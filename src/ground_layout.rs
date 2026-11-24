use std::error::Error;

use plusd_render::{Filter, ModelData, ModelPart, Renderer, TextureData, Wrap};
use plusd_terrain::Terrace;
use plusd_window::Window;

use crate::project::Grading;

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
                || path.min[i] < grading.min[i] + 4
                || path.max[i] > grading.max[i] - 4
        }) {
            return Err("path must remain four meters inside the terrace");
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
) -> Result<(), Box<dyn Error>> {
    let mut vertices = Vec::new();
    let mut uvs = Vec::new();
    let mut indices = Vec::new();
    for rect in &grading.paths {
        let [x0, z0] = rect.min.map(|v| v as f32);
        let [x1, z1] = rect.max.map(|v| v as f32);
        let base = vertices.len() as u32;
        for (x, z) in [(x0, z0), (x1, z0), (x0, z1), (x1, z1)] {
            let y = terrace.ground_at(x, z).ok_or("path is outside terrain")? + 0.04;
            vertices.push([x, y, z, 0.0, 1.0, 0.0]);
            uvs.push([x / 2.0, z / 2.0]);
        }
        indices.extend([0, 2, 1, 1, 2, 3].map(|i| base + i));
    }
    if indices.is_empty() {
        return Ok(());
    }
    let pixels: Vec<u8> = (0..128_u32 * 128)
        .flat_map(|i| {
            let hash = (i ^ 0x72d2_ade9).wrapping_mul(0x9e37_79b9);
            let gray = (hash ^ (hash >> 13)) as u8 / 4;
            [106 + gray, 89 + gray, 69 + gray, 255]
        })
        .collect();
    let model = gpu.add_model(ModelData {
        vertices: &vertices,
        uvs: &uvs,
        indices: &indices,
        parts: vec![ModelPart {
            node: 0,
            indices: 0..indices.len() as u32,
            color: [1.0; 3],
            texture: Some(0),
            maps: [None; 4],
            surface: [0.0, 1.0, 0.0, 0.0],
            emissive: [0.0; 3],
            alpha_mask: None,
            double_sided: false,
        }],
        textures: &[TextureData {
            size: [128, 128],
            rgba8: &pixels,
            wrap: [Wrap::Repeat; 2],
            min: Filter::Linear,
            mag: Filter::Linear,
        }],
    })?;
    gpu.set_model_casts_shadow(model, false)?;
    Ok(())
}
