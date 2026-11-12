use std::error::Error;

use plusd_animation::Matrix;
use plusd_render::{ModelId, RASTER_PROJECTION, Renderer};
use plusd_window::Window;

use crate::{model_asset::StaticProp, project::ProjectTree};

pub struct TreeAsset {
    near: StaticProp,
    far: StaticProp,
    origin: [f32; 3],
    lod_pixels: f32,
}

pub struct Tree {
    near: ModelId,
    far: ModelId,
    origin: [f32; 3],
    height: f32,
    lod_pixels: f32,
    impostor: Option<bool>,
    previous_eye: Option<[f32; 3]>,
}

impl TreeAsset {
    pub fn load(tree: &ProjectTree, seed: u32) -> Result<Self, Box<dyn Error>> {
        let [x, z] = tree.position;
        let y = plusd_terrain::ground_at(seed, x, z).ok_or("tree is outside the valley")?;
        let origin = [x, y, z];
        Ok(Self {
            near: StaticProp::load(Some(&tree.near), &[], origin)?,
            far: StaticProp::load(Some(&tree.far), &[], origin)?,
            origin,
            lod_pixels: tree.lod_pixels,
        })
    }

    pub fn submit(self, gpu: &mut Renderer<Window>) -> Result<Tree, Box<dyn Error>> {
        let height = self.near.height();
        if height <= 0.0 {
            return Err("tree mesh must extend above its origin".into());
        }
        let near = self.near.submit_with_id(gpu)?;
        let far = self.far.submit_with_id(gpu)?;
        Ok(Tree {
            near,
            far,
            origin: self.origin,
            height,
            lod_pixels: self.lod_pixels,
            impostor: None,
            previous_eye: None,
        })
    }
}

impl Tree {
    pub fn update(
        &mut self,
        gpu: &mut Renderer<Window>,
        eye: [f32; 3],
        viewport_height: u32,
    ) -> Result<(), Box<dyn Error>> {
        let [dx, dy, dz] = core::array::from_fn(|axis| eye[axis] - self.origin[axis]);
        let distance = dx.hypot(dz).hypot(dy - self.height * 0.5);
        let pixels =
            self.height * RASTER_PROJECTION[0] * viewport_height as f32 * 0.5 / distance.max(0.1);
        let impostor = use_impostor(pixels, self.lod_pixels, self.impostor);
        if self.impostor != Some(impostor) {
            gpu.set_model_visible(self.near, !impostor)?;
            gpu.set_model_visible(self.far, impostor)?;
            eprintln!(
                "Game PlusD tree LOD: {} ({pixels:.1} px)",
                if impostor { "impostor" } else { "mesh" }
            );
            self.impostor = Some(impostor);
        }
        if impostor && self.previous_eye != Some(eye) {
            let angle = dx.atan2(dz);
            let (sin, cos) = angle.sin_cos();
            let pose: Matrix = [
                [cos, 0.0, -sin, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [sin, 0.0, cos, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ];
            gpu.set_model_pose(self.far, &[pose], self.origin)?;
            self.previous_eye = Some(eye);
        }
        Ok(())
    }
}

fn use_impostor(pixels: f32, threshold: f32, previous: Option<bool>) -> bool {
    let boundary = match previous {
        Some(true) => threshold * 1.10,
        Some(false) => threshold * 0.90,
        None => threshold,
    };
    pixels < boundary
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn impostor_hysteresis_stabilizes_small_camera_movements() {
        assert!(!use_impostor(300.0, 90.0, None));
        assert!(use_impostor(30.0, 90.0, Some(false)));
        assert!(use_impostor(95.0, 90.0, Some(true)));
        assert!(!use_impostor(85.0, 90.0, Some(false)));
        assert!(!use_impostor(30.0, 0.0, Some(true)));
    }
}
