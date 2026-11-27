use std::error::Error;

use plusd_render::{Filter, ModelData, ModelPart, Renderer, TextureData, Wrap};
use plusd_terrain::Terrace;
use plusd_window::Window;

use crate::project::{Grading, PathRect};

const EDGE_WIDTH: f32 = 0.8;

pub fn prepare(seed: u32, grading: &Grading) -> Result<Terrace, &'static str> {
    let terrace = Terrace::new(seed, grading.min, grading.max, grading.feather)
        .ok_or("invalid terrace bounds or transition width")?;
    if grading.paths.len() > 32 {
        return Err("a terrace supports at most 32 path rectangles");
    }
    for (index, path) in grading.paths.iter().enumerate() {
        // Leave the outermost coarse LOD cells available for the slope transition.
        if (0..2).any(|i| {
            path.min[i] >= path.max[i]
                || path.min[i] < grading.min[i] + 5
                || path.max[i] > grading.max[i] - 5
        }) {
            return Err("path must remain five meters inside the terrace");
        }
        if grading.paths[..index]
            .iter()
            .any(|other| (0..2).all(|i| other.min[i] < path.max[i] && path.min[i] < other.max[i]))
        {
            return Err("path rectangles can touch but must not overlap");
        }
    }
    Ok(terrace)
}

pub fn upload_paths(
    gpu: &mut Renderer<Window>,
    grading: &Grading,
    terrace: Terrace,
    snow: bool,
) -> Result<(), Box<dyn Error>> {
    if grading.paths.is_empty() {
        return Ok(());
    }
    let min: [i32; 2] = core::array::from_fn(|i| {
        grading
            .paths
            .iter()
            .map(|rect| rect.min[i])
            .min()
            .unwrap_or(0)
            - 1
    });
    let max: [i32; 2] = core::array::from_fn(|i| {
        grading
            .paths
            .iter()
            .map(|rect| rect.max[i])
            .max()
            .unwrap_or(0)
            + 1
    });
    let [x0, z0] = min.map(|v| v as f32);
    let [x1, z1] = max.map(|v| v as f32);
    let y = terrace.ground_at(x0, z0).ok_or("path is outside terrain")? + 0.04;
    let vertices = [(x0, z0), (x1, z0), (x0, z1), (x1, z1)].map(|(x, z)| [x, y, z, 0.0, 1.0, 0.0]);
    let size = core::array::from_fn(|i| ((max[i] - min[i]) as u32 * 12).min(1024));
    let mut pixels = Vec::with_capacity((size[0] * size[1] * 4) as usize);
    for row in 0..size[1] {
        for col in 0..size[0] {
            let x = x0 + (col as f32 + 0.5) / size[0] as f32 * (x1 - x0);
            let z = z0 + (row as f32 + 0.5) / size[1] as f32 * (z1 - z0);
            let distance = distance_to_paths(&grading.paths, [x, z]);
            let grain = (col.wrapping_mul(0x9e37_79b9) ^ row.wrapping_mul(0x85eb_ca6b))
                .wrapping_mul(0xc2b2_ae35);
            let noise = (grain ^ (grain >> 16)) as u8;
            let shade = noise / 7 + (9.0 * (x * 0.58 + z * 0.37).sin() + 9.0) as u8;
            let alpha = if distance == 0.0 {
                255
            } else {
                let coverage = (1.0 - distance / EDGE_WIDTH).clamp(0.0, 1.0);
                if coverage * 255.0 > f32::from(noise) {
                    255
                } else {
                    0
                }
            };
            let verge = if distance > 0.0 { 13 } else { 0 };
            let base = if snow { [71, 77, 81] } else { [113, 94, 75] };
            pixels.extend(base.map(|value| value + shade - verge));
            pixels.push(alpha);
        }
    }
    let indices = [0, 2, 1, 1, 2, 3];
    let model = gpu.add_model(ModelData {
        vertices: &vertices,
        uvs: &[[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]],
        indices: &indices,
        parts: vec![ModelPart {
            node: 0,
            indices: 0..indices.len() as u32,
            color: [1.0; 3],
            texture: Some(0),
            maps: [None; 4],
            surface: [0.0, 1.0, 0.0, 0.0],
            emissive: [0.0; 3],
            alpha_mask: Some((1.0, 0.5)),
            double_sided: false,
        }],
        textures: &[TextureData {
            size,
            rgba8: &pixels,
            wrap: [Wrap::Clamp; 2],
            min: Filter::Linear,
            mag: Filter::Linear,
        }],
    })?;
    gpu.set_model_casts_shadow(model, false)?;
    Ok(())
}

fn distance_to_paths(paths: &[PathRect], [x, z]: [f32; 2]) -> f32 {
    paths
        .iter()
        .fold(f32::INFINITY, |nearest, rect| {
            let offset = |axis, v: f32| {
                (rect.min[axis] as f32 - v)
                    .max(v - rect.max[axis] as f32)
                    .max(0.0)
            };
            let dx = offset(0, x);
            let dz = offset(1, z);
            nearest.min(dx * dx + dz * dz)
        })
        .sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adjoining_rectangles_have_no_gravel_seam() {
        let paths = [
            PathRect {
                min: [-2, -2],
                max: [0, 2],
            },
            PathRect {
                min: [0, -1],
                max: [3, 1],
            },
        ];
        assert_eq!(distance_to_paths(&paths, [0.0, 0.0]), 0.0);
        assert_eq!(distance_to_paths(&paths, [1.0, 1.5]), 0.5);
    }
}
