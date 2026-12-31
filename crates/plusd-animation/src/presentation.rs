//! Artistic sampling of pose clocks only. The host owns root motion, collision,
//! input, contacts and action events. No allocations or game-specific rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cadence {
    Expressive,
    DramaticHold,
    /// Contacts use the current host sample, without intentional delay.
    Contact,
}

impl Cadence {
    fn hz(self) -> f64 {
        match self {
            Self::Expressive => 24.,
            Self::DramaticHold => 12.,
            Self::Contact => 60.,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BodyClock {
    /// Real movement phase accumulated from accepted displacement.
    pub travel: f32,
    /// Host animation time, independent of travel and of the render rate.
    pub idle: f32,
    /// Desired stride contribution, 0 = idle, 1 = full stride.
    pub weight: f32,
}

impl BodyClock {
    fn valid(self) -> bool {
        self.travel.is_finite()
            && self.travel >= 0.
            && self.idle.is_finite()
            && self.idle >= 0.
            && (0.0..=1.).contains(&self.weight)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PresentationClock {
    last: Option<BodyClock>,
    held: BodyClock,
    last_sample: f64,
}

impl PresentationClock {
    /// Samples body clocks on a common wall-clock lattice, never the total
    /// root position. Weight slews independently of the held clip clocks.
    /// Contact windows bypass holding and blending delay. On a seek, reset
    /// or long gap, use the current input rather than chasing old samples.
    pub fn sample(&mut self, input: BodyClock, mode: Cadence) -> Option<BodyClock> {
        if !input.valid() {
            return None;
        }
        let now = f64::from(input.idle);
        let previous = self.last;
        self.last = Some(input);
        let Some(previous) = previous else {
            return Some(self.reset_to(input));
        };
        let then = f64::from(previous.idle);
        let dt = now - then;
        if !(0.0..=0.25).contains(&dt) || input.travel < previous.travel || mode == Cadence::Contact
        {
            return Some(self.reset_to(input));
        }
        if dt == 0. {
            return Some(self.held);
        }
        // Absolute lattice avoids accumulating error when 24 Hz crosses
        // 60/120/144 Hz refresh. Interpolate *clocks* at the latest boundary,
        // not matrices or physics. Never rewind when changing cadence.
        let tick = ((now * mode.hz() + 0.000001) as u64) as f64;
        let at = (tick / mode.hz()).min(now);
        if at > self.last_sample + 0.0000001 {
            let u = ((at - then) / dt).clamp(0., 1.) as f32;
            self.held.travel = previous.travel + (input.travel - previous.travel) * u;
            self.held.idle = at as f32;
            self.last_sample = at;
        }
        // Separate presentation transition; no extra distance is generated.
        // The stride phase freezes if travel stops, while the body settles.
        let change = input.weight - self.held.weight;
        self.held.weight += change.clamp(-8. * dt as f32, 10. * dt as f32);
        Some(self.held)
    }

    fn reset_to(&mut self, input: BodyClock) -> BodyClock {
        self.held = input;
        self.last_sample = f64::from(input.idle);
        input
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(t: f32, weight: f32) -> BodyClock {
        BodyClock {
            travel: t * 0.5,
            idle: t,
            weight,
        }
    }

    #[test]
    fn expressive_and_hold_are_independent_of_display_refresh() {
        for (mode, expected) in [(Cadence::Expressive, 24), (Cadence::DramaticHold, 12)] {
            for display in [60, 120, 144] {
                let mut clock = PresentationClock::default();
                let mut old = clock.sample(input(0., 1.), mode).unwrap();
                let mut changes = 0;
                for i in 1..=display {
                    let t = i as f32 / display as f32;
                    let sample = clock.sample(input(t, 1.), mode).unwrap();
                    assert!(sample.idle >= old.idle && sample.idle <= t + 0.000001);
                    assert!((sample.travel - sample.idle * 0.5).abs() < 0.00001);
                    if sample.idle != old.idle {
                        changes += 1;
                    }
                    old = sample;
                }
                assert_eq!(changes, expected, "{mode:?} at {display}");
            }
        }
    }

    #[test]
    fn moving_hold_continues_idle_with_no_travel() {
        let mut clock = PresentationClock::default();
        let mut last = BodyClock::default();
        for i in 0..=120 {
            last = clock
                .sample(
                    BodyClock {
                        travel: 0.,
                        idle: i as f32 / 120.,
                        weight: 0.,
                    },
                    Cadence::DramaticHold,
                )
                .unwrap();
            assert_eq!(last.travel, 0.);
            assert_eq!(last.weight, 0.);
        }
        assert_eq!(last.idle, 1.);
    }

    #[test]
    fn settle_does_not_generate_distance_and_contact_is_current() {
        let mut c = PresentationClock::default();
        c.sample(input(0., 1.), Cadence::Expressive).unwrap();
        let mut prior = 1.;
        for i in 1..=16 {
            let p = c
                .sample(
                    BodyClock {
                        travel: 0.,
                        idle: i as f32 / 60.,
                        weight: 0.,
                    },
                    Cadence::Expressive,
                )
                .unwrap();
            assert_eq!(p.travel, 0.);
            assert!(p.weight <= prior && p.weight >= 0.);
            prior = p.weight;
        }
        assert_eq!(prior, 0.);
        let contact = input(0.28, 0.72);
        assert_eq!(c.sample(contact, Cadence::Contact), Some(contact));
    }

    #[test]
    fn cadence_switch_seek_pause_and_invalid_input() {
        let mut c = PresentationClock::default();
        let mut prior = BodyClock::default();
        for i in 0..3000 {
            let t = i as f32 / 144.;
            let mode = match i / 137 % 3 {
                0 => Cadence::Expressive,
                1 => Cadence::DramaticHold,
                _ => Cadence::Contact,
            };
            let sample = c.sample(input(t, 0.4), mode).unwrap();
            assert!(sample.idle >= prior.idle && sample.travel >= prior.travel);
            prior = sample;
        }
        let frozen = c
            .sample(input(2999. / 144., 0.4), Cadence::Expressive)
            .unwrap();
        assert_eq!(frozen, prior);
        assert!(c.sample(input(f32::NAN, 1.), Cadence::Contact).is_none());
        let new = input(0., 0.2);
        assert_eq!(c.sample(new, Cadence::Expressive), Some(new));
        c.reset();
        assert_eq!(
            c.sample(input(4., 0.8), Cadence::Expressive),
            Some(input(4., 0.8))
        );
    }
}
