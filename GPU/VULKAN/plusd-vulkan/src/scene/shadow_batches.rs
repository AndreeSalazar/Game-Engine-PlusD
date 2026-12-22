//! Conservative caster range culling for strictly static ground.
use super::Mesh;
type ShadowCameraData = [[f32; 4]; 4];

const INDICES_PER_BATCH: usize = 6144; // multiple of three; order is preserved.

#[derive(Debug, Clone, Copy)]
pub(super) struct Batch {
    first: u32,
    count: u32,
    lo: [f32; 3],
    hi: [f32; 3],
}

pub(super) fn build(vertices: &[[f32; 10]], indices: &[u32]) -> Vec<Batch> {
    // Terrain materials 15/16 do not participate in any vertex deformation.
    // Unknown/mixed meshes, skinned models, snow banks and props keep full draws.
    if indices.len() <= INDICES_PER_BATCH || !vertices.iter().all(|v| v[6] == 15.0 || v[6] == 16.0)
    {
        return Vec::new();
    }
    indices
        .chunks(INDICES_PER_BATCH)
        .enumerate()
        .map(|(i, chunk)| {
            let mut lo = [f32::INFINITY; 3];
            let mut hi = [f32::NEG_INFINITY; 3];
            for &index in chunk {
                let vertex = vertices[index as usize]; // already validated by Mesh::new_with_uv
                for axis in 0..3 {
                    lo[axis] = lo[axis].min(vertex[axis]);
                    hi[axis] = hi[axis].max(vertex[axis]);
                }
            }
            Batch {
                first: (i * INDICES_PER_BATCH) as u32,
                count: chunk.len() as u32,
                lo,
                hi,
            }
        })
        .collect()
}

impl Batch {
    fn visible(&self, camera: &ShadowCameraData) -> bool {
        // Compute conservative intervals in light space; no center-only test.
        // Padding accounts for the GPU's f32 position/projection arithmetic.
        let center: [f64; 3] = std::array::from_fn(|i| {
            (f64::from(self.lo[i]) + f64::from(self.hi[i])) * 0.5 - f64::from(camera[0][i])
        });
        let half: [f64; 3] = std::array::from_fn(|i| {
            (f64::from(self.hi[i]) - f64::from(self.lo[i])) * 0.5
                + (f64::from(
                    self.lo[i]
                        .abs()
                        .max(self.hi[i].abs())
                        .max(camera[0][i].abs()),
                ) * 1e-6)
                    .max(0.05)
        });
        let interval = |axis: usize| {
            let c: f64 = (0..3).map(|i| center[i] * f64::from(camera[axis][i])).sum();
            let r: f64 = (0..3)
                .map(|i| half[i] * f64::from(camera[axis][i].abs()))
                .sum();
            (c - r, c + r)
        };
        let (xmin, xmax) = interval(1);
        let (ymin, ymax) = interval(2);
        let (zmin, zmax) = interval(3);
        let far = f64::from(camera[3][3]);
        let near = f64::from(camera[2][3]).max(0.0);
        if zmax < near || zmin > far {
            return false;
        }
        let (xlim, ylim) = if camera[2][3] < 0.0 {
            let radius = f64::from(camera[1][3]);
            (radius, radius)
        } else {
            // A perspective frustum widens with z; the largest possible
            // depth gives a conservative rectangle enclosing this interval.
            let width = zmax.min(far) / f64::from(camera[1][3]);
            (width * f64::from(camera[0][3]), width)
        };
        !(xmin > xlim || xmax < -xlim || ymin > ylim || ymax < -ylim)
    }
}

fn ranges(batches: &[Batch], camera: &ShadowCameraData) -> Vec<(u32, u32)> {
    let mut result: Vec<(u32, u32)> = Vec::new();
    for batch in batches.iter().filter(|batch| batch.visible(camera)) {
        if let Some((first, count)) = result.last_mut()
            && *first + *count == batch.first
        {
            *count += batch.count;
        } else {
            result.push((batch.first, batch.count));
        }
    }
    result
}

impl Mesh {
    pub(crate) fn shadow_ranges(&self, camera: &ShadowCameraData) -> Option<Vec<(u32, u32)>> {
        if self.shadow_batches.is_empty() || self.index_window.is_some() {
            None
        } else {
            Some(ranges(&self.shadow_batches, camera))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camera(ortho: bool) -> ShadowCameraData {
        [
            [0., 0., 0., 1.],
            [1., 0., 0., if ortho { 2. } else { 1. }],
            [0., 1., 0., if ortho { -1. } else { 0.1 }],
            [0., 0., 1., 10.],
        ]
    }

    #[test]
    fn bounds_intersecting_frustum_are_kept_even_with_center_outside() {
        let across = Batch {
            first: 0,
            count: 3,
            lo: [-1., -1., 1.],
            hi: [20., 1., 4.],
        };
        let right = Batch {
            first: 3,
            count: 3,
            lo: [12., 0., 2.],
            hi: [14., 1., 3.],
        };
        let back = Batch {
            first: 6,
            count: 3,
            lo: [-1., -1., -3.],
            hi: [1., 1., -2.],
        };
        for mode in [true, false] {
            let c = camera(mode);
            assert!(across.visible(&c));
            assert!(!right.visible(&c));
            assert!(!back.visible(&c));
        }
    }

    #[test]
    fn visible_ranges_are_coalesced_without_reordering() {
        let b = |first, x| Batch {
            first,
            count: 3,
            lo: [x, 0., 1.],
            hi: [x + 0.1, 1., 2.],
        };
        let batches = [b(0, 0.), b(3, 0.), b(6, 9.), b(9, 0.)];
        assert_eq!(ranges(&batches, &camera(true)), vec![(0, 6), (9, 3)]);
    }

    #[test]
    fn only_known_static_ground_materials_are_batched() {
        let mut vertices = vec![[0.; 10]; 3];
        for vertex in &mut vertices {
            vertex[6] = 16.;
        }
        let indices = (0..INDICES_PER_BATCH + 3)
            .map(|i| (i % 3) as u32)
            .collect::<Vec<_>>();
        let batches = build(&vertices, &indices);
        assert_eq!(batches.len(), 2);
        assert_eq!(batches[1].count, 3);
        vertices[1][6] = 17.;
        assert!(build(&vertices, &indices).is_empty());
    }
}
