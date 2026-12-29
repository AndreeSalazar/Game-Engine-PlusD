//! Authored ambient clips: bounded samples, world-clock phase, resident index windows.
use serde::Deserialize;

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Clip {
    pub frames: u32,
    pub indices_per_frame: u32,
    fps: f64,
    #[serde(default)]
    phase_seconds: f64,
    #[serde(default)]
    hold_seconds: f64,
    #[serde(default)]
    ping_pong: bool,
    pub(super) radius: f32,
    #[serde(skip)]
    pub(super) last: Option<u32>,
}
impl Clip {
    pub(super) fn valid(&self) -> bool {
        (2..=360).contains(&self.frames)
            && self.indices_per_frame > 0
            && self.indices_per_frame.is_multiple_of(3)
            && self
                .indices_per_frame
                .checked_mul(self.frames)
                .is_some_and(|n| n <= 3_000_000)
            && (1.0..=30.0).contains(&self.fps)
            && (0.0..=3600.0).contains(&self.phase_seconds)
            && (0.0..=30.0).contains(&self.hold_seconds)
            && (32.0..=112.0).contains(&self.radius)
    }
    pub(super) fn window(&self, seconds: f64) -> (u32, u32) {
        let duration = f64::from(self.frames - 1) / self.fps;
        let one = duration + self.hold_seconds;
        let t = (seconds + self.phase_seconds).rem_euclid(if self.ping_pong {
            2.0 * one
        } else {
            one + 1.0 / self.fps
        });
        let t = if self.ping_pong && t >= one {
            duration - (t - one).min(duration)
        } else {
            t.min(duration)
        };
        let frame = ((t * self.fps + 1e-7).floor() as u32).min(self.frames - 1);
        (frame * self.indices_per_frame, self.indices_per_frame)
    }
    pub(super) fn matches(&self, count: usize) -> bool {
        self.valid() && self.indices_per_frame as usize * self.frames as usize == count
    }
}
pub(super) fn check_budget(layers: &[super::Layer]) -> Result<(), Box<dyn std::error::Error>> {
    let mut count = 0;
    let mut bytes = 0_u64;
    for layer in layers.iter().filter(|l| l.ambient.is_some()) {
        count += 1;
        bytes = bytes
            .checked_add(std::fs::metadata(&layer.path)?.len())
            .ok_or("ambient byte overflow")?;
        if count > 64 || bytes > 64 * 1024 * 1024 {
            return Err("ambient clip disk budget exceeded".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn clip() -> Clip {
        Clip {
            frames: 3,
            indices_per_frame: 6,
            fps: 2.,
            phase_seconds: 0.,
            hold_seconds: 1.,
            ping_pong: true,
            radius: 96.,
            last: None,
        }
    }
    #[test]
    fn world_clock_has_endpoint_holds_and_no_jump() {
        let c = clip();
        assert_eq!(
            [0., 0.5, 1., 1.9, 2., 2.5, 3., 3.9, 4.].map(|t| c.window(t).0),
            [0, 6, 12, 12, 12, 6, 0, 0, 0]
        );
        assert_eq!(c.window(100.5), c.window(0.5));
    }
    #[test]
    fn rejects_bad_counts_rates_and_overflow() {
        let mut c = clip();
        assert!(c.matches(18));
        assert!(!c.matches(17));
        c.fps = f64::NAN;
        assert!(!c.valid());
        c.fps = 2.;
        c.indices_per_frame = u32::MAX;
        assert!(!c.valid());
    }
    #[test]
    fn phases_independent_and_loop_holds() {
        let mut c = clip();
        c.phase_seconds = 0.5;
        assert_eq!(c.window(0.), (6, 6));
        c.phase_seconds = 0.;
        c.ping_pong = false;
        assert_eq!(c.window(2.), (12, 6));
        assert_eq!(c.window(2.5), (0, 6));
    }
}
