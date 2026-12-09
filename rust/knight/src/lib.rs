mod knight_data;

use core::cell::UnsafeCell;
use core::f32::consts::{PI, TAU};
use knight_data::{KNIGHT_COLS as KC, KNIGHT_DATA, KNIGHT_ROWS as KR};

const LOOP: f32 = 2.4;
const P2: f32 = 2.0 * LOOP;
const WAVE: f32 = 3.2;
const BREATH: f32 = 0.9;
const SWAY: f32 = 0.7;
const CLOAK: f32 = 3.2;
const GRASS_WIND: f32 = 2.0;
const GRASS_HEIGHT: f32 = 1.7;
const HORIZON: f32 = 0.56;

const KNIGHT_RGB: [f32; 3] = [0.64, 0.66, 0.70];
const RED: [f32; 3] = [0.80, 0.09, 0.11];
const RED_DARK: [f32; 3] = [0.34, 0.02, 0.04];
const GRASS_FAR: [f32; 3] = [0.20, 0.27, 0.26];
const GRASS_NEAR: [f32; 3] = [0.32, 0.50, 0.28];
const GRASS_TIP: [f32; 3] = [0.82, 0.72, 0.40];

const LEVELS: [f32; 6] = [0.06, 0.18, 0.32, 0.48, 0.64, 0.80];

// Non-space glyphs: BUCKETS ("." ":-" "=+" "*%" "#" "@") + GRASS_CHARS ("|/\\',.+xX%&")
static GLYPHS: [u32; 20] = [
    '.' as u32,
    ':' as u32,
    '-' as u32,
    '=' as u32,
    '+' as u32,
    '*' as u32,
    '%' as u32,
    '#' as u32,
    '@' as u32,
    '|' as u32,
    '/' as u32,
    '\\' as u32,
    '\'' as u32,
    ',' as u32,
    '.' as u32,
    '+' as u32,
    'x' as u32,
    'X' as u32,
    '%' as u32,
    '&' as u32,
];

const START: [u8; 7] = [0, 0, 1, 3, 5, 7, 8];
const COUNT: [u32; 7] = [0, 1, 2, 2, 2, 1, 1];
const GRASS0: i8 = 9;
const FABRIC: i8 = 6;

const G_PIPE: i8 = 0;
const G_SLASH: i8 = 1;
const G_BACK: i8 = 2;
const G_TICK: i8 = 3;
const G_COMMA: i8 = 4;
const G_DOT: i8 = 5;

const CLOAK_PAD: usize = 8;
const K_STRIDE: usize = KC + CLOAK_PAD;
const NP: usize = 22;
const DETAIL: f32 = 1.5;

#[inline(always)]
fn clamp01(x: f32) -> f32 {
    if x < 0.0 {
        0.0
    } else if x > 1.0 {
        1.0
    } else {
        x
    }
}

#[inline(always)]
fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = clamp01((x - a) / (b - a));
    t * t * (3.0 - 2.0 * t)
}

#[inline(always)]
fn hash3(a: i32, b: i32, c: i32) -> u32 {
    let mut h = (a.wrapping_mul(73856093)
        ^ b.wrapping_mul(19349663)
        ^ c.wrapping_mul(83492791)) as u32;
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    h ^ (h >> 16)
}

#[inline(always)]
fn rnd(k: i32, n: i32) -> f32 {
    (hash3(k, n, 5150) as f64 / 4294967296.0) as f32
}

#[inline(always)]
fn lerp3(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] {
    let k = clamp01(k);
    [
        a[0] + (b[0] - a[0]) * k,
        a[1] + (b[1] - a[1]) * k,
        a[2] + (b[2] - a[2]) * k,
    ]
}

struct Strand {
    amp: f32,
    ph: f32,
    bx: [f32; 20],
    by: [f32; 20],
    nx: [f32; 20],
    ny: [f32; 20],
    base_w: [f32; 20],
    pts: [[f32; 2]; 20],
    hws: [f32; 20],
    dir_x: f32,
    dir_y: f32,
}

struct Wrap {
    pts: Vec<[f32; 2]>,
    work: Vec<[f32; 2]>,
    hws: Vec<f32>,
    av: Vec<f32>,
}

struct Particle {
    p: f32,
    s_idx: usize,
    ph0: f32,
    at_idx: usize,
    dist_scale: f32,
    lift_scale: f32,
}

struct Blade {
    x: f32,
    y: f32,
    h: f32,
    lean0: f32,
    ph: f32,
    ph2: f32,
    steps: usize,
    inv_steps: f32,
    br: f32,
    bg: f32,
    bb: f32,
    dr: f32,
    dg: f32,
    db: f32,
    wind_scale: f32,
    sway_scale: f32,
    lum_base: f32,
    tip_tint: f32,
    is_far: bool,
    x60: f32,
    x17: f32,
}

struct Fluff {
    k: usize,
    x0: f32,
    y0: f32,
    laps: f32,
    bob: f32,
    ph: f32,
}

struct KnightState {
    cols: usize,
    rows: usize,
    kx: i32,
    ky: i32,

    xc: Vec<f32>,
    yr: Vec<f32>,
    cell_hash: Vec<u32>,

    knight_lum: Vec<f32>,
    knight_mask: Vec<u8>,
    cloak_w: Vec<f32>,

    lum: Vec<f32>,
    rgb: Vec<f32>,
    is_knight: Vec<u8>,
    glyph: Vec<i8>,
    cells: Vec<u8>,

    strands: Vec<Strand>,
    wraps: Vec<Wrap>,
    particles: Vec<Particle>,
    blades: Vec<Blade>,
    front_from: Option<usize>,
    fluffs: Vec<Fluff>,

    av: [f32; 20],
    s_pow: [f32; 20],
    s_s2: [f32; 20],
    s_s13: [f32; 20],
    s_s26: [f32; 20],
    s_s17: [f32; 20],
    seg: [f32; 40 * 9],
}

impl KnightState {
    fn new(cols: u32, rows: u32) -> Self {
        let cols = (cols as usize).max(1);
        let rows = (rows as usize).max(1);
        let n = cols * rows;

        let kc_hi = (KC as f32 * DETAIL).round() as i32;
        let kr_hi = (KR as f32 * DETAIL).round() as i32;
        let kx = ((cols as i32 - kc_hi) as f32 * 0.5).floor() as i32;
        let ky = rows as i32 - kr_hi;

        let mut xc = Vec::with_capacity(cols);
        for c in 0..cols {
            xc.push((c as f32 + 0.5) * 0.5 / DETAIL);
        }
        let mut yr = Vec::with_capacity(rows);
        for r in 0..rows {
            yr.push((r as f32 + 0.5) / DETAIL);
        }

        let mut cell_hash = Vec::with_capacity(n);
        for r in 0..rows {
            for c in 0..cols {
                cell_hash.push(hash3(r as i32, c as i32, 1));
            }
        }

        let mut knight_lum = Vec::with_capacity(KC * KR);
        for &v in KNIGHT_DATA.iter() {
            knight_lum.push(v as f32 / 15.0);
        }

        let mut knight_mask = vec![0u8; KC * KR];
        for r in 0..KR {
            for c in 0..KC {
                let mut on = 0u8;
                'outer: for dr in -1i32..=1 {
                    for dc in -2i32..=2 {
                        let rr = r as i32 + dr;
                        let cc = c as i32 + dc;
                        if rr >= 0
                            && rr < KR as i32
                            && cc >= 0
                            && cc < KC as i32
                            && knight_lum[rr as usize * KC + cc as usize] > 0.08
                        {
                            on = 1;
                            break 'outer;
                        }
                    }
                }
                knight_mask[r * KC + c] = on;
            }
        }

        let mut cloak_w = vec![0.0f32; KR * K_STRIDE];
        for r in 0..KR {
            let rf = r as f32;
            let rw = smoothstep(12.0, 22.0, rf)
                * (1.0 - smoothstep(96.0, 106.0, rf))
                * (0.6 + 0.4 * smoothstep(40.0, 90.0, rf));
            for c in 0..K_STRIDE {
                cloak_w[r * K_STRIDE + c] =
                    smoothstep(KC as f32 * 0.63, KC as f32 * 0.97, c as f32) * rw;
            }
        }

        let ox = kx as f32 * 0.5 / DETAIL;
        let oy = ky as f32 / DETAIL;

        let mut av = [0.0f32; 20];
        let mut s_pow = [0.0f32; 20];
        let mut s_s2 = [0.0f32; 20];
        let mut s_s13 = [0.0f32; 20];
        let mut s_s26 = [0.0f32; 20];
        let mut s_s17 = [0.0f32; 20];
        for i in 0..20 {
            let s = i as f32 / 19.0;
            av[i] = s;
            s_pow[i] = s.powf(1.35);
            s_s2[i] = 0.35 * s * s;
            s_s13[i] = TAU * 1.3 * s;
            s_s26[i] = TAU * 2.6 * s;
            s_s17[i] = TAU * 1.7 * s;
        }

        let strand_defs: [([f32; 2], [f32; 2], [f32; 2], f32, f32, f32); 4] = [
            ([42.0, 24.0], [55.0, 17.0], [75.0, 8.5], 4.6, 0.9, 0.0),
            ([40.0, 26.0], [56.0, 24.0], [77.0, 30.0], 5.6, 1.0, 1.9),
            ([47.0, 20.0], [60.0, 12.0], [78.0, 4.0], 1.1, 1.3, 0.9),
            ([52.0, 29.0], [64.0, 32.0], [79.0, 38.0], 1.3, 1.2, 2.7),
        ];

        let mut strands = Vec::with_capacity(4);
        for &(r0, c0, t0, width, amp, ph) in &strand_defs {
            let r = [r0[0] + ox, r0[1] + oy];
            let cp = [c0[0] + ox, c0[1] + oy];
            let t = [t0[0] + ox, t0[1] + oy];
            let mut bx = [0.0f32; 20];
            let mut by = [0.0f32; 20];
            let mut nx = [0.0f32; 20];
            let mut ny = [0.0f32; 20];
            let mut base_w = [0.0f32; 20];
            for i in 0..20 {
                let s = i as f32 / 19.0;
                let u = 1.0 - s;
                bx[i] = u * u * r[0] + 2.0 * u * s * cp[0] + s * s * t[0];
                by[i] = u * u * r[1] + 2.0 * u * s * cp[1] + s * s * t[1];
                let tx = 2.0 * u * (cp[0] - r[0]) + 2.0 * s * (t[0] - cp[0]);
                let ty = 2.0 * u * (cp[1] - r[1]) + 2.0 * s * (t[1] - cp[1]);
                let tl = tx.hypot(ty) + 1e-9;
                nx[i] = -ty / tl;
                ny[i] = tx / tl;
                base_w[i] = width
                    * (0.7 + 0.3 * (PI * (s * 1.2).min(1.0)).sin())
                    * (1.0 - 0.25 * s);
            }
            let dx = t[0] - cp[0];
            let dy = t[1] - cp[1];
            let dl = dx.hypot(dy) + 1e-9;
            strands.push(Strand {
                amp,
                ph,
                bx,
                by,
                nx,
                ny,
                base_w,
                pts: [[0.0; 2]; 20],
                hws: [0.0; 20],
                dir_x: dx / dl,
                dir_y: dy / dl,
            });
        }

        let wrap_defs: [(&[[f32; 2]], &[f32]); 2] = [
            (
                &[
                    [24.5, 27.0],
                    [27.0, 29.5],
                    [31.0, 30.5],
                    [35.0, 28.5],
                    [39.0, 26.0],
                ],
                &[3.2, 3.6, 3.4, 3.2, 3.0],
            ),
            (&[[30.0, 30.0], [31.5, 32.5], [33.0, 33.6]], &[1.8, 1.5, 1.0]),
        ];
        let mut wraps = Vec::with_capacity(2);
        for &(pts_in, hws_in) in &wrap_defs {
            let pts: Vec<[f32; 2]> = pts_in.iter().map(|p| [p[0] + ox, p[1] + oy]).collect();
            let work = pts.clone();
            let hws = hws_in.to_vec();
            let len = pts.len();
            let av_w: Vec<f32> = (0..len).map(|k| k as f32 / (len - 1) as f32).collect();
            wraps.push(Wrap {
                pts,
                work,
                hws,
                av: av_w,
            });
        }

        let mut particles = Vec::with_capacity(NP);
        for p in 0..NP {
            let pi = p as i32;
            particles.push(Particle {
                p: p as f32,
                s_idx: p % 4,
                ph0: p as f32 / NP as f32,
                at_idx: (14 + (hash3(pi, 2, 9) % 6) as usize).min(19),
                dist_scale: 6.0 + 10.0 * rnd(pi, 3),
                lift_scale: 2.0 + 4.0 * rnd(pi, 4),
            });
        }

        let logical_cols = cols as f32 / DETAIL;
        let logical_rows = rows as f32 / DETAIL;
        let h0 = logical_rows * HORIZON;
        let n_blades = ((cols as f32) * 5.5).round() as usize;
        let mut blades = Vec::with_capacity(n_blades);
        for k in 0..n_blades {
            let ki = k as i32;
            let depth = rnd(ki, 1).powf(0.75);
            let x = rnd(ki, 2) * logical_cols * 0.5;
            let y = h0 + depth * (logical_rows + 3.0 - h0);
            let h = (0.8 + 10.0 * GRASS_HEIGHT * depth * depth)
                * (0.45 + 1.0 * rnd(ki, 3).powf(1.4))
                * (0.8 + 0.2 * GRASS_HEIGHT);
            let lean0 = 0.15 + (rnd(ki, 4) - 0.5) * 0.35;
            let ph = rnd(ki, 5) * TAU;
            let tint = rnd(ki, 6);
            let bc = lerp3(GRASS_FAR, GRASS_NEAR, depth);
            blades.push(Blade {
                x,
                y,
                h,
                lean0,
                ph,
                ph2: ph * 1.7,
                steps: 1,
                inv_steps: 1.0,
                br: bc[0],
                bg: bc[1],
                bb: bc[2],
                dr: GRASS_TIP[0] - bc[0],
                dg: GRASS_TIP[1] - bc[1],
                db: GRASS_TIP[2] - bc[2],
                wind_scale: 0.6 + 0.6 * depth,
                sway_scale: 0.5 + depth,
                lum_base: 0.12 + 0.32 * depth,
                tip_tint: 0.25 + 0.35 * tint,
                is_far: depth < 0.1,
                x60: x / 60.0,
                x17: TAU * (x / 17.0) + 1.3,
            });
        }
        blades.sort_by(|a, b| a.y.total_cmp(&b.y));
        let front_from = blades.iter().position(|b| b.y > logical_rows - 4.0);
        for (k, b) in blades.iter_mut().enumerate() {
            if let Some(ff) = front_from {
                if k >= ff && b.h > 10.0 {
                    b.h = 10.0;
                }
            }
            let steps = ((b.h * DETAIL).round() as usize).max(1);
            b.steps = steps;
            b.inv_steps = 1.0 / steps as f32;
        }

        let n_fluff = ((cols as f32) / 3.5).round() as usize;
        let mut fluffs = Vec::with_capacity(n_fluff);
        for k in 0..n_fluff {
            let ki = k as i32;
            fluffs.push(Fluff {
                k,
                x0: rnd(ki, 11) * logical_cols * 0.5,
                y0: h0 * (0.25 + 0.95 * rnd(ki, 12)),
                laps: (1 + (k % 2)) as f32,
                bob: 1.0 + 3.0 * rnd(ki, 13),
                ph: rnd(ki, 14) * TAU,
            });
        }

        Self {
            cols,
            rows,
            kx,
            ky,
            xc,
            yr,
            cell_hash,
            knight_lum,
            knight_mask,
            cloak_w,
            lum: vec![0.0; n],
            rgb: vec![0.0; n * 3],
            is_knight: vec![0; n],
            glyph: vec![-1; n],
            cells: vec![255; n * 4],
            strands,
            wraps,
            particles,
            blades,
            front_from,
            fluffs,
            av,
            s_pow,
            s_s2,
            s_s13,
            s_s26,
            s_s17,
            seg: [0.0; 40 * 9],
        }
    }

    #[inline(always)]
    fn set_cell(&mut self, i: usize, l: f32, r: f32, g: f32, b: f32, gl: i8) {
        self.lum[i] = l;
        self.is_knight[i] = 0;
        self.glyph[i] = gl;
        let j = i * 3;
        self.rgb[j] = r;
        self.rgb[j + 1] = g;
        self.rgb[j + 2] = b;
    }

    #[inline(always)]
    fn sample_knight(&self, x: f32, y: f32) -> f32 {
        if x < 0.0 || y < 0.0 || x > (KC - 1) as f32 || y > (KR - 1) as f32 {
            return 0.0;
        }
        let c0 = x.floor() as usize;
        let r0 = y.floor() as usize;
        let c1 = (c0 + 1).min(KC - 1);
        let r1 = (r0 + 1).min(KR - 1);
        let fx = x - c0 as f32;
        let fy = y - r0 as f32;
        let row0 = r0 * KC;
        let row1 = r1 * KC;
        (self.knight_lum[row0 + c0] * (1.0 - fx) + self.knight_lum[row0 + c1] * fx) * (1.0 - fy)
            + (self.knight_lum[row1 + c0] * (1.0 - fx) + self.knight_lum[row1 + c1] * fx) * fy
    }

    fn brush_cloth(
        &mut self,
        pts: &[[f32; 2]],
        hws: &[f32],
        av: &[f32],
        t: f32,
        k_id: i32,
        tatter: bool,
        ph: f32,
    ) {
        let n = pts.len();
        let ns = n - 1;
        let mut ymin = 1e9f32;
        let mut ymax = -1e9f32;
        let mut maxw = 0.0f32;
        for k in 0..n {
            ymin = ymin.min(pts[k][1]);
            ymax = ymax.max(pts[k][1]);
            maxw = maxw.max(hws[k]);
        }
        for s in 0..ns {
            let o = s * 9;
            let ax = pts[s][0];
            let ay = pts[s][1];
            let dx = pts[s + 1][0] - ax;
            let dy = pts[s + 1][1] - ay;
            self.seg[o] = ax;
            self.seg[o + 1] = ay;
            self.seg[o + 2] = dx;
            self.seg[o + 3] = dy;
            self.seg[o + 4] = 1.0 / (dx * dx + dy * dy + 1e-9);
            self.seg[o + 5] = hws[s];
            self.seg[o + 6] = hws[s + 1] - hws[s];
            self.seg[o + 7] = av[s];
            self.seg[o + 8] = av[s + 1] - av[s];
        }

        let r0 = (((ymin - maxw - 1.0) * DETAIL).floor().max(0.0) as usize).min(self.rows);
        let r1 = (((ymax + maxw + 1.0) * DETAIL).ceil().max(0.0) as usize).min(self.rows);
        let t_phase = -TAU * (t / LOOP) + ph + PI * 0.5;

        let red_r0 = RED_DARK[0];
        let red_g0 = RED_DARK[1];
        let red_b0 = RED_DARK[2];
        let red_dr = RED[0] - red_r0;
        let red_dg = RED[1] - red_g0;
        let red_db = RED[2] - red_b0;

        for r in r0..r1 {
            let py = self.yr[r];
            let mut rx0 = 1e9f32;
            let mut rx1 = -1e9f32;
            for s in 0..ns {
                let o = s * 9;
                let pw = self.seg[o + 5].max(self.seg[o + 5] + self.seg[o + 6]) + 1.0;
                let ya = self.seg[o + 1];
                let yb = ya + self.seg[o + 3];
                if py < ya.min(yb) - pw || py > ya.max(yb) + pw {
                    continue;
                }
                let xa = self.seg[o];
                let xb = xa + self.seg[o + 2];
                rx0 = rx0.min(xa.min(xb) - pw);
                rx1 = rx1.max(xa.max(xb) + pw);
            }
            if rx0 > rx1 {
                continue;
            }
            let c0 = (((rx0 * 2.0 * DETAIL).floor().max(0.0)) as usize).min(self.cols);
            let c1 = (((rx1 * 2.0 * DETAIL).ceil().max(0.0)) as usize).min(self.cols);
            let row_off = r * self.cols;
            for c in c0..c1 {
                let px = self.xc[c];
                let mut best = 1.0f32;
                let mut best_s = -1i32;
                let mut best_u = 0.0f32;
                for s in 0..ns {
                    let o = s * 9;
                    let qx = px - self.seg[o];
                    let qy = py - self.seg[o + 1];
                    let dx = self.seg[o + 2];
                    let dy = self.seg[o + 3];
                    let u = ((qx * dx + qy * dy) * self.seg[o + 4]).clamp(0.0, 1.0);
                    let ex = qx - dx * u;
                    let ey = qy - dy * u;
                    let mut hw = self.seg[o + 5] + self.seg[o + 6] * u;
                    if hw < 1e-3 {
                        hw = 1e-3;
                    }
                    let q2 = (ex * ex + ey * ey) / (hw * hw);
                    if q2 < best {
                        best = q2;
                        best_s = s as i32;
                        best_u = u;
                    }
                }
                if best_s < 0 {
                    continue;
                }
                let o = best_s as usize * 9;
                let cr = self.seg[o + 2] * (py - self.seg[o + 1])
                    - self.seg[o + 3] * (px - self.seg[o]);
                let a = self.seg[o + 7] + self.seg[o + 8] * best_u;
                let q = best.sqrt() * if cr > 0.0 { 1.0 } else if cr < 0.0 { -1.0 } else { 0.0 };

                let thr = if tatter { smoothstep(0.82, 1.0, a) } else { 0.0 };
                if thr > 0.0 {
                    let hn = (hash3((a * 55.0).floor() as i32, ((q + 1.0) * 2.5).floor() as i32, k_id + 7) % 1000) as f32 * 0.001;
                    let hn2 = (hash3((a * 40.0).floor() as i32, k_id, 3) % 1000) as f32 * 0.001;
                    if hn < thr * 0.45 || q.abs() > 1.0 - 0.35 * thr * hn2 {
                        continue;
                    }
                }
                let crest = 0.5 + 0.5 * (TAU * 1.3 * a + t_phase).cos();
                let across = 0.92 + 0.08 * (q * PI).cos();
                let rolled = 1.0 - 0.22 * smoothstep(0.72, 1.0, q.abs());
                let l = (0.4 + 0.32 * crest) * across * rolled;
                let lk = clamp01(0.2 + 0.8 * crest);
                let gl = FABRIC + (((l - 0.26) / 0.1).floor() as i32).clamp(0, 4) as i8;
                self.set_cell(
                    row_off + c,
                    l,
                    red_r0 + red_dr * lk,
                    red_g0 + red_dg * lk,
                    red_b0 + red_db * lk,
                    gl,
                );
            }
        }
    }

    fn scarf(&mut self, t: f32) {
        for k in 0..self.strands.len() {
            let ph = self.strands[k].ph;
            let amp = WAVE * self.strands[k].amp;
            let w_phase1 = -TAU * (t / LOOP) + ph;
            let w_phase2 = -TAU * (2.0 * t / LOOP) + ph * 1.7;
            let t_phase = -TAU * (t / LOOP) + ph + 1.0;

            let mut pts = [[0.0f32; 2]; 20];
            let mut hws = [0.0f32; 20];
            {
                let s = &mut self.strands[k];
                for i in 0..20 {
                    let w1 = (self.s_s13[i] + w_phase1).sin();
                    let w2 = (self.s_s26[i] + w_phase2).sin();
                    let d = amp * (self.s_pow[i] * w1 + self.s_s2[i] * w2);
                    pts[i][0] = s.bx[i] + s.nx[i] * d;
                    pts[i][1] = s.by[i] + s.ny[i] * d;
                    let twist = 0.78 + 0.22 * (self.s_s17[i] + t_phase).sin();
                    hws[i] = s.base_w[i] * twist;
                }
                s.pts = pts;
                s.hws = hws;
            }
            let av = self.av;
            self.brush_cloth(&pts, &hws, &av, t, k as i32, true, ph);
        }

        let wob = 0.35 * (TAU * t / LOOP).sin();
        for k in 0..self.wraps.len() {
            let mut work_buf = [[0.0f32; 2]; 8];
            let mut hws_buf = [0.0f32; 8];
            let mut av_buf = [0.0f32; 8];
            let len = {
                let w = &mut self.wraps[k];
                let len = w.pts.len();
                for i in 0..len {
                    let wy = w.pts[i][1] + wob * (i as f32 * 1.3 + k as f32).sin();
                    w.work[i][0] = w.pts[i][0];
                    w.work[i][1] = wy;
                    work_buf[i] = [w.pts[i][0], wy];
                    hws_buf[i] = w.hws[i];
                    av_buf[i] = w.av[i];
                }
                len
            };
            self.brush_cloth(
                &work_buf[..len],
                &hws_buf[..len],
                &av_buf[..len],
                t,
                9 + k as i32,
                false,
                0.7 + k as f32,
            );
        }

        let t_norm = t / (LOOP * 2.0);
        for p in 0..NP {
            let (s_idx, ph0, at_idx, dist_scale, lift_scale, pf) = {
                let pt = &self.particles[p];
                (
                    pt.s_idx,
                    pt.ph0,
                    pt.at_idx,
                    pt.dist_scale,
                    pt.lift_scale,
                    pt.p,
                )
            };
            let ph = (t_norm + ph0).rem_euclid(1.0);
            let s = &self.strands[s_idx];
            let at = s.pts[at_idx];
            let dist = ph * dist_scale;
            let x = at[0] + s.dir_x * dist + 1.5 * (TAU * ph * 2.0 + pf).sin();
            let y = at[1] + s.dir_y * dist - ph * lift_scale;
            let c = (x * 2.0 * DETAIL).floor() as i32;
            let r = (y * DETAIL).floor() as i32;
            if c < 0 || c >= self.cols as i32 || r < 0 || r >= self.rows as i32 {
                continue;
            }
            let i = r as usize * self.cols + c as usize;
            let l = 0.68 * (1.0 - 0.7 * ph) * smoothstep(0.0, 0.08, ph);
            if l > self.lum[i] {
                self.set_cell(i, l, RED[0], RED[1], RED[2], FABRIC);
            }
        }
    }

    fn blades(&mut self, t: f32, from: usize, to: usize) {
        let t_norm = t / P2;
        let wt2 = TAU * 2.0 * t_norm;
        let w3 = TAU * 3.0 * t_norm;
        let w5 = TAU * 5.0 * t_norm;

        for k in from..to {
            let b = &self.blades[k];
            let wave_phase = TAU * (b.x60 - t_norm);
            let g0 = 0.5 + 0.5 * wave_phase.sin();
            let gust = g0 * g0 * g0;
            let w = GRASS_WIND * (0.18 + 0.55 * gust + 0.12 * (b.x17 - wt2).sin());
            let mut lean = b.lean0
                + w * b.wind_scale
                + (0.35 * (w3 + b.ph).sin() + 0.15 * (w5 + b.ph2).sin()) * b.sway_scale;
            if lean < -1.1 {
                lean = -1.1;
            } else if lean > 1.5 {
                lean = 1.5;
            }
            let s0 = 0.5 + 0.5 * (wave_phase - 0.3).sin();
            let sheen = s0 * s0 * s0;

            let h = b.h;
            let steps = b.steps;
            let inv_steps = b.inv_steps;
            let lean_h = lean * h * 0.55;
            let lum_base = b.lum_base;
            let tip_tint = b.tip_tint;
            let sheen45 = 0.45 * sheen;
            let sheen7 = 0.7 * sheen;
            let br = b.br;
            let bg = b.bg;
            let bb = b.bb;
            let dr = b.dr;
            let dg = b.dg;
            let db = b.db;
            let is_far = b.is_far;
            let bx = b.x;
            let by = b.y;

            for s in 0..=steps {
                let u = s as f32 * inv_steps;
                let u2 = u * u;
                let x = bx + lean_h * u2;
                let y = by - h * u;
                let r = (y * DETAIL).floor() as i32;
                let c = (x * 2.0 * DETAIL).floor() as i32;
                if r < 0 || r >= self.rows as i32 || c < 0 || c >= self.cols as i32 {
                    continue;
                }
                let i = r as usize * self.cols + c as usize;
                let slope = 2.2 * lean * u;
                let g = if is_far {
                    if u > 0.5 { G_TICK } else { G_DOT }
                } else if u > 0.9 && steps > 2 {
                    if slope > 0.5 { G_TICK } else { G_COMMA }
                } else if slope > 0.6 {
                    G_SLASH
                } else if slope < -0.6 {
                    G_BACK
                } else {
                    G_PIPE
                };
                let l = lum_base * (0.7 + 0.3 * u) * (0.75 + sheen7 * u);
                if l >= self.lum[i] {
                    let mut tk = u2 * tip_tint + sheen45 * u;
                    if tk > 1.0 {
                        tk = 1.0;
                    }
                    self.lum[i] = l;
                    self.is_knight[i] = 0;
                    self.glyph[i] = g;
                    let j = i * 3;
                    self.rgb[j] = br + dr * tk;
                    self.rgb[j + 1] = bg + dg * tk;
                    self.rgb[j + 2] = bb + db * tk;
                }
            }
        }
    }

    fn fluff(&mut self, t: f32) {
        let span = (self.cols as f32 / DETAIL) * 0.5;
        let t_p2 = t / P2;
        let tau_t = TAU * t_p2;
        for idx in 0..self.fluffs.len() {
            let f = &self.fluffs[idx];
            let x = (f.x0 + span * f.laps * t_p2).rem_euclid(span);
            let y = f.y0 + f.bob * (tau_t + f.ph).sin();
            let r = (y * DETAIL).floor() as i32;
            let c = (x * 2.0 * DETAIL).floor() as i32;
            if r < 0 || r >= self.rows as i32 || c < 0 || c >= self.cols as i32 {
                continue;
            }
            let i = r as usize * self.cols + c as usize;
            if self.lum[i] < 0.1 {
                let gl = if f.k % 3 != 0 { G_DOT } else { FABRIC };
                self.lum[i] = 0.42;
                self.is_knight[i] = 0;
                self.glyph[i] = gl;
                let j = i * 3;
                self.rgb[j] = GRASS_TIP[0];
                self.rgb[j + 1] = GRASS_TIP[1];
                self.rgb[j + 2] = GRASS_TIP[2];
            }
        }
    }

    fn render(&mut self, t: f32) {
        self.lum.fill(0.0);
        self.glyph.fill(-1);
        self.is_knight.fill(0);

        let back_to = self.front_from.unwrap_or(self.blades.len());
        self.blades(t, 0, back_to);
        self.fluff(t);

        let t_loop = t / LOOP;
        let t_p2 = t / P2;
        let breath = BREATH * (0.5 - 0.5 * (TAU * t_p2).cos());
        let sway = SWAY * (TAU * t_p2 + 0.8).sin();

        let kr_hi = (KR as f32 * DETAIL).round() as usize;
        let ks_hi = (K_STRIDE as f32 * DETAIL).round() as usize;
        let inv_detail = 1.0 / DETAIL;

        for r in 0..kr_hi {
            let out_r = r as i32 + self.ky;
            if out_r < 0 || out_r >= self.rows as i32 {
                continue;
            }
            let rf = r as f32 * inv_detail;
            let wgt = smoothstep(KR as f32 * 0.92, KR as f32 * 0.35, rf);
            let row_lift = rf + breath * wgt;
            let row_sway = sway * wgt * wgt;
            let row_wave2 = 0.3 * (TAU * (2.0 * t_loop - rf / 9.0) + 1.1).sin();
            let row_phase1 = t_loop - rf / 22.0;
            let w_row_off = (rf as usize).min(KR - 1) * K_STRIDE;
            let out_row_off = out_r as usize * self.cols;

            for c in 0..ks_hi {
                let out_c = c as i32 + self.kx;
                if out_c >= self.cols as i32 {
                    break;
                }
                if out_c < 0 {
                    continue;
                }
                let cf = c as f32 * inv_detail;
                let w = self.cloak_w[w_row_off + (cf as usize).min(K_STRIDE - 1)];
                let mut dx = 0.0f32;
                let mut dy = 0.0f32;
                if w > 0.0 {
                    dx = CLOAK
                        * w
                        * (0.35
                            + 0.55 * (TAU * (row_phase1 - cf / 45.0)).sin()
                            + row_wave2);
                    dy = 0.35 * CLOAK * w * (TAU * (t_loop - cf / 16.0) + 0.5).sin();
                }
                let sx = cf - dx + row_sway;
                let sy = row_lift - dy;
                let l = self.sample_knight(sx, sy);
                let i = out_row_off + out_c as usize;
                if l < 0.06 {
                    let mr = sy.round() as i32;
                    let mc = sx.round() as i32;
                    if mr >= 0
                        && mr < KR as i32
                        && mc >= 0
                        && mc < KC as i32
                        && self.knight_mask[mr as usize * KC + mc as usize] != 0
                    {
                        self.lum[i] = 0.0;
                    }
                    continue;
                }
                self.lum[i] = l;
                self.glyph[i] = -1;
                self.is_knight[i] = 1;
                let j = i * 3;
                self.rgb[j] = KNIGHT_RGB[0];
                self.rgb[j + 1] = KNIGHT_RGB[1];
                self.rgb[j + 2] = KNIGHT_RGB[2];
            }
        }

        if let Some(ff) = self.front_from {
            self.blades(t, ff, self.blades.len());
        }
        self.scarf(t);

        let l0 = LEVELS[0];
        let l1 = LEVELS[1];
        let l2 = LEVELS[2];
        let l3 = LEVELS[3];
        let l4 = LEVELS[4];
        let l5 = LEVELS[5];

        let total = self.cols * self.rows;
        for i in 0..total {
            let l = self.lum[i];
            let g_idx = self.glyph[i];
            let out = i * 4;
            let glyph_out: u8 = if g_idx >= 0 {
                (GRASS0 + g_idx) as u8
            } else {
                if l < l0 {
                    self.cells[out] = 255;
                    self.cells[out + 1] = 0;
                    self.cells[out + 2] = 0;
                    self.cells[out + 3] = 0;
                    continue;
                }
                let level = if l < l2 {
                    if l < l1 { 1 } else { 2 }
                } else if l < l4 {
                    if l < l3 { 3 } else { 4 }
                } else if l < l5 {
                    5
                } else {
                    6
                };
                START[level] + (self.cell_hash[i] % COUNT[level]) as u8
            };
            let k = (if self.is_knight[i] != 0 {
                0.9
            } else {
                0.6 + 0.45 * l
            }) * 255.0;
            let j = i * 3;
            self.cells[out] = glyph_out;
            self.cells[out + 1] = (self.rgb[j] * k).clamp(0.0, 255.0) as u8;
            self.cells[out + 2] = (self.rgb[j + 1] * k).clamp(0.0, 255.0) as u8;
            self.cells[out + 3] = (self.rgb[j + 2] * k).clamp(0.0, 255.0) as u8;
        }
    }
}

struct StateCell(UnsafeCell<Option<KnightState>>);
unsafe impl Sync for StateCell {}

static STATE: StateCell = StateCell(UnsafeCell::new(None));

#[no_mangle]
pub extern "C" fn init(cols: u32, rows: u32) {
    unsafe {
        *STATE.0.get() = Some(KnightState::new(cols, rows));
    }
}

#[no_mangle]
pub extern "C" fn render(t: f32) {
    unsafe {
        if let Some(state) = (*STATE.0.get()).as_mut() {
            state.render(t);
        }
    }
}

#[no_mangle]
pub extern "C" fn get_cell_ptr() -> *const u8 {
    unsafe {
        match (*STATE.0.get()).as_ref() {
            Some(state) => state.cells.as_ptr(),
            None => core::ptr::null(),
        }
    }
}

#[no_mangle]
pub extern "C" fn get_cols() -> u32 {
    unsafe {
        match (*STATE.0.get()).as_ref() {
            Some(state) => state.cols as u32,
            None => 0,
        }
    }
}

#[no_mangle]
pub extern "C" fn get_rows() -> u32 {
    unsafe {
        match (*STATE.0.get()).as_ref() {
            Some(state) => state.rows as u32,
            None => 0,
        }
    }
}

#[no_mangle]
pub extern "C" fn get_glyphs_ptr() -> *const u32 {
    GLYPHS.as_ptr()
}

#[no_mangle]
pub extern "C" fn get_glyphs_len() -> u32 {
    GLYPHS.len() as u32
}
