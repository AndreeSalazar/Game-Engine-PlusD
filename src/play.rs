use std::time::Instant;

use plusd_game::{Game, Motion, Progress, TrialLayout};
use plusd_render::Marker;
use plusd_scene::{Camera, View};
use plusd_window::Key;

pub struct Play {
    seed: u32,
    game: Game,
    food: Marker,
    orbital: bool,
    overview: Camera,
    keys: [bool; 8],
    last_tick: Option<Instant>,
}

impl Play {
    pub fn new(seed: u32, layout: TrialLayout) -> Option<Self> {
        let ground = |x, z| plusd_terrain::ground_at(seed, x, z);
        let [x, z] = layout.food;
        Some(Self {
            seed,
            game: Game::new(layout, ground)?,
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
        let hint = if self.orbital {
            "Vista orbital | Flechas: orbitar | W/S: zoom | F1: jugar"
        } else {
            match self.game.progress() {
                Progress::FindFood => "Busca el marcador naranja y pulsa E | WASD + flechas",
                Progress::Carrying => "Acércate al cachorro y pulsa E para alimentarlo",
                Progress::Fed => "Cachorro alimentado | R: reiniciar",
            }
        };
        format!("{project_name} | Valle {} | {hint}", self.seed)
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
                if pressed
                    && !repeat
                    && let Some(progress) = self.game.interact()
                {
                    eprintln!("Game PlusD trial: {progress:?}");
                }
                return;
            }
            Key::R => {
                if pressed
                    && !repeat
                    && let Some(reset) = Self::new(self.seed, self.game.layout())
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

    pub fn moving(&self) -> bool {
        self.keys.contains(&true)
    }

    pub fn tick(&mut self) {
        if !self.moving() {
            self.last_tick = None;
            return;
        }
        let now = Instant::now();
        let seconds = self
            .last_tick
            .replace(now)
            .map_or(0.0, |last| (now - last).as_secs_f32());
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
    }

    pub fn view(&self) -> View {
        if self.orbital {
            return self.overview.view();
        }
        let (eye, yaw, pitch) = self.game.camera();
        View::from_eye(eye, yaw, pitch)
    }

    pub fn food_markers(&self) -> &[Marker] {
        if self.game.progress() == Progress::FindFood {
            std::slice::from_ref(&self.food)
        } else {
            &[]
        }
    }

    pub fn fed(&self) -> bool {
        self.game.progress() == Progress::Fed
    }
}
