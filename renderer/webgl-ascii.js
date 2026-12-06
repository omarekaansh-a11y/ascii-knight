/**
 * WebGL2 (with WebGL1 fallback) ASCII Grid & Bloom Renderer.
 *
 * Shared WASM/WebGL ABI:
 * - Cell buffer: cols * rows * 4 bytes (RGBA8): [glyph_idx, r, g, b]
 *   where glyph_idx === 255 means empty/transparent cell.
 * - Glyphs table: UTF-32 codepoints for glyph indices 0..len-1 (max 254).
 */

const ATLAS_GRID = 16; // 16x16 = 256 slots (0..254 glyphs, 255 = empty)
const DEFAULT_FONT_STACK = 'Menlo, Consolas, "DejaVu Sans Mono", ui-monospace, SFMono-Regular, monospace';

/**
 * Check whether WebGL2 or WebGL1 is supported in the current environment.
 * @returns {boolean}
 */
export function isWebGLSupported() {
  if (typeof document === 'undefined') return false;
  try {
    const canvas = document.createElement('canvas');
    const attrs = { alpha: false, antialias: false, depth: false, stencil: false };
    return !!(
      canvas.getContext('webgl2', attrs) ||
      canvas.getContext('webgl', attrs) ||
      canvas.getContext('experimental-webgl', attrs)
    );
  } catch {
    return false;
  }
}

/**
 * Parse a CSS color string or RGB array into normalized [r, g, b] floats in [0, 1].
 * @param {string|number[]|Float32Array|Uint8Array} ground
 * @returns {[number, number, number]}
 */
function parseGroundColor(ground) {
  if (!ground) return [0x14 / 255, 0x15 / 255, 0x18 / 255];
  if (Array.isArray(ground) || ArrayBuffer.isView(ground)) {
    const r = Number(ground[0]) || 0;
    const g = Number(ground[1]) || 0;
    const b = Number(ground[2]) || 0;
    const scale = (r > 1 || g > 1 || b > 1) ? 1 / 255 : 1;
    return [r * scale, g * scale, b * scale];
  }
  if (typeof ground === 'string') {
    const s = ground.trim();
    if (s.startsWith('#')) {
      if (s.length === 4) {
        return [
          parseInt(s[1] + s[1], 16) / 255,
          parseInt(s[2] + s[2], 16) / 255,
          parseInt(s[3] + s[3], 16) / 255,
        ];
      }
      if (s.length >= 7) {
        return [
          parseInt(s.slice(1, 3), 16) / 255,
          parseInt(s.slice(3, 5), 16) / 255,
          parseInt(s.slice(5, 7), 16) / 255,
        ];
      }
    }
    const m = s.match(/[\d.]+/g);
    if (m && m.length >= 3) {
      return [Number(m[0]) / 255, Number(m[1]) / 255, Number(m[2]) / 255];
    }
  }
  return [0x14 / 255, 0x15 / 255, 0x18 / 255];
}

function compileShader(gl, type, source) {
  const shader = gl.createShader(type);
  gl.shaderSource(shader, source);
  gl.compileShader(shader);
  if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
    const log = gl.getShaderInfoLog(shader) || 'Unknown shader compile error';
    gl.deleteShader(shader);
    throw new Error(`WebGL shader error: ${log}`);
  }
  return shader;
}

function createProgram(gl, vsSource, fsSource) {
  const vs = compileShader(gl, gl.VERTEX_SHADER, vsSource);
  const fs = compileShader(gl, gl.FRAGMENT_SHADER, fsSource);
  const prog = gl.createProgram();
  gl.attachShader(prog, vs);
  gl.attachShader(prog, fs);
  gl.bindAttribLocation(prog, 0, 'aPos');
  gl.linkProgram(prog);
  gl.deleteShader(vs);
  gl.deleteShader(fs);
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
    const log = gl.getProgramInfoLog(prog) || 'Unknown program link error';
    gl.deleteProgram(prog);
    throw new Error(`WebGL program link error: ${log}`);
  }
  return prog;
}

function buildShaders(isWebGL2) {
  const vs = isWebGL2
    ? `#version 300 es
layout(location = 0) in vec2 aPos;
out vec2 vUv;
void main() {
  vUv = aPos * 0.5 + 0.5;
  gl_Position = vec4(aPos, 0.0, 1.0);
}`
    : `attribute vec2 aPos;
varying vec2 vUv;
void main() {
  vUv = aPos * 0.5 + 0.5;
  gl_Position = vec4(aPos, 0.0, 1.0);
}`;

  const asciiFsBody = (sampleFn, fragOut, fragDecl) => `${fragDecl}
precision highp float;
${isWebGL2 ? 'in' : 'varying'} vec2 vUv;

uniform sampler2D uCellTex;
uniform sampler2D uAtlasTex;
uniform vec2 uGridSize;     // (cols, rows)
uniform vec2 uViewScale;    // aspect-fit scale
uniform vec2 uAtlasCellPx;  // (cellW, cellH) in atlas pixels
uniform vec2 uAtlasTexSize; // (atlasW, atlasH) in pixels
uniform vec3 uGround;
uniform float uCompositeGround; // 1.0 = composite over ground, 0.0 = transparent bg for bloom pass

void main() {
  vec2 gridUv = vec2(vUv.x, 1.0 - vUv.y);
  vec2 fittedUv = (gridUv - 0.5) * uViewScale + 0.5;

  if (fittedUv.x < 0.0 || fittedUv.x >= 1.0 || fittedUv.y < 0.0 || fittedUv.y >= 1.0) {
    ${fragOut} = uCompositeGround > 0.5 ? vec4(uGround, 1.0) : vec4(0.0);
    return;
  }

  vec2 cellCoord = floor(fittedUv * uGridSize);
  vec2 cellSampleUv = (cellCoord + 0.5) / uGridSize;
  vec4 cell = ${sampleFn}(uCellTex, cellSampleUv);

  float glyphIdx = floor(cell.r * 255.0 + 0.5);
  if (glyphIdx >= 254.5) {
    ${fragOut} = uCompositeGround > 0.5 ? vec4(uGround, 1.0) : vec4(0.0);
    return;
  }

  float col = mod(glyphIdx, 16.0);
  float row = floor(glyphIdx / 16.0);

  vec2 localUv = fract(fittedUv * uGridSize);
  // Clamp half-texel inward within the glyph cell to prevent atlas neighbor bleeding
  vec2 halfTexel = 0.5 / uAtlasCellPx;
  vec2 clampedLocal = clamp(localUv, halfTexel, 1.0 - halfTexel);

  vec2 atlasPx = (vec2(col, row) + clampedLocal) * uAtlasCellPx;
  vec2 atlasUv = atlasPx / uAtlasTexSize;

  float alpha = ${sampleFn}(uAtlasTex, atlasUv).a;
  vec3 fg = cell.gba;

  if (uCompositeGround > 0.5) {
    ${fragOut} = vec4(mix(uGround, fg, alpha), 1.0);
  } else {
    ${fragOut} = vec4(fg * alpha, alpha);
  }
}`;

  const asciiFs = isWebGL2
    ? `#version 300 es\n` + asciiFsBody('texture', 'fragColor', 'out vec4 fragColor;')
    : asciiFsBody('texture2D', 'gl_FragColor', '');

  const downsampleFs = isWebGL2
    ? `#version 300 es
precision highp float;
in vec2 vUv;
uniform sampler2D uSrcTex;
uniform vec2 uTexelSize;
out vec4 fragColor;
void main() {
  vec4 c = texture(uSrcTex, vUv) * 0.25;
  c += texture(uSrcTex, vUv + vec2(-uTexelSize.x, -uTexelSize.y)) * 0.1875;
  c += texture(uSrcTex, vUv + vec2( uTexelSize.x, -uTexelSize.y)) * 0.1875;
  c += texture(uSrcTex, vUv + vec2(-uTexelSize.x,  uTexelSize.y)) * 0.1875;
  c += texture(uSrcTex, vUv + vec2( uTexelSize.x,  uTexelSize.y)) * 0.1875;
  fragColor = c;
}`
    : `precision highp float;
varying vec2 vUv;
uniform sampler2D uSrcTex;
uniform vec2 uTexelSize;
void main() {
  vec4 c = texture2D(uSrcTex, vUv) * 0.25;
  c += texture2D(uSrcTex, vUv + vec2(-uTexelSize.x, -uTexelSize.y)) * 0.1875;
  c += texture2D(uSrcTex, vUv + vec2( uTexelSize.x, -uTexelSize.y)) * 0.1875;
  c += texture2D(uSrcTex, vUv + vec2(-uTexelSize.x,  uTexelSize.y)) * 0.1875;
  c += texture2D(uSrcTex, vUv + vec2( uTexelSize.x,  uTexelSize.y)) * 0.1875;
  gl_FragColor = c;
}`;

  const compositeFs = isWebGL2
    ? `#version 300 es
precision highp float;
in vec2 vUv;
uniform sampler2D uAsciiTex;
uniform sampler2D uBloomTex;
uniform vec3 uGround;
uniform float uBloomIntensity;
out vec4 fragColor;
void main() {
  vec4 ascii = texture(uAsciiTex, vUv);
  vec4 bloom = texture(uBloomTex, vUv);
  vec3 col = mix(uGround, ascii.rgb / max(ascii.a, 1e-4), ascii.a);
  col += bloom.rgb * uBloomIntensity;
  fragColor = vec4(col, 1.0);
}`
    : `precision highp float;
varying vec2 vUv;
uniform sampler2D uAsciiTex;
uniform sampler2D uBloomTex;
uniform vec3 uGround;
uniform float uBloomIntensity;
void main() {
  vec4 ascii = texture2D(uAsciiTex, vUv);
  vec4 bloom = texture2D(uBloomTex, vUv);
  vec3 col = mix(uGround, ascii.rgb / max(ascii.a, 1e-4), ascii.a);
  col += bloom.rgb * uBloomIntensity;
  gl_FragColor = vec4(col, 1.0);
}`;

  return { vs, asciiFs, downsampleFs, compositeFs };
}

/**
 * Create a WebGL2 (with WebGL1 fallback) ASCII Grid & Bloom Renderer.
 *
 * @param {HTMLCanvasElement} canvas
 * @param {object} [options]
 * @param {string} [options.fontFamily]
 * @param {number} [options.maxDpr=2]
 * @param {number} [options.cellAspect=2]
 * @returns {{
 *   setWallpaper: (cfg: { cols: number, rows: number, glyphs: Uint32Array|number[]|string[], ground?: string|number[], cover?: boolean, bloom?: boolean|number, cellAspect?: number }) => void,
 *   renderCellBuffer: (uint8Array: Uint8Array, t?: number) => void,
 *   resize: () => void,
 *   destroy: () => void,
 *   isWebGL2: boolean
 * }}
 */
export function createWebGLAsciiRenderer(canvas, options = {}) {
  if (!canvas) throw new Error('createWebGLAsciiRenderer: canvas is required');

  const ctxAttrs = {
    alpha: false,
    antialias: false,
    depth: false,
    stencil: false,
    premultipliedAlpha: false,
    preserveDrawingBuffer: false,
    powerPreference: 'high-performance',
  };

  let gl = canvas.getContext('webgl2', ctxAttrs);
  const isWebGL2 = !!gl;
  if (!gl) {
    gl = canvas.getContext('webgl', ctxAttrs) || canvas.getContext('experimental-webgl', ctxAttrs);
  }
  if (!gl) {
    throw new Error('WebGL is not supported in this browser');
  }

  const fontFamily = options.fontFamily || DEFAULT_FONT_STACK;
  const maxDpr = options.maxDpr || 2;
  const maxTexSize = gl.getParameter(gl.MAX_TEXTURE_SIZE) || 2048;

  const shaders = buildShaders(isWebGL2);
  const asciiProg = createProgram(gl, shaders.vs, shaders.asciiFs);
  const downsampleProg = createProgram(gl, shaders.vs, shaders.downsampleFs);
  const compositeProg = createProgram(gl, shaders.vs, shaders.compositeFs);

  // Uniform locations
  const uAscii = {
    uCellTex: gl.getUniformLocation(asciiProg, 'uCellTex'),
    uAtlasTex: gl.getUniformLocation(asciiProg, 'uAtlasTex'),
    uGridSize: gl.getUniformLocation(asciiProg, 'uGridSize'),
    uViewScale: gl.getUniformLocation(asciiProg, 'uViewScale'),
    uAtlasCellPx: gl.getUniformLocation(asciiProg, 'uAtlasCellPx'),
    uAtlasTexSize: gl.getUniformLocation(asciiProg, 'uAtlasTexSize'),
    uGround: gl.getUniformLocation(asciiProg, 'uGround'),
    uCompositeGround: gl.getUniformLocation(asciiProg, 'uCompositeGround'),
  };
  const uDown = {
    uSrcTex: gl.getUniformLocation(downsampleProg, 'uSrcTex'),
    uTexelSize: gl.getUniformLocation(downsampleProg, 'uTexelSize'),
  };
  const uComp = {
    uAsciiTex: gl.getUniformLocation(compositeProg, 'uAsciiTex'),
    uBloomTex: gl.getUniformLocation(compositeProg, 'uBloomTex'),
    uGround: gl.getUniformLocation(compositeProg, 'uGround'),
    uBloomIntensity: gl.getUniformLocation(compositeProg, 'uBloomIntensity'),
  };

  // Fullscreen quad geometry
  const quadBuf = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, quadBuf);
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);

  let vao = null;
  if (isWebGL2) {
    vao = gl.createVertexArray();
    gl.bindVertexArray(vao);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
    gl.bindVertexArray(null);
  }

  gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
  gl.disable(gl.DEPTH_TEST);
  gl.disable(gl.BLEND);

  // Textures
  const cellTex = gl.createTexture();
  gl.bindTexture(gl.TEXTURE_2D, cellTex);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);

  const atlasTex = gl.createTexture();
  gl.bindTexture(gl.TEXTURE_2D, atlasTex);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);

  // Offscreen atlas canvas
  const atlasCanvas = document.createElement('canvas');
  const atlasCtx = atlasCanvas.getContext('2d');

  // State
  let destroyed = false;
  let contextLost = false;
  let cols = 0;
  let rows = 0;
  let cellAspect = options.cellAspect || 2.0;
  let groundRgb = parseGroundColor(null);
  let useCover = true;
  let bloomIntensity = 0;
  let currentGlyphs = [];
  let atlasCellW = 32;
  let atlasCellH = 64;
  let atlasTexW = atlasCellW * ATLAS_GRID;
  let atlasTexH = atlasCellH * ATLAS_GRID;

  // Bloom FBOs: [fullResAscii, half, quarter, eighth]
  let fbos = [];

  function deleteFBOs() {
    for (let i = 0; i < fbos.length; i++) {
      gl.deleteFramebuffer(fbos[i].fbo);
      gl.deleteTexture(fbos[i].tex);
    }
    fbos = [];
  }

  function createFBO(w, h) {
    const tex = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);

    const fbo = gl.createFramebuffer();
    gl.bindFramebuffer(gl.FRAMEBUFFER, fbo);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    return { fbo, tex, w, h };
  }

  function ensureBloomFBOs() {
    if (bloomIntensity <= 0 || contextLost) return;
    const w = Math.max(1, canvas.width);
    const h = Math.max(1, canvas.height);
    if (fbos.length === 4 && fbos[0].w === w && fbos[0].h === h) return;

    deleteFBOs();
    const w1 = Math.max(1, Math.ceil(w / 2));
    const h1 = Math.max(1, Math.ceil(h / 2));
    const w2 = Math.max(1, Math.ceil(w / 4));
    const h2 = Math.max(1, Math.ceil(h / 4));
    const w3 = Math.max(1, Math.ceil(w / 8));
    const h3 = Math.max(1, Math.ceil(h / 8));
    fbos = [
      createFBO(w, h),
      createFBO(w1, h1),
      createFBO(w2, h2),
      createFBO(w3, h3),
    ];
  }

  function computeAtlasCellSize() {
    const dpr = Math.min(maxDpr, (typeof window !== 'undefined' && window.devicePixelRatio) || 1);
    const viewW = Math.max(1, canvas.width || 1280);
    const approxCellW = cols > 0 ? viewW / cols : 10;
    const targetW = Math.round(Math.max(24 * dpr, Math.min(64, approxCellW * 2)));
    const maxCellW = Math.floor(maxTexSize / ATLAS_GRID);
    const maxCellH = Math.floor(maxTexSize / ATLAS_GRID);

    let cw = Math.max(16, Math.min(maxCellW, targetW));
    let ch = Math.max(16, Math.min(maxCellH, Math.round(cw * cellAspect)));
    if (ch >= maxCellH) {
      cw = Math.max(16, Math.floor(ch / Math.max(0.25, cellAspect)));
    }
    return { cw, ch };
  }

  function rebuildAtlas(glyphs) {
    if (contextLost || !atlasCtx) return;
    const { cw, ch } = computeAtlasCellSize();
    atlasCellW = cw;
    atlasCellH = ch;
    atlasTexW = cw * ATLAS_GRID;
    atlasTexH = ch * ATLAS_GRID;

    atlasCanvas.width = atlasTexW;
    atlasCanvas.height = atlasTexH;
    atlasCtx.clearRect(0, 0, atlasTexW, atlasTexH);

    // Choose crisp font size so 'M' fills cell width without vertical clipping
    const fontSize = Math.max(8, Math.min(cw / 0.6, ch * (cellAspect < 1.35 ? 0.92 : 1.0)));
    atlasCtx.font = `${fontSize}px ${fontFamily}`;
    atlasCtx.textAlign = 'center';
    atlasCtx.textBaseline = 'middle';
    atlasCtx.fillStyle = '#ffffff';

    const count = Math.min(glyphs ? glyphs.length : 0, 255);
    for (let i = 0; i < count; i++) {
      const entry = glyphs[i];
      let chStr = '';
      if (typeof entry === 'number') {
        if (entry <= 32) continue;
        chStr = String.fromCodePoint(entry);
      } else if (typeof entry === 'string') {
        if (!entry || entry === ' ') continue;
        chStr = entry;
      } else {
        continue;
      }

      const col = i & 15;
      const row = i >> 4;
      const x = col * cw;
      const y = row * ch;

      atlasCtx.save();
      atlasCtx.beginPath();
      atlasCtx.rect(x, y, cw, ch);
      atlasCtx.clip();
      atlasCtx.fillText(chStr, x + cw * 0.5, y + ch * 0.5);
      atlasCtx.restore();
    }

    gl.bindTexture(gl.TEXTURE_2D, atlasTex);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, atlasCanvas);
  }

  function computeViewScale() {
    if (cols <= 0 || rows <= 0) return [1, 1];
    const vw = Math.max(1, canvas.width);
    const vh = Math.max(1, canvas.height);
    const viewAspect = vw / vh;
    const gridAspect = cols / (rows * cellAspect);

    if (useCover) {
      return viewAspect > gridAspect
        ? [1.0, gridAspect / viewAspect]
        : [viewAspect / gridAspect, 1.0];
    }
    return viewAspect > gridAspect
      ? [viewAspect / gridAspect, 1.0]
      : [1.0, gridAspect / viewAspect];
  }

  function drawQuad() {
    if (isWebGL2 && vao) {
      gl.bindVertexArray(vao);
      gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    } else {
      gl.bindBuffer(gl.ARRAY_BUFFER, quadBuf);
      gl.enableVertexAttribArray(0);
      gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
      gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    }
  }

  function resize() {
    if (destroyed) return;
    const dpr = Math.min(maxDpr, (typeof window !== 'undefined' && window.devicePixelRatio) || 1);
    const cssW = canvas.clientWidth || (typeof window !== 'undefined' ? window.innerWidth : 1280);
    const cssH = canvas.clientHeight || (typeof window !== 'undefined' ? window.innerHeight : 720);
    const targetW = Math.max(1, Math.round(cssW * dpr));
    const targetH = Math.max(1, Math.round(cssH * dpr));

    if (canvas.width !== targetW || canvas.height !== targetH) {
      canvas.width = targetW;
      canvas.height = targetH;
      if (bloomIntensity > 0) {
        ensureBloomFBOs();
      }
      if (cols > 0 && currentGlyphs.length > 0) {
        const { cw } = computeAtlasCellSize();
        if (Math.abs(cw - atlasCellW) > atlasCellW * 0.25) {
          rebuildAtlas(currentGlyphs);
        }
      }
    }
  }

  function setWallpaper(cfg) {
    if (destroyed || !cfg) return;
    const newCols = Math.max(1, cfg.cols | 0);
    const newRows = Math.max(1, cfg.rows | 0);
    const gridChanged = newCols !== cols || newRows !== rows;

    cols = newCols;
    rows = newRows;
    cellAspect = cfg.cellAspect > 0 ? cfg.cellAspect : (options.cellAspect || 2.0);
    groundRgb = parseGroundColor(cfg.ground);
    useCover = cfg.cover !== undefined ? !!cfg.cover : true;
    bloomIntensity = typeof cfg.bloom === 'number'
      ? Math.max(0, cfg.bloom)
      : (cfg.bloom ? 0.5 : 0);

    currentGlyphs = cfg.glyphs ? Array.from(cfg.glyphs) : [];

    resize();

    if (!contextLost) {
      if (gridChanged) {
        gl.bindTexture(gl.TEXTURE_2D, cellTex);
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, cols, rows, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
      }
      rebuildAtlas(currentGlyphs);
      if (bloomIntensity > 0) {
        ensureBloomFBOs();
      } else {
        deleteFBOs();
      }
    }
  }

  function renderCellBuffer(uint8Array /* , t */) {
    if (destroyed || contextLost || cols <= 0 || rows <= 0 || !uint8Array) return;
    const expectedBytes = cols * rows * 4;
    if (uint8Array.byteLength < expectedBytes) return;

    const uploadView = uint8Array.byteLength === expectedBytes
      ? uint8Array
      : uint8Array.subarray(0, expectedBytes);

    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, cellTex);
    gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, cols, rows, gl.RGBA, gl.UNSIGNED_BYTE, uploadView);

    gl.activeTexture(gl.TEXTURE1);
    gl.bindTexture(gl.TEXTURE_2D, atlasTex);

    const [sx, sy] = computeViewScale();

    if (bloomIntensity > 0) {
      ensureBloomFBOs();
      const fullFbo = fbos[0];

      // Pass 1: Render ASCII grid (transparent background) into fullFbo
      gl.bindFramebuffer(gl.FRAMEBUFFER, fullFbo.fbo);
      gl.viewport(0, 0, fullFbo.w, fullFbo.h);
      gl.useProgram(asciiProg);
      gl.uniform1i(uAscii.uCellTex, 0);
      gl.uniform1i(uAscii.uAtlasTex, 1);
      gl.uniform2f(uAscii.uGridSize, cols, rows);
      gl.uniform2f(uAscii.uViewScale, sx, sy);
      gl.uniform2f(uAscii.uAtlasCellPx, atlasCellW, atlasCellH);
      gl.uniform2f(uAscii.uAtlasTexSize, atlasTexW, atlasTexH);
      gl.uniform3f(uAscii.uGround, groundRgb[0], groundRgb[1], groundRgb[2]);
      gl.uniform1f(uAscii.uCompositeGround, 0.0);
      drawQuad();

      // Passes 2-4: Progressive 1/2 -> 1/4 -> 1/8 multi-tap downsample blur
      gl.useProgram(downsampleProg);
      gl.uniform1i(uDown.uSrcTex, 0);
      for (let i = 1; i < fbos.length; i++) {
        const src = fbos[i - 1];
        const dst = fbos[i];
        gl.bindFramebuffer(gl.FRAMEBUFFER, dst.fbo);
        gl.viewport(0, 0, dst.w, dst.h);
        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, src.tex);
        gl.uniform2f(uDown.uTexelSize, 1.0 / src.w, 1.0 / src.h);
        drawQuad();
      }

      // Pass 5: Composite ASCII + bloom over ground color to screen
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      gl.viewport(0, 0, canvas.width, canvas.height);
      gl.useProgram(compositeProg);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, fullFbo.tex);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, fbos[3].tex);
      gl.uniform1i(uComp.uAsciiTex, 0);
      gl.uniform1i(uComp.uBloomTex, 1);
      gl.uniform3f(uComp.uGround, groundRgb[0], groundRgb[1], groundRgb[2]);
      gl.uniform1f(uComp.uBloomIntensity, bloomIntensity);
      drawQuad();
    } else {
      // Single-pass crisp rendering directly to screen
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      gl.viewport(0, 0, canvas.width, canvas.height);
      gl.useProgram(asciiProg);
      gl.uniform1i(uAscii.uCellTex, 0);
      gl.uniform1i(uAscii.uAtlasTex, 1);
      gl.uniform2f(uAscii.uGridSize, cols, rows);
      gl.uniform2f(uAscii.uViewScale, sx, sy);
      gl.uniform2f(uAscii.uAtlasCellPx, atlasCellW, atlasCellH);
      gl.uniform2f(uAscii.uAtlasTexSize, atlasTexW, atlasTexH);
      gl.uniform3f(uAscii.uGround, groundRgb[0], groundRgb[1], groundRgb[2]);
      gl.uniform1f(uAscii.uCompositeGround, 1.0);
      drawQuad();
    }
  }

  function onContextLost(e) {
    e.preventDefault();
    contextLost = true;
  }

  function onContextRestored() {
    contextLost = false;
  }

  canvas.addEventListener('webglcontextlost', onContextLost, false);
  canvas.addEventListener('webglcontextrestored', onContextRestored, false);

  function destroy() {
    if (destroyed) return;
    destroyed = true;
    canvas.removeEventListener('webglcontextlost', onContextLost, false);
    canvas.removeEventListener('webglcontextrestored', onContextRestored, false);

    deleteFBOs();
    gl.deleteTexture(cellTex);
    gl.deleteTexture(atlasTex);
    gl.deleteBuffer(quadBuf);
    if (isWebGL2 && vao) gl.deleteVertexArray(vao);
    gl.deleteProgram(asciiProg);
    gl.deleteProgram(downsampleProg);
    gl.deleteProgram(compositeProg);
  }

  return {
    setWallpaper,
    renderCellBuffer,
    resize,
    destroy,
    isWebGL2,
  };
}
