use std::error::Error;

use plusd_render::{ModelData, ModelId, ModelInstance, ModelPart, Renderer};
use plusd_vegetation::Plant;
use plusd_visibility::Frustum;
use plusd_window::Window;

use crate::tree::placement;

pub struct Grass {
    plants: Vec<Plant>,
    visible: Vec<ModelInstance>,
    model: ModelId,
}

impl Grass {
    pub fn new(gpu: &mut Renderer<Window>, plants: Vec<Plant>) -> Result<Self, Box<dyn Error>> {
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        for (yaw, height, bend) in [(0.0_f32, 0.31, 0.10), (1.94, 0.42, 0.12), (4.1, 0.27, 0.13)] {
            let (sin, cos) = yaw.sin_cos();
            let width = 0.04;
            let first = vertices.len() as u32;
            for [side, y, forward] in [
                [-width, -0.02, 0.0],
                [width, -0.02, 0.0],
                [-width * 0.55, height * 0.58, bend * 0.32],
                [width * 0.55, height * 0.58, bend * 0.32],
                [0.0, height, bend],
            ] {
                vertices.push([
                    cos * side - sin * forward,
                    y,
                    sin * side + cos * forward,
                    -sin,
                    0.0,
                    cos,
                ]);
            }
            indices.extend([0, 1, 2, 2, 1, 3, 2, 3, 4].map(|i| i + first));
        }
        let model = gpu.add_model(ModelData {
            vertices: &vertices,
            indices: &indices,
            uvs: &vec![[0.0; 2]; vertices.len()],
            parts: vec![ModelPart {
                node: 0,
                indices: 0..indices.len() as u32,
                color: [0.17, 0.36, 0.045],
                texture: None,
                maps: [None; 4],
                surface: [0.0, 1.0, 0.0, 0.0],
                emissive: [0.0; 3],
                alpha_mask: Some((1.0, 0.0)),
                double_sided: true,
            }],
            textures: &[],
        })?;
        gpu.set_model_casts_shadow(model, false)?;
        Ok(Self {
            plants,
            visible: Vec::new(),
            model,
        })
    }

    pub fn update(
        &mut self,
        gpu: &mut Renderer<Window>,
        frustum: &Frustum,
        eye: [f32; 3],
    ) -> Result<usize, &'static str> {
        self.visible.clear();
        for &plant in &self.plants {
            let [x, y, z] = plant.origin;
            let [dx, dy, dz] = [x - eye[0], y - eye[1], z - eye[2]];
            let distance_squared = dx * dx + dy * dy + dz * dz;
            if distance_squared < 38.0 * 38.0
                && frustum.intersects([x - 0.75, y - 0.1, z - 0.75], [x + 0.75, y + 1.4, z + 0.75])
            {
                let fade = ((distance_squared.sqrt() - 28.0) / 10.0).max(0.0);
                self.visible.push(placement(plant, plant.yaw, fade, 0.84));
            }
        }
        gpu.set_model_instances(self.model, &self.visible)?;
        Ok(self.visible.len())
    }
}
