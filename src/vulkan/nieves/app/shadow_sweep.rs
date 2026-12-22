//! Deterministic, opt-in porch camera sweep; final pose returns to the start.
use super::*;
use std::io::Write as _;
use std::path::{Path, PathBuf};

const STEPS: u32 = 60;
const INTERVAL: u32 = 15;

pub(in super::super) struct ShadowSweep {
    start: Option<u32>,
    final_path: PathBuf,
}

impl ShadowSweep {
    pub(in super::super) fn from_env(options: &Options) -> Result<Option<Self>, AnyError> {
        if std::env::var_os("PLUSD_SHADOW_SWEEP").is_none() {
            return Ok(None);
        }
        if options.practical_shot != Some(refuge_room::PracticalView::Porch) {
            return Err("PLUSD_SHADOW_SWEEP requires --practical-shot porch".into());
        }
        let path = options
            .capture
            .as_ref()
            .ok_or("shadow sweep requires --capture")?;
        let sweep = Self {
            start: None,
            final_path: path.clone(),
        };
        for step in (0..=STEPS).step_by(INTERVAL as usize) {
            if sweep.path(step)?.exists() {
                return Err("shadow sweep needs new capture paths".into());
            }
        }
        Ok(Some(sweep))
    }

    fn path(&self, step: u32) -> Result<PathBuf, AnyError> {
        if step == STEPS {
            return Ok(self.final_path.clone());
        }
        let stem = Path::new(&self.final_path)
            .file_stem()
            .and_then(|v| v.to_str())
            .ok_or("invalid sweep capture path")?;
        Ok(self
            .final_path
            .with_file_name(format!("{stem}-sweep-{step:03}.png")))
    }

    pub(super) fn advance(&mut self, frame: u32) -> f32 {
        let start = *self.start.get_or_insert(frame);
        offset(frame.saturating_sub(start).min(STEPS))
    }

    fn relative(&self, frame: u32) -> Option<u32> {
        self.start.map(|start| frame.saturating_sub(start))
    }

    pub(super) fn capture(&self, frame: u32) -> bool {
        self.relative(frame)
            .is_some_and(|step| step <= STEPS && step.is_multiple_of(INTERVAL))
    }

    pub(super) fn finished(&self, frame: u32) -> bool {
        self.relative(frame) == Some(STEPS)
    }

    pub(super) fn write(&self, frame: u32, [w, h]: [u32; 2], rgba: &[u8]) -> Result<(), AnyError> {
        let step = self.relative(frame).ok_or("sweep not started")?;
        let path = self.path(step)?;
        let file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?;
        let mut writer = std::io::BufWriter::new(file);
        use image::ImageEncoder;
        image::codecs::png::PngEncoder::new(&mut writer).write_image(
            rgba,
            w,
            h,
            image::ExtendedColorType::Rgba8,
        )?;
        writer.flush()?;
        println!(
            "{}",
            json!({"type":"nieves_shadow_sweep_frame","step":step,"offset_m":offset(step),"size":[w,h],"path":path})
        );
        Ok(())
    }

    pub(super) fn report(&self, frame: u32) -> serde_json::Value {
        json!({"type":"nieves_shadow_sweep","steps":self.relative(frame),"amplitude_m":0.6,"captures":STEPS/INTERVAL+1,"end_offset_m":offset(STEPS)})
    }
}

fn offset(step: u32) -> f32 {
    if step.is_multiple_of(STEPS / 2) {
        0.0
    } else {
        0.6 * (std::f32::consts::TAU * step as f32 / STEPS as f32).sin()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closes_loop_with_five_captures_and_continuous_motion() {
        let mut s = ShadowSweep {
            start: None,
            final_path: PathBuf::from("porch.png"),
        };
        assert_eq!(s.advance(123), 0.0);
        let captures = (123..=183)
            .filter(|&frame| s.capture(frame))
            .collect::<Vec<_>>();
        assert_eq!(captures, vec![123, 138, 153, 168, 183]);
        assert_eq!(s.advance(138), 0.6);
        assert_eq!(s.advance(153), 0.0);
        assert_eq!(s.advance(168), -0.6);
        assert_eq!(s.advance(183), 0.0);
        assert!(s.finished(183));
        assert_eq!(s.path(15).unwrap(), PathBuf::from("porch-sweep-015.png"));
        assert_eq!(s.path(60).unwrap(), PathBuf::from("porch.png"));
    }
}
