//! Rules for the first playable day. Coordinates and distances use meters.
#![no_std]

mod construction;
mod day;
mod signal;
mod winter;
pub use signal::{SignalLink, SignalStage, aimed_use};
pub use winter::{WEATHER_HZ, WINTER_DEMO_SECONDS, WinterFront, WinterSample};

use construction::Construction;
pub use construction::{BedWork, ConstructionConfig};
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InteractionTarget {
    Food,
    Pup,
    Bed,
    Wood,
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
    construction: Option<Construction>,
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
            construction: None,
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

    pub fn with_construction(
        mut self,
        config: ConstructionConfig,
        ground: impl Fn(f32, f32) -> Option<f32>,
    ) -> Option<Self> {
        self.day.as_ref()?;
        let [x, z] = config.wood;
        ground_height(x, z, &ground)?;
        self.construction = Some(Construction::new(config)?);
        Some(self)
    }

    pub fn bed_work(&self) -> Option<BedWork> {
        self.construction.as_ref().map(|site| site.work)
    }

    pub fn wood_carried(&self) -> u8 {
        self.construction
            .as_ref()
            .map_or(0, |site| site.wood_carried)
    }

    pub fn blueprint_selected(&self) -> bool {
        self.construction
            .as_ref()
            .is_some_and(|site| site.blueprint_selected)
    }

    pub fn toggle_blueprint(&mut self) {
        if !self.day.as_ref().is_some_and(Day::ended)
            && let Some(site) = &mut self.construction
            && site.work == BedWork::Unplaced
        {
            site.blueprint_selected = !site.blueprint_selected;
        }
    }

    pub fn can_hammer(&self) -> bool {
        matches!(self.bed_work(), Some(BedWork::NeedsHammer { .. }))
            && self
                .day
                .as_ref()
                .is_some_and(|day| !day.ended() && in_reach(self.feet, day.config.bed))
    }

    pub fn hammer(&mut self) -> bool {
        if self.can_hammer()
            && let Some(site) = &mut self.construction
        {
            site.strike();
            return true;
        }
        false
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
        matches!(self.bed_work(), None | Some(BedWork::Built))
            && self.interact_with(InteractionTarget::Bed)
    }

    pub fn layout(&self) -> TrialLayout {
        self.layout
    }

    pub fn camera(&self) -> ([f32; 3], f32, f32) {
        let [x, y, z] = self.feet;
        ([x, y + EYE_HEIGHT, z], self.yaw, self.pitch)
    }

    pub fn feet(&self) -> [f32; 3] {
        self.feet
    }

    pub fn progress(&self) -> Progress {
        self.progress
    }

    /// The current playable day contains one child.
    pub fn child_count(&self) -> u8 {
        1
    }

    /// Applies a relative camera turn in radians, independent of the simulation step.
    pub fn look(&mut self, yaw_delta: f32, pitch_delta: f32) {
        if !yaw_delta.is_finite() || !pitch_delta.is_finite() {
            return;
        }
        let turn = core::f32::consts::TAU;
        self.yaw = libm::fmodf(self.yaw + libm::fmodf(yaw_delta, turn), turn);
        self.pitch = (self.pitch + pitch_delta).clamp(-1.25, 1.25);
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
        self.look(
            motion.turn_left.clamp(-1.0, 1.0) * seconds * 1.85,
            motion.look_down.clamp(-1.0, 1.0) * seconds * 1.4,
        );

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
        let target = match self.progress {
            Progress::FindFood => InteractionTarget::Food,
            Progress::Carrying => InteractionTarget::Pup,
            Progress::Fed => return None,
        };
        self.interact_with(target).then_some(self.progress)
    }

    pub fn can_interact(&self, target: InteractionTarget) -> bool {
        if self.day.as_ref().is_some_and(Day::ended) {
            return false;
        }
        match target {
            InteractionTarget::Food => {
                self.progress == Progress::FindFood && in_reach(self.feet, self.layout.food)
            }
            InteractionTarget::Pup => {
                self.progress == Progress::Carrying && in_reach(self.feet, self.layout.pup)
            }
            InteractionTarget::Bed => self.day.as_ref().is_some_and(|day| {
                !day.assigned
                    && in_reach(self.feet, day.config.bed)
                    && match self.bed_work() {
                        Some(BedWork::Unplaced) => self.blueprint_selected(),
                        Some(BedWork::NeedsWood { .. }) => self.wood_carried() > 0,
                        Some(BedWork::NeedsHammer { .. }) => false,
                        Some(BedWork::Built) | None => true,
                    }
            }),
            InteractionTarget::Wood => self
                .construction
                .as_ref()
                .is_some_and(|site| site.wood_available() && in_reach(self.feet, site.config.wood)),
        }
    }

    pub fn can_headpat(&self) -> bool {
        self.day.as_ref().is_none_or(|day| !day.ended()) && in_reach(self.feet, self.layout.pup)
    }

    pub fn interact_with(&mut self, target: InteractionTarget) -> bool {
        if !self.can_interact(target) {
            return false;
        }
        match target {
            InteractionTarget::Food => self.progress = Progress::Carrying,
            InteractionTarget::Pup => self.progress = Progress::Fed,
            InteractionTarget::Bed => {
                if let Some(site) = &mut self.construction
                    && site.work != BedWork::Built
                {
                    site.use_site();
                } else if let Some(day) = &mut self.day {
                    day.assigned = true;
                }
            }
            InteractionTarget::Wood => {
                if let Some(site) = &mut self.construction {
                    site.wood_carried += 1;
                }
            }
        }
        true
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
    fn bed_requires_materials_and_three_strikes_before_assignment() {
        let ground = |_, _| Some(0.0);
        let day = DayConfig {
            bed: LAYOUT.spawn,
            duration_seconds: 60.0,
        };
        let mut game = Game::new(LAYOUT, ground)
            .unwrap()
            .with_day(day, ground)
            .unwrap()
            .with_construction(
                ConstructionConfig {
                    wood: [0.0, 8.0],
                    wood_required: 2,
                },
                ground,
            )
            .unwrap();
        assert!(!game.interact_with(InteractionTarget::Bed));
        game.toggle_blueprint();
        assert!(!game.assign_bed());
        assert!(game.interact_with(InteractionTarget::Bed));
        assert!(!game.interact_with(InteractionTarget::Bed));
        assert!(!game.hammer());
        assert!(game.interact_with(InteractionTarget::Wood));
        assert!(game.interact_with(InteractionTarget::Bed));
        assert_eq!(game.bed_work(), Some(BedWork::NeedsWood { remaining: 1 }));
        assert!(game.interact_with(InteractionTarget::Wood));
        assert!(!game.interact_with(InteractionTarget::Wood));
        assert!(game.interact_with(InteractionTarget::Bed));
        assert_eq!(game.wood_carried(), 0);
        for _ in 0..18 {
            game.step(0.05, FORWARD, ground);
        }
        assert!(!game.hammer());
        for _ in 0..18 {
            game.step(
                0.05,
                Motion {
                    forward: -1.0,
                    ..FORWARD
                },
                ground,
            );
        }
        for _ in 0..2 {
            assert!(game.hammer());
            assert!(!game.assign_bed());
        }
        assert!(game.hammer());
        assert!(!game.hammer());
        assert_eq!(game.bed_work(), Some(BedWork::Built));
        assert!(game.assign_bed());
        assert!(!game.assign_bed());
        game.advance_day(60.0);
        assert_eq!(
            game.day_status(),
            Some(DayStatus::Night(NightReport {
                fed: false,
                rested: true
            }))
        );
    }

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
    fn relative_look_clamps_pitch_and_turns_the_walking_direction() {
        let ground = |_, _| Some(0.0);
        let mut game = Game::new(LAYOUT, ground).unwrap();
        let (before, _, _) = game.camera();
        let right = -core::f32::consts::FRAC_PI_2;
        game.look(right, 10.0);
        assert_eq!(game.camera(), (before, right, 1.25));
        game.look(f32::NAN, -10.0);
        assert_eq!(game.camera(), (before, right, 1.25));
        game.look(0.0, -10.0);
        game.step(0.05, FORWARD, ground);
        let ([x, _, z], _, pitch) = game.camera();
        assert!(x > before[0] && (z - before[2]).abs() < 1e-5);
        assert_eq!(pitch, -1.25);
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
