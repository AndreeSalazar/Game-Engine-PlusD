use std::time::Instant;

use plusd_game::{DayConfig, DayStatus, Game, InteractionTarget, Motion, Progress, TrialLayout};
use plusd_render::{Lighting, Marker};
use plusd_scene::{Camera, View};
use plusd_window::Key;

const METERS_PER_FOOTSTEP: f32 = 1.5;

pub struct Play {
    seed: u32,
    game: Game,
    day: Option<DayConfig>,
    food: Marker,
    targets: [Option<Target>; 3],
    orbital: bool,
    overview: Camera,
    keys: [bool; 8],
    last_tick: Option<Instant>,
    step_distance: f32,
}

#[derive(Default)]
pub struct Tick {
    pub phase_changed: bool,
    pub footstep: bool,
}

struct Target {
    kind: InteractionTarget,
    center: [f32; 3],
    radius: f32,
}

impl Play {
    pub fn new(seed: u32, layout: TrialLayout, day: Option<DayConfig>) -> Option<Self> {
        let ground = |x, z| plusd_terrain::ground_at(seed, x, z);
        let target = |kind, [x, z]: [f32; 2], height, radius| -> Option<Target> {
            Some(Target {
                kind,
                center: [x, ground(x, z)? + height, z],
                radius,
            })
        };
        let game = Game::new(layout, ground)?;
        let game = match day {
            Some(config) => game.with_day(config, ground)?,
            None => game,
        };
        let food = target(InteractionTarget::Food, layout.food, 0.40, 0.40)?;
        let pup = target(InteractionTarget::Pup, layout.pup, 0.49, 0.50)?;
        let bed = match day {
            Some(config) => Some(target(InteractionTarget::Bed, config.bed, 0.19, 0.57)?),
            None => None,
        };
        Some(Self {
            seed,
            game,
            day,
            food: Marker {
                center: food.center,
                radius: food.radius,
                color: [1.0, 0.36, 0.04],
            },
            targets: [Some(food), Some(pup), bed],
            orbital: false,
            overview: Camera::default(),
            keys: [false; 8],
            last_tick: None,
            step_distance: 0.0,
        })
    }

    pub fn title(&self, project_name: &str, cursor_captured: bool) -> String {
        let status = self.game.day_status();
        let hint = if self.orbital {
            "Vista orbital | Flechas: orbitar | W/S: zoom | F1: jugar".into()
        } else if let Some(DayStatus::Night(report)) = status {
            let food = if report.fed {
                "comida lista"
            } else {
                "faltó comida"
            };
            let rest = if report.rested {
                "descanso listo"
            } else {
                "faltó cama"
            };
            format!("{food}, {rest} | R: reiniciar")
        } else {
            let food = match self.game.progress() {
                Progress::FindFood => "Apunta al marcador naranja y pulsa E | WASD + flechas",
                Progress::Carrying => "Apunta al cachorro y pulsa E para alimentarlo",
                Progress::Fed => "Cachorro alimentado | R: reiniciar",
            };
            if status.is_some() {
                let bed = if self.game.bed_assigned() {
                    "Cama asignada"
                } else {
                    "Apunta a la cama y pulsa E"
                };
                format!("{food} | {bed}")
            } else {
                food.into()
            }
        };
        let phase = match status {
            Some(DayStatus::Morning) => " | Mañana",
            Some(DayStatus::Afternoon) => " | Tarde",
            Some(DayStatus::Night(_)) => " | Noche",
            None => "",
        };
        let mouse = if self.orbital {
            ""
        } else if cursor_captured {
            " | Esc: soltar ratón"
        } else {
            " | Clic: mirar con ratón"
        };
        format!(
            "{project_name} | Valle {}{phase} | {hint}{mouse}",
            self.seed
        )
    }

    pub fn is_orbital(&self) -> bool {
        self.orbital
    }

    pub fn mouse_look(&mut self, [x, y]: [f64; 2], sensitivity: f32) {
        if !self.orbital {
            let radians = f64::from(sensitivity);
            self.game.look((-x * radians) as f32, (y * radians) as f32);
        }
    }

    pub fn key(&mut self, key: Key, pressed: bool, repeat: bool) -> Option<InteractionTarget> {
        if matches!(key, Key::F1) && pressed && !repeat {
            self.orbital = !self.orbital;
            self.clear_input();
            return None;
        }
        if self.orbital {
            if pressed {
                match key {
                    Key::Left => self.overview.orbit(-0.065, 0.0),
                    Key::Right => self.overview.orbit(0.065, 0.0),
                    Key::Up => self.overview.orbit(0.0, 0.045),
                    Key::Down => self.overview.orbit(0.0, -0.045),
                    Key::W => self.overview.zoom(0.94),
                    Key::S => self.overview.zoom(1.065),
                    Key::R => self.overview = Camera::default(),
                    _ => {}
                }
            }
            return None;
        }
        let index = match key {
            Key::A => 0,
            Key::D => 1,
            Key::S => 2,
            Key::W => 3,
            Key::Left => 4,
            Key::Right => 5,
            Key::Up => 6,
            Key::Down => 7,
            Key::E => {
                if pressed
                    && !repeat
                    && let Some(target) = self.target(&self.view())
                    && self.game.interact_with(target)
                {
                    match target {
                        InteractionTarget::Bed => eprintln!("Game PlusD bed: Assigned"),
                        _ => eprintln!("Game PlusD trial: {:?}", self.game.progress()),
                    }
                    return Some(target);
                }
                return None;
            }
            Key::R => {
                if pressed
                    && !repeat
                    && let Some(reset) = Self::new(self.seed, self.game.layout(), self.day)
                {
                    *self = reset;
                }
                return None;
            }
            Key::F1 | Key::Escape | Key::H => return None,
        };
        self.keys[index] = pressed;
        None
    }

    pub fn clear_input(&mut self) {
        self.keys.fill(false);
        self.last_tick = None;
        self.step_distance = 0.0;
    }

    pub fn tick(&mut self) -> Tick {
        if self.orbital {
            self.last_tick = None;
            return Tick::default();
        }
        let now = Instant::now();
        let seconds = self
            .last_tick
            .replace(now)
            .map_or(0.0, |last| (now - last).as_secs_f32());
        self.advance(seconds)
    }

    fn advance(&mut self, seconds: f32) -> Tick {
        let previous = self.game.day_status();
        self.game.advance_day(seconds);
        let current = self.game.day_status();
        if previous != current
            && let Some(status) = current
        {
            eprintln!("Game PlusD day: {status:?}");
        }
        let mut tick = Tick {
            phase_changed: previous != current,
            ..Tick::default()
        };
        if !self.keys.contains(&true) {
            return tick;
        }
        let [a, d, s, w, left, right, up, down] = self.keys;
        let axis = |positive, negative| f32::from(i8::from(positive) - i8::from(negative));
        let [x, _, z] = self.game.feet();
        self.game.step(
            seconds,
            Motion {
                strafe: axis(d, a),
                forward: axis(w, s),
                turn_left: axis(left, right),
                look_down: axis(down, up),
            },
            |x, z| plusd_terrain::ground_at(self.seed, x, z),
        );
        let [next_x, _, next_z] = self.game.feet();
        self.step_distance += (next_x - x).hypot(next_z - z);
        if self.step_distance >= METERS_PER_FOOTSTEP {
            self.step_distance -= METERS_PER_FOOTSTEP;
            tick.footstep = true;
        }
        tick
    }

    pub fn view(&self) -> View {
        if self.orbital {
            return self.overview.view();
        }
        let (eye, yaw, pitch) = self.game.camera();
        View::from_eye(eye, yaw, pitch)
    }

    pub fn target(&self, view: &View) -> Option<InteractionTarget> {
        if self.orbital {
            return None;
        }
        self.targets
            .iter()
            .flatten()
            .filter(|target| self.game.can_interact(target.kind))
            .filter_map(|target| {
                view.sphere_hit(target.center, target.radius)
                    .map(|distance| (distance, target.kind))
            })
            .min_by(|left, right| left.0.total_cmp(&right.0))
            .map(|(_, kind)| kind)
    }

    pub fn can_headpat(&self) -> bool {
        !self.orbital
            && self.game.can_headpat()
            && self
                .targets
                .iter()
                .flatten()
                .find(|target| target.kind == InteractionTarget::Pup)
                .is_some_and(|pup| self.view().sphere_hit(pup.center, pup.radius).is_some())
    }

    pub fn food_origin(&self) -> [f32; 3] {
        self.food.center
    }

    pub fn food_available(&self) -> bool {
        self.game.progress() == Progress::FindFood
            && !matches!(self.game.day_status(), Some(DayStatus::Night(_)))
    }

    pub fn food_markers(&self) -> &[Marker] {
        if self.food_available() {
            std::slice::from_ref(&self.food)
        } else {
            &[]
        }
    }

    pub fn fed(&self) -> bool {
        self.game.progress() == Progress::Fed
    }

    pub fn hud(&self) -> Option<plusd_ui::Status> {
        use plusd_ui::{Phase, Ration, Status};
        if self.orbital {
            return None;
        }
        let phase = match self.game.day_status()? {
            DayStatus::Morning => Phase::Morning,
            DayStatus::Afternoon => Phase::Afternoon,
            DayStatus::Night(_) => Phase::Night,
        };
        let ration = match (self.game.progress(), phase) {
            (Progress::Fed, _) => Ration::Fed,
            (_, Phase::Night) => Ration::Missed,
            (Progress::Carrying, _) => Ration::Carrying,
            (Progress::FindFood, _) => Ration::Available,
        };
        Some(Status {
            phase,
            children: self.game.child_count(),
            ration,
        })
    }

    pub fn sleeping(&self) -> bool {
        matches!(self.game.day_status(), Some(DayStatus::Night(report)) if report.rested)
    }

    pub fn is_night(&self) -> bool {
        matches!(self.game.day_status(), Some(DayStatus::Night(_)))
    }

    pub fn lighting(&self) -> Lighting {
        match self.game.day_status() {
            Some(DayStatus::Afternoon) => Lighting {
                sky: [0.64, 0.46, 0.31],
                brightness: 0.82,
            },
            Some(DayStatus::Night(_)) => Lighting {
                sky: [0.034, 0.060, 0.12],
                brightness: 0.28,
            },
            _ => Lighting::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn footsteps_follow_distance_and_pause_when_looking_or_blocked() {
        let layout = TrialLayout {
            spawn: [0.0, 0.0],
            food: [0.0, -1.6],
            pup: [0.0, 1.6],
        };
        let mut play = Play::new(8941, layout, None).unwrap();
        play.key(Key::W, true, false);
        let steps = (0..21).filter(|_| play.advance(0.05).footstep).count();
        assert_eq!(steps, 3);
        play.key(Key::W, false, false);
        play.key(Key::Right, true, false);
        assert!((0..20).all(|_| !play.advance(0.05).footstep));
        play.key(Key::F1, true, false);
        play.key(Key::W, true, false);
        assert!(!play.tick().footstep);
        assert_eq!(play.step_distance, 0.0);

        let edge = TrialLayout {
            spawn: [0.0, -256.0],
            ..layout
        };
        let mut play = Play::new(8941, edge, None).unwrap();
        play.key(Key::W, true, false);
        assert!((0..20).all(|_| !play.advance(0.05).footstep));
    }

    #[test]
    fn aim_selects_only_the_available_target_and_e_applies_its_action() {
        let layout = TrialLayout {
            spawn: [0.0, 0.0],
            food: [0.0, -1.6],
            pup: [0.0, 1.6],
        };
        let day = DayConfig {
            bed: [1.6, 0.0],
            duration_seconds: 60.0,
        };
        let mut play = Play::new(8941, layout, Some(day)).unwrap();
        play.key(Key::E, true, false);
        assert_eq!(play.game.progress(), Progress::FindFood);

        for (index, kind) in [
            InteractionTarget::Food,
            InteractionTarget::Pup,
            InteractionTarget::Bed,
        ]
        .into_iter()
        .enumerate()
        {
            let center = play.targets[index].as_ref().unwrap().center;
            let (eye, yaw, pitch) = play.game.camera();
            let [x, y, z]: [f32; 3] = core::array::from_fn(|axis| center[axis] - eye[axis]);
            play.game
                .look((-x).atan2(-z) - yaw, (-y).atan2(x.hypot(z)) - pitch);
            assert_eq!(play.can_headpat(), kind == InteractionTarget::Pup);
            assert_eq!(play.target(&play.view()), Some(kind));
            assert_eq!(play.key(Key::E, true, false), Some(kind));
            assert_eq!(play.target(&play.view()), None);
            assert_eq!(play.can_headpat(), kind == InteractionTarget::Pup);
        }
        assert!(play.fed());
        assert!(play.game.bed_assigned());
        play.key(Key::F1, true, false);
        assert!(play.is_orbital());
        assert_eq!(play.target(&play.view()), None);
        assert!(!play.can_headpat());
    }

    #[test]
    fn mouse_turns_both_axes_in_first_person_only() {
        let layout = TrialLayout {
            spawn: [0.0, 0.0],
            food: [0.0, -1.6],
            pup: [0.0, 1.6],
        };
        let mut play = Play::new(8941, layout, None).unwrap();
        let (eye, yaw, pitch) = play.game.camera();
        play.mouse_look([120.0, 80.0], 0.0025);
        let (after, right, down) = play.game.camera();
        assert_eq!(after, eye);
        assert!(right < yaw && down > pitch);
        play.key(Key::F1, true, false);
        play.mouse_look([120.0, 80.0], 0.0025);
        assert_eq!(play.game.camera(), (after, right, down));
    }
}
