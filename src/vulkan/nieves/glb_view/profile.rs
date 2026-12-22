//! Bounded, fixed-camera GLB profile. CPU wall intervals and GPU timestamps
//! are recorded separately; the extra drain frame is not a measured CPU frame.
use super::AnyError;
use serde_json::{Value, json};
use std::{fs::OpenOptions, path::PathBuf, time::Instant};

const WARMUP: u32 = 60;

pub(super) struct Options {
    pub frames: u32,
    pub output: PathBuf,
    pub limit_fps: Option<u32>,
}

pub(super) struct Profile {
    frames: u32,
    presented: u32,
    previous: Option<Instant>,
    gaps: Vec<f64>,
    draw_wall: Vec<f64>,
    gpu: Vec<[f64; 3]>,
}

fn stats(values: &[f64]) -> Value {
    if values.is_empty() {
        return Value::Null;
    }
    let mut sorted = values.to_vec();
    sorted.sort_unstable_by(f64::total_cmp);
    let percentile = |p: usize| sorted[(sorted.len() * p).div_ceil(100) - 1];
    json!({"count":sorted.len(), "p50":percentile(50), "p95":percentile(95),
           "p99":percentile(99), "max":sorted.last(), "mean":sorted.iter().sum::<f64>()/sorted.len() as f64})
}

impl Profile {
    pub(super) fn new(frames: u32) -> Self {
        Self {
            frames,
            presented: 0,
            previous: None,
            gaps: Vec::with_capacity(frames as usize),
            draw_wall: Vec::with_capacity(frames as usize),
            gpu: Vec::with_capacity(frames as usize),
        }
    }

    pub(super) fn presented(
        &mut self,
        now: Instant,
        draw_wall_ms: f64,
        previous_gpu: Option<[f64; 3]>,
    ) -> bool {
        self.presented += 1;
        let gap = self
            .previous
            .replace(now)
            .map(|last| now.duration_since(last).as_secs_f64() * 1000.0);
        if (WARMUP + 1..=WARMUP + self.frames).contains(&self.presented) {
            self.gaps.push(gap.expect("warmup completed"));
            self.draw_wall.push(draw_wall_ms);
        }
        // The timer read on this draw belongs to the immediately preceding frame.
        if (WARMUP + 2..=WARMUP + self.frames + 1).contains(&self.presented)
            && let Some(sample) = previous_gpu
        {
            self.gpu.push(sample);
        }
        self.presented == WARMUP + self.frames + 1
    }

    pub(super) fn write(self, opts: &Options, metadata: Value) -> Result<(), AnyError> {
        if self.gaps.len() != self.frames as usize
            || self.draw_wall.len() != self.frames as usize
            || self.presented != WARMUP + self.frames + 1
        {
            return Err("Perfil GLB incompleto; no se escribió informe".into());
        }
        if !self.gpu.is_empty() && self.gpu.len() != self.frames as usize {
            return Err("Perfil GLB: muestras GPU parciales; no se escribió informe".into());
        }
        let pass = |i: usize| stats(&self.gpu.iter().map(|v| v[i]).collect::<Vec<_>>());
        let gpu_total = stats(
            &self
                .gpu
                .iter()
                .map(|v| v.iter().sum::<f64>())
                .collect::<Vec<_>>(),
        );
        let report = json!({"metadata":metadata, "warmup_frames":WARMUP, "measured_frames":self.frames, "limit_fps":opts.limit_fps,
            "drain_frames":1, "frame_gap_ms":stats(&self.gaps), "draw_call_wall_ms":stats(&self.draw_wall),
            "gpu_pass_total_ms":gpu_total, "gpu_shadow_ms":pass(0), "gpu_scene_ms":pass(1),
            "gpu_compose_ms":pass(2), "trace":{"frame_gap_ms":self.gaps,"draw_wall_ms":self.draw_wall,"gpu_passes_ms":self.gpu}});
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&opts.output)?;
        serde_json::to_writer(file, &report)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn profile_excludes_warmup_and_drains_the_last_gpu_sample() {
        let mut p = Profile::new(60);
        let start = Instant::now();
        for n in 1..=121 {
            let previous_gpu = (n > 1).then_some([1.0, 2.0, 3.0]);
            assert_eq!(
                p.presented(start + Duration::from_millis(n * 10), 7.0, previous_gpu),
                n == 121
            );
        }
        assert_eq!(p.gaps, vec![10.0; 60]);
        assert_eq!(p.draw_wall, vec![7.0; 60]);
        assert_eq!(p.gpu, vec![[1.0, 2.0, 3.0]; 60]);
        assert_eq!(stats(&[5., 1., 3., 2., 4.])["p95"], 5.0);
    }
}
