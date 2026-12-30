//! Explicit temporal QA: static authored CINE fixture, deterministic lateral motion and cuts.
use plusd_vulkan::{Present, SmokeTrail, TerrainView};
use std::cell::Cell;
use std::{error::Error, path::PathBuf};

pub(crate) const FRAMES: u32 = 36;
const TITLE: &str = "CINE offscreen emission and occlusion test";
const EVENT_TITLE: &str = "CINE temporal light smoke test";
pub(crate) struct TemporalQa {
    output: PathBuf,
    events: bool,
    cold: bool,
    last_light: Cell<Option<bool>>,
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
        let events = title == EVENT_TITLE;
        let cold = std::env::var("PLUSD_CINE_EVENT_COLD").as_deref() == Ok("1");
        if (title != TITLE && !events)
            || (cold && !events)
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
                "PLUSD_SMOKE_TRAIL",
            ]
            .iter()
            .any(|k| std::env::var_os(k).is_some())
            || !output.is_dir()
            || output.read_dir()?.next().is_some()
        {
            return Err("CINE temporal QA requires authored fixture, 36 frames, fixed input, validation and empty output directory; no overlapping capture or profiling".into());
        }
        Ok(Some(Self {
            output,
            events,
            cold,
            last_light: Cell::new(None),
        }))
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
        if self.events {
            self.prepare_events(present, frame)?;
        } else {
            let base = view.basis[0];
            let right = view.basis[1];
            let distance = offset(frame);
            view.basis[0] = std::array::from_fn(|i| base[i] + right[i] * distance);
            eprintln!(
                "CINE_TEMPORAL_QA frame={frame} step={} offset={distance:.5}",
                step(frame)
            );
        }
        let file = self.output.join(format!("frame-{frame:03}.png"));
        // OutOfDate may retry; successful frame files must never be overwritten.
        if file.exists() {
            return Err("CINE temporal QA capture already exists".into());
        }
        Ok(Some(file))
    }

    fn prepare_events<W>(
        &self,
        present: &mut Present<W>,
        frame: u32,
    ) -> Result<(), Box<dyn Error>> {
        let state = event(frame);
        // Daylight and local emitter are orthogonal transitions. The cold
        // reference explicitly discards old color via the existing light setter;
        // normal replay only calls it when the local emitter actually changes.
        let sun: [u32; 5] = if state.day {
            [
                0x03008080,
                0x00a6b3ff,
                0x12595040,
                0.65_f32.to_bits(),
                0.0_f32.to_bits(),
            ]
        } else {
            [
                0x0380ff80,
                0x00b39966,
                0x030d0f16,
                0.01_f32.to_bits(),
                0.0_f32.to_bits(),
            ]
        };
        present.set_daylight(sun);
        if self.cold || self.last_light.get() != Some(state.light) {
            let color = if state.light {
                [1.0, 0.18, 0.05, 250.0]
            } else {
                [0.08, 0.35, 1.0, 90.0]
            };
            present
                .set_adaptive_local_lights(&[[[0.2, 1.5, 0.1, 6.0], color]], &[[[0.0; 4]; 2]])?;
            self.last_light.set(Some(state.light));
        }
        let smoke = state.smoke.map(|time| SmokeTrail {
            origin: [0.7, 0.55, -0.15],
            radius: 0.68,
            seconds: time,
            strength: 0.95,
            probe_lighting: true,
        });
        present.set_smoke_trail(smoke)?;
        eprintln!(
            "CINE_EVENT_QA frame={frame} light={} day={} smoke={} cold={}",
            state.light,
            state.day,
            state.smoke.unwrap_or(-1.0),
            self.cold
        );
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Event {
    light: bool,
    day: bool,
    smoke: Option<f32>,
}
fn event(frame: u32) -> Event {
    let (light, day, smoke) = match frame / 4 {
        0 => (false, false, None),
        1 => (true, false, None),
        2 => (true, false, Some(0.8)),
        3 => (true, false, Some(2.2)),
        4 => (true, false, None),
        5 => (true, true, None),
        6 => (true, true, Some(0.8)),
        7 | 8 => (false, false, None),
        _ => unreachable!("bounded QA"),
    };
    Event { light, day, smoke }
}
#[test]
fn event_protocol_separates_smoke_local_and_day_transitions() {
    assert_eq!(event(0), event(28));
    assert_eq!(event(1), event(35));
    assert_eq!(event(4), event(16));
    assert_ne!(event(4).light, event(0).light);
    assert_eq!(event(8).light, event(16).light);
    assert_eq!(event(8).day, event(12).day);
    assert_ne!(event(8).smoke, event(12).smoke);
    assert_ne!(event(16).day, event(20).day);
    assert_eq!(event(16).light, event(20).light);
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
