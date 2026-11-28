//! Deterministic heightfield in meters. Vertices use world position and normal.
#![no_std]

extern crate alloc;

use alloc::{vec, vec::Vec};
use core::ops::Range;

mod lod;
mod terrace;
pub use lod::Lod;
pub use terrace::Terrace;

pub const WORLD_SIZE: u32 = 512;
pub const CHUNK_SIZE: u32 = 32;
const CHUNKS_PER_SIDE: u32 = WORLD_SIZE / CHUNK_SIZE;
const SAMPLES_PER_SIDE: u32 = CHUNK_SIZE + 1;
const VERTICES_PER_CHUNK: u32 = SAMPLES_PER_SIDE * SAMPLES_PER_SIDE;

/// Signed terrain-page address. It remains stable when pages load in a different order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PageCoord {
    pub x: i64,
    pub z: i64,
}

impl PageCoord {
    pub const fn new(x: i64, z: i64) -> Self {
        Self { x, z }
    }
}

pub struct TerrainMesh {
    pub vertices: Vec<[f32; 6]>,
    pub indices: Vec<u32>,
    pub chunks: Vec<Chunk>,
}

#[derive(Clone)]
pub struct Chunk {
    pub indices: Range<u32>,
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub lods: [Lod; 2],
}

/// One on-demand terrain page. Vertex X/Z coordinates and bounds are page-local meters.
/// Apply the page origin relative to the current render origin before sending it to the GPU.
pub struct TerrainPage {
    pub coord: PageCoord,
    pub vertices: Vec<[f32; 6]>,
    pub indices: Vec<u32>,
    pub bounds: Chunk,
}

/// Builds one deterministic 32 m page without allocating the surrounding world.
/// The i64 address lets the caller stream far from the initial valley while mesh positions stay local.
pub fn generate_page(seed: u32, coord: PageCoord) -> Result<TerrainPage, &'static str> {
    generate_page_from(coord, |x, z| infinite_height(seed, x, z))
}

fn generate_page_from(
    coord: PageCoord,
    height: impl Fn(i64, i64) -> f32,
) -> Result<TerrainPage, &'static str> {
    let origin_x = coord
        .x
        .checked_mul(i64::from(CHUNK_SIZE))
        .ok_or("terrain page X coordinate overflow")?;
    let origin_z = coord
        .z
        .checked_mul(i64::from(CHUNK_SIZE))
        .ok_or("terrain page Z coordinate overflow")?;
    origin_x
        .checked_sub(1)
        .and_then(|_| origin_x.checked_add(i64::from(CHUNK_SIZE) + 1))
        .ok_or("terrain page X sample overflow")?;
    origin_z
        .checked_sub(1)
        .and_then(|_| origin_z.checked_add(i64::from(CHUNK_SIZE) + 1))
        .ok_or("terrain page Z sample overflow")?;

    let mut mesh = TerrainMesh {
        vertices: Vec::with_capacity(VERTICES_PER_CHUNK as usize),
        indices: Vec::with_capacity((CHUNK_SIZE * CHUNK_SIZE * 6) as usize),
        chunks: vec![Chunk {
            indices: 0..0,
            min: [f32::INFINITY; 3],
            max: [f32::NEG_INFINITY; 3],
            lods: core::array::from_fn(|_| Lod {
                indices: 0..0,
                error_meters: 0.0,
            }),
        }],
    };

    for z in 0..SAMPLES_PER_SIDE {
        for x in 0..SAMPLES_PER_SIDE {
            let world_x = origin_x + i64::from(x);
            let world_z = origin_z + i64::from(z);
            let sample = page_vertex(&height, world_x, world_z, x as f32, z as f32);
            for (axis, &value) in sample[..3].iter().enumerate() {
                mesh.chunks[0].min[axis] = mesh.chunks[0].min[axis].min(value);
                mesh.chunks[0].max[axis] = mesh.chunks[0].max[axis].max(value);
            }
            mesh.vertices.push(sample);
        }
    }

    for z in 0..CHUNK_SIZE {
        for x in 0..CHUNK_SIZE {
            let a = z * SAMPLES_PER_SIDE + x;
            let c = a + SAMPLES_PER_SIDE;
            mesh.indices
                .extend_from_slice(&[a, c, a + 1, a + 1, c, c + 1]);
        }
    }
    mesh.chunks[0].indices = 0..mesh.indices.len() as u32;
    lod::append(&mut mesh);

    let bounds = mesh.chunks.pop().ok_or("terrain page bounds are missing")?;
    Ok(TerrainPage {
        coord,
        vertices: mesh.vertices,
        indices: mesh.indices,
        bounds,
    })
}

/// Samples the same triangles as the mesh at a world-space X/Z coordinate.
pub fn ground_at(seed: u32, x: f32, z: f32) -> Option<f32> {
    sample_ground(|x, z| height(seed, x, z), x, z)
}

/// Samples the full-resolution triangles used by procedural pages.
pub fn page_ground_at(seed: u32, x: f64, z: f64) -> Option<f32> {
    page_ground_from(|x, z| infinite_height(seed, x, z), x, z)
}

fn page_ground_from(height: impl Fn(i64, i64) -> f32, x: f64, z: f64) -> Option<f32> {
    if ![x, z]
        .into_iter()
        .all(|value| (-1e12..=1e12).contains(&value))
    {
        return None;
    }
    let ix = libm::floor(x) as i64;
    let iz = libm::floor(z) as i64;
    let u = (x - ix as f64) as f32;
    let v = (z - iz as f64) as f32;
    let right = height(ix + 1, iz);
    let bottom = height(ix, iz + 1);
    Some(if u + v <= 1.0 {
        height(ix, iz) * (1.0 - u - v) + right * u + bottom * v
    } else {
        height(ix + 1, iz + 1) * (u + v - 1.0) + right * (1.0 - v) + bottom * (1.0 - u)
    })
}

fn sample_ground(height: impl Fn(f32, f32) -> f32, x: f32, z: f32) -> Option<f32> {
    let half = WORLD_SIZE as f32 * 0.5;
    let bounds = -half..=half;
    if !bounds.contains(&x) || !bounds.contains(&z) {
        return None;
    }

    let cell_x = libm::floorf(x).min(half - 1.0);
    let cell_z = libm::floorf(z).min(half - 1.0);
    let u = x - cell_x;
    let v = z - cell_z;
    let right = height(cell_x + 1.0, cell_z);
    let bottom = height(cell_x, cell_z + 1.0);
    if u + v <= 1.0 {
        let top = height(cell_x, cell_z);
        Some(top * (1.0 - u - v) + right * u + bottom * v)
    } else {
        let corner = height(cell_x + 1.0, cell_z + 1.0);
        Some(corner * (u + v - 1.0) + right * (1.0 - v) + bottom * (1.0 - u))
    }
}

/// Generates 16 × 16 chunks. Adjacent chunks sample the same world coordinates.
pub fn generate(seed: u32) -> TerrainMesh {
    generate_from(|x, z| height(seed, x, z))
}

fn generate_from(height: impl Fn(f32, f32) -> f32) -> TerrainMesh {
    let chunks = (CHUNKS_PER_SIDE * CHUNKS_PER_SIDE) as usize;
    let mut mesh = TerrainMesh {
        vertices: Vec::with_capacity(chunks * VERTICES_PER_CHUNK as usize),
        indices: Vec::with_capacity(chunks * (CHUNK_SIZE * CHUNK_SIZE * 6) as usize),
        chunks: Vec::with_capacity(chunks),
    };
    for chunk_z in 0..CHUNKS_PER_SIDE {
        for chunk_x in 0..CHUNKS_PER_SIDE {
            let base = (chunk_z * CHUNKS_PER_SIDE + chunk_x) * VERTICES_PER_CHUNK;
            let mut min = [f32::INFINITY; 3];
            let mut max = [f32::NEG_INFINITY; 3];
            for z in 0..SAMPLES_PER_SIDE {
                for x in 0..SAMPLES_PER_SIDE {
                    let world_x = (chunk_x * CHUNK_SIZE + x) as f32 - WORLD_SIZE as f32 / 2.0;
                    let world_z = (chunk_z * CHUNK_SIZE + z) as f32 - WORLD_SIZE as f32 / 2.0;
                    let sample = vertex(&height, world_x, world_z);
                    for (axis, &value) in sample[..3].iter().enumerate() {
                        min[axis] = min[axis].min(value);
                        max[axis] = max[axis].max(value);
                    }
                    mesh.vertices.push(sample);
                }
            }
            let start = mesh.indices.len() as u32;
            for z in 0..CHUNK_SIZE {
                for x in 0..CHUNK_SIZE {
                    let a = base + z * SAMPLES_PER_SIDE + x;
                    let c = a + SAMPLES_PER_SIDE;
                    mesh.indices
                        .extend_from_slice(&[a, c, a + 1, a + 1, c, c + 1]);
                }
            }
            mesh.chunks.push(Chunk {
                indices: start..mesh.indices.len() as u32,
                min,
                max,
                lods: core::array::from_fn(|_| Lod {
                    indices: 0..0,
                    error_meters: 0.0,
                }),
            });
        }
    }
    lod::append(&mut mesh);
    mesh
}

fn vertex(height: &impl Fn(f32, f32) -> f32, x: f32, z: f32) -> [f32; 6] {
    let dx = height(x - 1.0, z) - height(x + 1.0, z);
    let dz = height(x, z - 1.0) - height(x, z + 1.0);
    let length = libm::sqrtf(dx * dx + 4.0 + dz * dz);
    [x, height(x, z), z, dx / length, 2.0 / length, dz / length]
}

fn height(seed: u32, x: f32, z: f32) -> f32 {
    let river_bend = 39.0 * libm::sinf(z * 0.016);
    let valley_side = (x - river_bend) / 107.0;
    let hills = 1.0 - libm::expf(-valley_side * valley_side);
    let broad = noise(seed, x / 119.0, z / 108.0);
    let ridge = noise(seed ^ 0x9712_864b, x / 55.0, z / 69.0);
    let detail = noise(seed ^ 0x26d4_8879, x / 22.0, z / 22.0);
    let fine = noise(seed ^ 0xda01_96c5, x / 8.0, z / 8.0);
    let back_hills = 1.0 - libm::expf(-((z + 191.0) / 62.0) * ((z + 191.0) / 62.0));
    4.0 + (10.0 + 28.0 * hills) * broad
        + hills * (24.0 + 49.0 * ridge)
        + (1.0 - back_hills) * (12.0 + 27.0 * broad)
        + 7.0 * detail
        + 1.5 * fine
}

fn page_vertex(
    height: impl Fn(i64, i64) -> f32,
    x: i64,
    z: i64,
    local_x: f32,
    local_z: f32,
) -> [f32; 6] {
    let dx = height(x - 1, z) - height(x + 1, z);
    let dz = height(x, z - 1) - height(x, z + 1);
    let length = libm::sqrtf(dx * dx + 4.0 + dz * dz);
    [
        local_x,
        height(x, z),
        local_z,
        dx / length,
        2.0 / length,
        dz / length,
    ]
}

fn infinite_height(seed: u32, x: i64, z: i64) -> f32 {
    -18.0
        + 115.0 * wide_noise(seed, x, z, 4096)
        + 34.0 * wide_noise(seed ^ 0x9712_864b, x, z, 512)
        + 8.0 * wide_noise(seed ^ 0x26d4_8879, x, z, 64)
        + 1.5 * wide_noise(seed ^ 0xda01_96c5, x, z, 8)
}

fn wide_noise(seed: u32, x: i64, z: i64, scale: i64) -> f32 {
    let cell_x = x.div_euclid(scale);
    let cell_z = z.div_euclid(scale);
    let smooth = |value: f32| value * value * (3.0 - 2.0 * value);
    let tx = smooth(x.rem_euclid(scale) as f32 / scale as f32);
    let tz = smooth(z.rem_euclid(scale) as f32 / scale as f32);
    let lerp = |a, b, t| a + (b - a) * t;
    let top = lerp(
        wide_hash(seed, cell_x, cell_z),
        wide_hash(seed, cell_x + 1, cell_z),
        tx,
    );
    let bottom = lerp(
        wide_hash(seed, cell_x, cell_z + 1),
        wide_hash(seed, cell_x + 1, cell_z + 1),
        tx,
    );
    lerp(top, bottom, tz)
}

fn wide_hash(seed: u32, x: i64, z: i64) -> f32 {
    let mut value = u64::from(seed)
        ^ (x as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ (z as u64).wrapping_mul(0x85eb_ca77_c2b2_ae63);
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    let unit = (value ^ (value >> 31)) >> 40;
    unit as f32 * (2.0 / 16_777_215.0) - 1.0
}

fn noise(seed: u32, x: f32, z: f32) -> f32 {
    let ix = libm::floorf(x) as i32;
    let iz = libm::floorf(z) as i32;
    let smooth = |t: f32| t * t * (3.0 - 2.0 * t);
    let tx = smooth(x - ix as f32);
    let tz = smooth(z - iz as f32);
    let lerp = |a, b, t| a + (b - a) * t;
    let top = lerp(hash(seed, ix, iz), hash(seed, ix + 1, iz), tx);
    let bottom = lerp(hash(seed, ix, iz + 1), hash(seed, ix + 1, iz + 1), tx);
    lerp(top, bottom, tz)
}

fn hash(seed: u32, x: i32, z: i32) -> f32 {
    let mut value =
        seed ^ (x as u32).wrapping_mul(0x9e37_79b9) ^ (z as u32).wrapping_mul(0x85eb_ca6b);
    value = (value ^ (value >> 16)).wrapping_mul(0x7feb_352d);
    value = (value ^ (value >> 15)).wrapping_mul(0x846c_a68b);
    ((value ^ (value >> 16)) >> 8) as f32 / 16_777_215.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_pages_are_deterministic_and_have_valid_lods() {
        let coord = PageCoord::new(-17, 29);
        let page = generate_page(8941, coord).unwrap();
        let repeated = generate_page(8941, coord).unwrap();
        let other_seed = generate_page(8942, coord).unwrap();
        assert_eq!(page.vertices, repeated.vertices);
        assert_eq!(page.indices, repeated.indices);
        assert_ne!(page.vertices, other_seed.vertices);
        assert_eq!(page.vertices.len(), VERTICES_PER_CHUNK as usize);
        assert_eq!(page.bounds.indices, 0..(CHUNK_SIZE * CHUNK_SIZE * 6));
        assert!(
            page.vertices
                .iter()
                .all(|vertex| vertex.iter().all(|value| value.is_finite()))
        );
        assert!(page.vertices.iter().all(|vertex| {
            (0.0..=CHUNK_SIZE as f32).contains(&vertex[0])
                && (0.0..=CHUNK_SIZE as f32).contains(&vertex[2])
        }));
        assert!(
            page.indices
                .iter()
                .all(|&index| index < page.vertices.len() as u32)
        );
        for lod in page.bounds.lods {
            assert!(lod.indices.end <= page.indices.len() as u32);
            assert!(lod.indices.start < lod.indices.end);
            assert!(lod.error_meters.is_finite());
        }
    }

    #[test]
    fn neighboring_pages_match_height_and_normals_across_negative_coordinates() {
        let left = generate_page(8941, PageCoord::new(-1, -1)).unwrap();
        let right = generate_page(8941, PageCoord::new(0, -1)).unwrap();
        for row in 0..=CHUNK_SIZE as usize {
            let a = left.vertices[row * SAMPLES_PER_SIDE as usize + CHUNK_SIZE as usize];
            let b = right.vertices[row * SAMPLES_PER_SIDE as usize];
            assert_eq!([a[1], a[3], a[4], a[5]], [b[1], b[3], b[4], b[5]]);
        }
    }

    #[test]
    fn page_generation_keeps_local_precision_at_very_large_signed_addresses() {
        let page = generate_page(8941, PageCoord::new(1_i64 << 54, -(1_i64 << 54))).unwrap();
        assert_eq!(page.vertices[0][0], 0.0);
        assert_eq!(page.vertices[0][2], 0.0);
        assert_eq!(page.vertices.last().unwrap()[0], CHUNK_SIZE as f32);
        assert_eq!(page.vertices.last().unwrap()[2], CHUNK_SIZE as f32);
        assert!(
            page.vertices
                .iter()
                .all(|vertex| { vertex.iter().all(|value| value.is_finite()) })
        );
    }

    #[test]
    fn page_generation_rejects_coordinates_that_overflow_sample_positions() {
        assert!(generate_page(8941, PageCoord::new(i64::MAX, 0)).is_err());
        assert!(generate_page(8941, PageCoord::new(0, i64::MIN)).is_err());
    }

    #[test]
    fn ground_queries_match_both_triangles_and_reject_outside_coordinates() {
        let mesh = generate(8941);
        for triangle in mesh.indices.as_chunks::<3>().0.iter().take(2) {
            let a = mesh.vertices[triangle[0] as usize];
            let b = mesh.vertices[triangle[1] as usize];
            let c = mesh.vertices[triangle[2] as usize];
            let center = |axis: usize| (a[axis] + b[axis] + c[axis]) / 3.0;
            let y = ground_at(8941, center(0), center(2)).unwrap();
            assert!((y - center(1)).abs() < 0.001);
        }
        assert_eq!(
            ground_at(8941, 256.0, 256.0),
            Some(height(8941, 256.0, 256.0))
        );
        assert_eq!(ground_at(8941, 256.01, 0.0), None);
        assert_eq!(ground_at(8941, f32::NAN, 0.0), None);
    }

    #[test]
    fn seed_controls_the_heightfield() {
        let first = generate(8941);
        let repeated = generate(8941);
        let different = generate(8942);
        assert_eq!(first.vertices, repeated.vertices);
        assert_eq!(first.indices, repeated.indices);
        assert_ne!(first.vertices, different.vertices);
    }

    #[test]
    fn mesh_has_valid_indices_and_matching_chunk_edges() {
        let mesh = generate(8941);
        assert_eq!(mesh.vertices.len(), 278_784);
        assert_eq!(mesh.chunks.last().unwrap().indices.end, 1_572_864);
        assert!(
            mesh.indices
                .iter()
                .all(|&index| (index as usize) < mesh.vertices.len())
        );
        let stride = SAMPLES_PER_SIDE as usize;
        let chunk = VERTICES_PER_CHUNK as usize;
        let per_side = CHUNKS_PER_SIDE as usize;
        assert_eq!(mesh.chunks.len(), per_side * per_side);
        let indices_per_chunk = CHUNK_SIZE * CHUNK_SIZE * 6;
        for (number, bounds) in mesh.chunks.iter().enumerate() {
            let start = number as u32 * indices_per_chunk;
            assert_eq!(bounds.indices, start..start + indices_per_chunk);
            for &index in &mesh.indices[bounds.indices.start as usize..bounds.indices.end as usize]
            {
                let vertex = mesh.vertices[index as usize];
                assert!(
                    (0..3)
                        .all(|axis| (bounds.min[axis]..=bounds.max[axis]).contains(&vertex[axis]))
                );
            }
        }
        for z in 0..per_side {
            for x in 0..per_side {
                let base = (z * per_side + x) * chunk;
                if x + 1 < per_side {
                    for row in 0..stride {
                        let end = base + row * stride + stride - 1;
                        assert_eq!(
                            mesh.vertices[end],
                            mesh.vertices[base + chunk + row * stride]
                        );
                    }
                }
                if z + 1 < per_side {
                    let next = base + per_side * chunk;
                    assert_eq!(
                        &mesh.vertices[base + chunk - stride..base + chunk],
                        &mesh.vertices[next..next + stride]
                    );
                }
            }
        }
    }
}
