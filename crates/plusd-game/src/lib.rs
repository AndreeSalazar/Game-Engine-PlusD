//! Rules for the first playable food delivery. Coordinates and distances use meters.
#![no_std]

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
        })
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
        self.progress = match self.progress {
            Progress::FindFood if self.in_reach(self.layout.food) => Progress::Carrying,
            Progress::Carrying if self.in_reach(self.layout.pup) => Progress::Fed,
            _ => return None,
        };
        Some(self.progress)
    }

    fn in_reach(&self, [target_x, target_z]: [f32; 2]) -> bool {
        let dx = self.feet[0] - target_x;
        let dz = self.feet[2] - target_z;
        dx * dx + dz * dz <= REACH_SQUARED
    }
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
}
