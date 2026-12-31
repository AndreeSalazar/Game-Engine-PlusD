//! Generic detail policy. Visibility is not gameplay authority.
#![forbid(unsafe_code)]
use crate::profile::CpuTier;
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Detail {
    S0,
    S1,
    S2,
    S3,
    S4,
}
#[derive(Debug, Clone, Copy)]
pub struct Signals {
    pub critical: bool,
    pub imminent: bool,
    pub local: bool,
    pub future_consequence: bool,
    pub visible: bool,
}
pub fn target(s: Signals) -> Detail {
    if s.critical {
        Detail::S0
    } else if s.imminent {
        Detail::S1
    } else if s.local || s.visible {
        Detail::S2
    } else if s.future_consequence {
        Detail::S3
    } else {
        Detail::S4
    }
}
pub struct Level {
    current: Detail,
    pending: Detail,
    count: u8,
}
impl Level {
    pub fn new(initial: Detail) -> Self {
        Self {
            current: initial,
            pending: initial,
            count: 0,
        }
    }
    pub fn update(&mut self, s: Signals) -> Detail {
        let requested = target(s);
        if requested <= self.current {
            self.current = requested;
            self.pending = requested;
            self.count = 0;
        } else {
            if requested != self.pending {
                self.pending = requested;
                self.count = 1;
            } else {
                self.count = self.count.saturating_add(1);
            }
            if self.count >= 3 {
                self.current = requested;
                self.count = 0;
            }
        }
        self.current
    }
}
/// Optional decision cadence at a fixed 60Hz game tick. S0 remains critical
/// every tick. S4 has no individual scheduled update: sector events own it.
pub fn due(level: Detail, tier: CpuTier, id: u64, tick: u64) -> bool {
    let enthusiast = matches!(tier, CpuTier::Enthusiast | CpuTier::Laboratory);
    let period = match (level, enthusiast) {
        (Detail::S0, _) => return true,
        (Detail::S1, true) => 1,
        (Detail::S1, false) => 2,
        (Detail::S2, true) => 4,
        (Detail::S2, false) => 6,
        (Detail::S3, true) => 6,
        (Detail::S3, false) => 12,
        (Detail::S4, _) => return false,
    };
    tick % period == id % period
}
#[cfg(test)]
mod tests {
    use super::*;
    fn remote() -> Signals {
        Signals {
            critical: false,
            imminent: false,
            local: false,
            future_consequence: false,
            visible: false,
        }
    }
    #[test]
    fn offscreen_danger_never_demoted() {
        let mut s = remote();
        s.critical = true;
        assert_eq!(target(s), Detail::S0);
        s.critical = false;
        s.imminent = true;
        assert_eq!(target(s), Detail::S1);
    }
    #[test]
    fn visibility_is_not_exclusive() {
        let mut s = remote();
        s.local = true;
        assert_eq!(target(s), Detail::S2);
        s.local = false;
        s.future_consequence = true;
        assert_eq!(target(s), Detail::S3);
        s.future_consequence = false;
        s.visible = true;
        assert_eq!(target(s), Detail::S2);
    }
    #[test]
    fn immediate_promotion_delayed_demotion() {
        let mut level = Level::new(Detail::S4);
        let mut s = remote();
        s.imminent = true;
        assert_eq!(level.update(s), Detail::S1);
        assert_eq!(level.update(remote()), Detail::S1);
        assert_eq!(level.update(remote()), Detail::S1);
        assert_eq!(level.update(remote()), Detail::S4);
    }
    #[test]
    fn fixed_tick_and_cadence() {
        for tier in [
            CpuTier::Compatibility,
            CpuTier::Standard,
            CpuTier::Enthusiast,
            CpuTier::Laboratory,
        ] {
            assert!((0..60).all(|t| due(Detail::S0, tier, 44, t)));
            assert!((0..60).all(|t| !due(Detail::S4, tier, 44, t)));
        }
        for (d, std, ent) in [
            (Detail::S1, 30, 60),
            (Detail::S2, 10, 15),
            (Detail::S3, 5, 10),
        ] {
            assert_eq!(
                (0..60)
                    .filter(|t| due(d, CpuTier::Standard, 13, *t))
                    .count(),
                std
            );
            assert_eq!(
                (0..60)
                    .filter(|t| due(d, CpuTier::Enthusiast, 13, *t))
                    .count(),
                ent
            );
        }
    }
}
