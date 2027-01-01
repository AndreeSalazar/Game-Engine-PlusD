//! Event timeline for World Life 0.4. Simulation owns emissions; listeners
//! consume them once, with a propagation delay. Visuals never gate sound.
use super::{Debris, STEP_HZ, V, World, sweep};
use plusd_audio::{Clip, MAX_WAV_BYTES, Mixer, Output, Spatial};
use plusd_vulkan::{FractureBurst, WorldBurst};
use serde::Deserialize;
use std::{
    collections::VecDeque,
    error::Error,
    fs::File,
    io::{Read, Write},
    path::{Path, PathBuf},
};
const MAX_PENDING: usize = 64;
const RATE: u32 = 48_000;
const MASTER: f32 = 0.38;
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Medium {
    Dust,
    Spray,
    Wind,
    Pressure,
    Stone,
    Wood,
    Metal,
}
impl Medium {
    fn tint(self) -> [f32; 3] {
        match self {
            Self::Dust => [0.47, 0.35, 0.26],
            Self::Stone => [0.51, 0.53, 0.56],
            Self::Wood => [0.63, 0.41, 0.20],
            Self::Spray => [0.36, 0.65, 0.76],
            Self::Wind => [0.65, 0.73, 0.79],
            Self::Pressure => [0.29, 0.53, 0.67],
            Self::Metal => [0.65, 0.62, 0.54],
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Dust => "dust",
            Self::Stone => "stone",
            Self::Wood => "wood",
            Self::Spray => "spray",
            Self::Wind => "wind",
            Self::Pressure => "pressure",
            Self::Metal => "metal",
        }
    }
}
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Spec {
    activity: PathBuf,
    voice: PathBuf,
    activity_bone: String,
    voice_bone: String,
    #[serde(default)]
    activity_offset: V,
    #[serde(default)]
    voice_offset: V,
    medium: Medium,
    reference_m: f32,
    activity_phase_s: f32,
    #[serde(default)]
    activity_marks: Vec<Mark>,
    voice_phase_s: f32,
    voice_cooldown_s: f32,
}
// Explicit contacts replace the single legacy activity cue for long clips.
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Mark {
    at_s: f32,
    bone: String,
    medium: Medium,
    strength: f32,
}
fn valid_marks(marks: &[Mark], cycle: u64, known: impl Fn(&str) -> bool) -> bool {
    let Some(first) = marks.first() else {
        return true;
    };
    if marks.len() > 64 {
        return false;
    }
    let gap = seconds(0.1);
    let mut prev = None;
    for m in marks {
        let t = seconds(m.at_s);
        if !(0.0..=60.).contains(&m.at_s)
            || t >= cycle
            || prev.is_some_and(|p| t < p + gap)
            || !(0.05..=1.).contains(&m.strength)
            || !matches!(m.medium, Medium::Spray | Medium::Dust | Medium::Pressure)
            || !known(&m.bone)
        {
            return false;
        }
        prev = Some(t);
    }
    cycle - prev.unwrap_or(0) + seconds(first.at_s) >= gap
}
#[derive(Clone, Debug)]
struct Emission {
    id: u64,
    tick: u64,
    origin: V,
    kind: Medium,
    source: &'static str,
    clip: usize,
    gain: f32,
    strength: f32,
}
#[derive(Clone, Debug)]
struct Arrival {
    id: u64,
    emitted: u64,
    arrived: u64,
    source: &'static str,
    distance: f32,
    gain: f32,
    spatial: Spatial,
    blocked: bool,
}
struct Offline {
    mixer: Mixer,
    pcm: Vec<[i16; 2]>,
    peak: f32,
    signal: u64,
    channel_energy: [f64; 2],
}
pub(super) struct Effects {
    spec: Spec,
    clips: Vec<Clip>,
    recent: VecDeque<Emission>,
    pending: Vec<Emission>,
    arrivals: VecDeque<Arrival>,
    next: u64,
    dropped: u64,
    last_voice: Option<u64>,
    was_loaded: bool,
    last_contact: Option<u64>,
    output: Option<Output>,
    device_attempted: bool,
    device_status: String,
    offline: Option<Offline>,
    last_listener_tick: Option<u64>,
    audio_submitted: u64,
    audio_rejected: u64,
    visual_peak: usize,
}
fn clip(root: &Path, rel: &Path) -> Result<Clip, Box<dyn Error>> {
    if rel.is_absolute()
        || rel
            .components()
            .any(|c| !matches!(c, std::path::Component::Normal(_)))
    {
        return Err("invalid local world audio path".into());
    }
    let p = root.join(rel).canonicalize()?;
    if !p.starts_with(root) {
        return Err("world audio outside scene folder".into());
    }
    let mut bytes = Vec::new();
    File::open(p)?
        .take(MAX_WAV_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    Ok(Clip::from_wav(&bytes)?)
}
// Four short, deterministic NON-musical material transients. Original
// creature calls are never synthesized, transformed or overwritten.
fn material_sound(kind: usize) -> Result<Clip, &'static str> {
    let lengths = [0.65, 0.9, 0.45, 0.7];
    let n = (RATE as f32 * lengths[kind]) as usize;
    let mut rng = 0x8179_a2cbu32.wrapping_add(kind as u32 * 17);
    let mut low = 0.;
    let mut frames = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
        let noise = ((rng >> 8) as f32 / 16777215.) * 2. - 1.;
        low += (noise - low) * [0.12, 0.06, 0.22, 0.35][kind];
        let envelope =
            (1. - (t * 100.).min(1.)).max(0.) * 0.13 + (-t * [9., 7., 16., 11.][kind]).exp();
        let body =
            ((t * [61., 47., 112., 177.][kind] * core::f32::consts::TAU).sin()) * (-t * 19.).exp();
        let f = ((low * 0.7 + noise * 0.08 + body * 0.35) * envelope).clamp(-0.9, 0.9);
        frames.push([f; 2]);
    }
    Clip::from_stereo_pcm(RATE, frames)
}
impl Spec {
    pub(super) fn open(&self, root: &Path, w: &World) -> Result<Effects, Box<dyn Error>> {
        let k = w
            .kaiju
            .as_ref()
            .ok_or("world effects requires animated kaiju")?;
        if !matches!(
            self.medium,
            Medium::Dust | Medium::Spray | Medium::Wind | Medium::Pressure
        ) || !(10.0..=500.).contains(&self.reference_m)
            || !(0.0..=60.).contains(&self.activity_phase_s)
            || !(0.0..=60.).contains(&self.voice_phase_s)
            || !(2.0..=120.).contains(&self.voice_cooldown_s)
            || seconds(self.activity_phase_s) >= k.cycle_ticks()
            || seconds(self.voice_phase_s) >= k.cycle_ticks()
            || self
                .activity_offset
                .iter()
                .chain(&self.voice_offset)
                .any(|x| !(-1.0..=1.0).contains(x))
            || k.bone_position(&self.activity_bone).is_none()
            || k.bone_position(&self.voice_bone).is_none()
            || !valid_marks(&self.activity_marks, k.cycle_ticks(), |n| {
                k.bone_position(n).is_some()
            })
        {
            return Err("invalid world effect cue or missing authored bone".into());
        }
        let root = root.canonicalize()?;
        let mut clips = vec![clip(&root, &self.activity)?, clip(&root, &self.voice)?];
        for i in 0..4 {
            clips.push(material_sound(i)?);
        }
        Ok(Effects {
            spec: self.clone(),
            clips,
            recent: VecDeque::new(),
            pending: Vec::new(),
            arrivals: VecDeque::new(),
            next: 1,
            dropped: 0,
            last_voice: None,
            was_loaded: false,
            last_contact: None,
            output: None,
            device_attempted: false,
            device_status: "not_opened".into(),
            offline: None,
            last_listener_tick: None,
            audio_submitted: 0,
            audio_rejected: 0,
            visual_peak: 0,
        })
    }
}
fn seconds(s: f32) -> u64 {
    (s * STEP_HZ as f32).round() as u64
}
fn delay_ticks(d: f32) -> u64 {
    (d / 343.0 * STEP_HZ as f32).ceil() as u64
}
fn spatialize(
    e: &Emission,
    eye: V,
    right: V,
    reference: f32,
    blocked: bool,
) -> (f32, Spatial, f32) {
    let delta: V = std::array::from_fn(|i| e.origin[i] - eye[i]);
    let distance = super::distance(e.origin, eye);
    let pan = if distance > 0.001 {
        (0..3).map(|i| right[i] * delta[i]).sum::<f32>() / distance
    } else {
        0.
    };
    let gain = (e.gain / (1. + (distance / reference).powi(2)) * if blocked { 0.32 } else { 1. })
        .clamp(0., 1.);
    let tone = (1. / (1. + distance / 220.) * if blocked { 0.25 } else { 1. }).clamp(0., 1.);
    (
        gain,
        Spatial {
            pan: pan.clamp(-1., 1.),
            tone,
        },
        distance,
    )
}
impl Effects {
    fn emit(
        &mut self,
        tick: u64,
        origin: V,
        kind: Medium,
        source: &'static str,
        clip: usize,
        levels: [f32; 2],
    ) {
        let e = Emission {
            id: self.next,
            tick,
            origin,
            kind,
            source,
            clip,
            gain: levels[0],
            strength: levels[1].clamp(0.05, 1.),
        };
        self.next += 1;
        if self.recent.len() == 128 {
            self.recent.pop_front();
        }
        self.recent.push_back(e.clone());
        if self.pending.len() == MAX_PENDING {
            self.dropped += 1;
            return;
        }
        self.pending.push(e);
    }
    pub(super) fn tick(&mut self, w: &World) {
        let Some(k) = &w.kaiju else {
            return;
        };
        let phase = w.tick % k.cycle_ticks();
        if self.spec.activity_marks.is_empty() {
            if phase == seconds(self.spec.activity_phase_s)
                && let Some(p) = k.bone_surface(&self.spec.activity_bone, self.spec.activity_offset)
            {
                self.emit(w.tick, p, self.spec.medium, "activity", 0, [0.42, 0.5]);
            }
        } else if let Ok(i) = self
            .spec
            .activity_marks
            .binary_search_by_key(&phase, |m| seconds(m.at_s))
        {
            let m = &self.spec.activity_marks[i];
            if let Some(p) = k.bone_surface(&m.bone, self.spec.activity_offset) {
                self.emit(
                    w.tick,
                    p,
                    m.medium,
                    "activity",
                    0,
                    [0.5 * m.strength, m.strength],
                );
            }
        }
        if phase == seconds(self.spec.voice_phase_s)
            && self
                .last_voice
                .is_none_or(|t| w.tick - t >= seconds(self.spec.voice_cooldown_s))
            && let Some(p) = k.bone_surface(&self.spec.voice_bone, self.spec.voice_offset)
        {
            self.last_voice = Some(w.tick);
            self.emit(w.tick, p, self.spec.medium, "voice", 1, [0.7, 0.7]);
        }
        let loaded = k.contact_load() > 0.;
        if loaded
            && !self.was_loaded
            && self.last_contact.is_none_or(|t| w.tick - t >= 24)
            && let Some(p) = k.contact_origin()
        {
            self.last_contact = Some(w.tick);
            self.emit(
                w.tick,
                p,
                self.spec.medium,
                "physical_contact",
                2,
                [0.48, (k.contact_load() / 30_000.) as f32],
            );
        }
        self.was_loaded = loaded;
        for e in w.events.iter().filter(|e| e.tick == w.tick) {
            let (kind, clip) = match e.debris {
                Debris::BrickDust => (Medium::Dust, 2),
                Debris::StoneDust => (Medium::Stone, 3),
                Debris::WoodFibres => (Medium::Wood, 4),
                Debris::None => (Medium::Metal, 5),
            };
            self.emit(e.tick, e.point, kind, "fracture", clip, [0.7, e.strength]);
        }
    }
    fn obstructed(w: &World, eye: V, source: V) -> bool {
        w.buildings.iter().any(|b| {
            b.body.pieces().filter(|p| !p.dynamic).any(|p| {
                let Some(bounds) = b.body.collider_bounds(p.id) else {
                    return false;
                };
                sweep(eye, source, [0.; 3], bounds).is_some_and(|t| t > 0.05 && t < 0.95)
            })
        })
    }
    fn dispatch(&mut self, w: &World, eye: V, right: V, device: bool) {
        if !super::valid_pos(eye) || right.iter().any(|v| !v.is_finite()) {
            return;
        }
        if device && !self.device_attempted {
            self.device_attempted = true;
            match Output::open(self.clips.clone(), MASTER) {
                Ok(o) => {
                    self.device_status = o.summary().to_owned();
                    self.output = Some(o);
                }
                Err(e) => {
                    self.device_status = format!("unavailable: {e}");
                    eprintln!("World Life audio: {}", self.device_status);
                }
            }
        }
        // Exactly-once consumption even when called several times for one tick.
        let now = w.tick;
        self.last_listener_tick = Some(now);
        let mut i = 0;
        while i < self.pending.len() {
            let e = &self.pending[i];
            let d = super::distance(e.origin, eye);
            if now.saturating_sub(e.tick) > STEP_HZ as u64 * 8 {
                self.pending.remove(i);
                self.dropped += 1;
                continue;
            }
            if d > 1800. || now.saturating_sub(e.tick) < delay_ticks(d) {
                i += 1;
                continue;
            }
            let e = self.pending.remove(i);
            let blocked = Self::obstructed(w, eye, e.origin);
            let (gain, spatial, distance) =
                spatialize(&e, eye, right, self.spec.reference_m, blocked);
            let arrival = Arrival {
                id: e.id,
                emitted: e.tick,
                arrived: now,
                source: e.source,
                distance,
                gain,
                spatial,
                blocked,
            };
            if self.arrivals.len() == 128 {
                self.arrivals.pop_front();
            }
            self.arrivals.push_back(arrival);
            if let Some(out) = &mut self.output {
                if out.play_spatial(e.clip, gain, spatial).is_ok() {
                    self.audio_submitted += 1;
                } else {
                    self.audio_rejected += 1;
                }
            }
            if let Some(off) = &mut self.offline {
                if off.mixer.play_spatial(e.clip, gain, spatial).is_ok() {
                    self.audio_submitted += 1;
                } else {
                    self.audio_rejected += 1;
                }
            }
        }
    }
    pub(super) fn runtime(&mut self, w: &World, eye: V, right: V, replay: bool) {
        // Controlled visual captures stay silent unless explicitly enabled.
        let device = !replay || std::env::var_os("PLUSD_WORLD_AUDIO_DEVICE").is_some();
        self.dispatch(w, eye, right, device);
    }
    pub(super) fn start_offline(&mut self) -> Result<(), Box<dyn Error>> {
        self.offline = Some(Offline {
            mixer: Mixer::new(self.clips.clone(), RATE, MASTER)?,
            pcm: Vec::with_capacity(192000),
            peak: 0.,
            signal: 0,
            channel_energy: [0.; 2],
        });
        Ok(())
    }
    pub(super) fn offline_frame(&mut self, w: &World, eye: V, right: V) {
        self.dispatch(w, eye, right, false);
        if let Some(out) = &mut self.offline {
            for _ in 0..RATE / 60 {
                let frame = out.mixer.next_frame();
                out.peak = out.peak.max(frame[0].abs()).max(frame[1].abs());
                out.signal += u64::from(frame[0] != 0. || frame[1] != 0.);
                for (energy, v) in out.channel_energy.iter_mut().zip(frame) {
                    *energy += f64::from(v) * f64::from(v);
                }
                out.pcm
                    .push(frame.map(|v| (v.clamp(-1., 1.) * 32767.).round() as i16));
            }
        }
        // Audio and GPU select from the same ID/time records at actual ticks.
        self.visual_peak = self
            .visual_peak
            .max(self.visuals(w.tick, eye, |_| 0.).len());
    }
    pub(super) fn save_offline(&self, path: &Path) -> Result<(), Box<dyn Error>> {
        let off = self.offline.as_ref().ok_or("no offline audio")?;
        let size = u32::try_from(off.pcm.len() * 4)?;
        let mut file = File::options().write(true).create_new(true).open(path)?;
        file.write_all(b"RIFF")?;
        file.write_all(&(36 + size).to_le_bytes())?;
        file.write_all(b"WAVEfmt ")?;
        file.write_all(&16u32.to_le_bytes())?;
        file.write_all(&1u16.to_le_bytes())?;
        file.write_all(&2u16.to_le_bytes())?;
        file.write_all(&RATE.to_le_bytes())?;
        file.write_all(&(RATE * 4).to_le_bytes())?;
        file.write_all(&4u16.to_le_bytes())?;
        file.write_all(&16u16.to_le_bytes())?;
        file.write_all(b"data")?;
        file.write_all(&size.to_le_bytes())?;
        let mut bytes = Vec::with_capacity(size as usize);
        for s in &off.pcm {
            for x in s {
                bytes.extend(x.to_le_bytes());
            }
        }
        file.write_all(&bytes)?;
        file.sync_all()?;
        Ok(())
    }
    pub(super) fn visuals(
        &self,
        tick: u64,
        eye: V,
        ground: impl Fn([f32; 2]) -> f32,
    ) -> Vec<WorldBurst> {
        self.recent
            .iter()
            .rev()
            .filter(|e| tick.saturating_sub(e.tick) < 300 && super::distance(e.origin, eye) < 1000.)
            .take(8)
            .map(|e| WorldBurst {
                scale: if e.source == "fracture" {
                    2.4
                } else if e.source == "physical_contact" {
                    (self.spec.reference_m / 20.).clamp(1.5, 12.)
                } else if e.source == "activity" && !self.spec.activity_marks.is_empty() {
                    // Size a footfall for the limb, not the actor's audio range.
                    // Bound the projected splash as the camera passes a contact.
                    let size = 0.9 + 1.35 * e.strength;
                    size.min((super::distance(e.origin, eye) * 0.19).max(0.3))
                } else {
                    (self.spec.reference_m / 10.).clamp(2., 32.)
                },
                flavor: match e.kind {
                    Medium::Spray => 1,
                    Medium::Wind => 2,
                    Medium::Pressure => 3,
                    _ => 0,
                },
                burst: FractureBurst {
                    origin: e.origin,
                    ground: ground([e.origin[0], e.origin[2]]).min(e.origin[1] - 0.05),
                    snow_cover: None,
                    boot_hardness: 0.,
                    tint: e.kind.tint(),
                    seconds: (tick - e.tick) as f32 / STEP_HZ as f32,
                    strength: e.strength,
                    fibres: matches!(e.kind, Medium::Wood | Medium::Wind),
                },
            })
            .collect()
    }
    pub(super) fn report(&self) -> serde_json::Value {
        serde_json::json!({"emissions":self.recent.iter().map(|e|serde_json::json!({"id":e.id,"tick":e.tick,"source":e.source,"medium":e.kind.label(),"origin":e.origin})).collect::<Vec<_>>(),
            "arrivals":self.arrivals.iter().map(|a|serde_json::json!({"id":a.id,"emitted":a.emitted,"arrived":a.arrived,"source":a.source,"distance_m":a.distance,"gain":a.gain,"pan":a.spatial.pan,"tone":a.spatial.tone,"blocked":a.blocked})).collect::<Vec<_>>(),
            "listener_tick":self.last_listener_tick,"pending":self.pending.len(),"dropped":self.dropped,"audio_submitted":self.audio_submitted,"audio_rejected":self.audio_rejected,"peak_emitters":self.visual_peak,"device":self.device_status,
            "offline":self.offline.as_ref().map(|o|serde_json::json!({"sample_rate":RATE,"frames":o.pcm.len(),"signal_frames":o.signal,"peak":o.peak,"channel_energy":o.channel_energy,"completed":o.mixer.completed_voices()}))})
    }
}
impl Drop for Effects {
    fn drop(&mut self) {
        if let Some(output) = &self.output {
            let stats = output.stats();
            eprintln!(
                "WORLD_AUDIO_DEVICE callbacks={} signal_frames={} completed={} dropped={} errors={} submitted={} rejected={}",
                stats.callbacks,
                stats.signal_frames,
                stats.completed_voices,
                stats.dropped_voices,
                stats.stream_errors,
                self.audio_submitted,
                self.audio_rejected
            );
        } else if self.device_attempted {
            eprintln!("WORLD_AUDIO_DEVICE {}", self.device_status);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn contacts_are_sorted_and_separated_in_simulation_time_including_wrap() {
        let at = |at_s| Mark {
            at_s,
            bone: "toe".into(),
            medium: Medium::Spray,
            strength: 0.4,
        };
        let valid = |list: &[Mark]| valid_marks(list, seconds(35.), |n| n == "toe");
        assert!(valid(&[]));
        assert!(valid(&[at(0.), at(0.5), at(34.75)]));
        assert!(!valid(&[at(1.), at(1.0001)]));
        assert!(!valid(&[at(2.), at(1.)]));
        assert!(!valid(&[at(0.), at(34.95)]));
        assert!(!valid(&[at(35.)]));
        assert!(!valid(&[at(f32::NAN)]));
        assert!(!valid(&[Mark {
            bone: "unknown".into(),
            ..at(1.)
        }]));
        assert!(!valid(&[Mark {
            strength: 1.2,
            ..at(1.)
        }]));
        assert!(!valid(
            &(0..65).map(|i| at(i as f32 * 0.25)).collect::<Vec<_>>()
        ));
    }
    fn synthetic() -> Effects {
        Effects {
            spec: Spec {
                activity: "a.wav".into(),
                voice: "b.wav".into(),
                activity_bone: "a".into(),
                voice_bone: "b".into(),
                activity_offset: [0.; 3],
                voice_offset: [0.; 3],
                medium: Medium::Dust,
                reference_m: 100.,
                activity_phase_s: 0.1,
                activity_marks: vec![],
                voice_phase_s: 0.25,
                voice_cooldown_s: 18.,
            },
            clips: vec![material_sound(0).unwrap()],
            recent: VecDeque::new(),
            pending: Vec::new(),
            arrivals: VecDeque::new(),
            next: 1,
            dropped: 0,
            last_voice: None,
            was_loaded: false,
            last_contact: None,
            output: None,
            device_attempted: false,
            device_status: String::new(),
            offline: None,
            last_listener_tick: None,
            audio_submitted: 0,
            audio_rejected: 0,
            visual_peak: 0,
        }
    }
    #[test]
    fn close_contacts_limit_splash_without_changing_emissions_or_legacy_scale() {
        let mut fx = synthetic();
        fx.emit(1, [0.; 3], Medium::Spray, "activity", 0, [0.4, 0.8]);
        assert_eq!(fx.visuals(1, [0.; 3], |_| 0.)[0].scale, 10.);
        fx.spec.activity_marks.push(Mark {
            at_s: 1.,
            bone: "toe".into(),
            medium: Medium::Spray,
            strength: 0.8,
        });
        let near = fx.visuals(1, [2., 0., 0.], |_| 0.)[0].scale;
        let far = fx.visuals(1, [80., 0., 0.], |_| 0.)[0].scale;
        assert!(near < 0.4 && (1.9..2.).contains(&far));
        assert_eq!(fx.pending.len(), 1);
    }
    #[test]
    fn dispatch_is_exactly_once_and_visuals_are_bounded_independently() {
        let mut fx = synthetic();
        let mut w = World::default();
        fx.start_offline().unwrap();
        fx.emit(1, [343., 0., 0.], Medium::Dust, "test", 0, [0.8, 0.5]);
        w.tick = 120;
        fx.offline_frame(&w, [0.; 3], [1., 0., 0.]);
        assert_eq!(fx.arrivals.len(), 0);
        w.tick = 121;
        fx.offline_frame(&w, [0.; 3], [1., 0., 0.]);
        fx.offline_frame(&w, [0.; 3], [1., 0., 0.]);
        assert_eq!(fx.arrivals.len(), 1);
        assert_eq!(fx.audio_submitted, 1);
        assert!(fx.offline.as_ref().unwrap().signal > 0);
        for i in 0..12 {
            fx.emit(
                121,
                [i as f32, 0., 0.],
                Medium::Stone,
                "fracture",
                0,
                [0.4, 0.5],
            );
        }
        assert_eq!(fx.visuals(121, [0.; 3], |_| 0.).len(), 8);
        assert_eq!(fx.visuals(421, [0.; 3], |_| 0.).len(), 0);
        assert_eq!(fx.pending.len(), 12);
    }
    #[test]
    fn actual_structure_occludes_the_sound_ray() {
        let recipe:super::super::Recipe=serde_json::from_str(r#"{"structures":[{"id":1,"origin":[0,0,0],"material":"masonry","pieces":[{"center":[0,0.5,0],"half":[0.5,0.5,0.5],"anchored":true},{"center":[0,1.5,0],"half":[0.5,0.5,0.5],"anchored":false}],"links":[[0,1]]}],"actors":[]}"#).unwrap();
        let w = recipe.build().unwrap();
        assert!(Effects::obstructed(&w, [-4., 0.5, 0.], [4., 0.5, 0.]));
        assert!(!Effects::obstructed(&w, [-4., 4., 0.], [4., 4., 0.]));
    }
    #[test]
    fn spatial_direction_delay_and_occlusion() {
        let e = Emission {
            id: 1,
            tick: 1,
            origin: [343., 0., 0.],
            kind: Medium::Dust,
            source: "test",
            clip: 0,
            gain: 0.8,
            strength: 0.5,
        };
        let (g, s, d) = spatialize(&e, [0.; 3], [1., 0., 0.], 100., false);
        assert_eq!(delay_ticks(d), 120);
        assert_eq!(s.pan, 1.);
        let (blocked, bs, _) = spatialize(&e, [0.; 3], [-1., 0., 0.], 100., true);
        assert_eq!(bs.pan, -1.);
        assert!(blocked < g && bs.tone < s.tone);
    }
    #[test]
    fn material_transients_are_valid_non_silent() {
        for i in 0..4 {
            let mut m = Mixer::new(vec![material_sound(i).unwrap()], RATE, 1.).unwrap();
            m.play_spatial(0, 0.8, Spatial { pan: 1., tone: 1. })
                .unwrap();
            let mut heard = false;
            for _ in 0..1000 {
                let [l, r] = m.next_frame();
                assert_eq!(l, 0.);
                heard |= r.abs() > 0.001;
            }
            assert!(heard);
        }
    }
}
