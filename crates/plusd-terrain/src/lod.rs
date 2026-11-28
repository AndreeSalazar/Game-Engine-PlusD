use alloc::vec::Vec;
use core::ops::Range;

use crate::{CHUNK_SIZE, SAMPLES_PER_SIDE, TerrainMesh, VERTICES_PER_CHUNK};

#[derive(Clone, Debug, PartialEq)]
pub struct Lod {
    pub indices: Range<u32>,
    pub error_meters: f32,
}

type Point = [u32; 2];

fn index([x, z]: Point) -> u32 {
    z * SAMPLES_PER_SIDE + x
}

fn coordinates(index: u32) -> Point {
    [index % SAMPLES_PER_SIDE, index / SAMPLES_PER_SIDE]
}

// Every level retains the full-resolution outer edges. Boundary cells fan from
// their center so additional perimeter vertices cannot create T-junctions.
fn template(step: u32) -> Vec<u32> {
    let mut indices = Vec::new();
    let mut triangle = |a, b, c| indices.extend([index(a), index(b), index(c)]);
    for z in (0..CHUNK_SIZE).step_by(step as usize) {
        for x in (0..CHUNK_SIZE).step_by(step as usize) {
            let corners = [[x, z], [x, z + step], [x + step, z + step], [x + step, z]];
            let edges = [
                x == 0,
                z + step == CHUNK_SIZE,
                x + step == CHUNK_SIZE,
                z == 0,
            ];
            if edges.into_iter().any(|boundary| boundary) {
                let center = [x + step / 2, z + step / 2];
                for (edge, boundary) in edges.into_iter().enumerate() {
                    let a = corners[edge];
                    let b = corners[(edge + 1) % 4];
                    let subdivisions = if boundary { step } else { 1 };
                    let point = |i| {
                        core::array::from_fn(|axis| {
                            (a[axis] * (subdivisions - i) + b[axis] * i) / subdivisions
                        })
                    };
                    for i in 0..subdivisions {
                        triangle(center, point(i), point(i + 1));
                    }
                }
            } else {
                let [a, b, c, d] = corners;
                triangle(a, b, d);
                triangle(d, b, c);
            }
        }
    }
    indices
}

pub(super) fn append(mesh: &mut TerrainMesh) {
    for (level, step) in [2, 4].into_iter().enumerate() {
        let template = template(step);
        let comparisons = comparison_points(&template);
        mesh.indices.reserve(template.len() * mesh.chunks.len());
        for (chunk, bounds) in mesh.chunks.iter_mut().enumerate() {
            let base = chunk as u32 * VERTICES_PER_CHUNK;
            let vertices = &mesh.vertices[base as usize..(base + VERTICES_PER_CHUNK) as usize];
            let error = comparisons
                .iter()
                .map(|sample| sample.error(vertices))
                .fold(0.0, f32::max);
            let start = mesh.indices.len() as u32;
            mesh.indices
                .extend(template.iter().map(|offset| base + offset));
            bounds.lods[level] = Lod {
                indices: start..mesh.indices.len() as u32,
                error_meters: error,
            };
        }
    }
}

struct Sample {
    fine: [(usize, f32); 3],
    coarse: [(usize, f32); 3],
}

impl Sample {
    fn error(&self, vertices: &[[f32; 6]]) -> f32 {
        let y = |weights: &[(usize, f32); 3]| {
            weights
                .iter()
                .map(|&(vertex, weight)| vertices[vertex][1] * weight)
                .sum::<f32>()
        };
        (y(&self.fine) - y(&self.coarse)).abs()
    }
}

// The difference is affine in each overlap of a coarse and fine triangle.
// Its extrema occur at fine vertices or where a coarse edge crosses a fine grid line.
fn comparison_points(indices: &[u32]) -> Vec<Sample> {
    let mut samples = Vec::new();
    for &[a, b, c] in indices.as_chunks::<3>().0 {
        let triangle = [a, b, c].map(coordinates);
        let [a, b, c] = triangle.map(|point| point.map(|value| value as f32));
        let cross = |[x, z]: [f32; 2], [u, v]: [f32; 2]| x * v - z * u;
        let sub = |[x, z]: [f32; 2], [u, v]: [f32; 2]| [x - u, z - v];
        let ab = sub(b, a);
        let ac = sub(c, a);
        let area = cross(ab, ac);
        let mut add = |point: [f32; 2]| {
            let offset = sub(point, a);
            let u = cross(offset, ac) / area;
            let v = cross(ab, offset) / area;
            let weights = [1.0 - u - v, u, v];
            if weights.into_iter().any(|weight| weight < -0.00001) {
                return;
            }
            let [x, z] = point;
            let left = (x as u32).min(CHUNK_SIZE - 1);
            let top = (z as u32).min(CHUNK_SIZE - 1);
            let u = x - left as f32;
            let v = z - top as f32;
            let at = |x, z| index([left + x, top + z]) as usize;
            let fine = if u + v <= 1.0 {
                [(at(0, 0), 1.0 - u - v), (at(1, 0), u), (at(0, 1), v)]
            } else {
                [
                    (at(1, 1), u + v - 1.0),
                    (at(1, 0), 1.0 - v),
                    (at(0, 1), 1.0 - u),
                ]
            };
            samples.push(Sample {
                fine,
                coarse: core::array::from_fn(|i| (index(triangle[i]) as usize, weights[i])),
            });
        };
        let [[xmin, xmax], [zmin, zmax]] = [0, 1].map(|axis| {
            let values = triangle.map(|p| p[axis]);
            [
                values.into_iter().min().unwrap(),
                values.into_iter().max().unwrap(),
            ]
        });
        for z in zmin..=zmax {
            for x in xmin..=xmax {
                add([x as f32, z as f32]);
            }
        }
        for (start, end) in [(a, b), (b, c), (c, a)] {
            let lines = |[x, z]: [f32; 2]| [x, z, x + z];
            for (low, high) in lines(start).into_iter().zip(lines(end)) {
                for line in (low.min(high) as u32 + 1)..high.max(low) as u32 {
                    let t = (line as f32 - low) / (high - low);
                    add(core::array::from_fn(|i| start[i] + t * (end[i] - start[i])));
                }
            }
        }
    }
    samples
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::collections::BTreeMap;

    #[test]
    fn every_level_covers_the_chunk_and_preserves_the_fine_border() {
        for step in [2, 4] {
            let mesh = template(step);
            let mut edges = BTreeMap::new();
            let mut area = 0;
            for &[a, b, c] in mesh.as_chunks::<3>().0 {
                let [a_x, a_z] = coordinates(a).map(|value| value as i32);
                let [b_x, b_z] = coordinates(b).map(|value| value as i32);
                let [c_x, c_z] = coordinates(c).map(|value| value as i32);
                let signed = (c_x - a_x) * (b_z - a_z) - (b_x - a_x) * (c_z - a_z);
                assert!(signed > 0);
                area += signed;
                for (a, b) in [(a, b), (b, c), (c, a)] {
                    *edges.entry((a.min(b), a.max(b))).or_insert(0) += 1;
                }
            }
            assert_eq!(area, 2 * (CHUNK_SIZE * CHUNK_SIZE) as i32);
            let mut border = 0;
            for ((a, b), count) in edges {
                if count == 1 {
                    let [x, z] = coordinates(a);
                    let [u, v] = coordinates(b);
                    assert!(
                        x == u && (x == 0 || x == CHUNK_SIZE) && z.abs_diff(v) == 1
                            || z == v && (z == 0 || z == CHUNK_SIZE) && x.abs_diff(u) == 1
                    );
                    border += 1;
                } else {
                    assert_eq!(count, 2);
                }
            }
            assert_eq!(border, CHUNK_SIZE * 4);
        }
    }
}
