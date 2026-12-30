//! Erode in bind space, emit from posed triangles after ragdoll deformation.
use super::{Death, Enemy, Pulse, V, Vertex, fx::Batch, smooth};
fn noise(mut n: u32) -> f32 {
    n ^= n >> 16;
    n = n.wrapping_mul(0x7feb352d);
    n ^= n >> 15;
    n = n.wrapping_mul(0x846ca68b);
    (n ^ (n >> 16)) as f32 / u32::MAX as f32
}
pub(super) struct Shard {
    point: V,
    seed: u32,
    start: f32,
    velocity: V,
    sampled_at: f32,
}
impl Shard {
    // Evaluate launch pose at its birth time and freeze it afterwards. Multiple
    // uploads at the same simulation time must not erase inherited velocity.
    fn sample_pose(&mut self, next: V, now: f32) {
        if self.sampled_at >= self.start || now <= self.sampled_at {
            return;
        }
        let dt = now - self.sampled_at;
        let fraction = ((self.start - self.sampled_at) / dt).clamp(0., 1.);
        self.velocity = std::array::from_fn(|a| ((next[a] - self.point[a]) / dt).clamp(-3., 3.));
        for (a, value) in next.iter().enumerate() {
            self.point[a] += (value - self.point[a]) * fraction;
        }
        self.sampled_at = now.min(self.start);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn launch_pose_interpolated_and_frozen_independent_of_same_tick_uploads() {
        let mut s = Shard {
            point: [0.; 3],
            seed: 1,
            start: 0.5,
            velocity: [0.; 3],
            sampled_at: 0.,
        };
        s.sample_pose([0.4, 0., 0.], 0.2);
        let velocity = s.velocity;
        s.sample_pose([0.4, 0., 0.], 0.2);
        assert_eq!(s.velocity, velocity);
        s.sample_pose([1.2, 0., 0.], 0.6);
        assert!((s.point[0] - 1.).abs() < 1e-6);
        assert_eq!(s.sampled_at, s.start);
        let p = s.point;
        s.sample_pose([9.; 3], 1.);
        assert_eq!(s.point, p);
    }
}
impl Death {
    fn release(&self, p: V) -> f32 {
        let [x, y, z] = p;
        let cell = |x: f32| (x * 7.).floor() as i32 as u32;
        let seed = cell(x).wrapping_mul(127)
            ^ cell(y).wrapping_mul(1511)
            ^ cell(z).wrapping_mul(31)
            ^ self.id as u32;
        let wave = match self.mode {
            0 => ((y - 1.25).abs() + 0.33 * x.abs() + 0.22 * z.abs()) * 0.55,
            1 => (1.94 - y) * 0.43,
            _ => y * 0.39 + self.side * x * 0.29,
        };
        0.06 + (wave + noise(seed) * 0.16).clamp(0., 0.88)
    }
    fn drift(&self, p: V, seed: u32, u: f32, gravity: f32) -> V {
        let a = noise(seed) * std::f32::consts::TAU;
        let side = noise(seed.wrapping_add(211)) - 0.5;
        let (s, c) = (a + u * 5.).sin_cos();
        let y = p[1].max(0.04);
        match self.mode {
            0 => {
                let w = smooth(u);
                let r = (1. - w) * u * 1.52;
                [
                    p[0] + (self.mouth[0] - p[0]) * w + c * r,
                    y + (self.mouth[1] - y) * w + s * r,
                    p[2] + (self.mouth[2] - p[2]) * w + s * r,
                ]
            }
            1 => [
                p[0] + c * u * 0.65,
                y + (1.63 + side) * u,
                p[2] + s * u * 0.65,
            ],
            _ => {
                let h = y + (1.15 + side) * u - gravity * 0.5 * u * u;
                [
                    p[0] + a.cos() * u * 1.12,
                    if h > 0.04 {
                        h
                    } else {
                        0.04 + 0.18 * (-h).min(1.) * (1. - u)
                    },
                    p[2] + a.sin() * u * 0.95,
                ]
            }
        }
    }
}
impl Pulse {
    pub(in super::super) fn fracture(
        &mut self,
        e: &Enemy,
        rest: &[[f32; 9]],
        base: u32,
        start: usize,
        v: &mut Vec<Vertex>,
        indices: &mut Vec<u32>,
    ) {
        if e.health != 0 {
            return;
        }
        let Some(d) = self
            .state
            .deaths
            .iter_mut()
            .find(|d| d.id == e.encounter_id)
        else {
            return;
        };
        let mut end = start;
        let mut sampled = 0;
        let limit = indices.len();
        // One stratified sample per group of faces. Follow the skeleton only until release.
        let stride = ((limit - start) / 3).div_ceil(72).max(1);
        let mode = d.mode;
        for k in (start..limit).step_by(3) {
            let tri = [indices[k], indices[k + 1], indices[k + 2]];
            let center: V = std::array::from_fn(|a| {
                tri.iter()
                    .map(|&j| rest[(j - base) as usize][a])
                    .sum::<f32>()
                    / 3.
            });
            let elapsed = e.fall - d.release(center);
            if elapsed < 0. {
                indices[end..end + 3].copy_from_slice(&tri);
                end += 3;
                if elapsed > -0.095 {
                    for id in tri {
                        let q = &mut v[id as usize];
                        q[6] = 436.;
                        q[7..].copy_from_slice(
                            &[[2.6, 0.016, 0.045], [1.5, 0.49, 0.054], [1.3, 0.085, 0.021]][d.mode],
                        );
                    }
                }
            }
            let t = (k - start) / 3;
            let seed = (t / stride) as u32 + e.encounter_id as u32 * 193;
            let offset = (noise(seed) * stride as f32) as usize;
            if t % stride != offset.min(stride - 1) {
                continue;
            }
            if d.releases.len() <= sampled {
                let point: V = std::array::from_fn(|a| {
                    tri.iter().map(|&j| v[j as usize][a]).sum::<f32>() / 3.
                });
                d.releases.push(Shard {
                    point,
                    seed,
                    start: e.fall - elapsed,
                    velocity: [0.; 3],
                    sampled_at: e.fall.min(e.fall - elapsed),
                });
            }
            let shard = &mut d.releases[sampled];
            let next: V =
                std::array::from_fn(|a| tri.iter().map(|&j| v[j as usize][a]).sum::<f32>() / 3.);
            shard.sample_pose(next, e.fall);
            sampled += 1;
        }
        indices.truncate(end);
        let mut fx = Batch(v, indices);
        let scale = self.visual.as_ref().map_or(1., |v| v.debris_scale);
        for shard in &d.releases {
            let u = (e.fall - shard.start) / 0.65;
            if !(0.0..1.0).contains(&u) {
                continue;
            }
            let seed = shard.seed;
            let path = |t: f32| {
                let mut q = d.drift(shard.point, seed, t, d.gravity);
                for (x, v) in q.iter_mut().zip(shard.velocity) {
                    *x += v * t * (1. - t) * 0.26;
                }
                q[1] = q[1].max(0.035);
                q
            };
            let q = path(u);
            let last = path((u - 0.025).max(0.));
            let tail = std::array::from_fn(|a| (q[a] - last[a]) * 0.56 * scale);
            let rgb = if seed.is_multiple_of(4) {
                [0.25, 0.042, 0.052]
            } else {
                [[2.5, 0.02, 0.07], [2.1, 0.62, 0.19], [1.42, 0.076, 0.035]][mode]
            };
            fx.spark(
                q,
                tail,
                (0.021 + 0.043 * noise(seed + 13)) * (1. - u) * scale,
                rgb,
            );
        }
    }
}
