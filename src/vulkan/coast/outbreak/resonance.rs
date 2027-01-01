//! Optional articulated cone attack. The sector supplies geometry, two sounds and combat tuning.
mod bank;
mod companion;
mod fracture;
mod fx;
mod gesture;
mod grip;
mod physics;
mod presentation;
mod pressure;
mod visual;
mod visual_socket;
use super::{Enemy, Game, Point, Wall, clear, distance};
use plusd_audio::{Clip, Output};
use serde::Deserialize;
use std::{error::Error, path::Path};
type V = [f32; 3];
type Vertex = [f32; 10];
const IMPACT: u16 = 19;
const RETURN: u16 = 49;
const READY: u16 = 105;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Pulse {
    mesh: String,
    inhale: String,
    blast: String,
    name: String,
    range: f32,
    damage: u8,
    visual: Option<visual::Visual>,
    physics: Option<physics::Physics>,
    organic: Option<Organic>,
    presentation: Option<presentation::Profile>,
    companion_file: Option<String>,
    #[serde(skip)]
    companion: Option<companion::Profile>,
    #[serde(skip)]
    grip: Option<grip::Track>,
    #[serde(skip)]
    visual_socket: Option<visual_socket::Snapshot>,
    #[serde(skip)]
    parts: Vec<bank::Part>,
    #[serde(skip)]
    quartet: bool,
    #[serde(skip)]
    sound: Option<Output>,
    #[serde(skip)]
    state: State,
}
#[derive(Default)]
struct State {
    tick: u16,
    player: Point,
    yaw: f32,
    deaths: Vec<Death>,
    physical: physics::State,
    meter: presentation::Meter,
    gesture: gesture::Gesture,
    autonomous: companion::State,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Organic {
    neon: f32,
    relief: f32,
    corona: f32,
}
impl Organic {
    fn valid(&self) -> bool {
        (0.0..=2.).contains(&self.neon)
            && (0.0..=2.).contains(&self.relief)
            && (0.1..=1.5).contains(&self.corona)
    }
}
struct Death {
    id: usize,
    mode: usize,
    mouth: V,
    side: f32,
    gravity: f32,
    releases: Vec<fracture::Shard>,
}
fn smooth(x: f32) -> f32 {
    let v = x.clamp(0., 1.);
    v * v * (3. - 2. * v)
}
impl Pulse {
    pub(super) fn load(&mut self, dir: &Path) -> Result<(), Box<dyn Error>> {
        if !(2.0..=25.).contains(&self.range)
            || !(1..=12).contains(&self.damage)
            || self.name.trim().is_empty()
            || self.name.len() > 48
            || self.name.chars().any(char::is_control)
            || self.visual.as_ref().is_some_and(|v| !v.valid())
            || self.physics.as_ref().is_some_and(|v| !v.valid())
            || self.organic.as_ref().is_some_and(|v| !v.valid())
            || self.presentation.as_ref().is_some_and(|v| !v.valid())
        {
            return Err("invalid resonance profile".into());
        }
        self.parts = bank::decode(&bank::read(dir, &self.mesh, 2_000_000)?)?;
        if let Some(name) = self
            .presentation
            .as_ref()
            .and_then(|p| p.grip_track.as_ref())
        {
            self.grip = Some(grip::decode(&bank::read(dir, name, 65536)?)?);
        }
        let clips = [&self.inhale, &self.blast].map(|file| -> Result<_, Box<dyn Error>> {
            Ok(Clip::from_wav(&bank::read(dir, file, 1_000_000)?)?)
        });
        let [a, b] = clips;
        let mut clips = vec![a?, b?];
        self.load_companion(dir, &mut clips)?;
        if std::env::var_os("PLUSD_VK_FRAMES").is_none()
            && std::env::var_os("PLUSD_MUTE_FX").is_none()
        {
            self.sound = Output::open(clips, 0.55)
                .map_err(|e| eprintln!("PlusD · audio FX: {e}"))
                .ok();
        }
        eprintln!(
            "PlusD · {} · {} vertices",
            self.name,
            self.parts.iter().map(|p| p.v.len()).sum::<usize>()
        );
        Ok(())
    }
    fn play(&mut self, n: usize) {
        if let Some(s) = &mut self.sound
            && let Err(e) = s.play(n, 1.)
        {
            eprintln!("PlusD · FX: {e}");
        }
    }
    pub(super) fn reset(&mut self) {
        self.state = State::default();
    }
    pub(super) fn start(&mut self) {
        if self.away() {
            self.recall();
            return;
        }
        if self.state.tick == 0 {
            self.state.tick = 1;
            self.state.meter.begin();
            self.play(0);
            eprintln!("PlusD · {} · carga", self.name);
        }
    }
    pub(super) fn active(&self) -> bool {
        matches!(self.state.tick, 1..=RETURN)
    }
    pub(super) fn has_visuals(&self, ammo: u8) -> bool {
        self.active()
            || self.state.physical.visible()
            || self.companion_phase(0.).is_some()
            || self.hungry(ammo)
    }
    pub(super) fn organic_enabled(&self) -> bool {
        self.organic.is_some()
    }
    pub(super) fn presentation_enabled(&self) -> bool {
        self.presentation.is_some()
    }
    // Interpolate presentation only. The contact/physics queries always sample
    // an integer tick and never depend on the monitor refresh rate.
    fn render_alpha(&self, game: &Game) -> f32 {
        if self.continuous_grip() {
            (game.accumulator / super::STEP).clamp(0., 1.)
        } else {
            0.
        }
    }
    pub(super) fn presentation(&self, game: &Game) -> (Option<f32>, Option<f32>) {
        let Some(p) = &self.presentation else {
            return (None, None);
        };
        let alpha = self.render_alpha(game);
        (
            (p.action && self.active())
                .then(|| self.phase(alpha))
                .or_else(|| self.companion_phase(alpha)),
            Some(self.state.meter.fraction()),
        )
    }
    pub(super) fn aura_scale(&self) -> f32 {
        self.presentation.as_ref().map_or(1., |p| {
            1. + (p.aura_peak - 1.) * self.state.meter.visual_fraction()
        })
    }
    pub(super) fn hud_cue(&self, ammo: u8) -> String {
        if let Some(cue) = self.companion_cue() {
            return cue;
        }
        if self.hungry(ammo) {
            return format!(
                " | {} | HAMBRE (AMARILLO) | {:03}%",
                self.name,
                (self.state.meter.fraction() * 100.).round() as u32
            );
        }
        let Some(p) = &self.presentation else {
            return self.cue().into();
        };
        let i = match self.state.tick {
            0 if self.state.meter.full() => 4,
            0 => 0,
            1..IMPACT => 1,
            IMPACT..=RETURN if self.state.meter.release_full() => 5,
            IMPACT..=RETURN => 2,
            _ => 3,
        };
        format!(
            " | {} | {:03}%",
            p.labels[i],
            (self.state.meter.fraction() * 100.).round() as u32
        )
    }
    fn cue(&self) -> &'static str {
        match self.state.tick {
            0 => " · B resonancia",
            1..IMPACT => " · Absorbiendo",
            IMPACT..=RETURN => " · Descarga",
            _ => " · Recuperando",
        }
    }
    pub(super) fn pullback(&self, alpha: f32) -> f32 {
        let t = f32::from(self.state.tick) + alpha;
        smooth(t / 16.) * (1. - smooth((t - 30.) / 19.))
    }
    pub(super) fn tick(&mut self, g: &mut Game, p: Point, yaw: f32, walls: &[Wall], delay: f32) {
        self.state.player = p;
        self.state.yaw = yaw;
        if self.quartet && self.state.tick == 1 {
            self.select(g, walls);
        }
        self.state
            .deaths
            .retain(|d| g.fallen.iter().any(|e| e.encounter_id == d.id));
        let center = self.center();
        if let Some(cfg) = &self.physics {
            g.dirty |= self.state.physical.step(
                cfg,
                self.state.tick,
                center,
                yaw,
                g.gravity.acceleration(),
            );
        }
        if self.state.tick == 0 {
            return;
        }
        g.dirty = true;
        if self.state.tick == IMPACT {
            self.play(1);
            self.state.meter.at_release();
            self.state.gesture.origin = p;
            self.state.gesture.heading = yaw;
            let (s, c) = yaw.sin_cos();
            let mouth = self.center();
            let was_live = !g.enemies.is_empty();
            for e in &mut g.enemies {
                if !gesture::in_cone(p, s, c, e.pos, self.range, walls) {
                    continue;
                }
                if self.quartet {
                    self.state.gesture.contact(e);
                }
                e.health = e.health.saturating_sub(self.damage);
                // A lethal hit hands the actual pre-impact pose to the ragdoll.
                if e.health > 0 {
                    e.recoil = 0.42;
                    e.recoil_duration = e.recoil;
                }
                if e.health == 0 {
                    let mode = (e.encounter_id + g.wave) % 3;
                    e.hit = false;
                    if let Some(p) = &self.presentation {
                        self.state.meter.event(p.gain_per_event);
                    }
                    self.state.deaths.push(Death {
                        releases: Vec::with_capacity(72),
                        id: e.encounter_id,
                        mode,
                        mouth,
                        side: (p[0] - e.pos[0]).signum(),
                        gravity: g.gravity.acceleration(),
                    });
                    g.fallen.push(e.clone());
                    eprintln!("PlusD · {} · id={} modo={mode}", self.name, e.encounter_id);
                }
            }
            g.enemies.retain(|e| e.health > 0);
            if was_live && g.enemies.is_empty() {
                g.delay = delay;
            }
        }
        self.state.tick = (self.state.tick + 1) % READY;
    }
}
#[cfg(test)]
mod tests;
