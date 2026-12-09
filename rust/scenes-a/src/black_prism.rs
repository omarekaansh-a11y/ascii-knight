use crate::common::{clamp01, hash, mix, noise, smooth, PaletteLut, H, INV_S, N, SCALE as RES_SCALE, W};

const PALETTE: [[u8; 3]; 27] = [
    [0x16, 0x16, 0x16], [0x24, 0x24, 0x24], [0x36, 0x36, 0x36], [0x4a, 0x4a, 0x4a],
    [0x63, 0x63, 0x63], [0x7e, 0x7e, 0x7e], [0x9c, 0x9c, 0x9c], [0xbc, 0xbc, 0xbc],
    [0xdc, 0xdc, 0xdc], [0xff, 0xff, 0xff],
    [0xff, 0x2a, 0x3c], [0x9a, 0x1c, 0x28], [0xff, 0x74, 0x17], [0xa0, 0x4a, 0x10],
    [0xff, 0xdf, 0x2e], [0xa0, 0x8c, 0x1c], [0x38, 0xf5, 0x6a], [0x1f, 0x9a, 0x42],
    [0x24, 0xdc, 0xff], [0x16, 0x87, 0x9e], [0x3a, 0x64, 0xff], [0x23, 0x3f, 0x9e],
    [0x9a, 0x4c, 0xff], [0x5f, 0x2f, 0x9e], [0xff, 0xf4, 0xc8], [0xd4, 0xf6, 0xff],
    [0xff, 0xd2, 0xd6],
];

const INK: [&str; 26] = [
    "                              00",
    "                            000000",
    "                           00000000",
    "                          0000000000",
    "                         000000000000",
    "                        00000000000000",
    "                       0000000000000000",
    "                      000000000000000000",
    "                    0000000000000000000000",
    "                   000000000000000000000000",
    "                  00000000000000000000000000",
    "                 0000000000000000000000000000",
    "                000000000000000000000000000000",
    "               00000000000000000000000000000000",
    "             000000000000000000000000000000000000",
    "            00000000000000000000000000000000000000",
    "           0000000000000000000000000000000000000000",
    "          000000000000000000000000000000000000000000",
    "         00000000000000000000000000000000000000000000",
    "        0000000000000000000000000000000000000000000000",
    "       000000000000000000000000000000000000000000000000",
    "     0000000000000000000000000000000000000000000000000000",
    "    000000000000000000000000000000000000000000000000000000",
    "   00000000000000000000000000000000000000000000000000000000",
    "  0000000000000000000000000000000000000000000000000000000000",
    " 000000000000000000000000000000000000000000000000000000000000",
];

const PRISM_SCALE: f32 = 1.36;
const TOP: f32 = 12.0;
const ENTER: f32 = 0.46;
const LEAVE: f32 = 0.5;
const RED: f32 = 0.05;
const VIOLET: f32 = 0.4;
const DUST: usize = 700;

const BANDS: [[f32; 3]; 7] = [
    [1.0, 0.08, 0.14],
    [1.0, 0.42, 0.04],
    [1.0, 0.88, 0.12],
    [0.2, 1.0, 0.38],
    [0.12, 0.84, 1.0],
    [0.2, 0.36, 1.0],
    [0.6, 0.28, 1.0],
];

#[inline(always)]
fn spectrum(u: f32) -> [f32; 3] {
    let f = clamp01(u) * (BANDS.len() - 1) as f32;
    let i = (f.floor() as usize).min(BANDS.len() - 2);
    let k = f - i as f32;
    let a = BANDS[i];
    let b = BANDS[i + 1];
    [mix(a[0], b[0], k), mix(a[1], b[1], k), mix(a[2], b[2], k)]
}

#[inline(always)]
fn seg(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> (f32, f32) {
    let dx = bx - ax;
    let dy = by - ay;
    let s = clamp01(((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy));
    let ex = ax + dx * s - px;
    let ey = ay + dy * s - py;
    ((ex * ex + ey * ey).sqrt(), s)
}

struct Mote {
    mx: f32,
    my: f32,
    vx: f32,
    vy: f32,
    ph: f32,
    tw: f32,
}

pub struct BlackPrism {
    lut: PaletteLut,
    floor_row: usize,
    ax: f32,
    ay: f32,
    by: f32,
    ex: f32,
    ey: f32,
    xx: f32,
    xy: f32,
    cov: Vec<f32>,
    rim: Vec<f32>,
    beam_d: Vec<f32>,
    beam_s: Vec<f32>,
    inner: Vec<f32>,
    ghost: Vec<f32>,
    fan_u: Vec<f32>,
    fan_r: Vec<f32>,
    sheen: Vec<f32>,
    motes: Vec<Mote>,
    spark: Vec<f32>,
    r_buf: Vec<f32>,
    g_buf: Vec<f32>,
    b_buf: Vec<f32>,
}

impl BlackPrism {
    pub fn new() -> Self {
        let gh = INK.len();
        let gw = INK.iter().map(|l| l.len()).max().unwrap_or(0);
        let mut c0 = gw;
        let mut c1 = 0usize;
        for l in &INK {
            for (c, ch) in l.bytes().enumerate() {
                if ch != b' ' {
                    c0 = c0.min(c);
                    c1 = c1.max(c);
                }
            }
        }
        let at = |c: isize, r: isize| -> f32 {
            if r >= 0 && (r as usize) < gh && c >= 0 {
                let line = INK[r as usize].as_bytes();
                let cu = c as usize;
                if cu < line.len() && line[cu] != b' ' {
                    return 1.0;
                }
            }
            0.0
        };
        let bilinear = |gx: f32, gy: f32| -> f32 {
            let x = gx - 0.5;
            let y = gy - 0.5;
            let xi = x.floor() as isize;
            let yi = y.floor() as isize;
            let fx = x - xi as f32;
            let fy = y - yi as f32;
            let a = at(xi, yi);
            let b = at(xi + 1, yi);
            let c = at(xi, yi + 1);
            let d = at(xi + 1, yi + 1);
            a + (b - a) * fx + (c - a) * fy + (a - b - c + d) * fx * fy
        };

        let left = 200.0 / 2.0 - ((c1 + 1 - c0) as f32 * PRISM_SCALE) / 2.0;
        let base = TOP + (gh as f32) * 2.0 * PRISM_SCALE;
        let floor_row = (base * RES_SCALE).round() as usize;

        let mut cov = vec![0.0f32; N];
        for r in 0..H {
            let py = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let px = (x as f32 + 0.5) * INV_S;
                let mut s = 0.0;
                for j in -1..=1 {
                    for i in -1..=1 {
                        let gx = c0 as f32 + ((px + i as f32 * 0.9) - left) / PRISM_SCALE;
                        let gy = ((py + j as f32 * 1.1) - TOP) / (2.0 * PRISM_SCALE);
                        s += bilinear(gx, gy);
                    }
                }
                cov[r * W + x] = smooth(0.38, 0.62, s / 9.0);
            }
        }

        let mut rim = vec![0.0f32; N];
        for r in 1..(H - 1) {
            for x in 1..(W - 1) {
                let k = r * W + x;
                let gx = cov[k + 1] - cov[k - 1];
                let gy = cov[k + W] - cov[k - W];
                rim[k] = clamp01((gx * gx + gy * gy).sqrt() * 1.25 * RES_SCALE);
            }
        }

        let ax = 100.0;
        let ay = TOP;
        let lx = left;
        let rx = 200.0 - left;
        let by = base;
        let ex = mix(ax, lx, ENTER);
        let ey = mix(ay, by, ENTER);
        let xx = mix(ax, rx, LEAVE);
        let xy = mix(ay, by, LEAVE);
        let sx = -4.0f32;
        let sy = ey + 21.0;
        let bx = mix(ex, xx, 0.62);
        let bby = by - 1.0;

        let mut beam_d = vec![0.0f32; N];
        let mut beam_s = vec![0.0f32; N];
        let mut inner = vec![0.0f32; N];
        let mut ghost = vec![0.0f32; N];
        let mut fan_u = vec![-1.0f32; N];
        let mut fan_r = vec![0.0f32; N];
        let mut sheen = vec![0.0f32; N];

        let beam_len = ((ex - sx).powi(2) + (ey - sy).powi(2)).sqrt();
        let l_norm = ((by - ay).powi(2) + (ax - lx).powi(2)).sqrt();
        let r_norm = ((by - ay).powi(2) + (rx - ax).powi(2)).sqrt();

        for r in 0..H {
            let py = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let k = r * W + x;
                let px = (x as f32 + 0.5) * INV_S;
                let (d, s) = seg(px, py, sx, sy, ex, ey);
                beam_d[k] = d;
                beam_s[k] = s * beam_len;
                let (di, si) = seg(px, py, ex, ey, xx, xy);
                let w_i = di / (1.0 + si * 0.8);
                inner[k] = (-w_i * w_i).exp();
                let (d1, _) = seg(px, py, ex, ey, bx, bby);
                let (d2, _) = seg(px, py, bx, bby, xx + 2.0, xy + 9.0);
                let w_g = d1.min(d2) / 0.8;
                ghost[k] = (-w_g * w_g).exp();

                let d_l = ((px - ax) * (by - ay) + (py - ay) * (ax - lx)) / l_norm;
                let d_r = ((rx - ax) * (py - ay) - (px - ax) * (by - ay)) / r_norm;
                let d_b = by - py;
                let edge = d_l.min(d_r).min(d_b);
                let up = smooth(by, ay + 10.0, py);
                let echo = (-((d_l - 6.0) / 0.8).powi(2)).exp() + 0.6 * (-((d_r - 6.0) / 0.8).powi(2)).exp();
                sheen[k] = (-edge / 1.4).exp() * 0.07
                    + echo * up * 0.16
                    + (-((d_b - 5.0) / 0.8).powi(2)).exp() * 0.06;

                let fx = px - xx;
                let fy = py - xy;
                if fx > -2.0 && py < base {
                    let a = fy.atan2(fx);
                    fan_u[k] = (a - RED) / (VIOLET - RED);
                    fan_r[k] = (fx * fx + fy * fy).sqrt();
                }
            }
        }

        let mut motes = Vec::with_capacity(DUST);
        for i in 0..DUST {
            let ii = i as i32;
            motes.push(Mote {
                mx: hash(ii, 1) * 200.0,
                my: hash(ii, 2) * base,
                vx: 0.6 + hash(ii, 3) * 2.4,
                vy: (hash(ii, 4) - 0.5) * 1.2,
                ph: hash(ii, 5) * 6.28,
                tw: 1.0 + hash(ii, 6) * 3.0,
            });
        }

        Self {
            lut: PaletteLut::new(&PALETTE),
            floor_row,
            ax,
            ay,
            by,
            ex,
            ey,
            xx,
            xy,
            cov,
            rim,
            beam_d,
            beam_s,
            inner,
            ghost,
            fan_u,
            fan_r,
            sheen,
            motes,
            spark: vec![0.0; N],
            r_buf: vec![0.0; N],
            g_buf: vec![0.0; N],
            b_buf: vec![0.0; N],
        }
    }

    pub fn render(&mut self, t: f32, cells: &mut [u8]) {
        let pulse = 0.84 + 0.16 * (t * 1.6).sin();
        self.spark.fill(0.0);
        let wf = 200.0f32;
        let ff = self.by;
        for m in &self.motes {
            let x = (m.mx + m.vx * t + 2.0 * (t * 0.4 + m.ph).sin()).rem_euclid(wf);
            let y = (m.my + m.vy * t + 1.5 * (t * 0.3 + m.ph * 2.0).sin()).rem_euclid(ff);
            let rx = (x * RES_SCALE).floor() as usize;
            let ry = (y * RES_SCALE).floor() as usize;
            if rx < W && ry < H {
                let k = ry * W + rx;
                let s = (0.5 + 0.5 * (t * m.tw + m.ph).sin()).powi(3);
                if s > self.spark[k] {
                    self.spark[k] = s;
                }
            }
        }

        for r in 0..H {
            let yf = (r as f32 + 0.5) * INV_S;
            for x in 0..W {
                let k = r * W + x;
                let xf = (x as f32 + 0.5) * INV_S;
                let (mut cr, mut cg, mut cbl) = (0.0f32, 0.0f32, 0.0f32);

                if r >= self.floor_row {
                    let below_r = r - self.floor_row;
                    let below = below_r as f32 * INV_S;
                    let m = (self.floor_row - 1 - below_r) * W;
                    let wob = (0.7 * RES_SCALE * (yf * 1.7 + t * 2.0).sin()).round() as isize;
                    let xi = x as isize;
                    let x0 = (xi - 1 + wob).clamp(0, (W - 1) as isize) as usize;
                    let x1 = (xi + 1 + wob).clamp(0, (W - 1) as isize) as usize;
                    let xc = (xi + wob).clamp(0, (W - 1) as isize) as usize;
                    let fall = 0.6 * (-below / 10.0).exp();
                    cr = (self.r_buf[m + x0] + 2.0 * self.r_buf[m + xc] + self.r_buf[m + x1]) * 0.25 * fall;
                    cg = (self.g_buf[m + x0] + 2.0 * self.g_buf[m + xc] + self.g_buf[m + x1]) * 0.25 * fall;
                    cbl = (self.b_buf[m + x0] + 2.0 * self.b_buf[m + xc] + self.b_buf[m + x1]) * 0.25 * fall;
                    if below_r == 0 {
                        let q = (xf - self.ax) / 60.0;
                        let h = 0.1 + 0.25 * (-q * q).exp();
                        cr += h;
                        cg += h;
                        cbl += h;
                    }
                    if xf > self.xx {
                        let u = clamp01((xf - self.xx) / (200.0 - self.xx));
                        let [sr, sg, sb] = spectrum(0.55 + 0.45 * u);
                        let spill = 0.13 * smooth(0.0, 0.25, u) * (-below / 4.0).exp() * pulse;
                        cr += sr * spill;
                        cg += sg * spill;
                        cbl += sb * spill;
                    }
                } else {
                    let c = self.cov[k];
                    let (mut lr, mut lg, mut lb) = (0.0f32, 0.0f32, 0.0f32);
                    let bd = self.beam_d[k];
                    if bd < 30.0 {
                        let wave = 0.85 + 0.15 * (self.beam_s[k] * 0.16 - t * 7.0).sin();
                        let core = (-(bd / 1.45).powi(2)).exp() * 1.3 * pulse * wave;
                        let halo = (-bd / 2.2).exp() * 0.3 * pulse;
                        let v = (core + halo) * smooth(0.0, 6.0, self.beam_s[k]) * (1.0 - c * 0.9);
                        lr += v;
                        lg += v;
                        lb += v * 1.02;
                    }

                    let u = self.fan_u[k];
                    if u > -0.3 && u < 1.3 && c < 0.9 {
                        let d = self.fan_r[k];
                        let band = smooth(-0.05, 0.04, u) * smooth(1.05, 0.96, u);
                        let [sr, sg, sb] = spectrum(u);
                        if band > 0.0 {
                            let shimmer = 0.82
                                + 0.18 * noise(u * 16.0 + t * 0.5, d * 0.05 - t * 0.9)
                                + 0.08 * (d * 0.32 - t * 5.0 + u * 4.0).sin();
                            let v = band * shimmer * pulse * (0.75 + 0.35 * (-d / 30.0).exp()) * smooth(0.0, 4.0, d) * (1.0 - c);
                            lr += sr * v;
                            lg += sg * v;
                            lb += sb * v;
                        }
                        let edge = (-0.0f32.max(-u).max(u - 1.0) * 12.0).exp() * (1.0 - band) * 0.12 * smooth(0.0, 10.0, d) * (1.0 - c);
                        lr += sr * edge;
                        lg += sg * edge;
                        lb += sb * edge;
                    }

                    let de = ((xf - self.ex).powi(2) + (yf - self.ey).powi(2)).sqrt();
                    let dx = ((xf - self.xx).powi(2) + (yf - self.xy).powi(2)).sqrt();
                    let spot = ((-de / 2.2).exp() * 1.1 + (-de / 7.0).exp() * 0.08) * pulse;
                    lr += spot;
                    lg += spot;
                    lb += spot;
                    let exit = ((-dx / 2.0).exp() * 0.7 + (-dx / 7.0).exp() * 0.08) * pulse;
                    lr += exit;
                    lg += exit * 0.97;
                    lb += exit * 0.95;

                    let lp = lr.max(lg).max(lb);
                    if self.spark[k] > 0.0 && lp > 0.02 {
                        let s = self.spark[k] * (lp * 4.0).min(1.0) * 1.4;
                        let n = 1.0 / lp.max(1e-3);
                        cr += s * (0.5 + 0.5 * lr * n);
                        cg += s * (0.5 + 0.5 * lg * n);
                        cbl += s * (0.5 + 0.5 * lb * n);
                    }
                    cr += lr;
                    cg += lg;
                    cbl += lb;

                    if c > 0.01 {
                        let py = (yf - self.ay) / (self.by - self.ay);
                        let drift = 0.5 + 0.5 * (t * 0.5 + (xf - yf) * 0.04).sin();
                        let mut g = 0.012 * py + self.sheen[k] * (0.5 + 0.5 * drift);
                        g += self.inner[k] * 0.55 * pulse + self.ghost[k] * 0.08;
                        let tint = smooth(0.4, 1.0, (xf - self.ex) / (self.xx - self.ex)) * self.inner[k] * 0.25;
                        cr += c * (g + tint * 0.3);
                        cg += c * (g + tint * 0.15);
                        cbl += c * (g + tint * 0.45);
                    }

                    let e = self.rim[k];
                    if e > 0.02 {
                        let near = (-de / 16.0).exp() * 0.5 + (-dx / 16.0).exp() * 0.35;
                        let da = ((xf - self.ax).powi(2) + (yf - self.ay).powi(2)).sqrt();
                        let top = (-da / 10.0).exp() * 0.25;
                        let v = e * (0.62 + near * pulse + top);
                        cr += v;
                        cg += v;
                        cbl += v;
                    }
                }

                self.r_buf[k] = cr;
                self.g_buf[k] = cg;
                self.b_buf[k] = cbl;

                let peak = cr.max(cg).max(cbl).max(1e-4);
                let level = clamp01(peak.powf(0.85) * 0.95);
                self.lut.write_halftone(cells, k, r, x, cr, cg, cbl, level, peak);
            }
        }
    }
}
