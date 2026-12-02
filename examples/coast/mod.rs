use plusd_vulkan::Present;
use plusd_window::Window;
use serde::Deserialize;
use std::{error::Error, fs::File, io::Read, path::Path};

const N: usize = 65;

#[derive(Deserialize)]
pub struct Coast {
    origin: [f32; 2],
    step: [f32; 2],
    heights: Vec<f32>,
    water: [f32; 5],
    #[serde(default)]
    props: Option<Props>,
}

#[derive(Deserialize)]
struct Props {
    source: String,
    vertices: Vec<[f32; 9]>,
    indices: Vec<u32>,
    placements: Vec<[f32; 3]>,
}

impl Coast {
    pub fn load(path: &Path) -> Result<Self, Box<dyn Error>> {
        let mut bytes = Vec::new();
        File::open(path)?.take(8388609).read_to_end(&mut bytes)?;
        if bytes.len() > 8388608 {
            return Err("sector demasiado grande".into());
        }
        let coast: Self = serde_json::from_slice(&bytes)?;
        let [x, z, xx, zz, _] = coast.water;
        if coast.heights.len() != N * N
            || coast.step.iter().any(|s| !(0.1..=64.0).contains(s))
            || coast
                .heights
                .iter()
                .chain(&coast.water)
                .chain(&coast.origin)
                .any(|n| !n.is_finite())
            || x >= xx
            || z >= zz
        {
            return Err("sector inválido".into());
        }
        Ok(coast)
    }

    pub fn ground(&self, [x, z]: [f32; 2]) -> f32 {
        let coord = |v: f32, s: f32| (32.0 + v / s).clamp(0.0, 64.0);
        let x = coord(x, self.step[0]);
        let z = coord(z, self.step[1]);
        let col = (x as usize).min(63);
        let row = (z as usize).min(63);
        let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let i = row * N + col;
        let top = mix(self.heights[i], self.heights[i + 1], x - col as f32);
        let bottom = mix(self.heights[i + N], self.heights[i + N + 1], x - col as f32);
        mix(top, bottom, z - row as f32)
    }

    pub fn eye_height(&self, xz: [f32; 2]) -> f32 {
        let [x, z, xx, zz, level] = self.water;
        let ground = self.ground(xz);
        if (x..=xx).contains(&xz[0]) && (z..=zz).contains(&xz[1]) {
            ground.max(level)
        } else {
            ground
        }
    }

    pub fn half_extent(&self, axis: usize) -> f32 {
        32.0 * self.step[axis]
    }

    pub fn upload(&self, present: &mut Present<Window>) -> Result<(), Box<dyn Error>> {
        let mut vertices = Vec::with_capacity(N * N + 4);
        let mut indices = Vec::with_capacity(64 * 64 * 6 + 6);
        for row in 0..N {
            for col in 0..N {
                let x = (col as f32 - 32.0) * self.step[0];
                let z = (row as f32 - 32.0) * self.step[1];
                let h = |r, c| self.heights[r * N + c];
                let l = col.saturating_sub(1);
                let r = (col + 1).min(N - 1);
                let t = row.saturating_sub(1);
                let b = (row + 1).min(N - 1);
                let nx = (h(row, l) - h(row, r)) / ((r - l) as f32 * self.step[0]);
                let nz = (h(t, col) - h(b, col)) / ((b - t) as f32 * self.step[1]);
                vertices.push([x, h(row, col), z, nx, 1.0, nz, 0.0]);
                if row + 1 < N && col + 1 < N {
                    let i = (row * N + col) as u32;
                    let j = i + N as u32;
                    indices.extend([i, j, i + 1, i + 1, j, j + 1]);
                }
            }
        }
        let [x, z, xx, zz, y] = self.water;
        // Sample the recovered bed across the water rectangle, limiting upload size per sector.
        let columns = ((xx - x) / 2.0).ceil().clamp(1.0, 128.0) as u32;
        let rows = ((zz - z) / 2.0).ceil().clamp(1.0, 128.0) as u32;
        let first = vertices.len() as u32;
        for row in 0..=rows {
            for col in 0..=columns {
                let px = x + (xx - x) * (col as f32 / columns as f32);
                let pz = z + (zz - z) * (row as f32 / rows as f32);
                let depth = y - self.ground([px, pz]);
                // The surface payload is a normal on land and bed depth in Y on water.
                vertices.push([px, y, pz, 0.0, depth, 0.0, 1.0]);
                if row < rows && col < columns {
                    let i = first + row * (columns + 1) + col;
                    let j = i + columns + 1;
                    indices.extend([i, j, i + 1, i + 1, j, j + 1]);
                }
            }
        }
        let water_triangles = rows * columns * 2;
        // Full-screen triangle at the far plane, drawn after opaque geometry.
        let sky = vertices.len() as u32;
        for [x, y] in [[-1.0, -1.0], [3.0, -1.0], [-1.0, 3.0]] {
            vertices.push([x, y, 0.0, 0.0, 1.0, 0.0, 2.0]);
        }
        indices.extend([sky, sky + 1, sky + 2]);
        if let Some(props) = &self.props {
            if props.indices.is_empty()
                || !props.indices.len().is_multiple_of(3)
                || props
                    .indices
                    .iter()
                    .any(|&i| i as usize >= props.vertices.len())
                || props.placements.len() > 32
                || props.vertices.len().saturating_mul(props.placements.len()) > 1_000_000
                || props.indices.len().saturating_mul(props.placements.len()) > 3_000_000
            {
                return Err("malla de objetos inválida".into());
            }
            let mut colored =
                Vec::with_capacity(vertices.len() + props.vertices.len() * props.placements.len());
            colored.extend(
                vertices
                    .into_iter()
                    .map(|[x, y, z, nx, ny, nz, m]| [x, y, z, nx, ny, nz, m, 1.0, 1.0, 1.0]),
            );
            for &[px, py, pz] in &props.placements {
                let base = colored.len() as u32;
                colored.extend(
                    props
                        .vertices
                        .iter()
                        .map(|&[x, y, z, nx, ny, nz, r, g, b]| {
                            [px + x, py + y, pz + z, nx, ny, nz, 3.0, r, g, b]
                        }),
                );
                indices.extend(props.indices.iter().map(|i| base + i));
            }
            present.set_colored_surface_mesh(&colored, &indices)?;
            eprintln!(
                "Costa ash: {} · {} colocaciones · {} triángulos por objeto",
                props.source,
                props.placements.len(),
                props.indices.len() / 3
            );
        } else {
            present.set_surface_mesh(&vertices, &indices)?;
        }
        eprintln!(
            "Costa ash: origen {:?}, 8192 triángulos PAMH y {water_triangles} de agua a {y} m",
            self.origin
        );
        Ok(())
    }
}
