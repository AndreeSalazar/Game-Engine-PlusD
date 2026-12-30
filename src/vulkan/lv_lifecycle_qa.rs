//! Explicit hardware QA for a single synthetic fixture. Never enabled in gameplay.
use plusd_vulkan::{Present, TerrainView};
use std::{error::Error, path::PathBuf};

pub(crate) const FRAMES: u32 = 108;
const PHASE: u32 = 12;
const WALL: usize = 1;

pub(crate) struct Lifecycle {
    output: PathBuf,
    applied: Option<u32>,
}

impl Lifecycle {
    pub(crate) fn from_env(title: &str, frames: u32) -> Result<Option<Self>, Box<dyn Error>> {
        let Some(output) = std::env::var_os("PLUSD_LV_LIFECYCLE_QA") else {
            return Ok(None);
        };
        let output = PathBuf::from(output);
        if title != "QA-LV-Multi-Closed"
            || frames != FRAMES
            || !matches!(
                std::env::var("PLUSD_VECTOR_LANTERN").as_deref(),
                Ok("9" | "11" | "12")
            )
            || std::env::var_os("PLUSD_VECTOR_GPU_READBACK").is_none()
            || std::env::var_os("PLUSD_VK_ENTRADA_FIJA").is_none()
            || !output.is_dir()
            || output.read_dir()?.next().is_some()
        {
            return Err("LV lifecycle QA requires the explicit fixture, 108 frames, mode 9/11/12, fixed input, readback and an empty output directory".into());
        }
        Ok(Some(Self {
            output,
            applied: None,
        }))
    }

    pub(crate) fn prepare<W>(
        &mut self,
        present: &mut Present<W>,
        frame: u32,
        view: &mut TerrainView,
    ) -> Result<Option<PathBuf>, Box<dyn Error>> {
        present.set_validation_frame(Some(frame));
        let phase = frame / PHASE;
        if self.applied != Some(phase) {
            match phase {
                0 => {
                    if present.world_layer_indices(WALL) != Some(36)
                        || present.world_layer_indices(0) != Some(42768)
                    {
                        return Err("LV lifecycle QA incorrect geometry".into());
                    }
                }
                1 => present.set_world_layer_visible(WALL, false)?,
                2 => present.set_world_layer_visible(WALL, true)?,
                3 => present.set_world_layer_index_window(WALL, 0, 33)?,
                4 => present.release_world_layer(WALL)?,
                5 => {
                    let (v, i) = wall();
                    present.load_world_layer(WALL, &v, &i)?;
                }
                6 => {
                    let (v, i) = wall();
                    present.load_world_layer(WALL, &v, &i[..33])?;
                }
                7 => {
                    present.release_world_layer(WALL)?;
                    let (v, i) = wall();
                    present.load_world_layer(WALL, &v, &i)?;
                }
                8 => {}
                _ => return Err("LV lifecycle QA frame out of range".into()),
            }
            self.applied = Some(phase);
        }
        // The first seven phases have EXACTLY the same camera. The last two
        // continuously move it laterally and through the source's depth.
        if phase == 7 {
            view.basis[0][0] = 5.8 * (frame % PHASE) as f32 / 11.;
        } else if phase == 8 {
            let t = (frame % PHASE) as f32 / 11.;
            view.basis[0][0] = 5.8 * (1. - t);
            view.basis[0][2] = -2. + 6.8 * t;
        }
        Ok(checkpoint(frame).then(|| self.output.join(format!("frame-{frame:03}.png"))))
    }

    pub(crate) fn report<W>(&self, present: &Present<W>, frame: u32) -> Result<(), Box<dyn Error>> {
        if checkpoint(frame) {
            eprintln!(
                "LV-CYCLE QA frame={frame} phase={} seconds={:.9}",
                frame / PHASE,
                frame as f32 / 60.0
            );
            present.report_vector_gpu()?;
        }
        Ok(())
    }
}

fn checkpoint(frame: u32) -> bool {
    matches!(frame % PHASE, 0 | 11)
}

// Exact world-space box from lv_optical_fixture.py, including normals and paint.
fn wall() -> (Vec<[f32; 10]>, Vec<u32>) {
    let lo = [-2.4, -0.5, 3.5];
    let hi = [2.4, 3., 4.];
    let mut v = Vec::with_capacity(24);
    let mut ix = Vec::with_capacity(36);
    for axis in 0..3 {
        let u = (axis + 1) % 3;
        let w = (axis + 2) % 3;
        for side in 0..2 {
            let a = side << axis;
            let b = a | 1 << u;
            let c = b | 1 << w;
            let d = a | 1 << w;
            let ids = if side == 1 {
                [a, b, c, d]
            } else {
                [a, d, c, b]
            };
            let base = v.len() as u32;
            for id in ids {
                let p: [f32; 3] =
                    std::array::from_fn(|j| if id & (1 << j) == 0 { lo[j] } else { hi[j] });
                let mut n = [0.; 3];
                n[axis] = if side == 1 { 1. } else { -1. };
                v.push([p[0], p[1], p[2], n[0], n[1], n[2], 9., 0.37, 0.42, 0.48]);
            }
            ix.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
        }
    }
    (v, ix)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixture_wall_is_exact_and_closed() {
        let (v, i) = wall();
        assert_eq!(v.len(), 24);
        assert_eq!(i.len(), 36);
        assert!(plusd_vulkan::vector_occlusion::SolidBox::certify(&v, &i).is_some());
        assert!(plusd_vulkan::vector_occlusion::SolidBox::certify(&v, &i[..33]).is_none());
        assert_eq!((0..FRAMES).filter(|&x| checkpoint(x)).count(), 18);
    }
}
