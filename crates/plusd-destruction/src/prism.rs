//! Convex XY hull extruded along Z. Used by localized Voronoi fragments.
//! Broad phase is a swept AABB; the narrow phase intersects SAT time intervals.
use super::{Body, Bounds, Piece, sweep_axis};

const CAPACITY: usize = 16;
const EPS: f32 = 0.00012;
type Point = [f32; 2];

#[derive(Clone, Copy, Debug)]
pub struct PrismHull {
    points: [Point; CAPACITY],
    len: usize,
}
fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}
fn cross(a: Point, b: Point) -> f32 {
    a[0] * b[1] - a[1] * b[0]
}
fn dot(a: Point, b: Point) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}

impl PrismHull {
    /// Project the actual mesh into XY, weld points, and form its convex boundary.
    /// Coordinates are stored relative to the midpoint of the supplied rest bounds.
    pub fn from_mesh(points: impl Iterator<Item = [f32; 3]>, bounds: Bounds) -> Option<Self> {
        let c = bounds.center();
        let mut input: Vec<_> = points.map(|p| [p[0] - c[0], p[1] - c[1]]).collect();
        if input.iter().flatten().any(|v| !v.is_finite()) {
            return None;
        }
        input.sort_unstable_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
        input.dedup_by(|a, b| (a[0] - b[0]).abs() < EPS * 0.25 && (a[1] - b[1]).abs() < EPS * 0.25);
        if input.len() < 3 {
            return None;
        }
        let mut boundary = Vec::new();
        fn push(h: &mut Vec<Point>, min: usize, p: Point) {
            while h.len() >= min + 2 {
                let a = h[h.len() - 2];
                let b = h[h.len() - 1];
                if cross(sub(b, a), sub(p, b)) > 0.000002 {
                    break;
                }
                h.pop();
            }
            h.push(p);
        }
        for &p in &input {
            push(&mut boundary, 0, p);
        }
        let upper = boundary.len() - 1;
        for &p in input[..input.len() - 1].iter().rev() {
            push(&mut boundary, upper, p);
        }
        boundary.pop();
        if !(3..=CAPACITY).contains(&boundary.len()) {
            return None;
        }
        let mut points = [[0.0; 2]; CAPACITY];
        points[..boundary.len()].copy_from_slice(&boundary);
        Some(Self {
            points,
            len: boundary.len(),
        })
    }
}

#[derive(Clone, Copy)]
pub(super) struct FramePrism {
    points: [Point; CAPACITY],
    len: usize,
    z: [f32; 2],
}
impl FramePrism {
    fn rectangle(b: Bounds) -> Self {
        let mut points = [[0.0; 2]; CAPACITY];
        points[..4].copy_from_slice(&[
            [b.min[0], b.min[1]],
            [b.max[0], b.min[1]],
            [b.max[0], b.max[1]],
            [b.min[0], b.max[1]],
        ]);
        Self {
            points,
            len: 4,
            z: [b.min[2], b.max[2]],
        }
    }
    fn shape(piece: Piece, hull: Option<PrismHull>) -> Self {
        let Some(mut hull) = hull else {
            return Self::rectangle(piece.bounds());
        };
        let [x, y, _] = piece.original.translated(piece.translation).center();
        let (s, c) = piece.roll.sin_cos();
        for p in &mut hull.points[..hull.len] {
            *p = [x + c * p[0] - s * p[1], y + s * p[0] + c * p[1]];
        }
        Self {
            points: hull.points,
            len: hull.len,
            z: [
                piece.original.min[2] + piece.translation[2],
                piece.original.max[2] + piece.translation[2],
            ],
        }
    }
    fn axes(&self) -> impl Iterator<Item = Point> + '_ {
        (0..self.len).map(|i| {
            let [x, y] = sub(self.points[(i + 1) % self.len], self.points[i]);
            let inv = x.hypot(y).max(0.000001).recip();
            [-y * inv, x * inv]
        })
    }
    fn project(&self, axis: Point) -> [f32; 2] {
        let mut extent = [f32::INFINITY, f32::NEG_INFINITY];
        for p in &self.points[..self.len] {
            let q = dot(*p, axis);
            extent[0] = extent[0].min(q);
            extent[1] = extent[1].max(q);
        }
        extent
    }
    fn bounds(&self) -> Bounds {
        let a = self.project([1.0, 0.0]);
        let b = self.project([0.0, 1.0]);
        Bounds {
            min: [a[0], b[0], self.z[0]],
            max: [a[1], b[1], self.z[1]],
        }
    }
    fn lowest_arm(&self, center: f32) -> f32 {
        let y = self.project([0.0, 1.0])[0];
        let mut r = 0.0;
        let mut count = 0.0_f32;
        for p in &self.points[..self.len] {
            if p[1] <= y + 0.008 {
                r += p[0] - center;
                count += 1.0;
            }
        }
        r / count.max(1.0)
    }
    fn overlap(&self, b: &Self) -> bool {
        let overlaps = |a: [f32; 2], b: [f32; 2]| a[0] < b[1] - EPS && a[1] > b[0] + EPS;
        overlaps(self.z, b.z)
            && self
                .axes()
                .chain(b.axes())
                .all(|a| overlaps(self.project(a), b.project(a)))
    }
    fn sweep(&self, b: &Self, axis: usize, shift: f32) -> f32 {
        let mut enter = f32::NEG_INFINITY;
        let mut exit = f32::INFINITY;
        let mut span = |a: [f32; 2], b: [f32; 2], d: f32| {
            if d.abs() < 1e-7 {
                return a[0] < b[1] - EPS && a[1] > b[0] + EPS;
            }
            let t0 = (b[0] - a[1]) / d;
            let t1 = (b[1] - a[0]) / d;
            enter = enter.max(t0.min(t1));
            exit = exit.min(t0.max(t1));
            enter < exit && exit > 0.00001 && enter <= 1.0
        };
        if !span(self.z, b.z, if axis == 2 { shift } else { 0.0 }) {
            return shift;
        }
        for n in self.axes().chain(b.axes()) {
            let d = if axis < 2 { shift * n[axis] } else { 0.0 };
            if !span(self.project(n), b.project(n), d) {
                return shift;
            }
        }
        // Existing deep overlap shouldn't glue the pair; accepted new hulls can't start
        // in this case. A small negative time is ordinary numerical contact.
        if enter < (-EPS / shift.abs().max(EPS)).max(-0.12) {
            return shift;
        }
        shift * enter.clamp(0.0, 1.0)
    }
    fn ray(&self, eye: [f32; 3], dir: [f32; 3], max: f32) -> Option<f32> {
        let mut lo = 0.0_f32;
        let mut hi = max;
        let mut halfspace = |dist: f32, vel: f32| {
            if vel.abs() < 0.000001 {
                return dist >= 0.0;
            }
            let t = -dist / vel;
            if vel > 0.0 {
                lo = lo.max(t);
            } else {
                hi = hi.min(t);
            }
            lo <= hi
        };
        if !halfspace(eye[2] - self.z[0], dir[2]) || !halfspace(self.z[1] - eye[2], -dir[2]) {
            return None;
        }
        for (i, n) in self.axes().enumerate() {
            if !halfspace(
                dot(sub([eye[0], eye[1]], self.points[i]), n),
                dot([dir[0], dir[1]], n),
            ) {
                return None;
            }
        }
        Some(lo)
    }
}

pub(super) fn bounds(piece: Piece, hull: Option<PrismHull>) -> Bounds {
    if hull.is_some() {
        FramePrism::shape(piece, hull).bounds()
    } else {
        piece.bounds()
    }
}
pub(super) fn lowest_arm(body: &Body) -> Option<f32> {
    body.hull
        .map(|h| FramePrism::shape(body.piece, Some(h)).lowest_arm(body.piece.bounds().center()[0]))
}
pub(super) fn overlaps(a: Piece, h: Option<PrismHull>, b: &Body) -> bool {
    if h.is_none() && b.hull.is_none() {
        return a.bounds().overlaps(b.piece.bounds());
    }
    if !bounds(a, h).overlaps(bounds(b.piece, b.hull)) {
        return false;
    }
    FramePrism::shape(a, h).overlap(&FramePrism::shape(b.piece, b.hull))
}
pub(super) fn intersects_static(a: Piece, h: Option<PrismHull>, b: Bounds) -> bool {
    if !bounds(a, h).overlaps(b) {
        return false;
    }
    h.is_none() || FramePrism::shape(a, h).overlap(&FramePrism::rectangle(b))
}
fn broad_sweep(a: Bounds, b: Bounds, axis: usize, d: f32) -> bool {
    (0..3).all(|i| {
        let delta = if i == axis { d } else { 0.0 };
        (a.min[i] + delta.min(0.0)) <= b.max[i] + EPS
            && (a.max[i] + delta.max(0.0)) >= b.min[i] - EPS
    })
}
pub(super) fn sweep(a: &Body, b: &Body, dx: Bounds, dy: Bounds, axis: usize, shift: f32) -> f32 {
    if a.hull.is_none() && b.hull.is_none() {
        return sweep_axis(dx, axis, shift, std::iter::once(dy));
    }
    if !broad_sweep(dx, dy, axis, shift) {
        return shift;
    }
    FramePrism::shape(a.piece, a.hull).sweep(&FramePrism::shape(b.piece, b.hull), axis, shift)
}
pub(super) fn sweep_static(a: &Body, dx: Bounds, b: Bounds, axis: usize, shift: f32) -> f32 {
    if a.hull.is_none() {
        return sweep_axis(dx, axis, shift, std::iter::once(b));
    }
    if !broad_sweep(dx, b, axis, shift) {
        return shift;
    }
    FramePrism::shape(a.piece, a.hull).sweep(&FramePrism::rectangle(b), axis, shift)
}
pub(super) fn ray(body: &Body, eye: [f32; 3], dir: [f32; 3], max: f32) -> Option<f32> {
    FramePrism::shape(body.piece, body.hull).ray(eye, dir, max)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Material;
    #[test]
    fn paired_triangles_share_a_seam_without_overlap_and_sweep_at_true_edge() {
        let b = Bounds {
            min: [0.0, 0.0, 0.0],
            max: [1.0; 3],
        };
        let first = PrismHull::from_mesh(
            [[0.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 1.0, 0.0]].into_iter(),
            b,
        )
        .unwrap();
        let second = PrismHull::from_mesh(
            [[1.0, 0.0, 0.0], [1.0, 1.0, 1.0], [0.0, 1.0, 0.0]].into_iter(),
            b,
        )
        .unwrap();
        let mut p = Piece {
            id: 0,
            original: b,
            material: Material::Stone,
            free_prop: false,
            tone: 0.0,
            dynamic: true,
            chipped: false,
            translation: [0.0; 3],
            roll: 0.0,
        };
        let a = FramePrism::shape(p, Some(first));
        assert!(!a.overlap(&FramePrism::shape(p, Some(second))));
        p.translation[0] = 0.2;
        let other = FramePrism::shape(p, Some(second));
        assert!((a.sweep(&other, 0, 0.45) - 0.2).abs() < 0.001);
        assert_eq!(a.sweep(&other, 0, -0.45), -0.45);
        assert!(a.ray([0.2, 0.2, 2.0], [0.0, 0.0, -1.0], 8.0).is_some());
        assert!(a.ray([0.8, 0.8, 2.0], [0.0, 0.0, -1.0], 8.0).is_none());
    }
}
