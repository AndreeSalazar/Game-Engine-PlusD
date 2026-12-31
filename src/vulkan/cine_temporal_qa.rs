//! Explicit temporal QA: static authored CINE fixture, deterministic lateral motion and cuts.
use plusd_vulkan::{GlassPane, Present, SmokeTrail, TerrainView};
use std::cell::Cell;
use std::{error::Error, path::PathBuf};

/// Bounded replay capture. Keep the historical quarter-rate cadence for existing studies.
pub(crate) struct Sequence {
    root: PathBuf,
    stride: u32,
}
impl Sequence {
    pub(crate) fn from_env() -> Option<Self> {
        let root = std::env::var_os("PLUSD_VK_SECUENCIA")?.into();
        let full = std::env::var("PLUSD_VK_CADA_CUADRO").as_deref() == Ok("1");
        Some(Self {
            root,
            stride: if full { 1 } else { 4 },
        })
    }
    pub(crate) fn frame(&self, index: u32) -> Option<PathBuf> {
        index.is_multiple_of(self.stride).then(|| {
            self.root
                .join(format!("toma-{:04}.png", index / self.stride))
        })
    }
}

#[test]
fn replay_images_are_contiguous_at_both_rates() {
    for stride in [1, 4] {
        let seq = Sequence {
            root: PathBuf::new(),
            stride,
        };
        let paths: Vec<_> = (0..=2 * stride).filter_map(|i| seq.frame(i)).collect();
        assert_eq!(
            paths,
            ["toma-0000.png", "toma-0001.png", "toma-0002.png"].map(PathBuf::from)
        );
    }
}

pub(crate) const FRAMES: u32 = 36;
const TITLE: &str = "CINE offscreen emission and occlusion test";
const EVENT_TITLE: &str = "CINE temporal light smoke test";
const GLASS_TITLE: &str = "CINE glass cadence test";
const PROXY_24: usize = 9001;
const PROXY_60: usize = 9002;
pub(crate) struct TemporalQa {
    output: PathBuf,
    events: bool,
    glass: bool,
    glass_control: bool,
    smoke_spatial: bool,
    proxies_loaded: Cell<bool>,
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
        let glass = title == GLASS_TITLE;
        let events = title == EVENT_TITLE || glass;
        let glass_control = std::env::var("PLUSD_CINE_GLASS_CONTROL").as_deref() == Ok("1");
        let cold = std::env::var("PLUSD_CINE_EVENT_COLD").as_deref() == Ok("1");
        let smoke_spatial = std::env::var("PLUSD_CINE_GLASS_SMOKE_QA").as_deref() == Ok("1");
        if (title != TITLE && !events)
            || (cold && !events)
            || ((glass_control || smoke_spatial) && !glass)
            || (glass && std::env::var("PLUSD_GLASS_PANE").as_deref() != Ok("1"))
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
            glass,
            glass_control,
            smoke_spatial,
            proxies_loaded: Cell::new(false),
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
            if self.glass {
                self.prepare_glass(present, frame, view)?;
            }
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

    fn prepare_glass<W>(
        &self,
        present: &mut Present<W>,
        frame: u32,
        view: &mut TerrainView,
    ) -> Result<(), Box<dyn Error>> {
        if !self.proxies_loaded.get() {
            for (id, count, y, color) in [
                (PROXY_24, 15, 1.5, [0.08, 0.95, 0.23]),
                (PROXY_60, 36, 2.15, [0.12, 0.55, 1.0]),
            ] {
                let (vertices, indices) = marker_mesh(count, y, color);
                present.load_world_layer(id, &vertices, &indices)?;
            }
            self.proxies_loaded.set(true);
        }
        let pose = pose24(frame);
        present.set_world_layer_animated_window(PROXY_24, pose * 6, 6)?;
        present.set_world_layer_animated_window(PROXY_60, frame * 6, 6)?;
        // Independent camera at every render tick, not a stepped character clock.
        let origin = view.basis[0];
        view.basis[0] =
            std::array::from_fn(|i| origin[i] + view.basis[1][i] * 0.012 * frame as f32);
        let pane_visible = (4..32).contains(&frame) && !self.glass_control;
        present.set_glass_pane(pane_visible.then_some(GlassPane {
            center: [-0.95 + 0.055 * frame as f32, 1.28, 0.42],
            half_size: [0.73, 1.02],
            yaw: 0.32 + 0.012 * frame as f32,
            ior: 1.52,
            thickness: 0.18,
            absorption: [0.65, 0.12, 0.20],
        }))?;
        eprintln!("GLASS_QA frame={frame} pose24={pose} pose60={frame} pane={pane_visible}");
        Ok(())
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
        let placement = spatial_smoke(frame);
        let smoke = state.smoke.map(|time| SmokeTrail {
            origin: if self.smoke_spatial {
                placement.0
            } else {
                [0.7, 0.55, -0.15]
            },
            radius: if self.smoke_spatial { 0.36 } else { 0.68 },
            seconds: time,
            strength: 0.95,
            probe_lighting: true,
        });
        if self.smoke_spatial {
            eprintln!("GLASS_SMOKE_QA frame={frame} placement={}", placement.1);
        }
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

// Explicit synthetic plume centers on both sides of the moving pane. The
// blocker is below the plume; origin and radius leave a generous depth gap.
fn spatial_smoke(frame: u32) -> ([f32; 3], &'static str) {
    let (z, side) = match frame {
        8..=11 => (-0.5, "front"),
        12..=15 | 24..=27 => (1.35, "behind"),
        _ => (0.0, "off"),
    };
    ([-0.95 + 0.055 * frame as f32 + 0.28, 1.55, z], side)
}
#[test]
fn spatial_smoke_fixture_crosses_a_fixed_depth_gap_without_changing_event_clock() {
    for frame in 0..FRAMES {
        let (p, side) = spatial_smoke(frame);
        assert_eq!(event(frame).smoke.is_some(), side != "off");
        match side {
            "front" => assert!(p[2] < 0.42 - 0.8),
            "behind" => assert!(p[2] > 0.42 + 0.8),
            _ => (),
        }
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

fn pose24(frame: u32) -> u32 {
    frame * 24 / 60
}
fn marker_mesh(count: usize, y: f32, color: [f32; 3]) -> (Vec<[f32; 10]>, Vec<u32>) {
    let mut vertices = Vec::with_capacity(count * 4);
    let mut indices = Vec::with_capacity(count * 6);
    for i in 0..count {
        let x = -1.35 + 2.7 * i as f32 / (count - 1) as f32;
        let start = vertices.len() as u32;
        for [dx, dy] in [[-0.15, -0.15], [-0.15, 0.15], [0.15, 0.15], [0.15, -0.15]] {
            vertices.push([
                x + dx,
                y + dy,
                1.7,
                0.,
                0.,
                -1.,
                9.,
                color[0],
                color[1],
                color[2],
            ]);
        }
        indices.extend([start, start + 1, start + 2, start, start + 2, start + 3]);
    }
    (vertices, indices)
}
#[test]
fn independent_cadence_holds_pose_two_or_three_render_ticks() {
    let sequence: Vec<_> = (0..36).map(pose24).collect();
    assert_eq!(&sequence[..8], &[0, 0, 0, 1, 1, 2, 2, 2]);
    assert_eq!(sequence[35], 14);
    for pose in 0..14 {
        assert!((2..=3).contains(&sequence.iter().filter(|&&p| p == pose).count()));
    }
    let (v, i) = marker_mesh(15, 1.5, [0., 1., 0.]);
    assert_eq!(v.len(), 60);
    assert_eq!(i.len(), 90);
    assert!(i.iter().all(|&x| (x as usize) < v.len()));
}
