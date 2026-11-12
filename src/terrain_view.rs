use std::ops::Range;

use plusd_render::{RASTER_PROJECTION, TerrainDraw};
use plusd_terrain::Chunk;
use plusd_visibility::Frustum;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TerrainStats {
    pub chunks: usize,
    pub triangles: u32,
    pub draws: usize,
}

#[derive(Default)]
pub struct TerrainView {
    chunks: Vec<Chunk>,
    ranges: Vec<Range<u32>>,
}

impl TerrainView {
    pub fn new(chunks: Vec<Chunk>) -> Self {
        let ranges = Vec::with_capacity(chunks.len());
        Self { chunks, ranges }
    }

    pub fn select(
        &mut self,
        camera: [[f32; 3]; 4],
        size: [u32; 2],
        culling: bool,
    ) -> (TerrainDraw<'_>, TerrainStats) {
        if !culling {
            return (TerrainDraw::All, self.total());
        }
        self.ranges.clear();
        let frustum =
            Frustum::perspective(camera, size[0] as f32 / size[1] as f32, RASTER_PROJECTION);
        let mut chunks = 0;
        let mut indices = 0;
        for chunk in &self.chunks {
            if !frustum.intersects(chunk.min, chunk.max) {
                continue;
            }
            chunks += 1;
            indices += chunk.indices.end - chunk.indices.start;
            if let Some(last) = self.ranges.last_mut()
                && last.end == chunk.indices.start
            {
                last.end = chunk.indices.end;
            } else {
                self.ranges.push(chunk.indices.clone());
            }
        }
        let stats = TerrainStats {
            chunks,
            triangles: indices / 3,
            draws: self.ranges.len(),
        };
        (TerrainDraw::Ranges(&self.ranges), stats)
    }

    pub fn total(&self) -> TerrainStats {
        TerrainStats {
            chunks: self.chunks.len(),
            triangles: self.chunks.last().map_or(0, |chunk| chunk.indices.end / 3),
            draws: usize::from(!self.chunks.is_empty()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_index_order_and_merges_adjacent_visible_chunks() {
        let chunks = [(-12.0, 0), (-13.0, 6), (4.0, 12), (-14.0, 18)].map(|(z, start)| Chunk {
            indices: start..start + 6,
            min: [-1.0, -1.0, z - 1.0],
            max: [1.0, 1.0, z + 1.0],
        });
        let mut terrain = TerrainView::new(Vec::from(chunks));
        let camera = [[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0]];
        let (draw, stats) = terrain.select(camera, [1280, 720], true);
        let TerrainDraw::Ranges(ranges) = draw else {
            panic!("expected ranges");
        };
        assert_eq!(ranges, [0..12, 18..24]);
        assert_eq!(
            stats,
            TerrainStats {
                chunks: 3,
                triangles: 6,
                draws: 2
            }
        );
        let (draw, stats) = terrain.select(camera, [1280, 720], false);
        assert!(matches!(draw, TerrainDraw::All));
        assert_eq!(
            stats,
            TerrainStats {
                chunks: 4,
                triangles: 8,
                draws: 1
            }
        );
    }
}
