use super::{Game, IMPACT, Pulse, V, Vertex};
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
    // Thin 3D filament, with a cross section that remains readable from either shoulder.
    pub(super) fn filament(&mut self, a: V, b: V, r: f32, tint: V) {
        let delta: V = std::array::from_fn(|i| b[i] - a[i]);
        let length = delta.iter().map(|x| x * x).sum::<f32>().sqrt();
        if length < 1e-5 || r < 1e-5 {
            return;
        }
        let d = delta.map(|x| x / length);
        let ref_axis = if d[1].abs() < 0.9 {
            [0., 1., 0.]
        } else {
            [1., 0., 0.]
        };
        let cross = |p: V, q: V| {
            [
                p[1] * q[2] - p[2] * q[1],
                p[2] * q[0] - p[0] * q[2],
                p[0] * q[1] - p[1] * q[0],
            ]
        };
        let u = cross(d, ref_axis);
        let l = u.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
        let u = u.map(|x| x / l);
        let w = cross(d, u);
        let base = self.0.len() as u32;
        for p in [a, b] {
            for n in [u, w, u.map(|x| -x), w.map(|x| -x)] {
                let q: V = std::array::from_fn(|i| p[i] + n[i] * r);
                self.0.push([
                    q[0], q[1], q[2], n[0], n[1], n[2], 436., tint[0], tint[1], tint[2],
                ]);
            }
        }
        for k in 0..4 {
            let n = (k + 1) % 4;
            self.1.extend([
                base + k,
                base + n,
                base + k + 4,
                base + k + 4,
                base + n,
                base + n + 4,
            ]);
        }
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
        self.pose(self.pullback(0.), 0., 0.).center
    }
    pub(in super::super) fn draw(
        &self,
        g: &Game,
        v: &mut Vec<Vertex>,
        i: &mut Vec<u32>,
        rest: &mut Vec<V>,
    ) {
        if let Some(cfg) = &self.physics {
            self.state.physical.draw(cfg, &mut Batch(v, i));
        }
        self.hunger_marker(g.ammo, &mut Batch(v, i));
        if self.organic.is_some() {
            rest.resize(v.len(), [-1., -1., 0.]);
        }
        // A skinned compact prop is already visible in the actor pass outside the cast.
        let alpha = self.render_alpha(g);
        let extra = self.companion_pose(alpha);
        if extra.is_none() && !self.active() && (self.grip.is_some() || g.enemies.is_empty()) {
            return;
        }
        let k = self.pullback(alpha);
        let time = g.clock;
        let beat = (time * 8.).sin().max(0.).powi(4);
        let t = f32::from(self.state.tick);
        let independent = extra.is_some();
        let warm = if independent { self.feeding_tint() } else { 0. };
        let pose = extra.unwrap_or_else(|| self.pose(k, beat, alpha));
        let ctr = pose.center;
        let (s, c) = pose.heading.sin_cos();
        let (sp, cp) = pose.pitch.sin_cos();
        let scale = pose.scale;
        let jaw = pose.jaw;
        let attached = self.visual_weight(alpha);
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
                [x, y, z]
            };
            for &[x, y, z, nx, ny, nz, r, a, b, hot] in &part.v {
                let local_p = rotate(x, y, z, true);
                let local_n = rotate(nx, ny, nz, false);
                let project = |[x, y, z]: V| {
                    let (x, z) = (cp * x - sp * z, sp * x + cp * z);
                    [-x * s - y * c, z, -x * c + y * s]
                };
                let p = project(local_p);
                let p = self.visual_point(
                    local_p,
                    std::array::from_fn(|i| ctr[i] + scale * p[i]),
                    1.,
                    attached,
                );
                let mut n = self.visual_point(local_n, project(local_n), 0., attached);
                if attached > 0. {
                    let length = n.iter().map(|v| v * v).sum::<f32>().sqrt();
                    if length > 1e-6 {
                        for v in &mut n {
                            *v /= length;
                        }
                    }
                }

                let organic = self.organic.as_ref().filter(|_| (0.2..0.3).contains(&hot));
                let m = if hot > 0.5 {
                    436.
                } else if organic.is_some() {
                    439.
                } else {
                    9.
                };
                let glow = if hot > 0.5 {
                    1. + hot * (1.2 + beat * 2.7)
                } else {
                    organic.map_or(1., |a| 0.85 + 0.18 * a.neon)
                };
                if self.organic.is_some() {
                    rest.push(organic.map_or([-1., -1., 0.], |a| {
                        [
                            x * (12. + a.relief * 7.),
                            y * (12. + a.relief * 7.),
                            z * (12. + a.relief * 7.),
                        ]
                    }));
                }
                // Selective warmth only in luminous channels; preserve flesh base materials.
                let w = if hot > 0.5 { warm } else { 0. };
                let [r, a, b] = [r + (1.0 - r) * w, a + (0.50 - a) * w, b + (0.035 - b) * w];
                v.push([
                    p[0],
                    p[1],
                    p[2],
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
        if independent {
            self.companion_effects(&pose, &mut Batch(v, i), alpha);
            return;
        }
        if let Some(track) = &self.grip {
            track.tethers(self, &pose, &mut Batch(v, i), alpha);
            if track.free(self, alpha) < 0.05 {
                return;
            }
        }
        if k < 0.01 {
            return;
        }
        let mut fx = Batch(v, i);
        if self.quartet {
            self.wave(&pose, &mut fx, alpha);
        }
        let (s, c) = self.state.yaw.sin_cos();
        for arm in 0..6 {
            let count = if self.physics.is_some() { 12 } else { 28 };
            for j in 0..count {
                let u = (j as f32 / count as f32 - time * 0.71).rem_euclid(1.);
                let angle = TAU * arm as f32 / 6. + time * 2.2 + u * 2.57;
                let (sn, cs) = angle.sin_cos();
                let r = k
                    * (0.4 + 1.67 * u)
                    * self.organic.as_ref().map_or(1., |a| a.corona)
                    * self.aura_scale();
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
        if let Some(art) = &self.organic {
            // The Blender aura is approximated by swept emissive paths for the
            // first native pilot; the volumetric shell is a separate future pass.
            for band in 0..2 {
                let energy = k * (0.55 + 0.45 * beat) * art.neon;
                let point = |j: u32| {
                    let angle = TAU * j as f32 / 48. + time * (1.4 + band as f32 * 0.4);
                    let r = k
                        * (1.55 + 0.36 * band as f32 + 0.09 * (angle * 7. + time).sin())
                        * art.corona
                        * self.aura_scale();
                    let a = 0.10 * (angle * 3.).cos();
                    [
                        ctr[0] + angle.cos() * r * c - s * a,
                        ctr[1] + angle.sin() * r,
                        ctr[2] - angle.cos() * r * s - c * a,
                    ]
                };
                for j in 0u32..48 {
                    if ((j / 6) + band).is_multiple_of(3) {
                        continue;
                    }
                    let rgb = if band == 0 {
                        [2.1 * energy, 0.06 * energy, 0.15 * energy]
                    } else {
                        [0.09 * energy, 1.5 * energy, 1.8 * energy]
                    };
                    fx.filament(point(j), point(j + 1), 0.009 * k, rgb);
                }
            }
        }
        if self.physics.is_some() {
            return;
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
