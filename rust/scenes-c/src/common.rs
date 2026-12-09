pub const W: usize = 300;
pub const H: usize = 150;
pub const N: usize = W * H;
pub const INV_S: f32 = 2.0 / 3.0;
pub const SCALE: f32 = 1.5;
pub const TAU: f32 = core::f32::consts::TAU;
pub const PI: f32 = core::f32::consts::PI;

pub const COVER: [f32; 4] = [0.0, 0.3, 0.6, 1.0];

pub const BAYER: [f32; 16] = [
    0.0 / 16.0 - 0.47,
    8.0 / 16.0 - 0.47,
    2.0 / 16.0 - 0.47,
    10.0 / 16.0 - 0.47,
    12.0 / 16.0 - 0.47,
    4.0 / 16.0 - 0.47,
    14.0 / 16.0 - 0.47,
    6.0 / 16.0 - 0.47,
    3.0 / 16.0 - 0.47,
    11.0 / 16.0 - 0.47,
    1.0 / 16.0 - 0.47,
    9.0 / 16.0 - 0.47,
    15.0 / 16.0 - 0.47,
    7.0 / 16.0 - 0.47,
    13.0 / 16.0 - 0.47,
    5.0 / 16.0 - 0.47,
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
pub fn mix(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

#[inline(always)]
pub fn smooth(a: f32, b: f32, v: f32) -> f32 {
    let k = clamp01((v - a) / (b - a));
    k * k * (3.0 - 2.0 * k)
}

#[inline(always)]
pub fn hash(x: i32, y: i32) -> f32 {
    let mut h = x.wrapping_mul(374761393).wrapping_add(y.wrapping_mul(668265263));
    h = (h ^ ((h as u32 >> 13) as i32)).wrapping_mul(1274126177);
    let u = (h as u32) ^ ((h as u32) >> 16);
    (u as f32) / 4294967296.0
}

#[inline]
pub fn noise(x: f32, y: f32) -> f32 {
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let fx = x - xi as f32;
    let fy = y - yi as f32;
    let u = fx * fx * (3.0 - 2.0 * fx);
    let v = fy * fy * (3.0 - 2.0 * fy);
    let a = hash(xi, yi);
    let b = hash(xi + 1, yi);
    let c = hash(xi, yi + 1);
    let d = hash(xi + 1, yi + 1);
    a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v
}

#[inline]
pub fn noise_wrap(x: f32, y: f32, px: i32, py: i32) -> f32 {
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let fx = x - xi as f32;
    let fy = y - yi as f32;
    let u = fx * fx * (3.0 - 2.0 * fx);
    let v = fy * fy * (3.0 - 2.0 * fy);
    let (x0, x1) = if px > 0 {
        let m = xi.rem_euclid(px);
        (m, (m + 1) % px)
    } else {
        (xi, xi + 1)
    };
    let (y0, y1) = if py > 0 {
        let m = yi.rem_euclid(py);
        (m, (m + 1) % py)
    } else {
        (yi, yi + 1)
    };
    let a = hash(x0, y0);
    let b = hash(x1, y0);
    let c = hash(x0, y1);
    let d = hash(x1, y1);
    a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v
}

#[inline]
pub fn fbm(x: f32, y: f32, octaves: usize) -> f32 {
    let mut s = 0.0f32;
    let mut n = 0.0f32;
    let mut amp = 0.5f32;
    let mut f = 1.0f32;
    for _ in 0..octaves {
        s += amp * noise(x * f, y * f);
        n += amp;
        amp *= 0.5;
        f *= 2.0;
    }
    s / n
}

#[inline]
pub fn fbm_wrap(x: f32, y: f32, octaves: usize, px: i32, py: i32) -> f32 {
    let mut s = 0.0f32;
    let mut n = 0.0f32;
    let mut amp = 0.5f32;
    let mut f = 1.0f32;
    let mut fi = 1i32;
    for _ in 0..octaves {
        s += amp * noise_wrap(x * f, y * f, px * fi, py * fi);
        n += amp;
        amp *= 0.5;
        f *= 2.0;
        fi *= 2;
    }
    s / n
}

pub struct PaletteLut {
    palette_f: Vec<[f32; 3]>,
    palette_u8: Vec<[u8; 3]>,
    lut: Vec<u8>,
}

impl PaletteLut {
    pub fn new(hexes: &[u32]) -> Self {
        let mut palette_f = Vec::with_capacity(hexes.len());
        let mut palette_u8 = Vec::with_capacity(hexes.len());
        for &c in hexes {
            let r = ((c >> 16) & 0xff) as u8;
            let g = ((c >> 8) & 0xff) as u8;
            let b = (c & 0xff) as u8;
            palette_u8.push([r, g, b]);
            palette_f.push([r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0]);
        }
        Self {
            palette_f,
            palette_u8,
            lut: vec![255u8; 32768],
        }
    }

    #[inline]
    pub fn nearest_rgb(&mut self, r: f32, g: f32, b: f32) -> [u8; 3] {
        let kr = ((r * 31.99) as i32).clamp(0, 31) as usize;
        let kg = ((g * 31.99) as i32).clamp(0, 31) as usize;
        let kb = ((b * 31.99) as i32).clamp(0, 31) as usize;
        let k = (kr << 10) | (kg << 5) | kb;
        let cached = self.lut[k];
        if cached != 255 {
            return self.palette_u8[cached as usize];
        }
        let mut best = 0usize;
        let mut bd = 1e9f32;
        for (i, p) in self.palette_f.iter().enumerate() {
            let dr = p[0] - r;
            let dg = p[1] - g;
            let db = p[2] - b;
            let d = 0.3 * dr * dr + 0.5 * dg * dg + 0.2 * db * db;
            if d < bd {
                bd = d;
                best = i;
            }
        }
        self.lut[k] = best as u8;
        self.palette_u8[best]
    }
}

#[inline(always)]
pub fn write_halftone(
    cells: &mut [u8],
    lut: &mut PaletteLut,
    k: usize,
    r: usize,
    x: usize,
    cr: f32,
    cg: f32,
    cb: f32,
    floor: f32,
    fade: f32,
    dim_shadows: bool,
) {
    let peak = cr.max(cg).max(cb).max(1e-4);
    let level = clamp01(floor + (1.0 - floor) * peak.powf(0.85) * 0.95) * fade;
    let step = (level * 3.0 + BAYER[(r & 3) * 4 + (x & 3)]).round().clamp(0.0, 3.0) as usize;
    let off = k * 4;
    if step == 0 {
        cells[off] = 255;
        cells[off + 1] = 0;
        cells[off + 2] = 0;
        cells[off + 3] = 0;
    } else {
        let want = ((level + 0.06) / COVER[step]).min(1.0);
        let s = if dim_shadows {
            ((0.3 + 0.7 * want) * (0.4 + 0.6 * smooth(0.14, 0.5, level))) / peak
        } else {
            (0.3 + 0.7 * want) / peak
        };
        let rgb = lut.nearest_rgb(clamp01(cr * s), clamp01(cg * s), clamp01(cb * s));
        cells[off] = (step - 1) as u8;
        cells[off + 1] = rgb[0];
        cells[off + 2] = rgb[1];
        cells[off + 3] = rgb[2];
    }
}
