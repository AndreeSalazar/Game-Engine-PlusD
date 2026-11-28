use std::ops::Range;

use plusd_render::TerrainDraw;
use plusd_terrain::Chunk;
use plusd_visibility::Frustum;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TerrainStats {
    pub chunks: usize,
    pub triangles: u32,
    pub draws: usize,
    pub levels: [usize; 3],
}

#[derive(Default)]
pub struct TerrainView {
    chunks: Vec<Chunk>,
    ranges: Vec<Range<u32>>,
    candidates: Vec<Range<u32>>,
    previous_levels: Vec<Option<usize>>,
}

impl TerrainView {
    pub fn new(chunks: Vec<Chunk>) -> Self {
        let count = chunks.len();
        Self {
            chunks,
            ranges: Vec::with_capacity(count),
            candidates: Vec::with_capacity(count),
            previous_levels: vec![None; count],
        }
    }

    pub fn select(
        &mut self,
        camera: [[f32; 3]; 4],
        size: [u32; 2],
        projection: [f32; 3],
        culling: bool,
        error_pixels: f32,
    ) -> (TerrainDraw<'_>, TerrainStats) {
        self.ranges.clear();
        self.candidates.clear();
        let frustum = Frustum::perspective(camera, size[0] as f32 / size[1] as f32, projection);
        let mut levels = [0; 3];
        let mut indices = 0;
        for (chunk, previous) in self.chunks.iter().zip(&mut self.previous_levels) {
            if culling && !frustum.intersects(chunk.min, chunk.max) {
                continue;
            }
            let level = select_level(chunk, camera, size[1], projection, error_pixels, *previous);
            *previous = Some(level);
            levels[level] += 1;
            let range = if level == 0 {
                &chunk.indices
            } else {
                &chunk.lods[level - 1].indices
            };
            indices += range.end - range.start;
            self.candidates.push(range.clone());
        }
        self.candidates.sort_unstable_by_key(|range| range.start);
        for range in &self.candidates {
            if let Some(last) = self.ranges.last_mut()
                && last.end == range.start
            {
                last.end = range.end;
            } else {
                self.ranges.push(range.clone());
            }
        }
        let stats = TerrainStats {
            chunks: levels.iter().sum(),
            triangles: indices / 3,
            draws: self.ranges.len(),
            levels,
        };
        (TerrainDraw::Ranges(&self.ranges), stats)
    }

    pub fn total(&self) -> TerrainStats {
        TerrainStats {
            chunks: self.chunks.len(),
            triangles: self.chunks.last().map_or(0, |chunk| chunk.indices.end / 3),
            draws: usize::from(!self.chunks.is_empty()),
            levels: [self.chunks.len(), 0, 0],
        }
    }
}

fn select_level(
    chunk: &Chunk,
    [eye, _, _, forward]: [[f32; 3]; 4],
    height: u32,
    projection: [f32; 3],
    error_pixels: f32,
    previous: Option<usize>,
) -> usize {
    const NEAR_DETAIL_METERS: f32 = 40.0;
    let offset = |axis: usize| eye[axis].clamp(chunk.min[axis], chunk.max[axis]) - eye[axis];
    if error_pixels == 0.0 || offset(0).hypot(offset(2)) <= NEAR_DETAIL_METERS {
        return 0;
    }
    let depth: f32 = forward
        .iter()
        .enumerate()
        .map(|(axis, &direction)| {
            let bound = if direction < 0.0 {
                chunk.max[axis]
            } else {
                chunk.min[axis]
            };
            (bound - eye[axis]) * direction
        })
        .sum();
    if depth <= projection[1] {
        return 0;
    }
    let pixels_per_meter = projection[0] * height as f32 * 0.5 / depth;
    for (index, lod) in chunk.lods.iter().enumerate().rev() {
        let level = index + 1;
        let budget = if previous.is_some_and(|previous| level > previous) {
            error_pixels * 0.8
        } else {
            error_pixels
        };
        if lod.error_meters * pixels_per_meter <= budget {
            return level;
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use plusd_render::RASTER_PROJECTION;

    #[test]
    fn keeps_index_order_and_merges_adjacent_visible_chunks() {
        let chunks = [(-12.0, 0), (-13.0, 6), (4.0, 12), (-14.0, 18)].map(|(z, start)| Chunk {
            indices: start..start + 6,
            min: [-1.0, -1.0, z - 1.0],
            max: [1.0, 1.0, z + 1.0],
            lods: core::array::from_fn(|_| plusd_terrain::Lod {
                indices: 0..0,
                error_meters: 0.0,
            }),
        });
        let mut terrain = TerrainView::new(Vec::from(chunks));
        let camera = [[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0]];
        let (draw, stats) = terrain.select(camera, [1280, 720], RASTER_PROJECTION, true, 0.0);
        let TerrainDraw::Ranges(ranges) = draw else {
            panic!("expected ranges");
        };
        assert_eq!(ranges, [0..12, 18..24]);
        assert_eq!(
            stats,
            TerrainStats {
                chunks: 3,
                triangles: 6,
                draws: 2,
                levels: [3, 0, 0],
            }
        );
        let (draw, stats) = terrain.select(camera, [1280, 720], RASTER_PROJECTION, false, 0.0);
        assert!(
            matches!(draw, TerrainDraw::Ranges(ranges) if ranges.len() == 1 && ranges[0] == (0..24))
        );
        assert_eq!(
            stats,
            TerrainStats {
                chunks: 4,
                triangles: 8,
                draws: 1,
                levels: [4, 0, 0],
            }
        );
    }

    #[test]
    fn selection_respects_resolution_near_field_and_hysteresis() {
        let mut chunk = Chunk {
            indices: 0..12,
            min: [-1.0, -1.0, -101.0],
            max: [1.0, 1.0, -100.0],
            lods: [
                plusd_terrain::Lod {
                    indices: 12..18,
                    error_meters: 0.08,
                },
                plusd_terrain::Lod {
                    indices: 18..21,
                    error_meters: 0.15,
                },
            ],
        };
        let camera = [[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0]];
        assert_eq!(
            select_level(&chunk, camera, 720, RASTER_PROJECTION, 1.0, None),
            2
        );
        assert_eq!(
            select_level(&chunk, camera, 720, RASTER_PROJECTION, 1.0, Some(1)),
            1
        );
        assert_eq!(
            select_level(&chunk, camera, 1440, RASTER_PROJECTION, 1.0, Some(2)),
            1
        );
        let [focal, near, far] = RASTER_PROJECTION;
        assert_eq!(
            select_level(&chunk, camera, 720, [focal * 2.0, near, far], 1.0, Some(2)),
            1
        );
        assert_eq!(
            select_level(&chunk, camera, 720, RASTER_PROJECTION, 0.0, None),
            0
        );
        chunk.max[2] = -10.0;
        assert_eq!(
            select_level(&chunk, camera, 720, RASTER_PROJECTION, 8.0, Some(2)),
            0
        );
    }
}
