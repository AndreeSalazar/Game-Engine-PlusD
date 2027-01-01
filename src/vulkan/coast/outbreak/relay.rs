//! Optional two-wave encounter. A local bypass or nearby moving cover can
//! silence the alarm. The result locks once, at the first pickup.
use super::{CROWD, Game, Point, Present, Window, distance, front::Batch};
use plusd_audio::{Clip, Output};
use serde::Deserialize;
use std::{error::Error, io::Read, path::Path};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Relay {
    stations: Vec<Point>,
    station_radius: f32,
    cover_radius: f32,
    cues: [String; 6],
    sounds: Option<[String; 3]>,
    #[serde(skip)]
    output: Option<Output>,
    #[serde(skip)]
    state: State,
}

#[derive(Default)]
struct State {
    linked: bool,
    covered: bool,
    outcome: Option<bool>,
    displayed: Option<Signal>,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Signal {
    Search,
    Linked,
    Covered,
    Alert,
    Silent,
    Open,
}

impl Relay {
    pub(super) fn load_audio(&mut self, dir: &Path) -> Result<(), Box<dyn Error>> {
        let Some(files) = &self.sounds else {
            return Ok(());
        };
        let mut clips = Vec::with_capacity(3);
        for file in files {
            let path = super::models::rooted(dir, file, true)?;
            let mut bytes = Vec::new();
            std::fs::File::open(path)?
                .take(256_001)
                .read_to_end(&mut bytes)?;
            if bytes.len() > 256_000 {
                return Err("relay sound exceeds 256 kB".into());
            }
            clips.push(Clip::from_wav(&bytes)?);
        }
        if std::env::var_os("PLUSD_VK_FRAMES").is_none()
            && std::env::var_os("PLUSD_MUTE_FX").is_none()
        {
            self.output = Output::open(clips, 0.44)
                .map_err(|e| eprintln!("relay audio: {e}"))
                .ok();
        }
        Ok(())
    }
    fn cue(&mut self, n: usize) {
        if let Some(out) = &mut self.output
            && let Err(e) = out.play(n, 1.)
        {
            eprintln!("relay audio: {e}");
        }
    }
    pub(super) fn validate(
        &self,
        pickup: Point,
        inside: impl Fn(Point) -> bool,
    ) -> Result<(), Box<dyn Error>> {
        if !(1..=4).contains(&self.stations.len())
            || !(0.5..=4.).contains(&self.station_radius)
            || !(1.0..=150.).contains(&self.cover_radius)
            || self
                .stations
                .iter()
                .any(|&p| !inside(p) || distance(p, pickup) <= self.station_radius + 5.)
            || self
                .cues
                .iter()
                .any(|s| s.trim().is_empty() || s.len() > 96 || s.chars().any(char::is_control))
        {
            return Err("invalid alarm relay stations, distances or cues".into());
        }
        Ok(())
    }
    pub(super) fn reset(&mut self) {
        self.state = State::default();
    }
    pub(super) fn track(&mut self, anchor: Option<Point>, pickup: Point) {
        self.state.covered = anchor.is_some_and(|p| distance(p, pickup) <= self.cover_radius);
    }
    pub(super) fn visit(&mut self, p: Point, collected: bool) {
        if self.state.outcome.is_some() {
            return;
        }
        if !self.state.linked
            && self
                .stations
                .iter()
                .any(|&s| distance(s, p) < self.station_radius)
        {
            self.state.linked = true;
            self.cue(0);
            eprintln!("relay: bypass linked");
        }
        if collected {
            self.state.outcome = Some(self.state.linked || self.state.covered);
            self.cue(if self.quiet() { 1 } else { 2 });
            eprintln!(
                "relay: quiet={} linked={} cover={}",
                self.quiet(),
                self.state.linked,
                self.state.covered
            );
        }
    }
    pub(super) fn quiet(&self) -> bool {
        self.state.outcome == Some(true)
    }
    fn signal(&self, g: &Game) -> Signal {
        match self.state.outcome {
            Some(_) if g.enemies.is_empty() && (self.quiet() || g.wave == 1) => Signal::Open,
            Some(true) => Signal::Silent,
            Some(false) => Signal::Alert,
            None if self.state.linked => Signal::Linked,
            None if self.state.covered => Signal::Covered,
            None => Signal::Search,
        }
    }
    pub(super) fn label(&self, g: &Game) -> &str {
        &self.cues[self.signal(g) as usize]
    }
    pub(super) fn upload(
        &mut self,
        g: &Game,
        present: &mut Present<Window>,
        pickup: Point,
        exit: Point,
    ) -> Result<(), Box<dyn Error>> {
        let signal = self.signal(g);
        if self.state.displayed != Some(signal) {
            let mesh = self.markers(signal, pickup, exit);
            present.load_world_layer(CROWD + 1, &mesh.v, mesh.indices())?;
            self.state.displayed = Some(signal);
        }
        Ok(())
    }
    // A double bar means a safe transfer, one bar means the siren is live.
    // The gate lights up only once the sound decision and combat are settled.
    fn markers(&self, signal: Signal, [x, z]: Point, [u, v]: Point) -> Batch {
        let mut b = Batch::default();
        let safe = [0.055, 4.2, 3.2];
        let fire = [4.5, 0.075, 0.009];
        let violet = [2.6, 0.17, 5.3];
        let waiting = matches!(signal, Signal::Search | Signal::Covered | Signal::Linked);
        if waiting {
            let n = if signal == Signal::Search { 1 } else { 2 };
            let color = if n == 1 { violet } else { safe };
            for i in 0..n {
                let dx = (i as f32 - (n - 1) as f32 * 0.5) * 0.28;
                b.add([x + dx, 2.45, z], [0.066, 2.22, 0.066], color);
            }
            for i in 0..16 {
                let (s, c) = (i as f32 * std::f32::consts::TAU / 16.).sin_cos();
                b.add(
                    [x + s * 0.58, 1.59 + c * 0.58, z],
                    [0.10, 0.10, 0.10],
                    color,
                );
            }
            if signal != Signal::Linked {
                for &[sx, sz] in &self.stations {
                    b.add([sx, 1.64, sz], [0.36, 0.075, 0.13], safe);
                    b.add([sx, 1.64, sz], [0.075, 0.36, 0.13], safe);
                }
            }
        }
        let color = match signal {
            Signal::Open => safe,
            Signal::Alert => fire,
            _ => [1.45, 0.37, 0.018],
        };
        for side in [-1., 1.] {
            b.add([u + side * 1.95, 1.75, v], [0.09, 3.5, 0.09], color);
        }
        if signal == Signal::Open {
            b.add([u, 3.48, v], [3.95, 0.09, 0.09], safe);
        }
        b.finish();
        b
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn relay() -> Relay {
        Relay {
            stations: vec![[14., 0.]],
            station_radius: 2.,
            cover_radius: 18.,
            cues: std::array::from_fn(|i| i.to_string()),
            sounds: None,
            output: None,
            state: State::default(),
        }
    }
    #[test]
    fn one_opportunity_latches_until_restart() {
        let mut r = relay();
        let p = [0., 0.];
        let mut g = Game::default();
        r.track(Some([0., 19.]), p);
        assert_eq!(r.signal(&g), Signal::Search);
        r.track(Some([0., 18.]), p);
        assert_eq!(r.signal(&g), Signal::Covered);
        r.visit(p, true);
        r.track(None, p);
        assert!(r.quiet());
        assert_eq!(r.signal(&g), Signal::Open);
        r.reset();
        r.visit(p, true);
        r.track(Some([0., 1.]), p);
        r.visit([14., 0.], true);
        assert!(!r.quiet());
        assert_eq!(r.signal(&g), Signal::Alert);
        g.wave = 1;
        assert_eq!(r.signal(&g), Signal::Open);
        r.reset();
        r.visit([14., 0.], false);
        assert_eq!(r.signal(&g), Signal::Linked);
        r.visit(p, true);
        assert!(r.quiet());
    }
    #[test]
    fn relay_contract_and_world_indicators_are_bounded() {
        let mut r = relay();
        assert!(r.validate([0., 0.], |_| true).is_ok());
        assert!(r.validate([10., 0.], |_| true).is_err());
        assert!(r.validate([0., 0.], |_| false).is_err());
        r.stations = vec![[12., 0.]; 4];
        for signal in [
            Signal::Search,
            Signal::Covered,
            Signal::Linked,
            Signal::Alert,
            Signal::Silent,
            Signal::Open,
        ] {
            let b = r.markers(signal, [0.; 2], [4., -21.]);
            assert!(!b.v.is_empty() && b.v.len() < 768);
            assert!(b.indices().iter().all(|&i| (i as usize) < b.v.len()));
        }
        r.cover_radius = f32::NAN;
        assert!(r.validate([0.; 2], |_| true).is_err());
    }
}
