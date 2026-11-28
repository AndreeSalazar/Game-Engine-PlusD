use std::{collections::HashMap, sync::Arc};

use plusd_terrain::{CHUNK_SIZE, Chunk, PageCoord, TerrainMesh, TerrainPage};

pub const HALF_EXTENT: i64 = 2_070_000;
const RADIUS: i64 = 6;
const PAGE_METERS: f64 = CHUNK_SIZE as f64;

#[derive(Clone, Default)]
pub struct PageWindow {
    center: Option<PageCoord>,
    cache: HashMap<PageCoord, Arc<TerrainPage>>,
}

impl PageWindow {
    pub fn update(
        &mut self,
        seed: u32,
        world: [f64; 2],
        terrace: Option<plusd_terrain::Terrace>,
    ) -> Result<Option<(TerrainMesh, usize)>, &'static str> {
        let page = world.map(|axis| (axis / PAGE_METERS).floor() as i64);
        let center = PageCoord::new(page[0], page[1]);
        if self.center == Some(center) {
            return Ok(None);
        }
        self.cache.retain(|coord, _| {
            (coord.x - center.x).abs() <= RADIUS && (coord.z - center.z).abs() <= RADIUS
        });
        let mut mesh = TerrainMesh {
            vertices: Vec::new(),
            indices: Vec::new(),
            chunks: Vec::new(),
        };
        let mut generated = 0;
        for z in -RADIUS..=RADIUS {
            for x in -RADIUS..=RADIUS {
                let coord = PageCoord::new(center.x + x, center.z + z);
                let page = match self.cache.entry(coord) {
                    std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
                    std::collections::hash_map::Entry::Vacant(entry) => {
                        generated += 1;
                        let page = match terrace {
                            Some(site) => site.atlas_page(coord),
                            None => plusd_terrain::generate_page(seed, coord),
                        }?;
                        entry.insert(Arc::new(page))
                    }
                };
                let [dx, dz] = [x, z].map(|value| value as f32 * CHUNK_SIZE as f32);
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
        Ok(Some((mesh, generated)))
    }

    pub fn origin(&self) -> [f64; 2] {
        self.center.map_or([0.0; 2], |page| {
            [page.x as f64 * PAGE_METERS, page.z as f64 * PAGE_METERS]
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_a_bounded_window_on_crossing_and_large_jump() {
        let mut pages = PageWindow::default();
        let (initial, generated) = pages.update(8941, [0.25, 0.25], None).unwrap().unwrap();
        assert_eq!(initial.chunks.len(), 169);
        assert_eq!(generated, 169);
        assert!(pages.update(8941, [0.5, 0.25], None).unwrap().is_none());
        let (_, generated) = pages.update(8941, [-0.25, 0.25], None).unwrap().unwrap();
        assert_eq!(generated, 13);
        assert_eq!(pages.origin(), [-32.0, 0.0]);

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
