pub const W: usize = 300;
pub const H: usize = 150;
pub const N: usize = W * H;
pub const INV_S: f32 = 2.0 / 3.0;
pub const SCALE: f32 = 1.5;

/// UTF-32 codepoints for "·•●" (indices 0, 1, 2). Space is 255 (empty).
pub const GLYPHS: [u32; 3] = [0x00B7, 0x2022, 0x25CF];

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
    let mut h = x.wrapping_mul(374761393).wrapping_add(y.wrapping_mul(668265263)) as u32;
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    ((h ^ (h >> 16)) as f32) / 4294967296.0
}

#[inline(always)]
pub fn noise(x: f32, y: f32) -> f32 {
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let fx = x - (xi as f32);
    let fy = y - (yi as f32);
    let u = fx * fx * (3.0 - 2.0 * fx);
    let v = fy * fy * (3.0 - 2.0 * fy);
    let a = hash(xi, yi);
    let b = hash(xi + 1, yi);
    let c = hash(xi, yi + 1);
    let d = hash(xi + 1, yi + 1);
    a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v
}

#[inline(always)]
pub fn noise_p(x: f32, y: f32, period: i32) -> f32 {
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let fx = x - (xi as f32);
    let fy = y - (yi as f32);
    let u = fx * fx * (3.0 - 2.0 * fx);
    let v = fy * fy * (3.0 - 2.0 * fy);
    let (x0, x1) = if period != 0 {
        let p0 = xi.rem_euclid(period);
        (p0, (p0 + 1) % period)
    } else {
        (xi, xi + 1)
    };
    let a = hash(x0, yi);
    let b = hash(x1, yi);
    let c = hash(x0, yi + 1);
    let d = hash(x1, yi + 1);
    a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v
}

#[inline(always)]
pub fn fbm(x: f32, y: f32, octaves: usize) -> f32 {
    let mut s = 0.0;
    let mut n = 0.0;
    let mut amp = 0.5;
    let mut f = 1.0;
    for _ in 0..octaves {
        s += amp * noise(x * f, y * f);
        n += amp;
        amp *= 0.5;
        f *= 2.0;
    }
    s / n
}

#[inline(always)]
pub fn fbm_p(x: f32, y: f32, octaves: usize, period: f32) -> f32 {
    let mut s = 0.0;
    let mut n = 0.0;
    let mut amp = 0.5;
    let mut f = 1.0;
    for _ in 0..octaves {
        s += amp * noise_p(x * f, y * f, (period * f) as i32);
        n += amp;
        amp *= 0.5;
        f *= 2.0;
    }
    s / n
}

#[inline(always)]
pub fn ridged(x: f32, y: f32, octaves: usize) -> f32 {
    let mut s = 0.0;
    let mut n = 0.0;
    let mut amp = 0.5;
    let mut f = 1.0;
    for i in 0..octaves {
        let v = 1.0 - (2.0 * noise(x * f + (i as f32) * 17.3, y * f) - 1.0).abs();
        s += amp * v * v;
        n += amp;
        amp *= 0.5;
        f *= 2.1;
    }
    s / n
}

pub struct PaletteLut {
    pub rgb: &'static [[u8; 3]],
    pub lut: [u8; 32768],
}

impl PaletteLut {
    pub fn new(rgb: &'static [[u8; 3]]) -> Self {
        Self {
            rgb,
            lut: [255; 32768],
        }
    }

    #[inline(always)]
    pub fn nearest(&mut self, r: f32, g: f32, b: f32) -> u8 {
        let ri = ((r * 31.99) as usize).min(31);
        let gi = ((g * 31.99) as usize).min(31);
        let bi = ((b * 31.99) as usize).min(31);
        let k = (ri << 10) | (gi << 5) | bi;
        let cached = self.lut[k];
        if cached != 255 {
            return cached;
        }
        let mut best = 0u8;
        let mut bd = 1e9f32;
        for (i, &[pr, pg, pb]) in self.rgb.iter().enumerate() {
            let dr = (pr as f32) / 255.0 - r;
            let dg = (pg as f32) / 255.0 - g;
            let db = (pb as f32) / 255.0 - b;
            let d = 0.3 * dr * dr + 0.5 * dg * dg + 0.2 * db * db;
            if d < bd {
                bd = d;
                best = i as u8;
            }
        }
        self.lut[k] = best;
        best
    }

    #[inline(always)]
    pub fn write_halftone(
        &mut self,
        cells: &mut [u8],
        k: usize,
        r: usize,
        x: usize,
        cr: f32,
        cg: f32,
        cb: f32,
        level: f32,
        peak: f32,
    ) {
        let dither = BAYER[(r & 3) * 4 + (x & 3)];
        let step = ((level * 3.0 + dither).round() as i32).clamp(0, 3) as usize;
        let off = k * 4;
        if step == 0 {
            cells[off] = 255;
            cells[off + 1] = 0;
            cells[off + 2] = 0;
            cells[off + 3] = 0;
        } else {
            let want = ((level + 0.06) / COVER[step]).min(1.0);
            let s = (0.3 + 0.7 * want) / peak;
            let idx = self.nearest(clamp01(cr * s), clamp01(cg * s), clamp01(cb * s)) as usize;
            let [pr, pg, pb] = self.rgb[idx];
            cells[off] = (step - 1) as u8;
            cells[off + 1] = pr;
            cells[off + 2] = pg;
            cells[off + 3] = pb;
        }
    }
}
