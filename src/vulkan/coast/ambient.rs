//! Authored ambient clips: bounded samples, world-clock phase, resident index windows.
use plusd_lvc::{
    priority::Camera,
    temporal::{Cadence, fast_view, reflected_cadence},
};
use serde::Deserialize;

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct TemporalContract {
    bounds3: [[f32; 3]; 2],
    max_step_m: f64,
}
impl TemporalContract {
    fn valid(&self) -> bool {
        self.max_step_m.is_finite()
            && (0.0..=10.).contains(&self.max_step_m)
            && (0..3).all(|i| {
                self.bounds3[0][i].is_finite()
                    && self.bounds3[1][i].is_finite()
                    && self.bounds3[0][i] <= self.bounds3[1][i]
            })
    }
}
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
    #[serde(default)]
    temporal: Option<TemporalContract>,
    #[serde(skip)]
    last_view: Option<(Camera, f64)>,
    #[serde(skip)]
    last_mode: Option<Cadence>,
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
            && self.temporal.as_ref().is_none_or(TemporalContract::valid)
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
    /// Prove the complete motion envelope and adjacent indexed corner
    /// displacement. Reject material, normal, or UV changes: those require
    /// native cadence, even if geometry barely moves.
    pub(super) fn validate_temporal(&self, mesh: &super::Props) -> bool {
        let Some(t) = &self.temporal else { return true };
        if !t.valid() || !self.matches(mesh.indices.len()) {
            return false;
        }
        if mesh
            .vertices
            .iter()
            .any(|v| (0..3).any(|i| v[i] < t.bounds3[0][i] || v[i] > t.bounds3[1][i]))
        {
            return false;
        }
        let n = self.indices_per_frame as usize;
        for frame in 0..self.frames as usize {
            let next = (frame + 1) % self.frames as usize;
            if next == 0 && self.ping_pong {
                continue;
            }
            for (&a, &b) in mesh.indices[frame * n..(frame + 1) * n]
                .iter()
                .zip(&mesh.indices[next * n..(next + 1) * n])
            {
                let (Some(a1), Some(b1)) =
                    (mesh.vertices.get(a as usize), mesh.vertices.get(b as usize))
                else {
                    return false;
                };
                if a1[3..] != b1[3..]
                    || mesh
                        .material_uv
                        .as_ref()
                        .is_some_and(|uv| uv.get(a as usize) != uv.get(b as usize))
                {
                    return false;
                }
                let distance = (0..3)
                    .map(|i| (f64::from(a1[i]) - f64::from(b1[i])).powi(2))
                    .sum::<f64>()
                    .sqrt();
                if !distance.is_finite() || distance > t.max_step_m {
                    return false;
                }
            }
        }
        true
    }

    pub(super) fn reset_temporal(&mut self) {
        self.last_view = None;
        self.last_mode = None;
    }

    pub(super) fn visual_window(
        &mut self,
        seconds: f64,
        camera: Option<Camera>,
        forecast: [f64; 2],
        reflection_level: Option<f64>,
    ) -> (u32, u32, Option<Cadence>) {
        let (base, count) = self.window(seconds);
        let Some(t) = &self.temporal else {
            return (base, count, None);
        };
        let mode = if let Some(c) = camera {
            let (old, dt) = self
                .last_view
                .map_or((None, 0.), |(v, at)| (Some(v), seconds - at));
            self.last_view = Some((c, seconds));
            reflected_cadence(
                c,
                t.bounds3,
                t.max_step_m,
                fast_view(old, c, dt, forecast[0].hypot(forecast[1])),
                forecast,
                reflection_level,
            )
        } else {
            self.last_view = None;
            Cadence::Native
        };
        let changed = (self.last_mode != Some(mode)).then_some(mode);
        self.last_mode = Some(mode);
        (mode.sample(base / count) * count, count, changed)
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
            temporal: None,
            last_view: None,
            last_mode: None,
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
    #[test]
    fn temporal_contract_checks_actual_corners_and_attributes() {
        let mut c = clip();
        c.temporal = Some(TemporalContract {
            bounds3: [[-1., -1., -1.], [1., 1., 1.]],
            max_step_m: 0.15,
        });
        let mut mesh = super::super::Props {
            source: String::new(),
            vertices: vec![[0., 0., 0., 0., 1., 0., 0.5, 0.5, 0.5]; 3],
            indices: vec![0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2],
            placements: vec![],
            material_uv: None,
            color_atlas: None,
            surface_atlas: None,
        };
        mesh.vertices[1][0] = 0.1;
        mesh.vertices[2][0] = 0.2;
        assert!(c.validate_temporal(&mesh));
        mesh.vertices[2][0] = 0.4;
        assert!(!c.validate_temporal(&mesh));
        mesh.vertices[2][0] = 0.2;
        mesh.vertices[1][6] = 0.6;
        assert!(!c.validate_temporal(&mesh));
        mesh.vertices[1][6] = 0.5;
        c.ping_pong = false;
        assert!(!c.validate_temporal(&mesh));
    }
    #[test]
    fn temporal_window_returns_to_native_without_accumulated_phase() {
        let mut c = clip();
        c.temporal = Some(TemporalContract {
            bounds3: [[-1., 0., -81.], [1., 2., -79.]],
            max_step_m: 0.01,
        });
        let camera = Camera {
            basis: [[0.; 3], [1., 0., 0.], [0., 1., 0.], [0., 0., -1.]],
            focal: 1.,
            width: 1280,
            height: 720,
        };
        assert_eq!(
            c.visual_window(0.99, Some(camera), [0.; 2], None).2,
            Some(Cadence::Native)
        );
        assert_eq!(
            c.visual_window(1.01, Some(camera), [0.; 2], None).2,
            Some(Cadence::Quarter)
        );
        let mut fast = camera;
        fast.basis[0][0] = 1.;
        let (first, _, mode) = c.visual_window(1.03, Some(fast), [0.; 2], None);
        assert_eq!(mode, Some(Cadence::Native));
        assert_eq!(first, c.window(1.03).0);
    }
}
