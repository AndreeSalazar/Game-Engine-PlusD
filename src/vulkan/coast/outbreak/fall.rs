//! Deform the last live skin with the relative rotation of each simulated link.
use super::{Enemy, rig::Blend};
use plusd_physics::ragdoll::Body;
use serde::Deserialize;

type V = [f32; 3];
type Skin = [(usize, f32); 4];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Profile {
    pub anchors: Vec<(usize, V, f32)>,
    links: Vec<[usize; 2]>,
    segments: Vec<[usize; 2]>,
}
impl Profile {
    pub fn valid(&self, bones: usize) -> bool {
        let n = self.anchors.len();
        (2..=64).contains(&n)
            && self.segments.len() == bones
            && (1..=256).contains(&self.links.len())
            && self.anchors.iter().all(|(i, p, r)| {
                *i < bones && p.iter().all(|x| x.abs() <= 8.) && (0.01..=0.6).contains(r)
            })
            && self
                .links
                .iter()
                .chain(&self.segments)
                .all(|&[a, b]| a < n && b < n && a != b)
    }
    pub fn start(
        &self,
        enemy: &Enemy,
        pose: &Blend<'_>,
        count: usize,
        player: [f32; 2],
    ) -> Option<Fall> {
        let (s, c) = enemy.angle.sin_cos();
        let [x, z] = enemy.pos;
        let dir = (z - player[1]).atan2(x - player[0]);
        let (dz, dx) = dir.sin_cos();
        let mut nodes = Vec::new();
        let mut rest = Vec::new();
        for (i, &(_, _, r)) in self.anchors.iter().enumerate() {
            let [a, b, d, ..] = pose.vertex(count + i);
            rest.push([a, b, d]);
            let k = enemy.size;
            let speed = (1.85 * b - 0.58).max(0.) / k;
            let spin = (enemy.stride * std::f32::consts::TAU).sin() * 0.45 + 0.6 * a;
            nodes.push((
                [x + (a * c + d * s) * k, b * k, z + (d * c - a * s) * k],
                [
                    (dx - dz * spin) * speed,
                    speed * 0.14,
                    (dz + dx * spin) * speed,
                ],
                r * k,
            ));
        }
        Some(Fall {
            body: Body::new(&nodes, &self.links)?,
            rest,
        })
    }
}

#[derive(Clone)]
pub(super) struct Fall {
    pub body: Body,
    rest: Vec<V>,
}
fn add(a: V, b: V) -> V {
    core::array::from_fn(|i| a[i] + b[i])
}
fn sub(a: V, b: V) -> V {
    core::array::from_fn(|i| a[i] - b[i])
}
fn mul(a: V, s: f32) -> V {
    a.map(|x| x * s)
}
fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn unit(a: V) -> V {
    mul(a, 1. / dot(a, a).sqrt().max(1e-6))
}
fn cross(a: V, b: V) -> V {
    core::array::from_fn(|i| a[(i + 1) % 3] * b[(i + 2) % 3] - a[(i + 2) % 3] * b[(i + 1) % 3])
}
fn rotate(a: V, b: V, p: V) -> V {
    let k = cross(a, b);
    let cosine = dot(a, b);
    if cosine < -0.9999 {
        let axis = unit(cross(
            a,
            if a[0].abs() < 0.9 {
                [1., 0., 0.]
            } else {
                [0., 1., 0.]
            },
        ));
        return sub(mul(axis, 2. * dot(axis, p)), p);
    }
    add(
        add(mul(p, cosine), cross(k, p)),
        mul(k, dot(k, p) / (1. + cosine)),
    )
}
pub(super) struct Transform {
    basis: [V; 3],
    offset: V,
}
impl Transform {
    fn apply(&self, [x, y, z]: V) -> V {
        add(
            add(mul(self.basis[0], x), mul(self.basis[1], y)),
            mul(self.basis[2], z),
        )
    }
}
impl Fall {
    pub fn palette(&self, profile: &Profile, enemy: &Enemy) -> Vec<Transform> {
        let (s, c) = enemy.angle.sin_cos();
        let local: Vec<_> = self
            .body
            .points()
            .iter()
            .map(|&[x, y, z]| {
                let x = x - enemy.pos[0];
                let z = z - enemy.pos[1];
                mul([x * c - z * s, y, x * s + z * c], 1. / enemy.size)
            })
            .collect();
        profile
            .segments
            .iter()
            .map(|&[i, j]| {
                let a = unit(sub(self.rest[j], self.rest[i]));
                let b = unit(sub(local[j], local[i]));
                let basis = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]].map(|p| rotate(a, b, p));
                Transform {
                    basis,
                    offset: sub(local[i], rotate(a, b, self.rest[i])),
                }
            })
            .collect()
    }
}
pub(super) fn deform(t: &[Transform], skin: &Skin, [x, y, z, nx, ny, nz]: [f32; 6]) -> [f32; 6] {
    let mut p = [0.; 3];
    let mut n = [0.; 3];
    for &(i, w) in skin {
        if w > 0. {
            p = add(p, mul(add(t[i].apply([x, y, z]), t[i].offset), w));
            n = add(n, mul(t[i].apply([nx, ny, nz]), w));
        }
    }
    let [a, b, c] = unit(n);
    [p[0], p[1].max(0.005), p[2], a, b, c]
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn turn_link_and_reverse_without_nan() {
        let x = [1., 0., 0.];
        for y in [[0., 1., 0.], [-1., 0., 0.], [0., 0., 1.]] {
            assert_eq!(rotate(x, y, x), y)
        }
    }
}
