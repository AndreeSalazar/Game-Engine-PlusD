//! Data-driven presentation policy. Content labels and tuning are supplied
//! by the authored project; this carrier does not alter encounter mechanics.
use serde::Deserialize;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Profile {
    pub action: bool,
    pub grip_track: Option<String>,
    #[serde(default)]
    pub visual_socket: Option<super::visual_socket::Recipe>,
    pub gain_per_event: u16,
    pub aura_peak: f32,
    pub labels: [String; 6],
}
impl Profile {
    pub(super) fn valid(&self) -> bool {
        self.grip_track
            .as_ref()
            .is_none_or(|s| self.action && !s.is_empty() && s.len() <= 128)
            && self
                .visual_socket
                .as_ref()
                .is_none_or(super::visual_socket::Recipe::valid)
            && (1..=1000).contains(&self.gain_per_event)
            && (1.0..=2.0).contains(&self.aura_peak)
            && self
                .labels
                .iter()
                .all(|s| !s.trim().is_empty() && s.len() <= 96 && !s.chars().any(char::is_control))
    }
}
#[derive(Default)]
pub(super) struct Meter {
    reserve: u16,
    active: u16,
    spend: bool,
}
impl Meter {
    pub(super) fn event(&mut self, gain: u16) {
        self.reserve = self.reserve.saturating_add(gain).min(1000)
    }
    pub(super) fn full(&self) -> bool {
        self.reserve == 1000
    }
    pub(super) fn release_full(&self) -> bool {
        self.active == 1000
    }
    pub(super) fn fraction(&self) -> f32 {
        f32::from(self.reserve) / 1000.
    }
    pub(super) fn visual_fraction(&self) -> f32 {
        f32::from(self.active.max(self.reserve)) / 1000.
    }
    pub(super) fn begin(&mut self) {
        self.active = self.reserve;
        self.spend = self.full();
    }
    pub(super) fn at_release(&mut self) {
        if self.spend {
            self.reserve = 0;
            self.spend = false;
        }
    }
}
#[cfg(test)]
#[test]
fn meter_accumulates_events_and_releases_only_at_full() {
    let mut m = Meter::default();
    m.event(350);
    m.begin();
    m.at_release();
    assert_eq!(m.fraction(), 0.35);
    m.event(650);
    assert!(m.full());
    m.begin();
    m.at_release();
    assert_eq!(m.fraction(), 0.);
    assert_eq!(m.visual_fraction(), 1.);
    m.event(300);
    assert_eq!(m.fraction(), 0.3);
    m.begin();
    assert_eq!(m.visual_fraction(), 0.3);
}
