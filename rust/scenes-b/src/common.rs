//! Shared math, noise, dithering, and palette LUT helpers for scenes-b.

pub const W: usize = 300;
pub const H: usize = 150;
pub const N: usize = W * H;
pub const SCALE: f32 = 1.5;
pub const INV_S: f32 = 2.0 / 3.0;

pub const GLYPHS: [u32; 3] = [
    0x00B7, // '·'
    0x2022, // '•'
    0x25CF, // '●'
];

pub const COVER: [f32; 4] = [0.0, 0.3, 0.6, 1.0];

pub const BAYER: [f32; 16] = [
    0.0 / 16.0 - 0.47,  8.0 / 16.0 - 0.47,  2.0 / 16.0 - 0.47, 10.0 / 16.0 - 0.47,
    12.0 / 16.0 - 0.47, 4.0 / 16.0 - 0.47, 14.0 / 16.0 - 0.47,  6.0 / 16.0 - 0.47,
    3.0 / 16.0 - 0.47, 11.0 / 16.0 - 0.47,  1.0 / 16.0 - 0.47,  9.0 / 16.0 - 0.47,
    15.0 / 16.0 - 0.47, 7.0 / 16.0 - 0.47, 13.0 / 16.0 - 0.47,  5.0 / 16.0 - 0.47,
];

#[inline(always)]
pub fn clamp01(v: f32) -> f32 {
    if v < 0.0 {
        0.0
    } else if v > 1.0 {
        1.0
    } else {
        v
    }
}

#[inline(always)]
pub fn smooth(a: f32, b: f32, v: f32) -> f32 {
    let k = clamp01((v - a) / (b - a));
    k * k * (3.0 - 2.0 * k)
}

#[inline(always)]
pub fn mix(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

#[inline(always)]
pub fn hash(x: i32, y: i32) -> f32 {
    let mut h = x.wrapping_mul(374761393).wrapping_add(y.wrapping_mul(668265263));
    h = (h ^ ((h as u32 >> 13) as i32)).wrapping_mul(1274126177);
    let u = (h ^ ((h as u32 >> 16) as i32)) as u32;
    (u as f32) / 4294967296.0
}

#[inline]
pub fn noise_p(x: f32, y: f32, period: i32) -> f32 {
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let fx = x - (xi as f32);
    let fy = y - (yi as f32);
    let u = fx * fx * (3.0 - 2.0 * fx);
    let v = fy * fy * (3.0 - 2.0 * fy);
    let (x0, x1) = if period > 0 {
        let m = ((xi % period) + period) % period;
        (m, (m + 1) % period)
    } else {
        (xi, xi + 1)
    };
    let a = hash(x0, yi);
    let b = hash(x1, yi);
    let c = hash(x0, yi + 1);
    let d = hash(x1, yi + 1);
    a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v
}

#[inline]
pub fn fbm_p(x: f32, y: f32, octaves: usize, period: f32) -> f32 {
    let mut s = 0.0f32;
    let mut n = 0.0f32;
    let mut amp = 0.5f32;
    let mut f = 1.0f32;
    for _ in 0..octaves {
        s += amp * noise_p(x * f, y * f, (period * f) as i32);
        n += amp;
        amp *= 0.5;
        f *= 2.0;
    }
    s / n
}

/// Value noise wrapping in y when `period > 0` (used by night-highway).
#[inline]
pub fn noise_py(x: f32, y: f32, period: i32) -> f32 {
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let fx = x - (xi as f32);
    let fy = y - (yi as f32);
    let u = fx * fx * (3.0 - 2.0 * fx);
    let v = fy * fy * (3.0 - 2.0 * fy);
    let (y0, y1) = if period > 0 {
        let m = ((yi % period) + period) % period;
        (m, (m + 1) % period)
    } else {
        (yi, yi + 1)
    };
    let a = hash(xi, y0);
    let b = hash(xi + 1, y0);
    let c = hash(xi, y1);
    let d = hash(xi + 1, y1);
    a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v
}

#[inline]
pub fn fbm_py(x: f32, y: f32, octaves: usize, period: f32) -> f32 {
    let mut s = 0.0f32;
    let mut n = 0.0f32;
    let mut amp = 0.5f32;
    let mut f = 1.0f32;
    for _ in 0..octaves {
        s += amp * noise_py(x * f, y * f, (period * f) as i32);
        n += amp;
        amp *= 0.5;
        f *= 2.0;
    }
    s / n
}

pub struct PaletteLut {
    pub lut: [u8; 32768],
}

impl PaletteLut {
    pub fn new(palette: &[[u8; 3]]) -> Self {
        let mut lut = [0u8; 32768];
        let mut pf = [[0.0f32; 3]; 64];
        let len = palette.len().min(64);
        for i in 0..len {
            pf[i] = [
                palette[i][0] as f32 / 255.0,
                palette[i][1] as f32 / 255.0,
                palette[i][2] as f32 / 255.0,
            ];
        }
        for ir in 0..32 {
            let r = (ir as f32 + 0.5) / 32.0;
            for ig in 0..32 {
                let g = (ig as f32 + 0.5) / 32.0;
                for ib in 0..32 {
                    let b = (ib as f32 + 0.5) / 32.0;
                    let mut best = 0u8;
                    let mut bd = 1e9f32;
                    for i in 0..len {
                        let dr = pf[i][0] - r;
                        let dg = pf[i][1] - g;
                        let db = pf[i][2] - b;
                        let d = 0.3 * dr * dr + 0.5 * dg * dg + 0.2 * db * db;
                        if d < bd {
                            bd = d;
                            best = i as u8;
                        }
                    }
                    lut[(ir << 10) | (ig << 5) | ib] = best;
                }
            }
        }
        Self { lut }
    }

    #[inline(always)]
    pub fn nearest(&self, r: f32, g: f32, b: f32) -> u8 {
        let ir = ((r * 31.99) as i32).clamp(0, 31) as usize;
        let ig = ((g * 31.99) as i32).clamp(0, 31) as usize;
        let ib = ((b * 31.99) as i32).clamp(0, 31) as usize;
        self.lut[(ir << 10) | (ig << 5) | ib]
    }
}

#[inline(always)]
pub fn write_halftone_cell(
    cells: &mut [u8],
    k: usize,
    r: usize,
    x: usize,
    cr: f32,
    cg: f32,
    cb: f32,
    level: f32,
    dither: f32,
    lut: &PaletteLut,
    palette: &[[u8; 3]],
) {
    let step = (level * 3.0 + dither).round().clamp(0.0, 3.0) as usize;
    let off = k * 4;
    if step == 0 {
        cells[off] = 255;
        cells[off + 1] = 0;
        cells[off + 2] = 0;
        cells[off + 3] = 0;
    } else {
        let peak = cr.max(cg).max(cb).max(1e-4);
        let want = ((level + 0.06) / COVER[step]).min(1.0);
        let s = (0.3 + 0.7 * want) / peak;
        let idx = lut.nearest(clamp01(cr * s), clamp01(cg * s), clamp01(cb * s)) as usize;
        let col = palette[idx];
        cells[off] = (step - 1) as u8;
        cells[off + 1] = col[0];
        cells[off + 2] = col[1];
        cells[off + 3] = col[2];
    }
    let _ = (r, x);
}
