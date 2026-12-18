use std::{collections::HashMap, sync::Arc};

use plusd_terrain::{CHUNK_SIZE, Chunk, PageCoord, TerrainMesh, TerrainPage};

use crate::atlas_workers::{self, PageWorkers};

#[derive(Debug)]
pub(crate) struct PageBuild {
    pub(crate) generated: usize,
    pub(crate) workers: usize,
}

#[cfg(feature = "wgpu-game")]
pub const HALF_EXTENT: i64 = 2_070_000;
const RADIUS: i64 = 6;
#[cfg(feature = "wgpu-game")]
const DIAMETER: i64 = 2 * RADIUS + 1;
const ANCHOR_RADIUS: u64 = 8;
const PAGE_METERS: f64 = CHUNK_SIZE as f64;

#[derive(Clone, Default)]
pub struct PageWindow {
    center: Option<PageCoord>,
    anchor: Option<PageCoord>,
    cache: HashMap<PageCoord, Arc<TerrainPage>>,
}

impl PageWindow {
    pub(crate) fn address(world: [f64; 2]) -> PageCoord {
        let [x, z] = world.map(|axis| (axis / PAGE_METERS).floor() as i64);
        PageCoord::new(x, z)
    }

    #[cfg(feature = "wgpu-game")]
    pub(crate) fn center(&self) -> Option<PageCoord> {
        self.center
    }

    #[cfg(feature = "wgpu-game")]
    pub(crate) fn center_meters(&self) -> [f64; 2] {
        self.center.map_or([0.0; 2], page_origin)
    }

    /// Test world-space X/Z bounds against all terrain pages currently resident.
    #[cfg(feature = "wgpu-game")]
    pub(crate) fn overlaps(&self, min: [f32; 2], max: [f32; 2]) -> bool {
        self.center.is_some()
            && self.center_meters().into_iter().enumerate().all(|(i, c)| {
                f64::from(max[i]) > c - RADIUS as f64 * PAGE_METERS
                    && f64::from(min[i]) < c + (RADIUS + 1) as f64 * PAGE_METERS
            })
    }

    #[cfg(feature = "wgpu-game")]
    pub(crate) fn covers_movement(&self, world: [f64; 2]) -> bool {
        let target = Self::address(world);
        self.center.is_some_and(|center| {
            center.x.abs_diff(target.x) < RADIUS as u64
                && center.z.abs_diff(target.z) < RADIUS as u64
        })
    }

    #[cfg(feature = "wgpu-game")]
    pub(crate) fn vertex_copies(&self, previous: &Self) -> Vec<plusd_render::VertexCopy> {
        let (Some(center), Some(old_center)) = (self.center, previous.center) else {
            return Vec::new();
        };
        if self.anchor != previous.anchor {
            return Vec::new();
        }
        let mut copies: Vec<plusd_render::VertexCopy> = Vec::new();
        let vertices = ((CHUNK_SIZE + 1) * (CHUNK_SIZE + 1)) as usize;
        for z in -RADIUS..=RADIUS {
            for x in -RADIUS..=RADIUS {
                let old_x = center.x + x - old_center.x;
                let old_z = center.z + z - old_center.z;
                if old_x.abs() <= RADIUS && old_z.abs() <= RADIUS {
                    let slot = |col, row| ((row + RADIUS) * DIAMETER + col + RADIUS) as usize;
                    let copy = plusd_render::VertexCopy {
                        source: slot(old_x, old_z) * vertices,
                        destination: slot(x, z) * vertices,
                        count: vertices,
                    };
                    if let Some(last) = copies.last_mut()
                        && last.source + last.count == copy.source
                        && last.destination + last.count == copy.destination
                    {
                        last.count += copy.count;
                    } else {
                        copies.push(copy);
                    }
                }
            }
        }
        copies
    }

    #[cfg(any(test, feature = "wgpu-game"))]
    pub fn update(
        &mut self,
        seed: u32,
        world: [f64; 2],
        terrace: Option<plusd_terrain::Terrace>,
    ) -> Result<Option<(TerrainMesh, usize)>, &'static str> {
        Ok(self
            .update_with_workers(seed, world, terrace, None)?
            .map(|(mesh, build)| (mesh, build.generated)))
    }

    pub(crate) fn update_with_workers(
        &mut self,
        seed: u32,
        world: [f64; 2],
        terrace: Option<plusd_terrain::Terrace>,
        workers: Option<&PageWorkers>,
    ) -> Result<Option<(TerrainMesh, PageBuild)>, &'static str> {
        let center = Self::address(world);
        if self.center == Some(center) {
            return Ok(None);
        }
        let anchor = self
            .anchor
            .filter(|anchor| {
                anchor.x.abs_diff(center.x) <= ANCHOR_RADIUS
                    && anchor.z.abs_diff(center.z) <= ANCHOR_RADIUS
            })
            .unwrap_or(center);
        let missing: Vec<_> = (-RADIUS..=RADIUS)
            .flat_map(|z| {
                (-RADIUS..=RADIUS).map(move |x| PageCoord::new(center.x + x, center.z + z))
            })
            .filter(|coord| !self.cache.contains_key(coord))
            .collect();
        let (pages, workers) = atlas_workers::build(workers, &missing, seed, terrace)?;
        let generated = missing.len();
        self.cache.retain(|coord, _| {
            (coord.x - center.x).abs() <= RADIUS && (coord.z - center.z).abs() <= RADIUS
        });
        self.cache
            .extend(missing.into_iter().zip(pages.into_iter().map(Arc::new)));
        let mut mesh = TerrainMesh {
            vertices: Vec::new(),
            indices: Vec::new(),
            chunks: Vec::new(),
        };
        for z in -RADIUS..=RADIUS {
            for x in -RADIUS..=RADIUS {
                let coord = PageCoord::new(center.x + x, center.z + z);
                let page = self
                    .cache
                    .get(&coord)
                    .ok_or("Atlas page missing after generation")?;
                let [dx, dz] = [coord.x - anchor.x, coord.z - anchor.z]
                    .map(|value| value as f32 * CHUNK_SIZE as f32);
                let vertex_start = mesh.vertices.len() as u32;
                let index_start = mesh.indices.len() as u32;
                mesh.vertices.extend(
                    page.vertices
                        .iter()
                        .map(|&[x, y, z, nx, ny, nz]| [x + dx, y, z + dz, nx, ny, nz]),
                );
                mesh.indices
                    .extend(page.indices.iter().map(|index| index + vertex_start));
                let bounds = &page.bounds;
                let offset = |point: [f32; 3]| [point[0] + dx, point[1], point[2] + dz];
                let range = |indices: &std::ops::Range<u32>| {
                    indices.start + index_start..indices.end + index_start
                };
                mesh.chunks.push(Chunk {
                    indices: range(&bounds.indices),
                    min: offset(bounds.min),
                    max: offset(bounds.max),
                    lods: bounds.lods.each_ref().map(|lod| plusd_terrain::Lod {
                        indices: range(&lod.indices),
                        error_meters: lod.error_meters,
                    }),
                });
            }
        }
        self.center = Some(center);
        self.anchor = Some(anchor);
        Ok(Some((mesh, PageBuild { generated, workers })))
    }

    pub fn origin(&self) -> [f64; 2] {
        self.anchor.map_or([0.0; 2], page_origin)
    }
}

fn page_origin(page: PageCoord) -> [f64; 2] {
    [page.x as f64 * PAGE_METERS, page.z as f64 * PAGE_METERS]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worker_counts_produce_identical_meshes_and_keep_crossings_serial() {
        let mut serial = PageWindow::default();
        let mut five = PageWindow::default();
        let mut eleven = PageWindow::default();
        let workers_five = PageWorkers::new(5).unwrap();
        let workers_eleven = PageWorkers::new(11).unwrap();
        for (world, expected) in [
            ([0.0, 0.0], 169),
            ([-1.0, 0.0], 13),
            ([2_060_000.0, -2_060_000.0], 169),
        ] {
            let (reference, generated) = serial.update(8941, world, None).unwrap().unwrap();
            assert_eq!(generated, expected);
            for (pages, workers, count) in [
                (&mut five, &workers_five, 5),
                (&mut eleven, &workers_eleven, 11),
            ] {
                let (mesh, build) = pages
                    .update_with_workers(8941, world, None, Some(workers))
                    .unwrap()
                    .unwrap();
                assert_eq!(build.generated, expected);
                assert_eq!(build.workers, if expected == 13 { 1 } else { count });
                assert_eq!(mesh.vertices.len(), reference.vertices.len());
                assert!(
                    mesh.vertices
                        .iter()
                        .zip(&reference.vertices)
                        .all(|(a, b)| { a.map(f32::to_bits) == b.map(f32::to_bits) })
                );
                assert_eq!(mesh.indices, reference.indices);
                assert_eq!(mesh.chunks.len(), reference.chunks.len());
                for (chunk, reference) in mesh.chunks.iter().zip(&reference.chunks) {
                    assert_eq!(chunk.indices, reference.indices);
                    assert_eq!(chunk.min, reference.min);
                    assert_eq!(chunk.max, reference.max);
                    for (lod, reference) in chunk.lods.iter().zip(&reference.lods) {
                        assert_eq!(lod.indices, reference.indices);
                        assert_eq!(lod.error_meters.to_bits(), reference.error_meters.to_bits());
                    }
                }
            }
        }
    }

    #[test]
    #[cfg(feature = "wgpu-game")]
    fn keeps_a_bounded_window_on_crossing_and_large_jump() {
        let mut pages = PageWindow::default();
        let (initial, generated) = pages.update(8941, [0.25, 0.25], None).unwrap().unwrap();
        assert_eq!(initial.chunks.len(), 169);
        assert_eq!(generated, 169);
        assert!(pages.update(8941, [0.5, 0.25], None).unwrap().is_none());
        let previous = pages.clone();
        let (next, generated) = pages.update(8941, [-0.25, 0.25], None).unwrap().unwrap();
        assert_eq!(generated, 13);
        assert_eq!(pages.origin(), [0.0, 0.0]);
        assert_eq!(initial.indices, next.indices);
        let copies = pages.vertex_copies(&previous);
        assert_eq!(
            copies.iter().map(|copy| copy.count).sum::<usize>(),
            156 * 33 * 33
        );
        for copy in copies {
            assert_eq!(
                initial.vertices[copy.source..copy.source + copy.count],
                next.vertices[copy.destination..copy.destination + copy.count],
            );
        }

        let world = [2_060_000.0, -2_060_000.0];
        let (remote, generated) = pages.update(8941, world, None).unwrap().unwrap();
        assert_eq!(generated, 169);
        assert_eq!(pages.cache.len(), 169);
        let [ox, oz] = pages.origin();
        let center = pages.cache.get(&pages.center.unwrap()).unwrap();
        let h = plusd_terrain::page_ground_at(8941, ox, oz).unwrap();
        assert_eq!(center.vertices[0][1], h);
        assert!(
            remote
                .indices
                .iter()
                .all(|index| (*index as usize) < remote.vertices.len())
        );
    }
}
