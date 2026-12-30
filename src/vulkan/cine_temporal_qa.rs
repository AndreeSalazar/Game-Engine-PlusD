//! Explicit temporal QA: static authored CINE fixture, deterministic lateral motion and cuts.
use plusd_vulkan::{Present, TerrainView};
use std::{error::Error, path::PathBuf};

pub(crate) const FRAMES: u32 = 36;
const TITLE: &str = "CINE offscreen emission and occlusion test";
pub(crate) struct TemporalQa {
    output: PathBuf,
}
fn step(frame: u32) -> i32 {
    match frame {
        0..=3 => 0,
        4..=11 => (frame - 3) as i32,
        12..=15 => 8,
        16..=19 => 84,
        20..=23 => 8,
        24..=31 => (31 - frame) as i32,
        _ => 0,
    }
}
fn offset(frame: u32) -> f32 {
    step(frame) as f32 * 0.03
}
impl TemporalQa {
    pub(crate) fn from_env(title: &str, frames: u32) -> Result<Option<Self>, Box<dyn Error>> {
        let Some(output) = std::env::var_os("PLUSD_CINE_TEMPORAL_QA") else {
            return Ok(None);
        };
        let output = PathBuf::from(output);
        if title != TITLE
            || frames != FRAMES
            || std::env::var_os("PLUSD_VK_ENTRADA_FIJA").is_none()
            || std::env::var_os("PLUSD_VK_VALIDATION").is_none()
            || std::env::var("PLUSD_CINE_EMISSION").as_deref() != Ok("4")
            || std::env::var("PLUSD_CINE_INDIRECT").as_deref() != Ok("3")
            || [
                "PLUSD_UNCAPPED_EXAM",
                "PLUSD_GPU_TIMINGS",
                "PLUSD_VK_CAPTURA_PNG",
                "PLUSD_VK_SECUENCIA",
                "PLUSD_LV_LIFECYCLE_QA",
            ]
            .iter()
            .any(|k| std::env::var_os(k).is_some())
            || !output.is_dir()
            || output.read_dir()?.next().is_some()
        {
            return Err("CINE temporal QA requires authored fixture, 36 frames, fixed input, validation and empty output directory; no overlapping capture or profiling".into());
        }
        Ok(Some(Self { output }))
    }
    pub(crate) fn prepare<W>(
        &self,
        present: &mut Present<W>,
        frame: u32,
        view: &mut TerrainView,
    ) -> Result<Option<PathBuf>, Box<dyn Error>> {
        if frame >= FRAMES {
            return Err("CINE temporal QA frame out of range".into());
        }
        // Isolate camera motion: same shader time and same static authored group.
        present.set_validation_frame(Some(0));
        let base = view.basis[0];
        let right = view.basis[1];
        let distance = offset(frame);
        view.basis[0] = std::array::from_fn(|i| base[i] + right[i] * distance);
        eprintln!(
            "CINE_TEMPORAL_QA frame={frame} step={} offset={distance:.5}",
            step(frame)
        );
        let file = self.output.join(format!("frame-{frame:03}.png"));
        // OutOfDate may retry; successful frame files must never be overwritten.
        if file.exists() {
            return Err("CINE temporal QA capture already exists".into());
        }
        Ok(Some(file))
    }
}
#[test]
fn deterministic_same_pose_and_cuts() {
    assert_eq!(step(0), step(35));
    for f in 4..=10 {
        assert_eq!(offset(f).to_bits(), offset(34 - f).to_bits());
    }
    assert_eq!(offset(12).to_bits(), offset(20).to_bits());
    assert!(offset(16) - offset(15) > 2.0);
    assert!(offset(19) - offset(20) > 2.0);
}
