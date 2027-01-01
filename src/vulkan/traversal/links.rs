//! The input still controls the route. Bridge poses have no root motion.
use super::{Mode, Run, ease};
use crate::coast::director::TraversalLink as Link;

#[derive(Default)]
pub(super) struct Links {
    pub(super) enabled: bool,
    active: Option<Link>,
    phase: f32,
    previous: f32,
    neutral: f32,
    from: f32,
}

impl Links {
    pub(super) fn sample(&self) -> Option<(Link, f32)> {
        self.active.map(|link| (link, self.phase))
    }
    pub(super) fn cancel(&mut self) {
        self.active = None;
        self.previous = 0.;
        self.phase = 0.;
    }
    pub(super) fn drive(&self, input: f32) -> f32 {
        if matches!(self.active, Some(Link::BrakeRight | Link::BrakeLeft)) {
            self.from + (input - self.from) * ease(self.phase)
        } else {
            input
        }
    }
    fn begin(&mut self, kind: Link) {
        self.active = Some(kind);
        self.phase = 0.;
    }
    pub(super) fn advance(
        &mut self,
        dt: f32,
        mode: Mode,
        charge: f32,
        guard: bool,
        front: f32,
        side: f32,
    ) {
        if !self.enabled || guard {
            self.cancel();
            return;
        }
        if let Some(kind) = self.active {
            self.phase += dt
                / match kind {
                    Link::Stand => 0.39,
                    Link::Push => 0.32,
                    _ => 0.34,
                };
            if self.phase >= 1. {
                self.active = None;
            }
        }
        if matches!(mode, Mode::Floor | Mode::Roof) {
            if front > 0.
                && (charge > 0.60 || (self.active == Some(Link::Stand) && self.phase < 0.48))
            {
                self.begin(Link::Push);
            } else if charge > 0.60 && side == 0. && front == 0. {
                self.begin(Link::Stand);
            } else if front <= 0. && self.active == Some(Link::Push)
                || (front != 0. || side != 0.) && self.active == Some(Link::Stand)
            {
                self.cancel();
            }
        } else if matches!(mode, Mode::Rise | Mode::Orbit) {
            if side == 0. {
                self.previous = self.drive(self.previous);
                self.active = None;
                self.neutral += dt;
                if self.neutral > 0.065 {
                    self.previous = 0.;
                }
            } else {
                if self.previous * side < 0. {
                    self.from = self.drive(self.previous);
                    self.begin(if side > 0. {
                        Link::BrakeRight
                    } else {
                        Link::BrakeLeft
                    });
                }
                self.neutral = 0.;
                self.previous = side;
            }
        }
    }
}

impl Run {
    pub(in crate::session) fn pressure(&self) -> f32 {
        if self.charge > 0. {
            return ease(self.charge / 0.74) * (0.94 - 0.51 * ease((self.charge - 0.91) / 0.38));
        }
        if let Some((link, phase)) = self.links.sample() {
            return match link {
                Link::Stand => 0.43 * (1. - ease(phase)),
                Link::Push => 0.68 * (1. - ease(phase)),
                _ => 0.70 * (std::f32::consts::PI * phase).sin(),
            };
        }
        if self.mode == Mode::Air && self.spin() {
            return 0.46 * (1. - ease(self.age / 0.43));
        }
        0.48 * ease(self.approach)
    }

    pub(in crate::session) fn replay(&mut self, route: &str, frames: u32, held: &mut [bool; 8]) {
        held.fill(false);
        let chain = matches!(route, "switch" | "switch_left");
        let intro = route == "entrada";
        self.focus = if chain {
            frames < 125
        } else {
            intro && frames < 148
        };
        let delay = if chain {
            125
        } else if intro {
            180
        } else {
            0
        };
        let Some(f) = frames.checked_sub(delay) else {
            self.grab = false;
            return;
        };
        let orbit = chain || matches!(route, "tower" | "kick" | "left" | "entrada");
        held[3] = f < 354;
        let right = !matches!(route, "left" | "switch_left");
        let reverse = chain && (198..255).contains(&f);
        held[usize::from(right ^ reverse)] = orbit && (149..315).contains(&f);
        self.grab = f < match route {
            "kick_low" => 99,
            "kick" | "entrada" => 201,
            "kick_high" => 200,
            _ => 354,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn turning_twice_keeps_contact_and_both_routes_reach_the_roof() {
        for route in ["switch", "switch_left"] {
            let mut run = Run {
                expressive: true,
                ..Default::default()
            };
            run.links.enabled = true;
            let mut b = super::super::Body {
                pos: [0., 14.],
                ..Default::default()
            };
            let mut seen = [false; 4];
            let mut held = [false; 8];
            let mut previous = 0.;
            for frame in 0..545 {
                run.replay(route, frame, &mut held);
                let cmd = [
                    u8::from(held[1]) as f32 - u8::from(held[0]) as f32,
                    u8::from(held[3]) as f32,
                ];
                for _ in 0..2 {
                    run.step(&mut b, [4.2, 11.5], cmd, 1. / 120., |_| 0.);
                    if let Some((gesture, phase)) = run.links.sample() {
                        seen[gesture as usize] = true;
                        assert!((0.0..=1.).contains(&phase));
                        if run.mode == Mode::Orbit {
                            assert!((b.pos[0].hypot(b.pos[1]) - 4.94).abs() < 0.001);
                            assert!((run.side - previous).abs() < 0.08);
                        }
                    }
                    assert!((0.0..=1.).contains(&run.pressure()));
                    previous = run.side;
                }
            }
            assert_eq!(seen, [true, false, true, true]);
            assert_eq!(run.mode, Mode::Roof);
        }
    }
}
