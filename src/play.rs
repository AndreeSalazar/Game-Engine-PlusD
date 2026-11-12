use std::time::Instant;

use plusd_game::{DayConfig, DayStatus, Game, Motion, Progress, TrialLayout};
use plusd_render::{Lighting, Marker};
use plusd_scene::{Camera, View};
use plusd_window::Key;

pub struct Play {
    seed: u32,
    game: Game,
    day: Option<DayConfig>,
    food: Marker,
    orbital: bool,
    overview: Camera,
    keys: [bool; 8],
    last_tick: Option<Instant>,
}

impl Play {
    pub fn new(seed: u32, layout: TrialLayout, day: Option<DayConfig>) -> Option<Self> {
        let ground = |x, z| plusd_terrain::ground_at(seed, x, z);
        let [x, z] = layout.food;
        let game = Game::new(layout, ground)?;
        let game = match day {
            Some(config) => game.with_day(config, ground)?,
            None => game,
        };
        Some(Self {
            seed,
            game,
            day,
            food: Marker {
                center: [x, ground(x, z)? + 0.40, z],
                radius: 0.40,
                color: [1.0, 0.36, 0.04],
            },
            orbital: false,
            overview: Camera::default(),
            keys: [false; 8],
            last_tick: None,
        })
    }

    pub fn title(&self, project_name: &str) -> String {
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
                Progress::FindFood => "Busca el marcador naranja y pulsa E | WASD + flechas",
                Progress::Carrying => "Acércate al cachorro y pulsa E para alimentarlo",
                Progress::Fed => "Cachorro alimentado | R: reiniciar",
            };
            if status.is_some() {
                let bed = if self.game.bed_assigned() {
                    "Cama asignada"
                } else {
                    "E junto a la cama para asignarla"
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
        format!("{project_name} | Valle {}{phase} | {hint}", self.seed)
    }

    pub fn key(&mut self, key: Key, pressed: bool, repeat: bool) {
        if matches!(key, Key::F1) && pressed && !repeat {
            self.orbital = !self.orbital;
            self.clear_input();
            return;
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
            return;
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
                if pressed && !repeat {
                    if let Some(progress) = self.game.interact() {
                        eprintln!("Game PlusD trial: {progress:?}");
                    } else if self.game.assign_bed() {
                        eprintln!("Game PlusD bed: Assigned");
                    }
                }
                return;
            }
            Key::R => {
                if pressed
                    && !repeat
                    && let Some(reset) = Self::new(self.seed, self.game.layout(), self.day)
                {
                    *self = reset;
                }
                return;
            }
            Key::F1 => return,
        };
        self.keys[index] = pressed;
    }

    pub fn clear_input(&mut self) {
        self.keys.fill(false);
        self.last_tick = None;
    }

    pub fn tick(&mut self) -> bool {
        if self.orbital {
            self.last_tick = None;
            return false;
        }
        let now = Instant::now();
        let seconds = self
            .last_tick
            .replace(now)
            .map_or(0.0, |last| (now - last).as_secs_f32());
        let previous = self.game.day_status();
        self.game.advance_day(seconds);
        let current = self.game.day_status();
        if previous != current
            && let Some(status) = current
        {
            eprintln!("Game PlusD day: {status:?}");
        }
        if !self.keys.contains(&true) {
            return previous != current;
        }
        let [a, d, s, w, left, right, up, down] = self.keys;
        let axis = |positive, negative| f32::from(i8::from(positive) - i8::from(negative));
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
        previous != current
    }

    pub fn view(&self) -> View {
        if self.orbital {
            return self.overview.view();
        }
        let (eye, yaw, pitch) = self.game.camera();
        View::from_eye(eye, yaw, pitch)
    }

    pub fn food_markers(&self) -> &[Marker] {
        if self.game.progress() == Progress::FindFood
            && !matches!(self.game.day_status(), Some(DayStatus::Night(_)))
        {
            std::slice::from_ref(&self.food)
        } else {
            &[]
        }
    }

    pub fn fed(&self) -> bool {
        self.game.progress() == Progress::Fed
    }

    pub fn sleeping(&self) -> bool {
        matches!(self.game.day_status(), Some(DayStatus::Night(report)) if report.rested)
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
