//! Seeded convex corner clipping. Exposed faces are real triangles, not decals.
use crate::{Bounds, Material, Profile};

#[derive(Clone, Debug)]
pub struct Face {
    pub points: Vec<[f32; 3]>,
    pub normal: [f32; 3],
    pub interior: bool,
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| a[i] * b[i]).sum()
}
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn normal(v: [f32; 3]) -> [f32; 3] {
    let size = dot(v, v).sqrt().max(0.00001);
    v.map(|x| x / size)
}

/// Clip a closed convex outward-wound mesh to n·p <= offset; generate an interior cap.
pub fn clip_convex(faces: &mut Vec<Face>, axis: [f32; 3], offset: f32) {
    let mut cap: Vec<[f32; 3]> = Vec::new();
    for face in faces.iter_mut() {
        let input = std::mem::take(&mut face.points);
        let Some(&last) = input.last() else { continue };
        let mut from = last;
        let mut from_dist = dot(from, axis) - offset;
        for to in input {
            let to_dist = dot(to, axis) - offset;
            if (from_dist <= 0.0) != (to_dist <= 0.0) {
                let t = from_dist / (from_dist - to_dist);
                let cut = std::array::from_fn(|i| from[i] + (to[i] - from[i]) * t);
                face.points.push(cut);
                if !cap
                    .iter()
                    .any(|p| (0..3).all(|i| (p[i] - cut[i]).abs() < 0.0001))
                {
                    cap.push(cut);
                }
            }
            if to_dist <= 0.0 {
                face.points.push(to);
            }
            from = to;
            from_dist = to_dist;
        }
    }
    faces.retain(|f| f.points.len() >= 3);
    if cap.len() < 3 {
        return;
    }
    let center: [f32; 3] =
        std::array::from_fn(|i| cap.iter().map(|p| p[i]).sum::<f32>() / cap.len() as f32);
    let axis = normal(axis);
    let off = if axis[0].abs() < 0.92 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let u = normal(cross(off, axis));
    let v = cross(axis, u);
    let angle = |p: [f32; 3]| {
        let d = std::array::from_fn(|i| p[i] - center[i]);
        dot(d, v).atan2(dot(d, u))
    };
    cap.sort_unstable_by(|a, b| angle(*a).total_cmp(&angle(*b)));
    faces.push(Face {
        points: cap,
        normal: axis,
        interior: true,
    });
}

/// Generates a closed chipped proxy with planar cap faces and consistent normals.
pub fn chipped_faces(bounds: Bounds, material: Material, profile: Profile, seed: u32) -> Vec<Face> {
    let center = bounds.center();
    let half: [f32; 3] = std::array::from_fn(|i| (bounds.max[i] - bounds.min[i]) * 0.5);
    if !profile.valid() || profile.cuts == 0 || half.iter().any(|v| !v.is_finite() || *v < 0.001) {
        return Vec::new();
    }
    let mut faces = Vec::with_capacity(10);
    for axis in 0..3 {
        let u = (axis + 1) % 3;
        let v = (axis + 2) % 3;
        for side in [-1.0, 1.0] {
            let mut n = [0.0; 3];
            n[axis] = side;
            let mut points: Vec<_> = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]
                .into_iter()
                .map(|[a, b]| {
                    let mut p = [0.0; 3];
                    p[axis] = side;
                    p[u] = a;
                    p[v] = b;
                    p
                })
                .collect();
            if side < 0.0 {
                points.reverse();
            }
            faces.push(Face {
                points,
                normal: n,
                interior: false,
            });
        }
    }
    let long = (0..3)
        .max_by(|a, b| half[*a].total_cmp(&half[*b]))
        .unwrap_or(0);
    let variation = (seed.wrapping_mul(0x9e37_79b9) >> 28) & 3;
    let corners = [4 | variation, variation ^ 3, 4 | (variation ^ 3), variation];
    for (i, corner) in corners
        .into_iter()
        .take(usize::from(profile.cuts))
        .enumerate()
    {
        let axis: [f32; 3] = std::array::from_fn(|j| {
            let side = if corner & (1 << j) != 0 { 1.0 } else { -1.0 };
            let weight = if material == Material::Timber && j == long {
                0.18
            } else {
                0.76 + 0.10 * (((seed >> ((j + i) % 16)) & 3) as f32)
            };
            side * weight
        });
        let reach = axis.iter().map(|v| v.abs()).sum::<f32>();
        let depth = profile.depth * (1.0 - i as f32 * 0.12);
        clip_convex(&mut faces, axis, reach * (1.0 - depth));
    }
    for face in &mut faces {
        face.normal = normal(std::array::from_fn(|i| face.normal[i] / half[i]));
        for p in &mut face.points {
            *p = std::array::from_fn(|i| center[i] + p[i] * half[i]);
        }
    }
    faces
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Profiles;
    #[test]
    fn cuts_add_closed_cap_faces_and_stay_in_the_collision_proxy() {
        let b = Bounds::from_center([0.0; 3], [1.0, 0.35, 0.19]);
        for material in [Material::Masonry, Material::Stone, Material::Timber] {
            let faces = chipped_faces(b, material, Profiles::default().for_material(material), 11);
            let cap = faces.iter().find(|f| f.interior).unwrap();
            assert!(cap.normal.iter().filter(|n| n.abs() > 0.04).count() >= 2);
            assert!(faces.iter().all(|f| f.points.len() >= 3));
            for p in faces.iter().flat_map(|f| f.points.iter()) {
                assert!((0..3).all(|i| p[i] >= b.min[i] - 1e-5 && p[i] <= b.max[i] + 1e-5));
            }
            // For every triangulated boundary segment, an adjacent polygon shares the
            // opposite segment; coordinates are compared with clipping tolerance.
            let edges: Vec<_> = faces
                .iter()
                .flat_map(|f| {
                    (0..f.points.len()).map(|i| (f.points[i], f.points[(i + 1) % f.points.len()]))
                })
                .collect();
            let close = |a: [f32; 3], b: [f32; 3]| (0..3).all(|i| (a[i] - b[i]).abs() < 1e-4);
            assert!(
                edges
                    .iter()
                    .all(|(a, b)| edges.iter().any(|(c, d)| close(*a, *d) && close(*b, *c)))
            );
        }
        assert!(
            chipped_faces(
                b,
                Material::Steel,
                Profiles::default().for_material(Material::Steel),
                11
            )
            .is_empty()
        );
    }
}
