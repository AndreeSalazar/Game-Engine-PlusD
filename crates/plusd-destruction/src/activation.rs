//! Pure distance policy for staged destruction. World streaming and contact are separate.
#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
pub enum Phase {
    #[default]
    Distant,
    Prepare,
    Armed,
    Active,
}

impl Phase {
    pub fn label(self) -> &'static str {
        match self {
            Self::Distant => "distant",
            Self::Prepare => "prepare",
            Self::Armed => "armed",
            Self::Active => "active",
        }
    }
}

/// Distances in metres, outermost first. Each band has its own hysteresis.
#[derive(Clone, Copy, Debug)]
pub struct Proximity {
    enter: [f32; 3],
    leave: [f32; 3],
    phase: Phase,
}

impl Proximity {
    pub fn new(enter: [f32; 3], leave: [f32; 3]) -> Option<Self> {
        let valid = enter
            .iter()
            .chain(&leave)
            .all(|x| x.is_finite() && *x > 0.0)
            && (0..3).all(|i| leave[i] > enter[i])
            && (0..2).all(|i| enter[i] > leave[i + 1]);
        valid.then_some(Self {
            enter,
            leave,
            phase: Phase::Distant,
        })
    }

    pub fn update(&mut self, distance: f32, prepared: bool) -> Phase {
        let previous = self.phase;
        let inside = |i: usize, band: Phase| {
            distance.is_finite()
                && distance >= 0.0
                && distance
                    <= if previous >= band {
                        self.leave[i]
                    } else {
                        self.enter[i]
                    }
        };
        self.phase = if prepared && inside(2, Phase::Active) {
            Phase::Active
        } else if prepared && inside(1, Phase::Armed) {
            Phase::Armed
        } else if inside(0, Phase::Prepare) {
            Phase::Prepare
        } else {
            Phase::Distant
        };
        self.phase
    }

    pub fn phase(self) -> Phase {
        self.phase
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bands() -> Proximity {
        Proximity::new([24.0, 12.0, 6.5], [28.0, 15.0, 8.0]).unwrap()
    }

    #[test]
    fn stages_and_hysteresis_without_implied_impact() {
        let mut p = bands();
        let cases = [
            (30.0, Phase::Distant),
            (20.0, Phase::Prepare),
            (11.0, Phase::Armed),
            (6.5, Phase::Active),
            (7.8, Phase::Active),
            (8.1, Phase::Armed),
            (13.0, Phase::Armed),
            (15.1, Phase::Prepare),
            (27.0, Phase::Prepare),
            (28.1, Phase::Distant),
        ];
        for (d, expected) in cases {
            assert_eq!(p.update(d, true), expected, "{d} m");
        }
    }

    #[test]
    fn teleport_waits_for_data_and_invalid_distance_fails_closed() {
        let mut p = bands();
        assert_eq!(p.update(0.0, false), Phase::Prepare);
        assert_eq!(p.update(0.0, true), Phase::Active);
        assert_eq!(p.update(f32::NAN, true), Phase::Distant);
        assert_eq!(p.update(-1.0, true), Phase::Distant);
        assert!(Proximity::new([10.0, 9.0, 5.0], [11.0, 10.1, 6.0]).is_none());
    }
}
