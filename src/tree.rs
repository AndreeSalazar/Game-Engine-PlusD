use std::error::Error;

use plusd_render::{ModelId, ModelInstance, RASTER_PROJECTION, Renderer};
use plusd_vegetation::{Plant, impostor_weight};
use plusd_visibility::Frustum;
use plusd_window::Window;

use crate::{model_asset::StaticProp, project::ProjectTree};

pub struct TreeAsset {
    near: StaticProp,
    far: StaticProp,
    plants: Vec<Plant>,
    lod_pixels: f32,
}

pub struct Trees {
    near: ModelId,
    far: ModelId,
    plants: Vec<Plant>,
    height: f32,
    radius: f32,
    lod_pixels: f32,
    batches: [Vec<ModelInstance>; 2],
    shadow_batch: Vec<[[f32; 4]; 4]>,
}

impl TreeAsset {
    pub fn load(
        tree: &ProjectTree,
        mut plants: Vec<Plant>,
        seed: u32,
    ) -> Result<Self, Box<dyn Error>> {
        let [x, z] = tree.position;
        let y = plusd_terrain::ground_at(seed, x, z).ok_or("tree is outside the valley")?;
        plants.push(Plant {
            origin: [x, y, z],
            yaw: 0.0,
            scale: 1.0,
        });
        Ok(Self {
            near: StaticProp::load(Some(&tree.near), &[], [0.0; 3])?,
            far: StaticProp::load(Some(&tree.far), &[], [0.0; 3])?,
            plants,
            lod_pixels: tree.lod_pixels,
        })
    }

    pub fn submit(self, gpu: &mut Renderer<Window>) -> Result<Trees, Box<dyn Error>> {
        let height = self.near.height().max(self.far.height());
        if height <= 0.0 {
            return Err("tree mesh must extend above its origin".into());
        }
        let radius = self
            .near
            .horizontal_radius()
            .max(self.far.horizontal_radius());
        let near = self.near.submit_batch(gpu)?;
        let far = self.far.submit_batch(gpu)?;
        gpu.set_model_casts_shadow(far, false)?;
        Ok(Trees {
            near,
            far,
            plants: self.plants,
            height,
            radius,
            lod_pixels: self.lod_pixels,
            batches: [Vec::new(), Vec::new()],
            shadow_batch: Vec::new(),
        })
    }
}

impl Trees {
    pub fn update_shadow(
        &mut self,
        gpu: &mut Renderer<Window>,
        projections: &[[[f32; 4]; 4]],
    ) -> Result<(), &'static str> {
        self.shadow_batch.clear();
        for &plant in &self.plants {
            let [x, y, z] = plant.origin;
            let height = self.height * plant.scale * 0.5;
            let radius = self.radius * plant.scale + 0.4;
            let center = [x, y + height, z];
            let half = [radius, height + 0.5, radius];
            if projections
                .iter()
                .any(|projection| plusd_shadow::intersects(*projection, center, half))
            {
                self.shadow_batch
                    .push(placement(plant, plant.yaw, 0.0, 0.13).transform);
            }
        }
        gpu.set_shadow_instances(self.near, &self.shadow_batch, 0.13)
    }

    pub fn update(
        &mut self,
        gpu: &mut Renderer<Window>,
        frustum: &Frustum,
        eye: [f32; 3],
        viewport_height: u32,
    ) -> Result<[usize; 2], &'static str> {
        let [near, far] = &mut self.batches;
        near.clear();
        far.clear();
        for &plant in &self.plants {
            let [x, y, z] = plant.origin;
            let height = self.height * plant.scale;
            let radius = self.radius * plant.scale + 0.4;
            if !frustum.intersects(
                [x - radius, y - 0.5, z - radius],
                [x + radius, y + height, z + radius],
            ) {
                continue;
            }
            let [dx, dy, dz] = [eye[0] - x, eye[1] - y - height * 0.5, eye[2] - z];
            let distance = dx.hypot(dz).hypot(dy);
            let pixels =
                height * RASTER_PROJECTION[0] * viewport_height as f32 * 0.5 / distance.max(0.1);
            let weight = impostor_weight(pixels, self.lod_pixels);
            if weight < 1.0 {
                near.push(placement(plant, plant.yaw, weight, 0.13));
            }
            if weight > 0.0 {
                far.push(placement(plant, dx.atan2(dz), -weight, 0.0));
            }
        }
        gpu.set_model_instances(self.near, near)?;
        gpu.set_model_instances(self.far, far)?;
        Ok([near.len(), far.len()])
    }
}

pub fn placement(plant: Plant, yaw: f32, fade: f32, wind: f32) -> ModelInstance {
    let (sin, cos) = yaw.sin_cos();
    let s = plant.scale;
    let [x, y, z] = plant.origin;
    ModelInstance {
        transform: [
            [s * cos, 0.0, -s * sin, 0.0],
            [0.0, s, 0.0, 0.0],
            [s * sin, 0.0, s * cos, 0.0],
            [x, y, z, 1.0],
        ],
        fade,
        wind,
    }
}
