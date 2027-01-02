//! Optional autonomous prop. One bounded queue of fresh contacts per cast.
use super::super::Combat;
use super::{Clip, Game, Point, Pulse, V, bank, distance};
use serde::Deserialize;
use std::{error::Error, path::Path};
mod display;
#[cfg(test)]
mod tests;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Profile {
    version: u8,
    capacity: u8,
    grant: u8,
    leash: f32,
    delay_ticks: [u16; 2],
    bite_ticks: u16,
    sizes: [f32; 3],
    giant_metres: f32,
    #[serde(default)]
    ink_impact: bool,
    #[serde(default)]
    charge_tension: bool,
    #[serde(default)]
    continuous_grip: bool,
    #[serde(default)]
    pressure_waves: bool,
    #[serde(default)]
    hunger_threshold: Option<u8>,
    #[serde(default)]
    hunger_style: HungerStyle,
    sounds: [String; 5],
    paths: [Vec<[f32; 5]>; 4],
    #[serde(skip)]
    span: f32,
}
impl Profile {
    fn valid(&self) -> bool {
        self.version == 1
            && (1..=8).contains(&self.capacity)
            && self.grant > 0
            && self.hunger_threshold.is_none_or(|v| v <= 120)
            && (1.0..=40.).contains(&self.leash)
            && self.delay_ticks[0] > 0
            && self.delay_ticks[0] <= self.delay_ticks[1]
            && self.delay_ticks[1] <= 150
            && (5..=45).contains(&self.bite_ticks)
            && self.sizes.iter().all(|s| (0.25..=6.).contains(s))
            && (6.0..=36.).contains(&self.giant_metres)
            && self
                .paths
                .iter()
                .all(|p| p.len() == 50 && p.iter().flatten().all(|v| (-4.0..=4.).contains(v)))
    }
}
#[derive(Default, Deserialize, PartialEq, Debug, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum HungerStyle {
    #[default]
    Arcs,
    Organic,
}
#[derive(Default, PartialEq, Debug, Clone, Copy)]
enum Mode {
    #[default]
    Held,
    Approach,
    Eat,
    Belch,
    Wait,
    Return,
}
#[derive(Default)]
pub(super) struct State {
    mode: Mode,
    age: u16,
    flight_age: u16,
    full: u8,
    shot: u16,
    reload: f32,
    reload_start: f32,
    reload_step: f32,
    seed: u32,
    source: Point,
    scraps: [Point; 8],
    count: usize,
    next: usize,
    wait: u16,
    delayed: Option<u16>,
    called: bool,
    peak: f32,
    giant: bool,
    from: V,
    from_scale: f32,
    from_heading: f32,
    from_pitch: f32,
    from_jaw: f32,
}
impl State {
    fn random(&mut self, n: u32) -> u32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        ((self.seed as u64 * n as u64) >> 32) as u32
    }
    fn delay(&mut self, c: &Profile) -> u16 {
        let [lo, hi] = c.delay_ticks;
        lo + self.random(u32::from(hi - lo + 1)) as u16
    }
    fn transition(&mut self, m: Mode) {
        self.mode = m;
        self.age = 0;
        eprintln!(
            "PlusD companion {:?} reserve={} scale={:.2}",
            m, self.full, self.peak
        );
    }
    fn remember(&mut self, q: super::gesture::Pose) {
        self.from = q.center;
        self.from_scale = q.scale;
        self.from_heading = q.heading;
        self.from_pitch = q.pitch;
        self.from_jaw = q.jaw;
    }
}
impl Pulse {
    pub(super) fn tension(&self, tick: f32) -> f32 {
        if !self.companion.as_ref().is_some_and(|p| p.charge_tension) {
            return 0.;
        }
        super::smooth((tick - 3.) / 10.) * (1. - super::smooth((tick - 17.) / 5.))
    }
    pub(in super::super) fn charge(&self, alpha: f32) -> f32 {
        self.tension(f32::from(self.state.tick) + alpha.clamp(0., 1.))
    }
    pub(in super::super) fn ink_phase(&self, alpha: f32) -> Option<f32> {
        let a = &self.state.autonomous;
        if !self.companion.as_ref()?.ink_impact || a.mode != Mode::Return || !a.giant {
            return None;
        }
        let phase = (f32::from(a.age) + alpha.clamp(0., 1.) - 15.) / 10.;
        (0.0..1.).contains(&phase).then_some(phase)
    }
    pub(super) fn load_companion(
        &mut self,
        dir: &Path,
        clips: &mut Vec<Clip>,
    ) -> Result<(), Box<dyn Error>> {
        let Some(file) = &self.companion_file else {
            return Ok(());
        };
        let mut profile: Profile = serde_json::from_slice(&bank::read(dir, file, 65536)?)?;
        if self.grip.is_none() || !profile.valid() {
            return Err("invalid autonomous prop profile".into());
        }
        // Axial span of the seven authored parts at the presentation aperture.
        let (s, c) = display::OPEN.sin_cos();
        let mut lo = f32::INFINITY;
        let mut hi = f32::NEG_INFINITY;
        for (i, part) in self.parts.iter().enumerate() {
            for p in &part.v {
                let x = if i == 0 {
                    p[0]
                } else {
                    0.32 + c * p[0] - s * p[2]
                };
                lo = lo.min(x);
                hi = hi.max(x);
            }
        }
        profile.span = hi - lo;
        if !(0.4..=3.).contains(&profile.span) {
            return Err("invalid prop span".into());
        }
        for path in &profile.sounds {
            clips.push(Clip::from_wav(&bank::read(dir, path, 1_000_000)?)?);
        }
        eprintln!(
            "PlusD companion span={:.3}m target={:.1}m",
            profile.span, profile.giant_metres
        );
        self.companion = Some(profile);
        Ok(())
    }
    pub(in super::super) fn autonomous(&self) -> bool {
        self.companion.is_some()
    }
    pub(in super::super) fn away(&self) -> bool {
        self.state.autonomous.mode != Mode::Held
    }
    pub(in super::super) fn unavailable(&self) -> bool {
        self.autonomous() && (self.away() || self.active())
    }
    pub(super) fn recall(&mut self) {
        if self.away() && self.state.autonomous.mode != Mode::Return {
            self.state.autonomous.called = true;
        }
    }
    pub(super) fn continuous_grip(&self) -> bool {
        self.companion.as_ref().is_some_and(|c| c.continuous_grip)
    }
    pub(super) fn pressure_waves(&self) -> bool {
        self.companion.as_ref().is_some_and(|c| c.pressure_waves)
    }
    pub(in super::super) fn observe(&mut self, g: &mut Game, before: usize) {
        if std::mem::take(&mut g.fired) {
            self.state.autonomous.shot = 8;
            self.play(2);
            eprintln!("PlusD companion shot ammo={}", g.ammo);
        }
        let a = &mut self.state.autonomous;
        for e in &g.fallen[before..] {
            if let Some(q) = a.scraps.get_mut(a.count) {
                *q = e.pos;
                a.count += 1;
            }
        }
    }
    pub(in super::super) fn advance_companion(&mut self, g: &mut Game, rules: Combat) {
        let Some(c) = &self.companion else { return };
        let active = self.active();
        if self.hungry(g.ammo) {
            // Refresh the small status glyph with the character's existing render updates.
            g.dirty = true;
        }
        let a = &mut self.state.autonomous;
        let p = self.state.player;
        let mut cue = None;
        if a.mode != Mode::Held || active || a.shot > 0 || a.reload > 0. || g.reload > 0. {
            g.dirty = true;
        }
        a.age = a.age.saturating_add(1);
        if a.mode != Mode::Held {
            a.flight_age = a.flight_age.saturating_add(1);
        }
        a.shot = a.shot.saturating_sub(1);
        if a.mode == Mode::Held {
            if g.reload > 0. && a.reload == 0. {
                cue = Some(6);
            }
            let duration = rules.reload_seconds.max(0.001);
            a.reload = (g.reload / duration).clamp(0., 1.);
            a.reload_step = super::super::STEP / duration;
            // Recoil can cover the first part of the reload. Play the whole
            // hand adjustment in the remaining interval without delaying ammo.
            if a.reload == 0. || a.shot > 0 || active {
                a.reload_start = 0.;
            } else if a.reload_start == 0. {
                a.reload_start = a.reload;
            }
            if active {
                a.shot = 0;
            }
            if !active && a.count > 0 && a.shot == 0 && a.reload == 0. {
                if a.seed == 0 {
                    a.seed = if std::env::var_os("PLUSD_VK_FRAMES").is_some() {
                        2143
                    } else {
                        std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map_or(2143, |d| d.subsec_nanos())
                    };
                }
                a.source = p;
                a.flight_age = 0;
                a.delayed = None;
                a.giant = false;
                a.called = false;
                a.next = 0;
                a.peak = 1.;
                a.wait = a.delay(c);
                a.transition(Mode::Approach);
                g.dirty = true;
            }
        } else if a.mode == Mode::Return {
            if a.age >= a.return_time() {
                a.transition(Mode::Held);
                a.count = 0;
                a.next = 0;
                a.called = false;
                a.delayed = None;
            }
        } else {
            if distance(p, a.source) > c.leash && a.delayed.is_none() {
                a.delayed = Some(a.delay(c));
                eprintln!("PlusD companion leash delay={:?}", a.delayed);
            }
            if let Some(t) = &mut a.delayed {
                *t = t.saturating_sub(1);
            }
            let expired = a.delayed == Some(0);
            if a.called
                || (a.mode != Mode::Belch
                    && (expired
                        || (a.mode == Mode::Wait && a.delayed.is_none() && a.age >= a.wait)))
            {
                let current = a.pose(c, p, self.state.yaw, 0.);
                a.remember(current);
                a.giant = expired && !a.called;
                a.peak = if a.giant {
                    c.giant_metres / c.span
                } else {
                    c.sizes[a.random(3) as usize]
                };
                a.transition(Mode::Return);
                cue = Some(5);
            } else {
                match a.mode {
                    Mode::Approach if a.age >= 10 => a.transition(Mode::Eat),
                    Mode::Eat if a.age >= c.bite_ticks => {
                        a.next += 1;
                        a.full += 1;
                        g.ammo = g.ammo.saturating_add(c.grant).min(rules.magazine);
                        eprintln!("PlusD companion bite={} ammo={}", a.full, g.ammo);
                        cue = Some(3);
                        if a.full == c.capacity {
                            g.ammo = rules.magazine;
                            a.full = 0;
                            a.transition(Mode::Belch);
                        } else if a.next < a.count {
                            a.transition(Mode::Eat);
                        } else {
                            a.transition(Mode::Wait);
                        }
                    }
                    Mode::Belch if a.age == 3 => cue = Some(4),
                    Mode::Belch if a.age >= 17 => a.transition(Mode::Wait),
                    _ => {}
                }
            }
        }
        if a.mode != Mode::Held || active {
            g.trigger = false;
            g.single = false;
        }
        if let Some(n) = cue {
            self.play(n);
        }
    }
    /// Artist-configured status only; never changes gameplay or the feeding sequence.
    pub(in super::super) fn hungry(&self, ammo: u8) -> bool {
        self.companion
            .as_ref()
            .and_then(|c| c.hunger_threshold)
            .is_some_and(|n| ammo <= n)
            && self.state.autonomous.mode == Mode::Held
            && !self.active()
    }
    /// Material presentation only: a warm vascular pulse during an organic performance.
    pub(super) fn feeding_tint(&self) -> f32 {
        let Some(c) = &self.companion else {
            return 0.;
        };
        if c.hunger_style != HungerStyle::Organic {
            return 0.;
        }
        let a = &self.state.autonomous;
        match a.mode {
            Mode::Approach => 0.20 * super::smooth(a.age as f32 / 10.),
            Mode::Eat => {
                let u = (a.age as f32 / c.bite_ticks as f32).clamp(0., 1.);
                0.20 + 0.65 * (u * std::f32::consts::PI).sin().powi(2)
            }
            Mode::Belch => 0.20 * (1. - super::smooth(a.age as f32 / 17.)),
            _ => 0.,
        }
    }
    pub(super) fn companion_cue(&self) -> Option<String> {
        let c = self.companion.as_ref()?;
        let a = &self.state.autonomous;
        let label = match a.mode {
            Mode::Held => return None,
            Mode::Approach | Mode::Eat => "Devorando · B llamar",
            Mode::Belch => "Saciada · B llamar",
            Mode::Wait => "Levitando · B llamar",
            Mode::Return if a.giant => "Retorno colosal",
            Mode::Return => "Regresando",
        };
        Some(format!(
            " | {} · {label} · {}/{}",
            self.name, a.full, c.capacity
        ))
    }
}
