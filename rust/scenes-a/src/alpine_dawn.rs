use crate::common::{
    clamp01, fbm_p, hash, mix, noise_p, ridged, smooth, PaletteLut, H, INV_S, N, SCALE, W,
};

const PALETTE: [[u8; 3]; 46] = [
    [0x0e, 0x14, 0x30], [0x15, 0x1d, 0x40], [0x1d, 0x27, 0x52], [0x26, 0x33, 0x65],
    [0x31, 0x41, 0x79], [0x3e, 0x50, 0x8c], [0x4f, 0x62, 0xa0], [0x65, 0x77, 0xb3],
    [0x80, 0x90, 0xc4], [0x9e, 0xaa, 0xd3], [0xbe, 0xc6, 0xe2],
    [0x4b, 0x3e, 0x6c], [0x6a, 0x54, 0x82], [0x8c, 0x6a, 0x92], [0xb0, 0x82, 0x9c],
    [0xcf, 0x96, 0xa4], [0xe8, 0xa9, 0xa8], [0xf5, 0xbc, 0xaa], [0xff, 0xd0, 0xb0],
    [0xff, 0xe2, 0xc2], [0xff, 0xf1, 0xe0], [0xfd, 0xfa, 0xf6],
    [0xff, 0xc8, 0x87], [0xf7, 0xa9, 0x65], [0xf2, 0xa0, 0x8f], [0xe5, 0x8a, 0x87],
    [0xf8, 0xb5, 0x9d], [0xd9, 0x7b, 0x7e], [0x7a, 0x4c, 0x4a], [0xa5, 0x65, 0x4f],
    [0x52, 0x3a, 0x4a], [0x1b, 0x20, 0x34], [0x26, 0x2c, 0x45], [0x36, 0x3c, 0x59],
    [0x0a, 0x14, 0x18], [0x0f, 0x1f, 0x24], [0x16, 0x2a, 0x2f], [0x20, 0x3a, 0x3c],
    [0xa3, 0xa7, 0xc6], [0xc6, 0xc3, 0xd8], [0xe0, 0xd4, 0xdc],
    [0x5a, 0x4f, 0x7e], [0x7b, 0x6c, 0x9c], [0x9a, 0x8c, 0xb6], [0xb8, 0xa8, 0xc8],
    [0xd8, 0xbc, 0xcb],
];

const K: f32 = 0.62;
const HZ: f32 = 56.5;
const CAM: f32 = 1.5;
const SHORE_Z: f32 = 46.0;
const SHORE: usize = 93;
const SUN_X: f32 = 151.0;
const SUN_Y: f32 = 50.0;

const SR: usize = SHORE;
const LR: usize = H - SHORE;
const MW: usize = 480;
const M0: usize = 54;
const MR: usize = SHORE + 3 - M0;
const CW: usize = 640;
const CR: usize = 51;

struct Peak {
    px: f32,
    pz: f32,
    ph: f32,
    pr: f32,
    c: f32,
    s: f32,
}

#[inline(always)]
fn terrain(x: f32, z: f32, peaks: &[Peak; 7]) -> f32 {
    let mut h = 0.0f32;
    for p in peaks {
        let dx = x - p.px;
        let dz = z - p.pz;
        let rx = dx * p.c - dz * p.s;
        let rz = dx * p.s + dz * p.c;
        let v = p.ph * (1.0 - (rx.abs() + rz.abs()) / p.pr);
        if v > h {
            h = v;
        }
    }
    let hills = (1.0 + 3.0 * fbm_p(x * 0.04, z * 0.04, 3, 0.0)) * smooth(SHORE_Z, SHORE_Z + 15.0, z);
    if hills > h {
        h = hills;
    }
    h += ((ridged(x * 0.06, z * 0.06, 3) - 0.45) * 6.0
        + (ridged(x * 0.2, z * 0.2, 2) - 0.45) * 1.6)
        * smooth(4.0, 22.0, h);
    h
}

fn march(u: f32, v: f32, oy: f32, peaks: &[Peak; 7]) -> f32 {
    let mut z = SHORE_Z;
    let mut prev = z;
    let mut i = 0;
    while i < 260 && z < 520.0 {
        let gap = oy + v * z - terrain(u * z, z, peaks);
        if gap < 0.0 {
            let mut a = prev;
            let mut b = z;
            for _ in 0..7 {
                let m = (a + b) * 0.5;
                if oy + v * m - terrain(u * m, m, peaks) < 0.0 {
                    b = m;
                } else {
                    a = m;
                }
            }
            return b;
        }
        prev = z;
        z += gap.mul_add(0.45, 0.0).max(0.35) + z * 0.002;
        i += 1;
    }
    0.0
}

pub struct AlpineDawn {
    lut: PaletteLut,
    depth: Vec<f32>,
    alt: Vec<f32>,
    sun: Vec<f32>,
    snow: Vec<f32>,
    up: Vec<f32>,
    rim: Vec<u8>,
    tree_top: [f32; W],
    src: Vec<f32>,
    fg: Vec<u8>,
    fg_shade: Vec<f32>,
    fg_rim: Vec<f32>,
    mist: Vec<f32>,
    cloud: Vec<f32>,
    hz: Vec<f32>,
    sky_r: Vec<f32>,
    sky_g: Vec<f32>,
    sky_b: Vec<f32>,
    glow_a: Vec<f32>,
    ar: Vec<f32>,
    ag: Vec<f32>,
    ab: Vec<f32>,
    fr: Vec<f32>,
    fg_buf: Vec<f32>,
    fb: Vec<f32>,
    floor: Vec<f32>,
    fade: Vec<f32>,
    wisp: [f32; W],
}

impl AlpineDawn {
    pub fn new() -> Self {
        let raw_peaks: [(f32, f32, f32, f32, f32); 7] = [
            (66.0, 11.0, 140.0, 0.95, 0.3),
            (38.0, 26.0, 115.0, 1.1, -0.15),
            (116.0, 22.0, 175.0, 0.9, 0.2),
            (92.0, 33.0, 150.0, 1.0, 0.1),
            (96.0, 25.0, 340.0, 1.1, 0.4),
            (180.0, 38.0, 200.0, 1.5, -0.1),
            (8.0, 30.0, 160.0, 1.2, 0.25),
        ];
        let peaks: [Peak; 7] = core::array::from_fn(|i| {
            let (sx, row, z, f, a) = raw_peaks[i];
            let h = CAM + ((HZ - row) / 100.0) * K * z - 1.5;
            Peak {
                px: ((sx - 100.0) / 100.0) * K * z,
                pz: z,
                ph: h,
                pr: h * f,
                c: a.cos(),
                s: a.sin(),
            }
        });

        let lv = [0.9f32, 0.3, 0.14];
        let ln = (lv[0] * lv[0] + lv[1] * lv[1] + lv[2] * lv[2]).sqrt();
        let l_dir = [lv[0] / ln, lv[1] / ln, lv[2] / ln];

        let mut depth = vec![0.0f32; SR * W];
        let mut alt = vec![0.0f32; SR * W];
        let mut sun = vec![0.0f32; SR * W];
        let mut snow = vec![0.0f32; SR * W];
        let mut up = vec![0.0f32; SR * W];

        for r in 0..SR {
            let y = (r as f32 + 0.5) * INV_S;
            let v = ((HZ - y) / 100.0) * K;
            for x in 0..W {
                let lx = (x as f32 + 0.5) * INV_S;
                let u = ((lx - 100.0) / 100.0) * K;
                let z = march(u, v, CAM, &peaks);
                let k = r * W + x;
                if z == 0.0 {
                    continue;
                }
                let px = u * z;
                let py = CAM + v * z;
                let e = 0.35;
                let hx = (terrain(px + e, z, &peaks) - terrain(px - e, z, &peaks)) / (2.0 * e);
                let hz_v = (terrain(px, z + e, &peaks) - terrain(px, z - e, &peaks)) / (2.0 * e);
                let nl = (hx * hx + 1.0 + hz_v * hz_v).sqrt();
                let nx = -hx / nl;
                let ny = 1.0 / nl;
                let nz = -hz_v / nl;
                let mut lit = (nx * l_dir[0] + ny * l_dir[1] + nz * l_dir[2]).max(0.0);
                if lit > 0.0 {
                    let mut s = 0.8f32;
                    while s < 160.0 {
                        let qx = px + l_dir[0] * s;
                        let qy = py + l_dir[1] * s + 0.15;
                        let qz = z + l_dir[2] * s;
                        if qz < SHORE_Z {
                            break;
                        }
                        if qy < terrain(qx, qz, &peaks) {
                            lit = 0.0;
                            break;
                        }
                        s += 0.6 + s * 0.04;
                    }
                }
                depth[k] = z;
                alt[k] = py;
                sun[k] = lit;
                up[k] = ny;
                let grain = fbm_p(px * 0.4, py * 0.25, 2, 0.0);
                let gully = ridged(px * 0.22 + z * 0.05, py * 0.045, 2);
                snow[k] = smooth(0.36, 0.52, ny + 0.3 * (grain - 0.5))
                    * smooth(5.0, 11.0, py + 5.0 * grain)
                    * (1.0 - 0.75 * smooth(0.62, 0.85, gully));
            }
        }

        let mut rim = vec![0u8; SR * W];
        for k in W..(SR * W) {
            rim[k] = if depth[k] != 0.0 && depth[k - W] == 0.0 && sun[k] > 0.0 {
                1
            } else {
                0
            };
        }

        let mut tree_top = [0.0f32; W];
        for x in 0..W {
            let lx = (x as f32 + 0.5) * INV_S;
            tree_top[x] = 62.0 - 0.6 - 1.2 * fbm_p(lx * 0.06, 2.3, 2, 0.0);
        }
        let mut tx = -2.0f32;
        while tx < 202.0 {
            let tip = 62.0 - 2.6 - hash((tx * 3.0) as i32, 8) * 4.0 - 1.5 * smooth(60.0, 0.0, tx);
            let slope = 1.1 + hash((tx * 5.0) as i32, 9) * 0.5;
            let x0 = (((tx - 6.0) * SCALE).floor() as isize).max(0) as usize;
            let x1 = (((tx + 6.0) * SCALE).ceil() as isize).min(W as isize) as usize;
            for x in x0..x1 {
                let lx = (x as f32 + 0.5) * INV_S;
                tree_top[x] = tree_top[x].min(tip + (lx - tx).abs() * slope);
            }
            tx += 1.6 + hash((tx * 9.0) as i32, 7) * 2.2;
        }

        let mut src = vec![0.0f32; LR * W];
        for r in SHORE..H {
            let y = (r as f32 + 0.5) * INV_S;
            let v = ((HZ - y) / 100.0) * K;
            for x in 0..W {
                let lx = (x as f32 + 0.5) * INV_S;
                let u = ((lx - 100.0) / 100.0) * K;
                let z = march(u, -v, -CAM, &peaks);
                let vs = -v - if z != 0.0 { (2.0 * CAM) / z } else { 0.0 };
                let mut row = HZ - (vs * 100.0) / K - 0.5;
                let mirror = 124.0 - y - 0.5;
                if mirror >= tree_top[x] {
                    row = mirror;
                }
                src[(r - SHORE) * W + x] = row * SCALE;
            }
        }

        let mut fg = vec![0u8; N];
        let mut fg_shade = vec![0.0f32; N];
        let mut fg_rim = vec![0.0f32; N];
        let pines: [(f32, f32, f32); 6] = [
            (9.0, 5.0, 1.15),
            (20.0, 38.0, 0.85),
            (32.0, 66.0, 0.5),
            (192.0, 10.0, 1.15),
            (181.0, 40.0, 0.75),
            (204.0, 26.0, 1.0),
        ];
        for r in 0..H {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let k = r * W + x;
                let lx = (x as f32 + 0.5) * INV_S;
                let bank_l = 88.0 + 14.0 * smooth(0.0, 52.0, lx) + 2.0 * fbm_p(lx * 0.2, 1.0, 2, 0.0);
                let bank_r = 90.0 + 12.0 * smooth(200.0, 160.0, lx) + 2.0 * fbm_p(lx * 0.2, 4.0, 2, 0.0);
                if y > bank_l || y > bank_r {
                    fg[k] = 1;
                    fg_shade[k] = 0.15 * hash(x as i32, r as i32);
                }
                for &(px, tip, s) in &pines {
                    let d = y - tip;
                    if d < 0.0 {
                        continue;
                    }
                    let tier = 3.4 * s;
                    let f = d / tier - (d / tier).floor();
                    let hw = (0.4 + d * 0.2)
                        * (0.5 + 0.5 * f)
                        * (1.0 + 0.6 * (hash(r as i32, (px.floor() as i32) * 7) - 0.5) * smooth(0.0, 8.0, d));
                    let dx = lx - px;
                    if dx.abs() <= hw {
                        fg[k] = 2;
                        let edge = hw - dx.abs() < 1.0;
                        let sunward = if px < SUN_X { dx > 0.0 } else { dx < 0.0 };
                        fg_shade[k] = if edge {
                            if sunward { 1.0 } else { 0.5 }
                        } else {
                            0.3 * hash((x * 3) as i32, (r * 5) as i32)
                        };
                        fg_rim[k] = if edge {
                            smooth(70.0, 44.0, y) * (0.75 + 0.25 * hash(x as i32, (r * 7) as i32))
                        } else {
                            0.0
                        };
                    }
                }
            }
        }

        let mut mist = vec![0.0f32; MW * MR];
        for r in 0..MR {
            let y = (r + M0) as f32 * INV_S;
            for x in 0..MW {
                let xf = x as f32;
                let q = fbm_p(xf * 0.0125, y * 0.1, 2, MW as f32 * 0.0125);
                mist[r * MW + x] = fbm_p(xf * 0.025 + q * 1.4, y * 0.22 + q, 4, MW as f32 * 0.025);
            }
        }

        let mut cloud = vec![0.0f32; CW * CR];
        for r in 0..CR {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..CW {
                let xf = x as f32;
                let q = fbm_p(xf * 0.0125, y * 0.12, 2, 8.0);
                let c = fbm_p(xf * 0.025 + q * 2.0, y * 0.2 + q * 0.8, 4, 16.0);
                cloud[r * CW + x] = smooth(0.52, 0.7, c - 0.06 * (y - 18.0).abs() / 10.0)
                    * smooth(5.0, 13.0, y)
                    * smooth(33.0, 24.0, y);
            }
        }

        let mut hz = vec![0.0f32; N];
        for k in 0..N {
            hz[k] = fbm_p(
                ((k % W) as f32 + 0.5) * INV_S * 0.03,
                ((k / W) as f32 + 0.5) * INV_S * 0.06,
                3,
                0.0,
            );
        }

        let mut sky_r = vec![0.0f32; SR * W];
        let mut sky_g = vec![0.0f32; SR * W];
        let mut sky_b = vec![0.0f32; SR * W];
        let mut glow_a = vec![0.0f32; SR * W];
        for r in 0..SR {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let lx = (x as f32 + 0.5) * INV_S;
                let v = clamp01(y / 52.0);
                let east = smooth(20.0, 190.0, lx);
                let dx = lx - SUN_X;
                let dy = (y - SUN_Y) * 2.2;
                let ds = (dx * dx + dy * dy).sqrt();
                let low = v.powf(1.9);
                let veil = (hz[r * W + x] - 0.5) * 0.1 * (1.0 - v);
                let idx = r * W + x;
                sky_r[idx] = 0.03 + veil + low * (0.56 + 0.2 * east);
                sky_g[idx] = 0.04 + veil + low * (0.48 + 0.02 * east);
                sky_b[idx] = 0.13 + veil * 1.6 + low * (0.62 - 0.12 * east);
                glow_a[idx] = (-ds / 6.0).exp() * 0.65 + (-ds / 15.0).exp() * 0.2 + (-ds / 50.0).exp() * 0.1;
            }
        }

        Self {
            lut: PaletteLut::new(&PALETTE),
            depth,
            alt,
            sun,
            snow,
            up,
            rim,
            tree_top,
            src,
            fg,
            fg_shade,
            fg_rim,
            mist,
            cloud,
            hz,
            sky_r,
            sky_g,
            sky_b,
            glow_a,
            ar: vec![0.0; SR * W],
            ag: vec![0.0; SR * W],
            ab: vec![0.0; SR * W],
            fr: vec![0.0; N],
            fg_buf: vec![0.0; N],
            fb: vec![0.0; N],
            floor: vec![0.0; N],
            fade: vec![1.0; N],
            wisp: [0.0; W],
        }
    }

    pub fn render(&mut self, t: f32, cells: &mut [u8]) {
        let warm = 0.75 - 0.5 * (-t / 60.0).exp();
        let line = 6.0 + 4.0 * (-t / 70.0).exp();
        let drift = t * 1.1;
        let pulse = 1.0 + 0.06 * ((t / 8.0) * core::f32::consts::TAU).sin();
        for x in 0..W {
            let lx = (x as f32 + 0.5) * INV_S;
            self.wisp[x] = noise_p((lx + drift * 0.6) * 0.06, 3.7, 0);
        }

        let lr = 1.0f32;
        let lg = mix(0.6, 0.8, warm);
        let lb = mix(0.55, 0.4, warm);

        for r in 0..SR {
            let y = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let k = r * W + x;
                let lx = (x as f32 + 0.5) * INV_S;
                let gl = self.glow_a[k] * pulse;
                let gg = 0.62 + 0.28 * smooth(0.15, 0.7, gl);
                let mut cr = self.sky_r[k] + gl;
                let mut cg = self.sky_g[k] + gl * gg;
                let mut cb = self.sky_b[k] + gl * (gg - 0.22);
                let mut fl = 0.21f32;
                let z = self.depth[k];
                if z != 0.0 {
                    let sn = self.snow[k];
                    let lit = self.sun[k] * smooth(line, line + 7.0, self.alt[k]);
                    let amb = (0.55 + 0.45 * self.up[k]) * (0.55 + 0.5 * smooth(4.0, 34.0, self.alt[k]));
                    let sl = smooth(0.08, 0.24, lit);
                    let gold = clamp01(0.6 * smooth(0.25, 0.8, lit) + 0.5 * smooth(14.0, 36.0, self.alt[k]));
                    let br = 0.78 + 0.3 * lit;
                    let sr = mix(0.13 * amb, lr * br, sl);
                    let sg = mix(0.17 * amb, mix(lg - 0.12, lg + 0.14, gold) * br, sl);
                    let sb = mix(0.36 * amb, mix(lb + 0.02, lb + 0.12, gold) * br, sl);
                    let rr = mix(0.06, 0.4, sl);
                    let rg = mix(0.07, 0.2, sl);
                    let rb = mix(0.14, 0.2, sl);
                    cr = mix(rr, sr, sn);
                    cg = mix(rg, sg, sn);
                    cb = mix(rb, sb, sn);
                    let wood = smooth(9.0, 4.0, self.alt[k]) * smooth(110.0, 75.0, z);
                    cr = mix(cr, 0.07, wood);
                    cg = mix(cg, 0.09, wood);
                    cb = mix(cb, 0.18, wood);
                    let fog = smooth(16.0, 3.0, self.alt[k]) * smooth(70.0, 150.0, z) * 0.6;
                    let haze = fog.max(clamp01(1.0 - (-(z - SHORE_Z) / 260.0).exp()) * 0.45);
                    cr = mix(cr, self.sky_r[k] + gl, haze);
                    cg = mix(cg, self.sky_g[k] + gl * gg, haze);
                    cb = mix(cb, self.sky_b[k] + gl * (gg - 0.22), haze);
                    if self.rim[k] != 0 && sl > 0.3 {
                        let a = (self.rim[k] as f32) * sl;
                        cr = mix(cr, 1.0, a);
                        cg = mix(cg, mix(0.89, 0.95, warm), a);
                        cb = mix(cb, mix(0.76, 0.88, warm), a);
                    }
                    fl = mix(mix(0.42, 0.3, wood), 0.04, sl);
                } else {
                    if y < 34.0 && hash(x as i32, (r * 3 + 11) as i32) > 0.985 {
                        let tw = 0.6 + 0.4 * (t * (1.5 + hash(x as i32, r as i32) * 3.0) + hash(r as i32, x as i32) * 6.28).sin();
                        let s = tw * smooth(150.0, 40.0, lx) * smooth(34.0, 6.0, y) * 0.75;
                        cr = cr.max(s * 0.9);
                        cg = cg.max(s * 0.92);
                        cb = cb.max(s);
                    }
                    if r < CR {
                        let sx = lx + t * 0.8;
                        let ix = (sx.floor() as isize).rem_euclid(CW as isize) as usize;
                        let fx = sx - sx.floor();
                        let c0 = self.cloud[r * CW + ix];
                        let c1 = self.cloud[r * CW + (ix + 1) % CW];
                        let c = (c0 + (c1 - c0) * fx) * (0.35 + 0.65 * smooth(40.0, 150.0, lx));
                        if c > 0.01 {
                            let dx = lx - SUN_X;
                            let dy = (y - SUN_Y) * 1.6;
                            let g = (-(dx * dx + dy * dy).sqrt() / 55.0).exp();
                            let b = clamp01(0.25 + 0.9 * g);
                            let kr = mix(0.32, 1.0, b);
                            let kg = mix(0.24, mix(0.62, 0.74, warm), b);
                            let kb = mix(0.4, 0.5, b);
                            cr = mix(cr, kr, c * 0.75);
                            cg = mix(cg, kg, c * 0.75);
                            cb = mix(cb, kb, c * 0.75);
                        }
                    }
                    let dx = lx - SUN_X;
                    let dy = y - SUN_Y;
                    let ds = (dx * dx + dy * dy).sqrt();
                    if ds < 4.5 {
                        let a = smooth(4.5, 3.3, ds);
                        cr = mix(cr, 1.0, a);
                        cg = mix(cg, 0.96, a);
                        cb = mix(cb, 0.86, a);
                    }
                }
                let e = smooth(20.0, 170.0, lx) * (0.6 + 0.4 * warm);
                let near = (-(lx - SUN_X).abs() / 22.0).exp() * 0.3;
                let mr = mix(0.48, 0.9, e) + near;
                let mg = mix(0.46, 0.7, e) + near * 0.75;
                let mb = mix(0.7, 0.7, e) + near * 0.5;
                if r >= M0 {
                    let mx = ((lx + drift).floor() as isize).rem_euclid(MW as isize) as usize;
                    let m = self.mist[(r - M0) * MW + mx];
                    let edge = 5.0 * (m - 0.5) + 4.0 * (self.wisp[x] - 0.5);
                    let band = smooth(50.0, 59.0, y + edge);
                    let a = (0.3 + 0.7 * smooth(0.32, 0.64, m)) * band * 0.6;
                    cr = mix(cr, mr, a);
                    cg = mix(cg, mg, a);
                    cb = mix(cb, mb, a);
                    if a > 0.05 {
                        fl = fl.max(0.2);
                    }
                }
                if y >= self.tree_top[x] {
                    let s = 0.4 + 0.6 * hash((x * 7) as i32, (r * 3) as i32);
                    cr = 0.04 + 0.03 * s;
                    cg = 0.06 + 0.04 * s;
                    cb = 0.1 + 0.05 * s;
                    fl = 0.0;
                    if r >= M0 {
                        let mx = ((lx * 0.7 + drift * 1.9 + 211.0).floor() as isize).rem_euclid(MW as isize) as usize;
                        let m = self.mist[(r - M0) * MW + mx];
                        let a = smooth(0.45, 0.72, m) * smooth(self.tree_top[x] + 1.0, 62.0, y) * 0.6;
                        cr = mix(cr, mr, a);
                        cg = mix(cg, mg, a);
                        cb = mix(cb, mb, a);
                    }
                }
                self.ar[k] = cr;
                self.ag[k] = cg;
                self.ab[k] = cb;
                self.fr[k] = cr;
                self.fg_buf[k] = cg;
                self.fb[k] = cb;
                self.floor[k] = fl;
                self.fade[k] = 1.0;
            }
        }

        for r in SHORE..H {
            let y = (r as f32 + 0.5) * INV_S;
            let d = (y - 62.0) / 38.0;
            for x in 0..W {
                let k = r * W + x;
                let lx = (x as f32 + 0.5) * INV_S;
                let w1 = noise_p(lx * 0.045 + t * 0.06, y * 0.5 - t * 0.35, 0);
                let w2 = noise_p(lx * 0.12 - t * 0.1, y * 1.1 - t * 0.7, 0);
                let sway = (w1 - 0.5) * (0.4 + 1.4 * d) + (w2 - 0.5) * 0.5;
                let sx = ((x as f32 + sway * SCALE).round() as isize).clamp(0, (W - 1) as isize) as usize;
                let sr_idx = ((self.src[(r - SHORE) * W + x] + (w2 - 0.5) * 0.6 * d * SCALE).round() as isize)
                    .clamp(0, (SR - 1) as isize) as usize;
                let sk = sr_idx * W + sx;
                let refl = 0.68 - 0.32 * d;
                let w3 = noise_p(lx * 0.03 + t * 0.04, y * 1.9 - t * 0.45, 0);
                let lift = 1.0 + (w3 - 0.5) * (0.4 + 0.5 * d);
                let ar = self.ar[sk];
                let ag = self.ag[sk];
                let ab = self.ab[sk];
                let grey = (ar + ag + ab) / 3.0;
                let deep = (self.hz[k] - 0.5) * 0.1 * d;
                let mut cr = 0.02 + deep + mix(grey, ar, 0.75) * refl * lift;
                let mut cg = 0.035 + deep + mix(grey, ag, 0.75) * refl * lift;
                let mut cb = 0.07 + deep * 1.6 + mix(grey, ab, 0.75) * refl * lift;
                let road_w = 1.5 + (y - 62.0) * 0.45;
                let road_q = (lx - SUN_X) / road_w;
                let road = (-road_q * road_q).exp();
                let glint = smooth(0.55, 0.85, w2) * road * (0.5 + 0.5 * warm);
                cr += glint;
                cg += glint * 0.8;
                cb += glint * 0.6;
                self.fr[k] = cr;
                self.fg_buf[k] = cg;
                self.fb[k] = cb;
                self.floor[k] = 0.26;
                self.fade[k] = smooth(102.0, 78.0, y);
                if r == SHORE {
                    self.fr[k] = 0.06;
                    self.fg_buf[k] = 0.12;
                    self.fb[k] = 0.14;
                    self.floor[k] = 0.0;
                }
            }
        }

        for k in 0..N {
            if self.fg[k] == 0 {
                continue;
            }
            let s = self.fg_shade[k];
            self.fr[k] = 0.02 + 0.05 * s;
            self.fg_buf[k] = 0.04 + 0.06 * s;
            self.fb[k] = 0.05 + 0.06 * s;
            self.floor[k] = 0.0;
            let e = self.fg_rim[k];
            if e > 0.0 && (s - 1.0).abs() < 1e-4 {
                self.fr[k] = mix(self.fr[k], 0.62, e);
                self.fg_buf[k] = mix(self.fg_buf[k], 0.4, e);
                self.fb[k] = mix(self.fb[k], 0.38, e);
                self.floor[k] = 0.12 * e;
            } else if e > 0.0 && (s - 0.5).abs() < 1e-4 {
                self.fr[k] = mix(self.fr[k], 0.2, e);
                self.fg_buf[k] = mix(self.fg_buf[k], 0.22, e);
                self.fb[k] = mix(self.fb[k], 0.36, e);
                self.floor[k] = 0.22 * e;
            }
            self.fade[k] = 1.0;
        }

        for r in 0..H {
            for x in 0..W {
                let k = r * W + x;
                let cr = self.fr[k];
                let cg = self.fg_buf[k];
                let cbl = self.fb[k];
                let fl = self.floor[k];
                let peak = cr.max(cg).max(cbl).max(1e-4);
                let level = clamp01(fl + (1.0 - fl) * peak.powf(1.1)) * self.fade[k];
                let step = ((level * 3.0 + crate::common::BAYER[(r & 3) * 4 + (x & 3)]).round() as i32)
                    .clamp(0, 3) as usize;
                let off = k * 4;
                if step == 0 {
                    cells[off] = 255;
                    cells[off + 1] = 0;
                    cells[off + 2] = 0;
                    cells[off + 3] = 0;
                } else {
                    let want = ((level + 0.06) / crate::common::COVER[step]).min(1.0);
                    let s = ((0.3 + 0.7 * want) * mix(0.5, 1.0, smooth(0.08, 0.5, peak))) / peak;
                    let idx = self.lut.nearest(clamp01(cr * s), clamp01(cg * s), clamp01(cbl * s)) as usize;
                    let [pr, pg, pb] = PALETTE[idx];
                    cells[off] = (step - 1) as u8;
                    cells[off + 1] = pr;
                    cells[off + 2] = pg;
                    cells[off + 3] = pb;
                }
            }
        }
    }
}
