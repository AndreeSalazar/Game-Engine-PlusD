//! Rules for the first playable day. Coordinates and distances use meters.
#![no_std]

mod day;

use day::Day;
pub use day::{DayConfig, DayStatus, NightReport};

const REACH_SQUARED: f32 = 2.2 * 2.2;
const SPEED: f32 = 4.5;
const EYE_HEIGHT: f32 = 1.66;

#[derive(Clone, Copy)]
pub struct TrialLayout {
    pub spawn: [f32; 2],
    pub food: [f32; 2],
    pub pup: [f32; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    FindFood,
    Carrying,
    Fed,
}

#[derive(Clone, Copy)]
pub struct Motion {
    pub strafe: f32,
    pub forward: f32,
    pub turn_left: f32,
    pub look_down: f32,
}

pub struct Game {
    layout: TrialLayout,
    feet: [f32; 3],
    yaw: f32,
    pitch: f32,
    progress: Progress,
    day: Option<Day>,
}

impl Game {
    pub fn new(layout: TrialLayout, ground: impl Fn(f32, f32) -> Option<f32>) -> Option<Self> {
        let [x, z] = layout.spawn;
        for [x, z] in [layout.food, layout.pup] {
            ground_height(x, z, &ground)?;
        }
        Some(Self {
            layout,
            feet: [x, ground_height(x, z, &ground)?, z],
            yaw: 0.0,
            pitch: 0.11,
            progress: Progress::FindFood,
            day: None,
        })
    }

    pub fn with_day(
        mut self,
        config: DayConfig,
        ground: impl Fn(f32, f32) -> Option<f32>,
    ) -> Option<Self> {
        let [x, z] = config.bed;
        ground_height(x, z, &ground)?;
        self.day = Some(Day::new(config)?);
        Some(self)
    }

    pub fn advance_day(&mut self, seconds: f32) {
        if let Some(day) = &mut self.day {
            day.advance(seconds);
        }
    }

    pub fn day_status(&self) -> Option<DayStatus> {
        self.day
            .as_ref()
            .map(|day| day.status(self.progress == Progress::Fed))
    }

    pub fn bed_assigned(&self) -> bool {
        self.day.as_ref().is_some_and(|day| day.assigned)
    }

    pub fn assign_bed(&mut self) -> bool {
        let Some(day) = &mut self.day else {
            return false;
        };
        if day.ended() || day.assigned || !in_reach(self.feet, day.config.bed) {
            return false;
        }
        day.assigned = true;
        true
    }

    pub fn layout(&self) -> TrialLayout {
        self.layout
    }

    pub fn camera(&self) -> ([f32; 3], f32, f32) {
        let [x, y, z] = self.feet;
        ([x, y + EYE_HEIGHT, z], self.yaw, self.pitch)
    }

    pub fn progress(&self) -> Progress {
        self.progress
    }

    pub fn step(&mut self, seconds: f32, motion: Motion, ground: impl Fn(f32, f32) -> Option<f32>) {
        if ![
            seconds,
            motion.strafe,
            motion.forward,
            motion.turn_left,
            motion.look_down,
        ]
        .iter()
        .all(|value| value.is_finite())
        {
            return;
        }
        let seconds = seconds.clamp(0.0, 0.05);
        self.yaw = libm::fmodf(
            self.yaw + motion.turn_left.clamp(-1.0, 1.0) * seconds * 1.85,
            core::f32::consts::TAU,
        );
        self.pitch =
            (self.pitch + motion.look_down.clamp(-1.0, 1.0) * seconds * 1.4).clamp(-1.25, 1.25);

        let strafe = motion.strafe.clamp(-1.0, 1.0);
        let forward = motion.forward.clamp(-1.0, 1.0);
        let magnitude = libm::sqrtf(strafe * strafe + forward * forward).max(1.0);
        let distance = seconds * SPEED / magnitude;
        let (sin, cos) = libm::sincosf(self.yaw);
        let [x, _, z] = self.feet;
        let next_x = x + (cos * strafe - sin * forward) * distance;
        let next_z = z - (sin * strafe + cos * forward) * distance;
        if let Some(height) = ground_height(next_x, next_z, &ground) {
            self.feet = [next_x, height, next_z];
        }
    }

    /// The phase advances once per successful interaction and tracks the carried ration.
    pub fn interact(&mut self) -> Option<Progress> {
        if self.day.as_ref().is_some_and(Day::ended) {
            return None;
        }
        self.progress = match self.progress {
            Progress::FindFood if in_reach(self.feet, self.layout.food) => Progress::Carrying,
            Progress::Carrying if in_reach(self.feet, self.layout.pup) => Progress::Fed,
            _ => return None,
        };
        Some(self.progress)
    }
}

fn in_reach([x, _, z]: [f32; 3], [target_x, target_z]: [f32; 2]) -> bool {
    let dx = x - target_x;
    let dz = z - target_z;
    dx * dx + dz * dz <= REACH_SQUARED
}

fn ground_height(x: f32, z: f32, ground: &impl Fn(f32, f32) -> Option<f32>) -> Option<f32> {
    if !x.is_finite() || !z.is_finite() {
        return None;
    }
    ground(x, z).filter(|height| height.is_finite())
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAYOUT: TrialLayout = TrialLayout {
        spawn: [0.0, 9.0],
        food: [0.0, 3.0],
        pup: [0.0, -5.0],
    };

    const FORWARD: Motion = Motion {
        strafe: 0.0,
        forward: 1.0,
        turn_left: 0.0,
        look_down: 0.0,
    };

    #[test]
    fn food_is_collected_and_delivered_once_within_reach() {
        let ground = |_, _| Some(2.0);
        let mut game = Game::new(LAYOUT, ground).unwrap();
        assert_eq!(game.interact(), None);
        for _ in 0..22 {
            game.step(0.05, FORWARD, ground);
        }
        assert_eq!(game.interact(), Some(Progress::Carrying));
        assert_eq!(game.interact(), None);
        for _ in 0..36 {
            game.step(0.05, FORWARD, ground);
        }
        assert_eq!(game.interact(), Some(Progress::Fed));
        assert_eq!(game.interact(), None);
    }

    #[test]
    fn camera_follows_ground_and_stays_inside_world() {
        let ground = |_, z: f32| (z >= 0.0).then_some(z * 0.5);
        let layout = TrialLayout {
            pup: [0.0, 0.0],
            ..LAYOUT
        };
        let mut game = Game::new(layout, ground).unwrap();
        for _ in 0..80 {
            game.step(0.05, FORWARD, ground);
        }
        let ([_, eye_y, z], _, _) = game.camera();
        assert!((0.0..=0.23).contains(&z));
        assert_eq!(eye_y, z * 0.5 + EYE_HEIGHT);
    }

    #[test]
    fn caller_can_move_the_trial_and_invalid_locations_fail() {
        let layout = TrialLayout {
            spawn: [20.0, 9.0],
            food: [20.0, 9.0],
            pup: [20.0, 8.0],
        };
        let ground = |x: f32, _| (x >= 20.0).then_some(2.0);
        let mut game = Game::new(layout, ground).unwrap();
        assert_eq!(game.interact(), Some(Progress::Carrying));
        assert_eq!(game.interact(), Some(Progress::Fed));
        assert!(
            Game::new(
                TrialLayout {
                    food: [19.0, 9.0],
                    ..layout
                },
                ground
            )
            .is_none()
        );
    }

    #[test]
    fn sunset_reports_each_need_and_closes_interactions() {
        let ground = |_, _| Some(0.0);
        let layout = TrialLayout {
            spawn: [0.0, 0.0],
            food: [0.0, 0.0],
            pup: [0.0, 0.0],
        };
        let day = DayConfig {
            bed: [0.0, 0.0],
            duration_seconds: 60.0,
        };
        for (fed, rested) in [(true, true), (true, false), (false, true), (false, false)] {
            let mut game = Game::new(layout, ground)
                .unwrap()
                .with_day(day, ground)
                .unwrap();
            assert_eq!(game.day_status(), Some(DayStatus::Morning));
            game.advance_day(f32::NAN);
            game.advance_day(29.0);
            assert_eq!(game.day_status(), Some(DayStatus::Morning));
            if fed {
                assert_eq!(game.interact(), Some(Progress::Carrying));
                assert_eq!(game.interact(), Some(Progress::Fed));
            }
            if rested {
                assert!(game.assign_bed());
                assert!(!game.assign_bed());
            }
            game.advance_day(1.0);
            assert_eq!(game.day_status(), Some(DayStatus::Afternoon));
            game.advance_day(30.0);
            assert_eq!(
                game.day_status(),
                Some(DayStatus::Night(NightReport { fed, rested }))
            );
            assert_eq!(game.interact(), None);
            assert!(!game.assign_bed());
        }
    }

    #[test]
    fn bed_requires_reach_and_valid_settings() {
        let ground = |_, _| Some(0.0);
        let day = DayConfig {
            bed: [0.0, -9.0],
            duration_seconds: 60.0,
        };
        let new = || Game::new(LAYOUT, ground).unwrap();
        assert!(
            new()
                .with_day(
                    DayConfig {
                        duration_seconds: 0.0,
                        ..day
                    },
                    ground
                )
                .is_none()
        );
        assert!(new().with_day(day, |_, _| None).is_none());
        let mut game = new().with_day(day, ground).unwrap();
        assert!(!game.assign_bed());
    }
}
