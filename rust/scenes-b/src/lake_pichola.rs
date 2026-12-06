use crate::common::{
    clamp01, fbm_p, hash, mix, noise_p, smooth, write_halftone_cell, PaletteLut, BAYER, H, N, W,
};

const HORIZON: usize = 62;
const SUN_X: f32 = 58.0;
const SUN_Y: f32 = 48.0;
const LP_Y: usize = 72;
const PLINTH: usize = 54;
const CW: usize = 600;

const AIR: u8 = 0;
const FAR: u8 = 1;
const NEAR: u8 = 2;
const BUILT: u8 = 3;
const LAMP: u8 = 4;

const PALETTE: [[u8; 3]; 31] = [
    [0x1c, 0x10, 0x28], [0x2a, 0x18, 0x40], [0x3d, 0x20, 0x58], [0x55, 0x28, 0x6a],
    [0x6e, 0x31, 0x78], [0x8a, 0x3c, 0x7c], [0xa8, 0x47, 0x7a], [0xc8, 0x5a, 0x6e],
    [0xe0, 0x70, 0x4e], [0xf0, 0x8a, 0x40], [0xf8, 0xa8, 0x40], [0xff, 0xc6, 0x5a],
    [0xff, 0xe0, 0x8a], [0xff, 0xf2, 0xc8], [0xff, 0xfa, 0xf0],
    [0x2b, 0x1c, 0x40], [0x3c, 0x28, 0x52], [0x4f, 0x36, 0x66], [0x6a, 0x4a, 0x7e], [0x9a, 0x7a, 0xa0],
    [0xf6, 0xe6, 0xd0], [0xe8, 0xcd, 0xb0], [0xd4, 0xa8, 0x88], [0xb8, 0x8a, 0x78],
    [0x8e, 0x6a, 0x6a], [0x6a, 0x4a, 0x58], [0xc8, 0x8a, 0x9a],
    [0xff, 0xd0, 0x70], [0xff, 0x9a, 0x3c], [0xb8, 0x32, 0x3a], [0x14, 0x0c, 0x1c],
];

const BLOCKS: [(usize, usize, usize, bool); 8] = [
    (114, 125, 49, false),
    (125, 138, 41, false),
    (138, 144, 33, true),
    (144, 158, 38, false),
    (158, 165, 28, true),
    (165, 178, 36, false),
    (178, 184, 31, true),
    (184, 200, 40, false),
];

const SMALL: &[&str] = &[
    "...cccccc...",
    "..cccccccc..",
    "r..pssosp...",
    "r..pssssp...",
    "gggggggggggg",
    "hhhhhhhhhhhh",
    ".hhhhhhhhhh.",
];
const MEDIUM: &[&str] = &[
    ".....cccccccccc.....",
    "....cccccccccccc....",
    "...cccccccccccccc...",
    ".r...psssossssp.....",
    ".r...pssssssssp.....",
    ".r...pssssssssp.....",
    "gggggggggggggggggggg",
    "hhhhhhhhhhhhhhhhhhhh",
    ".hhhhhhhhhhhhhhhhhh.",
    "...hhhhhhhhhhhhhh...",
];
const LARGE: &[&str] = &[
    "........cccccccccccccc......",
    ".......cccccccccccccccc.....",
    "......cccccccccccccccccc....",
    "......cccccccccccccccccc....",
    "..r.....psssssssosssssp.....",
    "..r.....psssssssssssssp.....",
    ".rr.....psssssssssssssp.....",
    "..r.....psssssssssssssp.....",
    "gggggggggggggggggggggggggggg",
    "hhhhhhhhhhhhhhhhhhhhhhhhhhhh",
    ".hhhhhhhhhhhhhhhhhhhhhhhhhh.",
    "...hhhhhhhhhhhhhhhhhhhhhh...",
];

struct BoatDef {
    art: &'static [&'static str],
    y: i32,
    v: f32,
    x0: f32,
    h: f32,
    hull_row: usize,
}

const STOPS: [[f32; 4]; 6] = [
    [0.0, 0.05, 0.025, 0.12],
    [0.25, 0.18, 0.07, 0.27],
    [0.5, 0.7, 0.2, 0.42],
    [0.7, 1.0, 0.4, 0.3],
    [0.85, 1.0, 0.58, 0.3],
    [1.0, 1.0, 0.72, 0.4],
];

fn ramp(v: f32, i: usize) -> f32 {
    for s in 1..STOPS.len() {
        if v <= STOPS[s][0] {
            let a = STOPS[s - 1];
            let b = STOPS[s];
            return mix(a[i], b[i], (v - a[0]) / (b[0] - a[0]));
        }
    }
    STOPS[STOPS.len() - 1][i]
}

#[inline]
fn lamp_glow(h: f32, t: f32) -> f32 {
    let c = (t / 36.0 + h * 7.3).rem_euclid(1.0);
    let mut on = smooth(0.0, 0.035, c);
    if c < 0.06 && (t * 31.0 + h * 90.0).sin() < 0.0 {
        on *= 0.3;
    }
    on * (0.86 + 0.14 * (t * (3.0 + h * 5.0) + h * 60.0).sin())
}

#[inline]
fn stone(s: f32) -> [f32; 3] {
    let k = clamp01(s);
    [mix(0.7, 1.0, k), mix(0.5, 0.84, k), mix(0.6, 0.6, k)]
}

#[inline]
fn marble(x: f32, s: f32) -> [f32; 3] {
    let k = clamp01(s * (0.55 + 0.45 * smooth(122.0, 82.0, x)));
    [mix(0.68, 1.0, k), mix(0.48, 0.9, k), mix(0.6, 0.8, k)]
}

pub struct LakePichola {
    lut: PaletteLut,
    sky_r: Vec<f32>,
    sky_g: Vec<f32>,
    sky_b: Vec<f32>,
    mat: Vec<u8>,
    sr: Vec<f32>,
    sg: Vec<f32>,
    sb: Vec<f32>,
    phase: Vec<f32>,
    lake: Vec<u8>,
    cover: Vec<f32>,
    lit: Vec<f32>,
    fr: Vec<f32>,
    fg: Vec<f32>,
    fb: Vec<f32>,
    birds: Vec<u8>,
    boats: [BoatDef; 3],
}

impl LakePichola {
    pub fn new() -> Self {
        let lut = PaletteLut::new(&PALETTE);
        let mut sky_r = vec![0.0f32; W * HORIZON];
        let mut sky_g = vec![0.0f32; W * HORIZON];
        let mut sky_b = vec![0.0f32; W * HORIZON];
        for r in 0..HORIZON {
            for x in 0..W {
                let k = r * W + x;
                let y = r as f32 + 0.5;
                let v = y / HORIZON as f32;
                let away = (x as f32 + 0.5 - SUN_X).abs() / 200.0;
                let veil = 0.93 + 0.14 * fbm_p(x as f32 * 0.04, y * 0.1, 3, 0.0);
                let mut cr = (ramp(v, 1) - 0.2 * away * v) * veil;
                let mut cg = (ramp(v, 2) - 0.08 * away * v) * veil;
                let mut cb = (ramp(v, 3) + 0.06 * away * v) * veil;
                let dx = x as f32 + 0.5 - SUN_X;
                let dy = y - SUN_Y;
                let dm = (dx * dx + dy * dy).sqrt();
                let g = (-dm / 8.0).exp() * 0.6 + (-dm / 26.0).exp() * 0.35 + (-dm / 70.0).exp() * 0.18;
                cr += g;
                cg += g * 0.75;
                cb += g * 0.4;
                let disk = smooth(6.2, 5.2, dm);
                sky_r[k] = mix(cr, 1.0, disk);
                sky_g[k] = mix(cg, 0.95, disk);
                sky_b[k] = mix(cb, 0.8, disk);
            }
        }

        let mut mat = vec![AIR; N];
        let mut sr = vec![0.0f32; N];
        let mut sg = vec![0.0f32; N];
        let mut sb = vec![0.0f32; N];
        let mut phase = vec![0.0f32; N];
        let mut lake = vec![0u8; N];

        let put = |mat: &mut [u8], sr: &mut [f32], sg: &mut [f32], sb: &mut [f32], x: i32, y: i32, cr: f32, cg: f32, cb: f32, m: u8| {
            if x < 0 || x >= W as i32 || y < 0 || y >= H as i32 {
                return;
            }
            let k = (y as usize) * W + (x as usize);
            mat[k] = m;
            sr[k] = cr;
            sg[k] = cg;
            sb[k] = cb;
        };
        let lamp_at = |mat: &mut [u8], sr: &mut [f32], sg: &mut [f32], sb: &mut [f32], phase: &mut [f32], x: i32, y: i32, h: f32, cr: f32, cg: f32, cb: f32| {
            put(mat, sr, sg, sb, x, y, cr, cg, cb, LAMP);
            if x >= 0 && x < W as i32 && y >= 0 && y < H as i32 {
                phase[(y as usize) * W + (x as usize)] = h;
            }
        };

        let back = |x: f32| -> f32 {
            HORIZON as f32
                - (6.0 + 9.0 * (-((x - 150.0) / 40.0).powi(2)).exp() + 5.0 * (-((x - 52.0) / 18.0).powi(2)).exp() + 3.0 * (-((x - 108.0) / 12.0).powi(2)).exp())
                - 3.0 * fbm_p(x * 0.05, 1.7, 3, 0.0)
        };
        let far = |x: f32| -> f32 {
            HORIZON as f32
                - (3.0 + 17.0 * (-((x - 26.0) / 20.0).powi(2)).exp() + 6.0 * (-((x - 26.0) / 7.0).powi(2)).exp() + 7.0 * (-((x - 6.0) / 10.0).powi(2)).exp() + 4.0 * (-((x - 54.0) / 11.0).powi(2)).exp())
                - 2.0 * fbm_p(x * 0.06, 5.3, 3, 0.0)
        };
        let near = |x: f32| -> f32 {
            HORIZON as f32 - (1.5 + 5.0 * (-((x - 8.0) / 22.0).powi(2)).exp() + 1.5 * (-((x - 60.0) / 14.0).powi(2)).exp()) - 2.2 * fbm_p(x * 0.25, 4.1, 2, 0.0)
        };

        for r in 0..HORIZON {
            for x in 0..W {
                let y = r as f32 + 0.5;
                let k = r * W + x;
                let fr = far(x as f32 + 0.5);
                let br = back(x as f32 + 0.5);
                let sunward = (-(x as f32 - SUN_X).abs() / 45.0).exp();
                if y >= near(x as f32 + 0.5) {
                    let s = 0.75 + 0.5 * fbm_p(x as f32 * 0.3, y * 0.3, 2, 0.0);
                    put(&mut mat, &mut sr, &mut sg, &mut sb, x as i32, r as i32, 0.1 * s, 0.05 * s, 0.13 * s, NEAR);
                } else if y >= fr {
                    let dd = y - fr;
                    let tex = 0.85 + 0.3 * fbm_p(x as f32 * 0.15, y * 0.25, 3, 0.0);
                    let rim = (-dd / 0.9).exp() * 0.3 * (0.3 + sunward);
                    let f = 1.0 - 0.3 * smooth(0.0, 14.0, dd);
                    put(
                        &mut mat, &mut sr, &mut sg, &mut sb, x as i32, r as i32,
                        mix(sky_r[k], 0.15, 0.86) * tex * f + rim,
                        mix(sky_g[k], 0.07, 0.86) * tex * f + rim * 0.55,
                        mix(sky_b[k], 0.21, 0.86) * tex * f + rim * 0.3,
                        FAR,
                    );
                } else if y >= br {
                    let dd = y - br;
                    let tex = 0.9 + 0.2 * fbm_p(x as f32 * 0.1, y * 0.2, 3, 0.0);
                    let rim = (-dd / 1.2).exp() * 0.4 * sunward;
                    put(
                        &mut mat, &mut sr, &mut sg, &mut sb, x as i32, r as i32,
                        mix(sky_r[k], 0.44, 0.55) * tex + rim,
                        mix(sky_g[k], 0.24, 0.55) * tex + rim * 0.65,
                        mix(sky_b[k], 0.42, 0.55) * tex + rim * 0.35,
                        FAR,
                    );
                }
            }
        }

        // Monsoon Palace
        {
            const M: i32 = 26;
            let base = far(M as f32 + 0.5).round() as i32 + 1;
            let mc = [0.11f32, 0.05, 0.14];
            for x in (M - 8)..(M + 9) {
                let fy = far(x as f32 + 0.5) as i32 + 1;
                for y in (base - 1)..fy {
                    put(&mut mat, &mut sr, &mut sg, &mut sb, x, y, mc[0], mc[1], mc[2], FAR);
                }
            }
            for x in (M - 6)..(M + 7) {
                for y in (base - 5)..base {
                    put(&mut mat, &mut sr, &mut sg, &mut sb, x, y, mc[0], mc[1], mc[2], BUILT);
                }
            }
            for x in (M - 2)..(M + 3) {
                for y in (base - 9)..(base - 5) {
                    put(&mut mat, &mut sr, &mut sg, &mut sb, x, y, mc[0], mc[1], mc[2], BUILT);
                }
            }
            let dome = |mat: &mut [u8], sr: &mut [f32], sg: &mut [f32], sb: &mut [f32], cx: f32, by: f32, rx: f32, ry: f32| {
                for y in (by - ry).floor() as i32..by as i32 {
                    for x in (cx - rx).floor() as i32..=(cx + rx) as i32 {
                        if ((x as f32 + 0.5 - cx) / rx).powi(2) + ((by - y as f32 - 0.5) / ry).powi(2) < 1.0 {
                            put(mat, sr, sg, sb, x, y, mc[0], mc[1], mc[2], BUILT);
                        }
                    }
                }
            };
            dome(&mut mat, &mut sr, &mut sg, &mut sb, M as f32 + 0.5, (base - 9) as f32, 3.0, 3.4);
            put(&mut mat, &mut sr, &mut sg, &mut sb, M, base - 13, mc[0], mc[1], mc[2], BUILT);
            dome(&mut mat, &mut sr, &mut sg, &mut sb, (M - 5) as f32, (base - 5) as f32, 1.6, 2.0);
            dome(&mut mat, &mut sr, &mut sg, &mut sb, (M + 6) as f32, (base - 5) as f32, 1.6, 2.0);
            for &x in &[M - 4, M - 1, M + 2, M + 5] {
                lamp_at(&mut mat, &mut sr, &mut sg, &mut sb, &mut phase, x, base - 3, hash(x, 7), mc[0], mc[1], mc[2]);
            }
            lamp_at(&mut mat, &mut sr, &mut sg, &mut sb, &mut phase, M, base - 7, hash(M, 8), mc[0], mc[1], mc[2]);
        }

        // City Palace
        for (bi, &(x0, x1, top, tower)) in BLOCKS.iter().enumerate() {
            let w = x1 - x0;
            let cx = (x0 + x1) as f32 / 2.0;
            let off = (w % 5) >> 1;
            for y in top..PLINTH {
                for x in x0..x1 {
                    let mut s = smooth(56.0, 36.0, y as f32) * if (bi & 1) != 0 { 0.92 } else { 1.0 };
                    if tower {
                        s += if (x as f32 + 0.5) < cx { 0.12 } else { -0.08 };
                    }
                    let ry = y - top;
                    let fy = ry % 5;
                    let g = (x as i32 - x0 as i32 - off as i32).div_euclid(5);
                    let fx = x as i32 - x0 as i32 - off as i32 - g * 5;
                    let fits = x >= x0 + off && x0 + off + (g as usize) * 5 + 5 <= x1;
                    let win = fits && ry > 0 && ((fy >= 3 && fx >= 1 && fx <= 3) || (fy == 2 && fx == 2));
                    if fy == 0 {
                        s += 0.14;
                    }
                    let [cr, cg, cb] = stone(s);
                    if win {
                        let h = hash(g * 31 + bi as i32 * 7, (ry / 5) as i32 + 3);
                        if h < 0.55 {
                            lamp_at(&mut mat, &mut sr, &mut sg, &mut sb, &mut phase, x as i32, y as i32, hash((h * 1e4) as i32, 2), cr * 0.3, cg * 0.2, cb * 0.32);
                        } else {
                            put(&mut mat, &mut sr, &mut sg, &mut sb, x as i32, y as i32, cr * 0.3, cg * 0.2, cb * 0.32, BUILT);
                        }
                    } else {
                        put(&mut mat, &mut sr, &mut sg, &mut sb, x as i32, y as i32, cr, cg, cb, BUILT);
                    }
                }
            }
            if tower {
                let rx = w as f32 / 2.0 + 0.4;
                let ry = rx * 1.35;
                for y in (top as f32 - ry).floor() as i32..top as i32 {
                    for x in (x0 as i32 - 1)..=(x1 as i32) {
                        let dx = (x as f32 + 0.5 - cx) / rx;
                        let dy = (top as f32 - y as f32 - 0.5) / ry;
                        if dx * dx + dy * dy < 1.0 {
                            let [cr, cg, cb] = stone(1.05 - 0.45 * (dx + 1.0) * 0.5 - 0.1 * (1.0 - dy));
                            put(&mut mat, &mut sr, &mut sg, &mut sb, x, y, cr, cg, cb, BUILT);
                        }
                    }
                }
                let fx = cx.floor() as i32;
                let fy0 = (top as f32 - ry).floor() as i32;
                put(&mut mat, &mut sr, &mut sg, &mut sb, fx, fy0 - 1, 1.0, 0.8, 0.5, BUILT);
                put(&mut mat, &mut sr, &mut sg, &mut sb, fx, fy0 - 2, 1.0, 0.8, 0.5, BUILT);
            } else {
                for x in x0..x1 {
                    if (x & 1) == 0 {
                        let [cr, cg, cb] = stone(0.9);
                        put(&mut mat, &mut sr, &mut sg, &mut sb, x as i32, top as i32 - 1, cr, cg, cb, BUILT);
                    }
                }
                let mut c = x0 as f32 + 3.5;
                while c + 2.5 < x1 as f32 {
                    let [r1, g1, b1] = stone(0.85);
                    put(&mut mat, &mut sr, &mut sg, &mut sb, (c - 1.5).floor() as i32, top as i32 - 1, r1, g1, b1, BUILT);
                    let [r2, g2, b2] = stone(0.6);
                    put(&mut mat, &mut sr, &mut sg, &mut sb, (c + 1.5).floor() as i32, top as i32 - 1, r2, g2, b2, BUILT);
                    for y in (top as i32 - 4)..(top as i32 - 1) {
                        for x in (c - 3.0).floor() as i32..=(c + 3.0) as i32 {
                            let dx = (x as f32 + 0.5 - c) / 2.4;
                            let dy = (top as f32 - 1.5 - y as f32 - 0.5) / 2.4;
                            if dx * dx + dy * dy < 1.0 {
                                let [cr, cg, cb] = stone(0.95 - 0.35 * (dx + 1.0) * 0.5);
                                put(&mut mat, &mut sr, &mut sg, &mut sb, x, y, cr, cg, cb, BUILT);
                            }
                        }
                    }
                    c += 6.0;
                }
            }
        }

        for y in PLINTH..HORIZON {
            for x in 110..W {
                if (y as f32) < near(x as f32 + 0.5) && x < 114 {
                    continue;
                }
                let fx = (x - 110) % 6;
                let ry = y - PLINTH;
                let [mut cr, mut cg, mut cb] = stone(0.2 + 0.1 * fbm_p(x as f32 * 0.4, y as f32 * 0.4, 2, 0.0));
                if y >= HORIZON - 2 {
                    cr *= 1.2;
                    cg *= 1.15;
                    cb *= 1.1;
                }
                if y == HORIZON - 2 {
                    cr *= 0.8;
                    cg *= 0.8;
                    cb *= 0.8;
                }
                let arch = (ry >= 3 && ry <= 5 && fx >= 2 && fx <= 4) || (ry == 2 && fx == 3);
                if arch {
                    let h = hash(((x - 110) / 6) as i32, 11);
                    if h < 0.4 {
                        lamp_at(&mut mat, &mut sr, &mut sg, &mut sb, &mut phase, x as i32, y as i32, hash((x >> 2) as i32, 12), cr * 0.4, cg * 0.3, cb * 0.45);
                    } else {
                        put(&mut mat, &mut sr, &mut sg, &mut sb, x as i32, y as i32, cr * 0.4, cg * 0.3, cb * 0.45, BUILT);
                    }
                } else {
                    put(&mut mat, &mut sr, &mut sg, &mut sb, x as i32, y as i32, cr, cg, cb, BUILT);
                }
            }
        }

        // Lake Palace
        {
            const LX: i32 = -20;
            let set_lp = |mat: &mut [u8], sr: &mut [f32], sg: &mut [f32], sb: &mut [f32], lake: &mut [u8], x: i32, y: i32, c: [f32; 3], m: u8| {
                put(mat, sr, sg, sb, x + LX, y, c[0], c[1], c[2], m);
                if x + LX >= 0 && x + LX < W as i32 && y >= 0 && y < H as i32 {
                    lake[(y as usize) * W + (x + LX) as usize] = 1;
                }
            };
            let mut storey = |x0: i32, x1: i32, top: i32, bottom: i32| {
                for y in top..bottom {
                    for x in x0..x1 {
                        let ry = y - top;
                        let fx = (x - x0) % 5;
                        let mut s = 0.95;
                        if ry == 0 {
                            s = 1.1;
                        }
                        if y >= LP_Y as i32 - 2 {
                            s = 0.7;
                        }
                        let c = marble(x as f32, s);
                        let win = (ry == 2 && fx == 2) || (ry >= 3 && ry <= 4 && fx >= 1 && fx <= 3);
                        let gate = y >= LP_Y as i32 - 2 && fx == 2 && bottom == LP_Y as i32;
                        if win || gate {
                            let dark = [c[0] * 0.42, c[1] * 0.3, c[2] * 0.42];
                            if win && hash((x - x0) / 5, top) < 0.6 {
                                set_lp(&mut mat, &mut sr, &mut sg, &mut sb, &mut lake, x, y, dark, LAMP);
                                phase[(y as usize) * W + (x + LX) as usize] = hash((x - x0) / 5 + 40, top);
                            } else {
                                set_lp(&mut mat, &mut sr, &mut sg, &mut sb, &mut lake, x, y, dark, BUILT);
                            }
                        } else {
                            set_lp(&mut mat, &mut sr, &mut sg, &mut sb, &mut lake, x, y, c, BUILT);
                        }
                    }
                }
            };
            storey(84, 120, 64, LP_Y as i32);
            storey(89, 115, 59, 64);
            let dome = |mat: &mut [u8], sr: &mut [f32], sg: &mut [f32], sb: &mut [f32], lake: &mut [u8], cx: f32, by: f32, rx: f32, ry: f32| {
                for y in (by - ry).floor() as i32..by as i32 {
                    for x in (cx - rx).floor() as i32..=(cx + rx) as i32 {
                        let dx = (x as f32 + 0.5 - cx) / rx;
                        let dy = (by - y as f32 - 0.5) / ry;
                        if dx * dx + dy * dy < 1.0 {
                            set_lp(mat, sr, sg, sb, lake, x, y, marble(x as f32, 1.1 - 0.5 * (dx + 1.0) * 0.5 - 0.1 * (1.0 - dy)), BUILT);
                        }
                    }
                }
            };
            for x in 98..107 {
                set_lp(&mut mat, &mut sr, &mut sg, &mut sb, &mut lake, x, 58, marble(x as f32, 0.85), BUILT);
            }
            dome(&mut mat, &mut sr, &mut sg, &mut sb, &mut lake, 102.5, 58.0, 4.8, 5.4);
            set_lp(&mut mat, &mut sr, &mut sg, &mut sb, &mut lake, 102, 52, marble(102.0, 1.1), BUILT);
            for &(c, by) in &[(86.5f32, 64.0f32), (117.5, 64.0), (91.5, 59.0), (112.5, 59.0)] {
                set_lp(&mut mat, &mut sr, &mut sg, &mut sb, &mut lake, (c - 1.5).floor() as i32, by as i32 - 1, marble(c, 0.8), BUILT);
                set_lp(&mut mat, &mut sr, &mut sg, &mut sb, &mut lake, (c + 1.5).floor() as i32, by as i32 - 1, marble(c, 0.8), BUILT);
                dome(&mut mat, &mut sr, &mut sg, &mut sb, &mut lake, c, by - 1.0, 2.4, 2.6);
            }
        }

        let mut cover = vec![0.0f32; CW * HORIZON];
        let mut lit = vec![0.0f32; CW * HORIZON];
        let density = |x: f32, y: f32| {
            fbm_p(x * 0.01, y * 0.12, 4, CW as f32 * 0.01) - 0.12 * smooth(16.0, 6.0, y) - 0.12 * smooth(34.0, 44.0, y)
        };
        for r in 0..HORIZON {
            for x in 0..CW {
                let y = r as f32 + 0.5;
                let d = density(x as f32, y);
                cover[r * CW + x] = smooth(0.54, 0.64, d);
                lit[r * CW + x] = clamp01(0.5 + (d - density(x as f32, y + 1.5)) * 9.0);
            }
        }

        let find_hull = |art: &[&str]| art.iter().position(|l| l.contains('h')).unwrap_or(0);
        let boats = [
            BoatDef { art: SMALL, y: 79, v: 1.8, x0: 120.0, h: 0.31, hull_row: find_hull(SMALL) },
            BoatDef { art: MEDIUM, y: 88, v: -2.6, x0: 175.0, h: 0.62, hull_row: find_hull(MEDIUM) },
            BoatDef { art: LARGE, y: 95, v: 3.2, x0: 60.0, h: 0.87, hull_row: find_hull(LARGE) },
        ];

        Self {
            lut,
            sky_r,
            sky_g,
            sky_b,
            mat,
            sr,
            sg,
            sb,
            phase,
            lake,
            cover,
            lit,
            fr: vec![0.0; N],
            fg: vec![0.0; N],
            fb: vec![0.0; N],
            birds: vec![0u8; N],
            boats,
        }
    }

    pub fn render(&mut self, t: f32, cells: &mut [u8]) {
        let drift = t * 0.6;
        self.birds.fill(0);
        let mark = |birds: &mut [u8], x: f32, y: f32| {
            let xi = x.round() as i32;
            let yi = y.round() as i32;
            if xi < 0 || xi >= W as i32 || yi < 0 || yi >= HORIZON as i32 {
                return;
            }
            birds[(yi as usize) * W + (xi as usize)] = 1;
        };

        let flock = (t * 2.6 + 130.0).rem_euclid(300.0) - 50.0;
        const FX_OFF: [f32; 8] = [0.0, 5.0, 9.0, 4.0, 12.0, 16.0, 8.0, 21.0];
        const FY_OFF: [f32; 8] = [0.0, 2.0, 4.0, -3.0, 5.0, 7.0, -5.0, 3.0];
        for i in 0..8 {
            let bx = flock - FX_OFF[i];
            let by = 30.0 + FY_OFF[i] + 1.2 * (t * 0.7 + i as f32).sin();
            let f = (t * 6.5 + i as f32 * 1.9).sin();
            let lift = if f > 0.35 { -1.0 } else if f < -0.35 { 1.0 } else { 0.0 };
            let dy_mid = if lift > 0.0 { 1.0 } else { 0.0 };
            mark(&mut self.birds, bx, by);
            mark(&mut self.birds, bx - 1.0, by - 1.0 + dy_mid);
            mark(&mut self.birds, bx + 1.0, by - 1.0 + dy_mid);
            mark(&mut self.birds, bx - 2.0, by - 1.0 + lift);
            mark(&mut self.birds, bx + 2.0, by - 1.0 + lift);
        }
        let pair = 230.0 - (t * 1.8).rem_euclid(300.0);
        for i in 0..2 {
            let bx = pair + i as f32 * 6.0;
            let by = 18.0 + i as f32 * 2.0 + (t * 0.5 + i as f32).sin();
            let lift = if (t * 5.0 + i as f32 * 2.0).sin() > 0.0 { -1.0 } else { 0.0 };
            mark(&mut self.birds, bx, by);
            mark(&mut self.birds, bx - 1.0, by - 1.0);
            mark(&mut self.birds, bx + 1.0, by - 1.0);
            mark(&mut self.birds, bx - 2.0, by - 1.0 + lift);
            mark(&mut self.birds, bx + 2.0, by - 1.0 + lift);
        }

        let span = (W + 70) as f32;
        let mut bx_arr = [0i32; 3];
        let mut bw_arr = [0i32; 3];
        let mut btop_arr = [0i32; 3];
        for (i, b) in self.boats.iter().enumerate() {
            bw_arr[i] = b.art[0].len() as i32;
            let bh = b.art.len() as i32;
            let x = (b.x0 + b.v * t).rem_euclid(span) - 35.0;
            bx_arr[i] = x.round() as i32;
            btop_arr[i] = b.y - bh + 1;
        }

        for r in 0..H {
            for x in 0..W {
                let k = r * W + x;
                let y = r as f32 + 0.5;
                let m = self.mat[k];
                let mut cr = 0.0f32;
                let mut cg = 0.0f32;
                let mut cb = 0.0f32;
                let mut floor = 0.12f32;
                let mut fade = 1.0f32;

                if m == LAMP {
                    let on = lamp_glow(self.phase[k], t);
                    cr = mix(self.sr[k], 1.0, on);
                    cg = mix(self.sg[k], 0.8, on);
                    cb = mix(self.sb[k], 0.4, on);
                } else if m != AIR {
                    cr = self.sr[k];
                    cg = self.sg[k];
                    cb = self.sb[k];
                    if m == NEAR { floor = 0.02; }
                    if m == FAR { floor = 0.05; }
                    if m == BUILT { floor = 0.04; }
                } else if r < HORIZON {
                    cr = self.sky_r[k];
                    cg = self.sky_g[k];
                    cb = self.sky_b[k];
                    floor = 0.04 + 0.08 * smooth(0.0, 30.0, y);
                    let sx = x as f32 + drift;
                    let ix = sx.floor() as usize;
                    let fx = sx - ix as f32;
                    let i0 = r * CW + (ix % CW);
                    let i1 = r * CW + ((ix + 1) % CW);
                    let c = self.cover[i0] + (self.cover[i1] - self.cover[i0]) * fx;
                    if c < 0.05 && y < 16.0 && hash(x as i32, r as i32 * 3 + 5) > 0.992 {
                        let s = (0.55 + 0.45 * (t * (1.3 + hash(x as i32, r as i32) * 2.0) + hash(r as i32, x as i32) * 6.28).sin()) * smooth(16.0, 4.0, y);
                        cr = cr.max(s * 0.95);
                        cg = cg.max(s * 0.9);
                        cb = cb.max(s);
                    }
                    if c > 0.01 {
                        let l = self.lit[i0] + (self.lit[i1] - self.lit[i0]) * fx;
                        let dx = x as f32 + 0.5 - SUN_X;
                        let dy = y - SUN_Y;
                        let near_sun = (-(dx * dx + dy * dy).sqrt() / 45.0).exp();
                        let low = smooth(6.0, 42.0, y);
                        let warm = clamp01(0.25 + 0.5 * low + 0.8 * near_sun);
                        let lr = mix(0.95, 1.0, warm);
                        let lg = mix(0.34, 0.78, warm);
                        let lb = mix(0.55, 0.42, warm);
                        let dr = mix(0.24, 0.5, low);
                        let dg = mix(0.11, 0.22, low);
                        let db = mix(0.32, 0.38, low);
                        let a = (c * 0.95).min(1.0);
                        cr = mix(cr, mix(dr, lr, l), a);
                        cg = mix(cg, mix(dg, lg, l), a);
                        cb = mix(cb, mix(db, lb, l), a);
                    }
                    if self.birds[k] != 0 {
                        cr = 0.1;
                        cg = 0.04;
                        cb = 0.1;
                    }
                } else {
                    let depth = (y - HORIZON as f32) / (H - HORIZON) as f32;
                    let w1 = noise_p(x as f32 * 0.03 + t * 0.03, y * 0.5 - t * 0.25, 0);
                    let w2 = noise_p(x as f32 * 0.08 - t * 0.05, y * 1.3 - t * 0.5, 0);
                    let sx = (x as f32 + (w1 - 0.5) * (1.5 + 5.0 * depth)).round().clamp(0.0, (W - 1) as f32) as usize;
                    let oy = (w2 - 0.5) * (1.0 + 3.0 * depth);
                    let mut src: Option<usize> = None;
                    if r >= LP_Y {
                        let ry = (2.0 * LP_Y as f32 - 1.0 - r as f32 + oy).round() as i32;
                        if ry >= 48 && ry < LP_Y as i32 && self.lake[(ry as usize) * W + sx] != 0 {
                            src = Some((ry as usize) * W + sx);
                        }
                    }
                    let src_idx = src.unwrap_or_else(|| {
                        let ry = (2.0 * HORIZON as f32 - 1.0 - r as f32 + oy).round().clamp(0.0, (HORIZON - 1) as f32) as usize;
                        ry * W + sx
                    });
                    let band = 0.4 + 0.6 * smooth(0.32, 0.68, w2);
                    let dim = (0.8 - 0.2 * depth) * (1.0 - 0.22 * smooth(110.0, 200.0, x as f32));
                    cr = self.fr[src_idx] * band * dim + 0.03;
                    cg = self.fg[src_idx] * band * dim * 0.96 + 0.02;
                    cb = self.fb[src_idx] * band * dim * 1.05 + 0.06;

                    let rd = (x as f32 + 0.5 - SUN_X) / (2.5 + depth * 16.0);
                    let road = (-rd * rd).exp();
                    let glint = smooth(0.6, 0.85, w2) * road;
                    cr += 0.8 * glint;
                    cg += 0.6 * glint;
                    cb += 0.3 * glint;

                    let haze = (-(y - HORIZON as f32) / 2.0).exp() * 0.12;
                    cr += haze;
                    cg += haze * 0.6;
                    cb += haze * 0.5;
                    floor = 0.1;
                    fade = smooth(H as f32 + 8.0, H as f32 - 16.0, y);

                    for i in 0..3 {
                        let b = &self.boats[i];
                        let bx = bx_arr[i];
                        let bw = bw_arr[i];
                        let a = if b.v > 0.0 { bx as f32 - x as f32 } else { x as f32 - (bx + bw) as f32 };
                        if a > -1.0 && a < 70.0 {
                            let s = bw as f32 / 22.0;
                            let dy = (y - b.y as f32 - 0.2).abs();
                            let arm = (-((dy - (a + 1.0) * 0.09 * s - 0.4) / (0.7 + 0.02 * a)).powi(2)).exp() * (-a / (30.0 * s)).exp();
                            let churn = (-(dy / (0.8 * s + 0.4)).powi(2)).exp() * (-a / (12.0 * s)).exp();
                            let lap = 0.5 + 0.5 * smooth(0.3, 0.7, noise_p(x as f32 * 0.6 + b.v * t * 0.6, y * 1.7, 0));
                            let wk = (arm * 1.3 + churn * 1.1).min(1.0) * lap;
                            cr = mix(cr, 1.0, wk * 0.8);
                            cg = mix(cg, 0.86, wk * 0.8);
                            cb = mix(cb, 0.66, wk * 0.8);
                        }
                        let ri = r as i32;
                        let xi = x as i32;
                        if ri > b.y && ri <= b.y + 3 && xi >= bx + 1 && xi < bx + bw - 1 {
                            let q = 0.35 + 0.15 * (ri - b.y) as f32;
                            cr *= q;
                            cg *= q;
                            cb *= q;
                        }
                    }
                }

                if r >= HORIZON {
                    let ri = r as i32;
                    let xi = x as i32;
                    for i in 0..3 {
                        let b = &self.boats[i];
                        let bx = bx_arr[i];
                        let bw = bw_arr[i];
                        let btop = btop_arr[i];
                        if ri < btop || ri > b.y || xi < bx || xi >= bx + bw {
                            continue;
                        }
                        let col = if b.v > 0.0 { xi - bx } else { bw - 1 - (xi - bx) } as usize;
                        let row = (ri - btop) as usize;
                        let ch = b.art[row].as_bytes()[col];
                        if ch == b'.' {
                            continue;
                        }
                        match ch {
                            b'h' => {
                                let s = 1.0 - 0.2 * (row as f32 - b.hull_row as f32);
                                cr = 0.55 * s;
                                cg = 0.26 * s;
                                cb = 0.16 * s;
                                floor = 0.04;
                            }
                            b'g' => { cr = 0.98; cg = 0.7; cb = 0.34; }
                            b'p' => { cr = 0.8; cg = 0.55; cb = 0.32; }
                            b's' => { cr = 0.2; cg = 0.08; cb = 0.12; floor = 0.02; }
                            b'r' => { cr = 0.1; cg = 0.04; cb = 0.08; floor = 0.0; }
                            b'c' => {
                                if row == 0 {
                                    cr = 1.0; cg = 0.88; cb = 0.72;
                                } else {
                                    cr = 0.88; cg = 0.22; cb = 0.24;
                                }
                            }
                            b'o' => {
                                let on = 0.85 + 0.15 * (t * 7.0 + b.h * 40.0).sin();
                                cr = on; cg = 0.8 * on; cb = 0.42 * on;
                            }
                            _ => {}
                        }
                        fade = 1.0;
                    }
                }

                self.fr[k] = cr;
                self.fg[k] = cg;
                self.fb[k] = cb;
                let peak = cr.max(cg).max(cb).max(1e-4);
                let level = clamp01(floor + (1.0 - floor) * peak.powf(0.85) * 0.95) * fade;
                let dither = BAYER[(r & 3) * 4 + (x & 3)];
                write_halftone_cell(cells, k, r, x, cr, cg, cb, level, dither, &self.lut, &PALETTE);
            }
        }
    }
}
