//! Deform the last live skin with the relative rotation of each simulated link.
use super::{Enemy, rig::Blend};
use plusd_physics::ragdoll::Body;
use serde::Deserialize;

type V = [f32; 3];
type Skin = [(usize, f32); 4];

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Profile {
    pub anchors: Vec<(usize, V, f32)>,
    links: Vec<[usize; 2]>,
    segments: Vec<[usize; 2]>,
    #[serde(default = "unit_impulse")]
    impulse_scale: f32,
}
fn unit_impulse() -> f32 {
    1.
}
impl Profile {
    pub(super) fn bytes(&self) -> usize {
        std::mem::size_of_val(self.anchors.as_slice())
            + std::mem::size_of_val(self.links.as_slice())
            + std::mem::size_of_val(self.segments.as_slice())
    }
    pub(super) fn report(&self) -> serde_json::Value {
        serde_json::json!({"anchors":self.anchors.len(),"links":self.links.len(),"segments":self.segments.len(),"impulse_scale":self.impulse_scale})
    }
    pub(super) fn valid_pose(&self, points: &[[f32; 6]]) -> bool {
        self.links.iter().chain(&self.segments).all(|&[a, b]| {
            let d = sub(
                [points[a][0], points[a][1], points[a][2]],
                [points[b][0], points[b][1], points[b][2]],
            );
            (0.002..=8.).contains(&dot(d, d).sqrt())
        })
    }
    pub(super) fn probe(
        &self,
        enemy: &Enemy,
        pose: &Blend<'_>,
        count: usize,
        strict: bool,
    ) -> serde_json::Value {
        let runs = [([-2.,0.],[1.2,-4.,3.2,4.]),([0.,-2.],[-4.,1.2,4.,3.2])].map(|(player,wall)| {
            let Some(mut fall)=self.start(enemy,pose,count,player,strict) else { return serde_json::json!({"started":false}) };
            let mut finite=true;
            let mut min_floor=f32::INFINITY;
            let mut max_penetration=0_f32;
            let mut trajectory=Vec::new();
            for frame in 0..=90 {
                if frame>0 { fall.body.step(&[wall]); }
                let points=fall.body.points();
                for (p, &(_,_,r)) in points.iter().zip(&self.anchors) {
                    finite &= p.iter().all(|v|v.is_finite());
                    if frame>0 {
                        min_floor=min_floor.min(p[1]-r);
                        let [x,z,xx,zz]=wall;
                        let penetration=(p[0]-x+r).min(xx-p[0]+r).min(p[2]-z+r).min(zz-p[2]+r);
                        max_penetration=max_penetration.max(penetration);
                    }
                }
                if frame%15==0 {
                    let centre=points.iter().fold([0.;3],|sum,&p|add(sum,p));
                    trajectory.push(serde_json::json!({"seconds":frame as f32/60.,"centroid":mul(centre,1./points.len() as f32)}));
                }
            }
            serde_json::json!({"started":true,"player":player,"wall":wall,"finite":finite,"floor_min_clearance_m":min_floor,"wall_max_penetration_m":max_penetration,"trajectory":trajectory})
        });
        serde_json::json!({"isolated_fixture":true,"runs":runs})
    }
    pub fn valid(&self, bones: usize) -> bool {
        let n = self.anchors.len();
        (0.5..=1.5).contains(&self.impulse_scale)
            && (2..=64).contains(&n)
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
        strict: bool,
    ) -> Option<Fall> {
        if strict
            && !self.valid_pose(
                &(0..self.anchors.len())
                    .map(|i| pose.vertex(count + i))
                    .collect::<Vec<_>>(),
            )
        {
            return None;
        }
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
            let speed = (1.85 * b - 0.58).max(0.) / k * self.impulse_scale;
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
            live_recoil: enemy.recoil,
        })
    }
}

#[derive(Clone)]
pub(super) struct Fall {
    pub body: Body,
    rest: Vec<V>,
    pub(super) live_recoil: f32,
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
