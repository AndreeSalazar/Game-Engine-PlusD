use super::{Game, IMPACT, Pulse, V, Vertex, smooth};
use std::f32::consts::TAU;
pub(super) struct Batch<'a>(pub &'a mut Vec<Vertex>, pub &'a mut Vec<u32>);
impl Batch<'_> {
    pub(super) fn ribbon(&mut self, a: V, b: V, width: f32, color: V) {
        let dx = b[0] - a[0];
        let dz = b[2] - a[2];
        let length = dx.hypot(dz);
        if length <= 1e-5 || width <= 1e-5 {
            return;
        }
        let p = [-dz * width / length, 0., dx * width / length];
        let base = self.0.len() as u32;
        for (q, sign) in [(a, 1.), (a, -1.), (b, 1.), (b, -1.)] {
            self.0.push([
                q[0] + sign * p[0],
                q[1],
                q[2] + sign * p[2],
                0.,
                1.,
                0.,
                436.,
                color[0],
                color[1],
                color[2],
            ]);
        }
        self.1
            .extend([base, base + 2, base + 1, base + 2, base + 3, base + 1]);
    }
    // A tapered double pyramid. Closed faces keep the streak visible from either shoulder.
    pub(super) fn spark(&mut self, p: V, d: V, r: f32, tint: V) {
        let base = self.0.len() as u32;
        let mat = if tint.iter().any(|&x| x > 1.) {
            436.
        } else {
            9.
        };
        for n in [
            [1., 0., 0.],
            [0., 0., 1.],
            [-1., 0., 0.],
            [0., 0., -1.],
            [0., 1., 0.],
            [0., -1., 0.],
        ] {
            let q: V = std::array::from_fn(|k| p[k] + n[k] * r + d[k] * n[1]);
            self.0.push([
                q[0], q[1], q[2], n[0], n[1], n[2], mat, tint[0], tint[1], tint[2],
            ]);
        }
        for k in 0..4 {
            let a = base + k;
            let b = base + (k + 1) % 4;
            self.1.extend([a, base + 4, b, b, base + 5, a]);
        }
    }
}
impl Pulse {
    pub(super) fn center(&self) -> V {
        let k = self.pullback();
        let (s, c) = self.state.yaw.sin_cos();
        let [x, z] = self.state.player;
        let side = 0.48 + 1.18 * k;
        let ahead = 0.38 + 2.17 * k;
        [
            x + c * side - s * ahead,
            1.26 + 1.38 * k,
            z - s * side - c * ahead,
        ]
    }
    pub(in super::super) fn draw(&self, g: &Game, v: &mut Vec<Vertex>, i: &mut Vec<u32>) {
        if !self.active() && g.enemies.is_empty() {
            return;
        }
        let ctr = self.center();
        let k = self.pullback();
        let time = g.clock;
        let beat = (time * 8.).sin().max(0.).powi(4);
        let t = f32::from(self.state.tick);
        let (s, c) =
            (self.state.yaw - 0.48 - 2.32 * k + 2.05 * smooth((t - 18.) / 6.) * k).sin_cos();
        let scale = 1.06 + k * (3.64 + beat * 0.23);
        let jaw = 0.05 + beat * 0.105 + k * (1.12 + 0.14 * (t * 0.72).sin());
        for (idx, part) in self.parts.iter().enumerate() {
            let base = v.len() as u32;
            let (st, ct) = ((idx as f32 - 1.) * TAU / 6.).sin_cos();
            let (sa, ca) = jaw.sin_cos();
            let rotate = |mut x: f32, mut y: f32, mut z: f32, point: bool| {
                if idx > 0 {
                    (x, z) = (ca * x - sa * z, sa * x + ca * z);
                    if point {
                        x += 0.32
                    }
                    (y, z) = (ct * y - st * z, st * y + ct * z);
                }
                [-x * s - y * c, z, -x * c + y * s]
            };
            for &[x, y, z, nx, ny, nz, r, a, b, hot] in &part.v {
                let p = rotate(x, y, z, true);
                let n = rotate(nx, ny, nz, false);
                let m = if hot > 0.5 { 436. } else { 9. };
                let glow = 1. + hot * (1.2 + beat * 2.7);
                v.push([
                    ctr[0] + scale * p[0],
                    ctr[1] + scale * p[1],
                    ctr[2] + scale * p[2],
                    n[0],
                    n[1],
                    n[2],
                    m,
                    glow * r,
                    glow * a,
                    glow * b,
                ]);
            }
            i.extend(part.i.iter().map(|n| base + n));
        }
        if k < 0.01 {
            return;
        }
        let mut fx = Batch(v, i);
        let (s, c) = self.state.yaw.sin_cos();
        for arm in 0..6 {
            for j in 0..28 {
                let u = (j as f32 / 28. - time * 0.71).rem_euclid(1.);
                let angle = TAU * arm as f32 / 6. + time * 2.2 + u * 2.57;
                let (sn, cs) = angle.sin_cos();
                let r = k * (0.4 + 1.67 * u);
                let p = [
                    ctr[0] + cs * r * c + s * u,
                    ctr[1] + r * sn,
                    ctr[2] - cs * r * s + c * u,
                ];
                let d = [-sn * c * r * 0.046, cs * r * 0.046, sn * s * r * 0.046];
                fx.spark(
                    p,
                    d,
                    0.016 * k,
                    if j % 7 == 0 {
                        [3., 1.18, 0.41]
                    } else {
                        [2.3, 0.017, 0.082]
                    },
                );
            }
        }
        if let Some(visual) = &self.visual {
            visual.discharge(self, &mut fx);
            return;
        }
        let age = t - f32::from(IMPACT);
        if (1.0..16.0).contains(&age) {
            for band in 0..3 {
                let u = (age - band as f32 * 1.5) / 15.;
                if !(0.0..1.0).contains(&u) {
                    continue;
                }
                for j in 0..72 {
                    let a = (j as f32 / 71. - 0.5) * 1.62;
                    let (sn, cs) = (self.state.yaw + a).sin_cos();
                    let r = self.range * u;
                    let y = 0.09 + 1.35 * (1. - u).powi(3) + 0.027 * (j as f32 * 2.61).sin();
                    fx.spark(
                        [
                            self.state.player[0] - sn * r,
                            y,
                            self.state.player[1] - cs * r,
                        ],
                        [cs * r * 0.014, 0.009, -sn * r * 0.014],
                        0.039 * (1. - u),
                        if band == 0 {
                            [2.6, 0.11, 0.09]
                        } else {
                            [1.6, 0.74, 0.21]
                        },
                    );
                }
            }
        }
    }
}
