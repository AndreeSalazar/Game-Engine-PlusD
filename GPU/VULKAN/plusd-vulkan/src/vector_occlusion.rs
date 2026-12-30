//! Conservative optical recovery oracle for explicitly certified solid cuboids.
//! A generic mesh AABB is NOT a blocker. No GPU commands occur here.

mod graph;
pub(crate) use graph::SourceGraph;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SolidBox {
    low: [f64; 3],
    high: [f64; 3],
}

fn finite_box(low: [f64; 3], high: [f64; 3]) -> bool {
    (0..3).all(|i| low[i].is_finite() && high[i].is_finite() && low[i] < high[i])
}

fn corners(low: [f64; 3], high: [f64; 3]) -> [[f64; 3]; 8] {
    std::array::from_fn(|i| {
        std::array::from_fn(|a| if i & (1 << a) == 0 { low[a] } else { high[a] })
    })
}

pub(crate) fn largest(blockers: impl IntoIterator<Item = SolidBox>) -> Vec<SolidBox> {
    let mut out = Vec::with_capacity(5);
    for b in blockers {
        out.push(b);
        out.sort_by(|a, b| b.area().total_cmp(&a.area()));
        out.truncate(4);
    }
    out
}

pub(crate) fn certified_blockers(vertices: &[[f32; 10]], indices: &[u32]) -> Vec<SolidBox> {
    largest(
        indices
            .as_chunks::<36>()
            .0
            .iter()
            .filter_map(|i| SolidBox::certify(vertices, i)),
    )
}

pub(crate) fn packet(blockers: &[SolidBox], generation: u64) -> Vec<u32> {
    if blockers.is_empty() || blockers.len() > 4 || generation == 0 {
        return vec![0; 40];
    }
    let mut out = vec![
        u32::from_le_bytes(*b"LVO1"),
        1,
        40,
        generation as u32,
        (generation >> 32) as u32,
        blockers.len() as u32,
        0,
        0,
    ];
    for b in blockers {
        let mut words = [0; 8];
        for i in 0..3 {
            words[i] = (b.low[i] as f32).to_bits();
            words[i + 4] = (b.high[i] as f32).to_bits();
        }
        out.extend(words);
    }
    out.resize(40, 0);
    out
}

impl SolidBox {
    fn area(self) -> f64 {
        let d: [f64; 3] = std::array::from_fn(|i| self.high[i] - self.low[i]);
        d[0] * d[1] + d[1] * d[2] + d[2] * d[0]
    }

    /// Only accept a closed outward-facing cuboid with two full triangles per face.
    /// The material whitelist is the engine's known opaque, undeformed 9/436 path.
    /// Arbitrary bounding boxes, alpha materials, missing or duplicate triangles fail.
    pub fn certify(vertices: &[[f32; 10]], indices: &[u32]) -> Option<Self> {
        if indices.len() != 36 {
            return None;
        }
        let mut low = [f64::INFINITY; 3];
        let mut high = [f64::NEG_INFINITY; 3];
        let mut points = [[0.0; 3]; 36];
        for (i, &idx) in indices.iter().enumerate() {
            let v = vertices.get(idx as usize)?;
            if !matches!(v[6], 9.0 | 436.0) || v[..3].iter().any(|x| !x.is_finite()) {
                return None;
            }
            points[i] = std::array::from_fn(|a| f64::from(v[a]));
            for axis in 0..3 {
                low[axis] = low[axis].min(points[i][axis]);
                high[axis] = high[axis].max(points[i][axis]);
            }
        }
        if !finite_box(low, high) {
            return None;
        }
        let mut faces = [[0_u8; 2]; 6];
        let mut counts = [0_usize; 6];
        for tri in points.as_chunks::<3>().0 {
            let mut ids = [0_usize; 3];
            for (j, point) in tri.iter().enumerate() {
                for a in 0..3 {
                    if point[a] == high[a] {
                        ids[j] |= 1 << a;
                    } else if point[a] != low[a] {
                        return None;
                    }
                }
            }
            if ids[0] == ids[1] || ids[1] == ids[2] || ids[0] == ids[2] {
                return None;
            }
            let axis = (0..3).find(|a| ids.iter().all(|id| (id >> a) & 1 == (ids[0] >> a) & 1))?;
            let side = (ids[0] >> axis) & 1;
            let face = axis * 2 + side;
            if counts[face] >= 2 {
                return None;
            }
            let u = (axis + 1) % 3;
            let v = (axis + 2) % 3;
            let normal = (tri[1][u] - tri[0][u]) * (tri[2][v] - tri[0][v])
                - (tri[1][v] - tri[0][v]) * (tri[2][u] - tri[0][u]);
            if (side == 1 && normal <= 0.0) || (side == 0 && normal >= 0.0) {
                return None;
            }
            let bit = ids.iter().fold(0_u8, |mask, &id| mask | (1 << id));
            faces[face][counts[face]] = bit;
            counts[face] += 1;
        }
        for (face, pair) in faces.iter().enumerate() {
            let common = pair[0] & pair[1];
            if counts[face] != 2
                || (pair[0] | pair[1]).count_ones() != 4
                || common.count_ones() != 2
            {
                return None;
            }
            let first = common.trailing_zeros();
            let second = (common & !(1 << first)).trailing_zeros();
            if (first ^ second).count_ones() != 2 {
                return None;
            }
        }
        Some(Self { low, high })
    }

    /// All eight rays must cross the SAME smaller solid strictly before reaching
    /// an expanded target. The cone behind a convex box is convex; this covers
    /// the entire target, not just its centre. Invalid/near-cut/overlap => keep it.
    pub fn covers(
        self,
        eye: [f64; 3],
        forward: [f64; 3],
        near: f64,
        target_low: [f64; 3],
        target_high: [f64; 3],
    ) -> bool {
        if !finite_box(target_low, target_high)
            || eye.iter().chain(&forward).any(|v| !v.is_finite())
            || !near.is_finite()
            || near <= 0.0
            || ((forward.iter().map(|v| v * v).sum::<f64>()) - 1.0).abs() > 1e-4
        {
            return false;
        }
        let pad: [f64; 3] = std::array::from_fn(|i| {
            0.01_f64.max(
                1e-6 * self.low[i]
                    .abs()
                    .max(self.high[i].abs())
                    .max(eye[i].abs())
                    .max(target_low[i].abs())
                    .max(target_high[i].abs()),
            )
        });
        let low = std::array::from_fn(|i| self.low[i] + pad[i]);
        let high = std::array::from_fn(|i| self.high[i] - pad[i]);
        if !finite_box(low, high) || (0..3).all(|i| eye[i] >= low[i] && eye[i] <= high[i]) {
            return false;
        }
        let depth = |p: [f64; 3]| (0..3).map(|i| (p[i] - eye[i]) * forward[i]).sum::<f64>();
        if corners(low, high).iter().any(|&p| depth(p) <= near + 0.01) {
            return false;
        }
        let target_low = std::array::from_fn(|i| target_low[i] - pad[i]);
        let target_high = std::array::from_fn(|i| target_high[i] + pad[i]);
        corners(target_low, target_high).iter().all(|&point| {
            if depth(point) <= near + 0.01 {
                return false;
            }
            let mut enter = 0.0_f64;
            let mut leave = 1.0_f64;
            for i in 0..3 {
                let direction = point[i] - eye[i];
                if direction.abs() < 1e-12 {
                    if eye[i] <= low[i] || eye[i] >= high[i] {
                        return false;
                    }
                    continue;
                }
                let a = (low[i] - eye[i]) / direction;
                let b = (high[i] - eye[i]) / direction;
                enter = enter.max(a.min(b));
                leave = leave.min(a.max(b));
            }
            enter > 1e-7 && leave < 1.0 - 1e-7 && leave - enter > 1e-7
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cube() -> (Vec<[f32; 10]>, Vec<u32>) {
        let vertices = corners([-2., -2., 2.], [2., 2., 3.])
            .iter()
            .map(|p| {
                let mut vertex = [0.; 10];
                for i in 0..3 {
                    vertex[i] = p[i] as f32;
                }
                vertex[6] = 9.;
                vertex
            })
            .collect();
        let mut indices = Vec::new();
        for axis in 0..3 {
            let u = (axis + 1) % 3;
            let v = (axis + 2) % 3;
            for side in 0..2 {
                let a = (side << axis) as u32;
                let b = a | 1 << u;
                let c = b | 1 << v;
                let d = a | 1 << v;
                if side == 1 {
                    indices.extend([a, b, c, a, c, d]);
                } else {
                    indices.extend([a, c, b, a, d, c]);
                }
            }
        }
        (vertices, indices)
    }
    #[test]
    fn external_packet_is_bounded_and_zeroes_removed_certificates() {
        let (v, i) = cube();
        let solid = SolidBox::certify(&v, &i).unwrap();
        let mut moved = v.clone();
        for x in &mut moved {
            x[0] += 20.;
        }
        let moved = SolidBox::certify(&moved, &i).unwrap();
        assert_ne!(solid, moved);
        let group = largest([solid, moved, solid, moved, solid]);
        assert_eq!(group.len(), 4);
        let full = packet(&group, 4);
        assert_eq!(full.len(), 40);
        assert_eq!(full[5], 4);
        let one = packet(&[solid], 4);
        assert_eq!(one.len(), 40);
        assert_eq!(one[5], 1);
        assert!(one[16..].iter().all(|&w| w == 0));
        assert!(packet(&[], 4).iter().all(|&w| w == 0));
        assert!(packet(&[solid], 0).iter().all(|&w| w == 0));
    }
    #[test]
    fn certificate_requires_opaque_closed_geometry_and_exact_faces() {
        let (mut v, i) = cube();
        assert!(SolidBox::certify(&v, &i).is_some());
        assert!(SolidBox::certify(&v, &i[..33]).is_none());
        let mut duplicate = i.clone();
        duplicate[3..6].copy_from_slice(&i[..3]);
        assert!(SolidBox::certify(&v, &duplicate).is_none());
        let mut reversed = i.clone();
        reversed.swap(1, 2);
        assert!(SolidBox::certify(&v, &reversed).is_none());
        v[0][6] = 438.;
        assert!(SolidBox::certify(&v, &i).is_none());
    }
    #[test]
    fn beam_covers_whole_box_but_never_a_sliver_or_near_cut() {
        let (v, i) = cube();
        let blocker = SolidBox::certify(&v, &i).unwrap();
        let eye = [0.; 3];
        let f = [0., 0., 1.];
        assert!(blocker.covers(eye, f, 0.1, [-1., -1., 6.], [1., 1., 7.]));
        assert!(!blocker.covers(eye, f, 0.1, [-1., -1., 6.], [7., 1., 7.]));
        assert!(!blocker.covers(eye, f, 0.1, [-1., -1., 1.], [1., 1., 2.]));
        assert!(!blocker.covers(eye, f, 2.5, [-1., -1., 6.], [1., 1., 7.]));
        assert!(!blocker.covers([0., 0., 2.5], f, 0.1, [-1., -1., 6.], [1., 1., 7.]));
        assert!(!blocker.covers(eye, f, 0.1, [-1., -1., 2.], [1., 1., 4.]));
        assert!(!blocker.covers(eye, f, 0.1, [-1., -1., 6.], [f64::NAN, 1., 7.]));
    }
}
