use crate::common::{
    clamp01, fbm_p, hash, mix, noise_p, smooth, write_halftone_cell, PaletteLut, BAYER, H, INV_S,
    N, SCALE, W,
};

const HORIZON: f32 = 60.0;
const HORIZON_R: usize = 90;
const MOON_X: f32 = 150.0;
const MOON_Y: f32 = 19.0;
const LAMP_X: f32 = 30.0;
const CW: usize = 960;

const AIR: u8 = 0;
const LAND: u8 = 1;
const TREE: u8 = 2;
const TOWER: u8 = 3;
const LANTERN: u8 = 4;
const CAP: u8 = 5;
const WALL: u8 = 6;
const PANE: u8 = 7;
const ROOF: u8 = 8;
const ISLE: u8 = 9;

const PALETTE: [[u8; 3]; 30] = [
    [0x15, 0x20, 0x3d], [0x1b, 0x2a, 0x50], [0x22, 0x34, 0x63], [0x2b, 0x40, 0x77], [0x36, 0x4e, 0x8b], [0x44, 0x5f, 0x9f], [0x58, 0x74, 0xb2], [0x70, 0x89, 0xc0],
    [0x8a, 0x9c, 0xc4], [0xa3, 0xb1, 0xcf], [0xbe, 0xc9, 0xdc], [0xd8, 0xdf, 0xea], [0xee, 0xf1, 0xf6], [0xf7, 0xf8, 0xfc],
    [0xff, 0xe9, 0xae], [0xff, 0xd2, 0x7c], [0xf3, 0xa6, 0x4a], [0xc4, 0x6c, 0x2d],
    [0x12, 0x1c, 0x1b], [0x18, 0x27, 0x24], [0x20, 0x35, 0x30], [0x2c, 0x47, 0x3d], [0x3c, 0x5c, 0x4c],
    [0x23, 0x2a, 0x36], [0x36, 0x3e, 0x4c], [0x55, 0x5d, 0x6c], [0x2a, 0x35, 0x50], [0x3a, 0x48, 0x68],
    [0x9c, 0x41, 0x36], [0xff, 0x5d, 0x4d],
];

#[inline(always)]
fn top_at(x: f32) -> f32 {
    HORIZON - 15.0 * smooth(86.0, 50.0, x) * (1.0 - 0.12 * smooth(24.0, 0.0, x)) - 1.6 * fbm_p(x * 0.15, 3.7, 3, 0.0)
}

pub struct NightCoast {
    lut: PaletteLut,
    mat: Vec<u8>,
    shade: Vec<f32>,
    tower_top: f32,
    haze: Vec<f32>,
    cover: Vec<f32>,
    lit: Vec<f32>,
}

impl NightCoast {
    pub fn new() -> Self {
        let lut = PaletteLut::new(&PALETTE);
        let mut mat = vec![AIR; N];
        let mut shade = vec![0.0f32; N];
        let base = top_at(LAMP_X);
        let tower_top = base - 15.0;

        let mut trees = Vec::new();
        let mut tx = 1.0f32;
        while tx < 76.0 {
            if !(tx > 22.0 && tx < 49.0) {
                let xi = tx as i32;
                trees.push((tx + hash(xi, 2) * 1.2, (4.0 + hash(xi, 3) * 7.0) * smooth(78.0, 56.0, tx), 2.0 + hash(xi, 4) * 1.6));
            }
            tx += 2.6 + hash((tx * 7.0) as i32, 1) * 2.6;
        }
        let cottage = top_at(41.0);

        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let k = r * W + x;
                let xf = (x as f32 + 0.5) * INV_S;
                let t0 = top_at(xf);
                let isle = HORIZON - 4.5 * (1.0 - ((xf - 180.0) / 26.0).powi(2)).max(0.0) - 1.4 * fbm_p(xf * 0.2, 9.0, 2, 0.0);
                if y >= t0 && y < HORIZON + 4.0 && xf < 90.0 {
                    mat[k] = LAND;
                    shade[k] = 0.2 + 0.45 * fbm_p(xf * 0.35, y * 0.35, 3, 0.0) + 0.5 * smooth(t0 + 3.0, t0, y) - 0.2 * smooth(HORIZON - 4.0, HORIZON + 4.0, y);
                } else if xf > 148.0 && y >= isle && y < HORIZON {
                    mat[k] = ISLE;
                }
                for &(tx, th, tw) in &trees {
                    if th < 1.0 {
                        continue;
                    }
                    let tb = top_at(tx);
                    let dy = y - (tb - th);
                    if dy >= 0.0 && y < tb + 2.0 && (xf - tx).abs() <= (dy / th) * tw + 0.4 {
                        mat[k] = TREE;
                        shade[k] = 0.1 + 0.35 * hash(x as i32 * 13 + r as i32, 5) + if xf > tx { 0.35 } else { 0.0 };
                    }
                }
                let dx = xf - LAMP_X;
                if y >= tower_top && y < base + 2.0 {
                    let hw = 3.0 - 1.1 * smooth(base, tower_top, y);
                    if dx.abs() <= hw {
                        mat[k] = TOWER;
                        shade[k] = 0.45 + 0.5 * (dx / hw);
                    }
                }
                if y >= tower_top - 1.0 && y < tower_top + 1.0 && dx.abs() <= 3.6 {
                    mat[k] = CAP;
                    shade[k] = 0.55;
                }
                if y >= tower_top - 7.0 && y < tower_top - 1.0 && dx.abs() <= 2.0 {
                    mat[k] = LANTERN;
                }
                if y >= tower_top - 10.0 && y < tower_top - 7.0 && dx.abs() <= 2.8 - (tower_top - 7.0 - y) * 0.8 {
                    mat[k] = CAP;
                    shade[k] = 0.4;
                }
                if xf >= 36.0 && xf <= 48.0 && y >= cottage - 5.0 && y < cottage + 1.0 {
                    mat[k] = WALL;
                    shade[k] = 0.3 + 0.4 * (xf - 36.0) / 11.0;
                    if ((xf >= 39.0 && xf < 40.0) || (xf >= 44.0 && xf < 45.0)) && y >= cottage - 4.0 && y < cottage - 1.5 {
                        mat[k] = PANE;
                    }
                }
                if y >= cottage - 10.0 && y < cottage - 5.0 && (xf - 42.0).abs() <= 7.5 - (cottage - 5.0 - y) * 1.2 {
                    mat[k] = ROOF;
                }
            }
        }

        let mut haze = vec![0.0f32; N];
        for k in 0..N {
            haze[k] = fbm_p(((k % W) as f32 + 0.5) * INV_S * 0.05, ((k / W) as f32 + 0.5) * INV_S * 0.08, 3, 0.0);
        }

        let mut cover = vec![0.0f32; CW * HORIZON_R];
        let mut lit = vec![0.0f32; CW * HORIZON_R];
        let density = |x: f32, y: f32| -> f32 {
            let q = fbm_p(x * 0.008, y * 0.02, 3, CW as f32 * INV_S * 0.008);
            let d = fbm_p(x * 0.018 + q * 2.4, y * 0.036 + q * 1.1, 5, CW as f32 * INV_S * 0.018);
            d + 0.05 * smooth(8.0, 22.0, y) - 0.04 * smooth(10.0, 0.0, y) - 0.16 * smooth(36.0, HORIZON - 4.0, y)
        };
        for r in 0..HORIZON_R {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..CW {
                let xf = (x as f32 + 0.5) * INV_S;
                let d = density(xf, y);
                cover[r * CW + x] = smooth(0.52, 0.63, d);
                let toward = density(xf + 2.5, y - 3.0);
                lit[r * CW + x] = clamp01(0.5 + (d - toward) * 11.0 - (d - 0.6) * 1.2);
            }
        }

        Self {
            lut,
            mat,
            shade,
            tower_top,
            haze,
            cover,
            lit,
        }
    }

    pub fn render(&mut self, t: f32, cells: &mut [u8]) {
        let beam = (t / 8.0) * std::f32::consts::TAU - 0.75;
        let cb_ang = beam.cos();
        let sb_ang = beam.sin();
        let flash = sb_ang.max(0.0).powi(14) * 2.2;
        let lamp_y = self.tower_top - 4.0;
        let drift = t * 1.4 * SCALE;

        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let k = r * W + x;
                let xf = (x as f32 + 0.5) * INV_S;
                let m = self.mat[k];
                let mut cr = 0.0f32;
                let mut cg = 0.0f32;
                let mut cbl = 0.0f32;
                let mut floor = 0.3f32;
                let mut fade = 1.0f32;
                let dmx = xf - MOON_X;
                let dmy = y - MOON_Y;
                let dm = (dmx * dmx + dmy * dmy).sqrt();

                if r < HORIZON_R && m == AIR {
                    let v = y / HORIZON;
                    let halo = (-dm / 24.0).exp() * 0.35 + (-dm / 9.0).exp() * 0.45;
                    let glow_h = v.powi(3) * 0.24;
                    let veil = 0.85 + 0.3 * self.haze[k];
                    cr = (0.04 + 0.1 * v * v + glow_h * 0.9) * veil + 0.3 * halo;
                    cg = (0.07 + 0.13 * v * v + glow_h) * veil + 0.35 * halo;
                    cbl = (0.17 + 0.2 * v * v + glow_h * 1.1) * veil + 0.42 * halo;
                    floor = 0.15;
                    let sx = x as f32 + drift;
                    let ix = sx.floor() as usize;
                    let fx = sx - ix as f32;
                    let i0 = r * CW + (ix % CW);
                    let i1 = r * CW + ((ix + 1) % CW);
                    let c = (self.cover[i0] + (self.cover[i1] - self.cover[i0]) * fx) * (0.15 + 0.85 * smooth(7.0, 24.0, dm));
                    let l = self.lit[i0] + (self.lit[i1] - self.lit[i0]) * fx;
                    if dm < 6.0 {
                        let face = 0.86 + 0.14 * fbm_p(xf * 0.5, y * 0.5, 2, 0.0);
                        let a = (1.0 - c * 0.8) * smooth(6.0, 5.0, dm);
                        cr = mix(cr, 0.96 * face, a);
                        cg = mix(cg, 0.97 * face, a);
                        cbl = mix(cbl, face, a);
                    } else if c < 0.05 && hash(x as i32, r as i32 * 3 + 11) > 0.982 {
                        let tw = 0.6 + 0.4 * (t * (1.5 + hash(x as i32, r as i32) * 3.0) + hash(r as i32, x as i32) * 6.28).sin();
                        let s = (0.5 + 0.5 * tw) * (1.0 - halo) * smooth(HORIZON, 20.0, y);
                        cr = cr.max(s * 0.92);
                        cg = cg.max(s * 0.94);
                        cbl = cbl.max(s);
                    }
                    if c > 0.01 {
                        let near = (-dm / 30.0).exp();
                        let b = clamp01(l * (0.5 + 0.6 * near) + 0.25 * smooth(30.0, HORIZON, y));
                        let (kr, kg, kb) = if b < 0.5 {
                            (mix(0.1, 0.36, b * 2.0), mix(0.13, 0.42, b * 2.0), mix(0.25, 0.58, b * 2.0))
                        } else {
                            (mix(0.36, 0.95, (b - 0.5) * 2.0), mix(0.42, 0.96, (b - 0.5) * 2.0), mix(0.58, 1.0, (b - 0.5) * 2.0))
                        };
                        let a = (c * 1.1).min(1.0);
                        cr = mix(cr, kr, a);
                        cg = mix(cg, kg, a);
                        cbl = mix(cbl, kb, a);
                    }
                } else if r >= HORIZON_R && (m == AIR || (m == LAND && y >= HORIZON + 4.0)) {
                    let v = (y - HORIZON) / (100.0 - HORIZON);
                    let w = 0.6 * noise_p(xf * 0.07 + t * 0.12, y * 0.45 - t * 0.6, 0)
                        + 0.4 * noise_p(xf * 0.2 - t * 0.25, y * 0.9 - t * 1.1, 0);
                    let swell = 0.45 + 0.95 * w;
                    cr = (0.08 - 0.04 * v) * swell;
                    cg = (0.13 - 0.06 * v) * swell;
                    cbl = (0.28 - 0.12 * v) * swell;

                    let road_w = 3.0 + (y - HORIZON) * 0.55;
                    let road = (-((xf - MOON_X) / road_w).powi(2)).exp();
                    let glint = smooth(0.5, 0.8, w) * road;
                    cr += 0.95 * glint + 0.07 * road;
                    cg += 0.95 * glint + 0.09 * road;
                    cbl += 0.95 * glint + 0.15 * road;

                    let lw = 1.3 + (y - HORIZON) * 0.22;
                    let refl = (-((xf - LAMP_X) / lw).powi(2)).exp() * smooth(0.45, 0.8, w) * (0.75 + 0.6 * flash);
                    cr += refl;
                    cg += 0.72 * refl;
                    cbl += 0.32 * refl;

                    if r < HORIZON_R + (8.0 * SCALE) as usize && xf < 90.0 {
                        let edge = smooth(90.0, 74.0, xf) * smooth(HORIZON + 8.0, HORIZON + 3.0, y);
                        let foam = smooth(0.5, 0.85, noise_p(xf * 0.45 - t * 0.6, y * 0.8 + t * 0.4, 0)) * edge;
                        cr += 0.65 * foam;
                        cg += 0.7 * foam;
                        cbl += 0.75 * foam;
                    }
                    let haze = (-(y - HORIZON) / 2.5).exp() * 0.16;
                    cr += haze * 0.8;
                    cg += haze * 0.9;
                    cbl += haze;
                    floor = 0.18;
                    fade = smooth(100.0, 74.0, y);
                } else {
                    match m {
                        LAND => {
                            let s = self.shade[k];
                            cr = 0.05 + 0.14 * s;
                            cg = 0.09 + 0.2 * s;
                            cbl = 0.1 + 0.18 * s;
                            floor = 0.1;
                        }
                        TREE => {
                            let s = self.shade[k];
                            cr = 0.03 + 0.07 * s;
                            cg = 0.07 + 0.14 * s;
                            cbl = 0.07 + 0.1 * s;
                            floor = 0.06;
                        }
                        ISLE => {
                            cr = 0.06;
                            cg = 0.08;
                            cbl = 0.15;
                            floor = 0.1;
                            if x == 276 && r == 82 {
                                let on = (t * 2.2).sin() > 0.55;
                                cr = if on { 1.0 } else { 0.35 };
                                cg = if on { 0.36 } else { 0.12 };
                                cbl = if on { 0.3 } else { 0.1 };
                            }
                        }
                        TOWER | CAP => {
                            let s = self.shade[k];
                            cr = 0.4 + 0.58 * s;
                            cg = 0.42 + 0.56 * s;
                            cbl = 0.48 + 0.52 * s;
                            if m == CAP {
                                cr *= 0.7;
                                cg *= 0.66;
                                cbl *= 0.68;
                            }
                        }
                        LANTERN => {
                            let g = 0.85 + 0.15 * flash.min(1.0);
                            cr = g;
                            cg = 0.84 * g;
                            cbl = 0.5 * g;
                        }
                        WALL => {
                            let s = self.shade[k];
                            cr = 0.3 + 0.4 * s;
                            cg = 0.32 + 0.4 * s;
                            cbl = 0.38 + 0.4 * s;
                        }
                        PANE => {
                            let g = 0.85 + 0.15 * (t * 3.0 + xf).sin();
                            cr = g;
                            cg = 0.72 * g;
                            cbl = 0.32 * g;
                        }
                        ROOF => {
                            cr = 0.4;
                            cg = 0.17;
                            cbl = 0.14;
                        }
                        _ => {}
                    }
                }

                let bx = xf - LAMP_X;
                let by = y - lamp_y;
                if m != TOWER && m != CAP && m != LANTERN {
                    if bx * cb_ang > 0.0 {
                        let along = bx.abs() / (cb_ang.abs() * 115.0 + 1.0);
                        if along < 1.0 {
                            let spread = 1.4 + bx.abs() * 0.11;
                            let b = (1.0 - along).powf(1.8) * (-((by / spread).powi(2))).exp() * 0.85;
                            cr += b;
                            cg += b * 0.84;
                            cbl += b * 0.5;
                        }
                    }
                    let dl = (bx * bx + by * by).sqrt();
                    let glow = (-dl / (3.5 + 3.0 * flash)).exp() * (0.5 + 0.6 * flash) + (-dl / 14.0).exp() * 0.12;
                    cr += glow;
                    cg += glow * 0.82;
                    cbl += glow * 0.5;
                }

                let peak = cr.max(cg).max(cbl).max(1e-4);
                let level = clamp01(floor + (1.0 - floor) * peak.powf(0.85) * 0.95) * fade;
                let dither = BAYER[(r & 3) * 4 + (x & 3)];
                write_halftone_cell(cells, k, r, x, cr, cg, cbl, level, dither, &self.lut, &PALETTE);
            }
        }
    }
}
