//! A closed convex collision hull and its unit-mass inertia, about its actual COM.
use super::{Bounds, Face};
use std::collections::BTreeMap;

pub(super) type V = [f32; 3];
pub(super) type Q = [f32; 4];
type M = [V; 3];
pub(super) const IDENTITY: Q = [0.0, 0.0, 0.0, 1.0];
pub(super) const X: V = [1.0, 0.0, 0.0];
pub(super) const Y: V = [0.0, 1.0, 0.0];
pub(super) const AXES: [V; 3] = [X, Y, [0.0, 0.0, 1.0]];

#[inline]
pub(super) fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
#[inline]
pub(super) fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
#[inline]
pub(super) fn scale(a: V, s: f32) -> V {
    [a[0] * s, a[1] * s, a[2] * s]
}
#[inline]
pub(super) fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
#[inline]
pub(super) fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
#[inline]
pub(super) fn unit(a: V) -> Option<V> {
    let sq = dot(a, a);
    (sq > 1e-12 && sq.is_finite()).then(|| scale(a, sq.sqrt().recip()))
}
pub(super) fn cap(a: V, max: f32) -> V {
    let sq = dot(a, a);
    if sq > max * max {
        scale(a, max / sq.sqrt())
    } else {
        a
    }
}
pub(super) fn inv_q(q: Q) -> Q {
    [-q[0], -q[1], -q[2], q[3]]
}
pub(super) fn rotate(q: Q, v: V) -> V {
    let i = [q[0], q[1], q[2]];
    let t = scale(cross(i, v), 2.0);
    add(v, add(scale(t, q[3]), cross(i, t)))
}
fn q_mul(a: Q, b: Q) -> Q {
    let u = [a[0], a[1], a[2]];
    let v = [b[0], b[1], b[2]];
    let [x, y, z] = add(add(scale(v, a[3]), scale(u, b[3])), cross(u, v));
    [x, y, z, a[3] * b[3] - dot(u, v)]
}
pub(super) fn advance(q: Q, angular: V, h: f32) -> Q {
    let angle = dot(angular, angular).sqrt() * h * 0.5;
    if angle < 1e-8 {
        return q;
    }
    let [x, y, z] = scale(angular, (angle.sin() / angle) * h * 0.5);
    let out = q_mul([x, y, z, angle.cos()], q);
    let factor = out.into_iter().map(|v| v * v).sum::<f32>().sqrt().recip();
    out.map(|v| v * factor)
}
pub(super) fn bounds(points: impl Iterator<Item = V>) -> Bounds {
    let mut b = Bounds {
        min: [f32::INFINITY; 3],
        max: [f32::NEG_INFINITY; 3],
    };
    for p in points {
        for (j, v) in p.into_iter().enumerate() {
            b.min[j] = b.min[j].min(v);
            b.max[j] = b.max[j].max(v);
        }
    }
    b
}
fn inverse(m: M) -> Option<M> {
    let rows = [cross(m[1], m[2]), cross(m[2], m[0]), cross(m[0], m[1])];
    let det = dot(m[0], rows[0]);
    (det.is_finite() && det > 1e-13)
        .then(|| std::array::from_fn(|i| std::array::from_fn(|j| rows[j][i] / det)))
}

#[derive(Clone, Debug)]
pub struct RigidHull {
    pub(super) vertices: Vec<V>,
    planes: Vec<(V, f32)>,
    pub(super) axes: Vec<V>,
    pub(super) edges: Vec<V>,
    pub(super) center: V,
    inv_inertia: M,
    pub(super) volume: f32,
    pub(super) radius: f32,
    rest_half: V,
}
fn distinct_axis(set: &mut Vec<V>, axis: V, limit: usize) -> Option<()> {
    if !set.iter().any(|&n| dot(n, axis).abs() > 0.99998) {
        if set.len() == limit {
            return None;
        }
        set.push(axis);
    }
    Some(())
}
impl RigidHull {
    /// Consume outward-wound polygons of one convex solid in the same rest
    /// frame as bounds. Weld edges, reject open/concave meshes, store vertices
    /// around the bounds midpoint and integrate density-independent inertia.
    pub fn from_faces(faces: &[Face], bounds: Bounds) -> Option<Self> {
        let c = bounds.center();
        let rest_half = scale(sub(bounds.max, bounds.min), 0.5);
        if !(4..=128).contains(&faces.len())
            || rest_half.iter().any(|v| !v.is_finite() || *v < 0.005)
        {
            return None;
        }
        let mut vertices: Vec<V> = Vec::new();
        let mut planes = Vec::<(V, f32)>::new();
        let mut axes = Vec::new();
        let mut edges_by_id = BTreeMap::<(usize, usize), [Option<V>; 2]>::new();
        let mut vol = 0.0;
        let mut first = [0.0; 3];
        let mut moment = [[0.0; 3]; 3];
        for f in faces {
            if !(3..=96).contains(&f.points.len()) {
                return None;
            }
            let mut ring = Vec::with_capacity(f.points.len());
            for p in &f.points {
                let p = sub(*p, c);
                if p.iter()
                    .enumerate()
                    .any(|(j, v)| !v.is_finite() || v.abs() > rest_half[j] + 0.0012)
                {
                    return None;
                }
                let j = if let Some(id) = vertices
                    .iter()
                    .position(|&q| dot(sub(p, q), sub(p, q)) < 2.5e-9)
                {
                    id
                } else {
                    vertices.push(p);
                    vertices.len() - 1
                };
                if ring.last() != Some(&j) {
                    ring.push(j);
                }
            }
            if ring.first() == ring.last() {
                ring.pop();
            }
            if ring.len() < 3 || vertices.len() > 96 {
                return None;
            }
            let a = vertices[ring[0]];
            let mut normal = [0.0; 3];
            for pair in ring[1..].windows(2) {
                let b = vertices[pair[0]];
                let c = vertices[pair[1]];
                normal = add(normal, cross(sub(b, a), sub(c, a)));
                let dv = dot(a, cross(b, c)) / 6.0;
                vol += dv;
                let sum = add(add(a, b), c);
                first = add(first, scale(sum, dv * 0.25));
                for (i, row) in moment.iter_mut().enumerate() {
                    for (j, v) in row.iter_mut().enumerate() {
                        *v +=
                            dv * 0.05 * (sum[i] * sum[j] + a[i] * a[j] + b[i] * b[j] + c[i] * c[j]);
                    }
                }
            }
            let n = unit(normal)?;
            let d = dot(n, a);
            if ring
                .iter()
                .any(|&i| (dot(n, vertices[i]) - d).abs() > 0.00048)
            {
                return None;
            }
            if !planes
                .iter()
                .any(|&(u, x)| dot(n, u) > 0.999998 && (d - x).abs() < 0.00012)
            {
                planes.push((n, d));
            }
            distinct_axis(&mut axes, n, 48)?;
            for j in 0..ring.len() {
                let a = ring[j];
                let b = ring[(j + 1) % ring.len()];
                let entry = edges_by_id.entry((a.min(b), a.max(b))).or_default();
                let lane = usize::from(a > b);
                if entry[lane].replace(n).is_some() {
                    return None;
                }
            }
        }
        if !vol.is_finite()
            || vol <= 1e-7
            || planes.len() < 4
            || vertices
                .iter()
                .any(|&v| planes.iter().any(|&(n, d)| dot(n, v) > d + 0.00055))
        {
            return None;
        }
        let actual = self::bounds(vertices.iter().copied());
        if (0..3).any(|i| {
            (actual.min[i] + rest_half[i]).abs() > 0.0012
                || (actual.max[i] - rest_half[i]).abs() > 0.0012
        }) {
            return None;
        }
        let mut edges = Vec::new();
        for ((a, b), [n, m]) in edges_by_id {
            let n = n?;
            let m = m?;
            if dot(n, m) < 0.99998 {
                distinct_axis(&mut edges, unit(sub(vertices[b], vertices[a]))?, 64)?;
            }
        }
        if edges.len() < 3 {
            return None;
        }
        let center = scale(first, 1.0 / vol);
        for (i, row) in moment.iter_mut().enumerate() {
            for (j, v) in row.iter_mut().enumerate() {
                *v = *v / vol - center[i] * center[j];
            }
        }
        let trace = moment[0][0] + moment[1][1] + moment[2][2];
        let m = std::array::from_fn(|i| {
            std::array::from_fn(|j| {
                if i == j {
                    trace + 0.000001 - moment[i][j]
                } else {
                    -moment[i][j]
                }
            })
        });
        let inv_inertia = inverse(m)?;
        let radius = vertices
            .iter()
            .map(|&v| dot(sub(v, center), sub(v, center)))
            .fold(0.0_f32, f32::max)
            .sqrt();
        Some(Self {
            vertices,
            planes,
            axes,
            edges,
            center,
            inv_inertia,
            volume: vol,
            rest_half,
            radius,
        })
    }

    pub(super) fn cuboid(b: Bounds) -> Self {
        let [x, y, z] = scale(sub(b.max, b.min), 0.5).map(|v| v.max(0.0001));
        let vertices = [-1.0, 1.0]
            .into_iter()
            .flat_map(|i| {
                [-1.0, 1.0]
                    .into_iter()
                    .flat_map(move |j| [-1.0, 1.0].into_iter().map(move |k| [i * x, j * y, k * z]))
            })
            .collect();
        let mut planes = Vec::with_capacity(6);
        for (i, n) in AXES.into_iter().enumerate() {
            let h = [x, y, z][i];
            planes.extend([(n, h), (scale(n, -1.0), h)]);
        }
        let inv_inertia = [
            [3.0 / (y * y + z * z), 0.0, 0.0],
            [0.0, 3.0 / (x * x + z * z), 0.0],
            [0.0, 0.0, 3.0 / (x * x + y * y)],
        ];
        Self {
            vertices,
            planes,
            axes: AXES.to_vec(),
            edges: AXES.to_vec(),
            center: [0.0; 3],
            inv_inertia,
            volume: 8.0 * x * y * z,
            rest_half: [x, y, z],
            radius: (x * x + y * y + z * z).sqrt(),
        }
    }

    pub(super) fn contains(&self, point: V, slop: f32) -> bool {
        self.planes.iter().all(|&(n, d)| dot(n, point) <= d + slop)
    }

    pub(super) fn fits(&self, b: Bounds) -> bool {
        let h = scale(sub(b.max, b.min), 0.5);
        h.iter()
            .zip(self.rest_half)
            .all(|(a, b)| a.is_finite() && (a - b).abs() < 0.0013)
    }

    pub(super) fn inertia_world(&self, q: Q, inv_mass: f32, axis: V) -> V {
        let a = rotate(inv_q(q), axis);
        rotate(q, self.inv_inertia.map(|r| dot(r, a) * inv_mass))
    }

    /// Clip a skin triangle against the posed convex hull in local space.
    /// Returns a point on the triangle inside the hull (1 mm contact skin).
    pub(super) fn clip_triangle(&self, pivot: V, q: Q, triangle: [V; 3]) -> Option<V> {
        if triangle.iter().flatten().any(|v| !v.is_finite()) {
            return None;
        }
        let inverse = inv_q(q);
        let mut polygon = Vec::from(triangle.map(|p| rotate(inverse, sub(p, pivot))));
        let mut next = Vec::with_capacity(12);
        for &(n, d) in &self.planes {
            if polygon.is_empty() {
                return None;
            }
            next.clear();
            let mut prev = *polygon.last()?;
            let mut d0 = d + 0.001 - dot(n, prev);
            for &cur in &polygon {
                let d1 = d + 0.001 - dot(n, cur);
                if (d0 < 0. && d1 > 0.) || (d0 > 0. && d1 < 0.) {
                    next.push(add(prev, scale(sub(cur, prev), d0 / (d0 - d1))));
                }
                if d1 >= 0. {
                    next.push(cur);
                }
                prev = cur;
                d0 = d1;
            }
            core::mem::swap(&mut polygon, &mut next);
        }
        if polygon.is_empty() {
            return None;
        }
        let centroid = scale(
            polygon.iter().copied().fold([0.; 3], add),
            1. / polygon.len() as f32,
        );
        Some(add(pivot, rotate(q, centroid)))
    }
    pub(super) fn ray(&self, pivot: V, q: Q, origin: V, dir: V, max: f32) -> Option<f32> {
        if !max.is_finite()
            || max < 0.0
            || !(origin.into_iter().chain(dir)).all(f32::is_finite)
            || dot(dir, dir) < 1e-12
        {
            return None;
        }
        let q = inv_q(q);
        let base = rotate(q, sub(origin, pivot));
        let dir = rotate(q, dir);
        let mut near = 0.0_f32;
        let mut far = max;
        for &(n, d) in &self.planes {
            let dist = d - dot(n, base);
            let speed = dot(n, dir);
            if speed.abs() < 1e-8 {
                if dist < 0.0 {
                    return None;
                }
            } else if speed < 0.0 {
                near = near.max(dist / speed);
            } else {
                far = far.min(dist / speed);
            }
            if near > far {
                return None;
            }
        }
        Some(near)
    }
}

#[cfg(test)]
mod skin_contact_tests {
    use super::*;
    #[test]
    fn rotated_hull_rejects_false_box_corner() {
        let h = RigidHull::cuboid(Bounds::from_center([0.; 3], [2., 0.25, 0.25]));
        let q = [0., 0., 0.38268343, 0.9238795];
        let false_hit = [[1.2, -1.2, 0.], [1.3, -1.2, 0.], [1.2, -1.3, 0.]];
        assert!(h.clip_triangle([0.; 3], q, false_hit).is_none());
        let true_hit = [[-0.3, -0.3, 0.], [0.3, 0.3, 0.], [0., 0., 0.4]];
        assert!(h.clip_triangle([0.; 3], q, true_hit).is_some());
    }
}
