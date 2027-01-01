//! Scene session. Owns navigation, camera, input and the bridge from gameplay to Present.
use crate::{
    coast,
    project::{Controller, Project},
};
use plusd_animation::{BodyClock, Cadence, PresentationClock};
use plusd_scene::View;
use plusd_vulkan::{Present, TerrainView};
use plusd_window::{Key, Window};
use std::{error::Error, path::Path, time::Instant};
#[path = "traversal.rs"]
mod traversal;

pub(super) struct Session {
    run: traversal::Run,
    project: Option<Project>,
    night_vision: crate::night_vision::NightVision,
    controller: Controller,
    coast: Option<coast::Coast>,
    seed: u32,
    xz: [f32; 2],
    yaw: f32,
    pitch: f32,
    orbit_distance: f32,
    follow_eye: Option<[f32; 3]>,
    free_eye: Option<[f32; 3]>,
    actor_delta: [f32; 4],
    walk_weight: f32,
    pose_style: bool,
    pose_clock: PresentationClock,
    idle_time: f32,
    authored_elapsed: f32,
    smoke_trail: Option<plusd_vulkan::SmokeTrail>,
    smoke_fixed: bool,
    hold_pose: bool,
    material_view: usize,
    velocity: [f32; 2],
    walk_time: f32,
    held: [bool; 8],
    run_held: bool,
    tick: Option<Instant>,
}

impl Session {
    pub(super) fn audit_position(&self) -> Option<[f32; 2]> {
        self.coast
            .as_ref()
            .filter(|c| c.world_walk)
            .map(|_| self.xz)
    }

    pub(super) fn settings(&self) -> Option<&Project> {
        self.project.as_ref()
    }

    pub(super) fn project(
        root: &Path,
        graphics: crate::project::graphics::Settings,
    ) -> Result<Self, Box<dyn Error>> {
        let (project, scene) = Project::open(root, graphics)?;
        let mut session = Self::from_scene(scene, Some(project));
        if let Ok(raw) = std::env::var("PLUSD_SMOKE_TRAIL") {
            let parts = raw
                .split(',')
                .map(str::trim)
                .map(str::parse::<f32>)
                .collect::<Result<Vec<_>, _>>()?;
            let [x, y, z, radius]: [f32; 4] = parts
                .try_into()
                .map_err(|_| "PLUSD_SMOKE_TRAIL requiere x,y,z,radio")?;
            let fixed = std::env::var("PLUSD_SMOKE_TIME")
                .ok()
                .map(|s| s.parse::<f32>())
                .transpose()?;
            let trail = plusd_vulkan::SmokeTrail {
                origin: [x, y, z],
                radius,
                seconds: fixed.unwrap_or(0.0),
                strength: 0.9,
                probe_lighting: std::env::var("PLUSD_SMOKE_PROBES").as_deref() != Ok("0"),
            };
            if !trail.valid() {
                return Err("PLUSD_SMOKE_TRAIL invalido".into());
            }
            session.smoke_fixed = fixed.is_some();
            session.smoke_trail = Some(trail);
        }
        if let Ok(stage) = std::env::var("PLUSD_SHADOW_STAGE") {
            session.material_view = crate::shadow_stage(&stage)? as usize;
        }
        Ok(session)
    }

    pub(super) fn sector(path: &Path) -> Result<Self, Box<dyn Error>> {
        let mut view = Self::from_scene(coast::Coast::load(path)?, None);
        if let Ok(stage) = std::env::var("PLUSD_SHADOW_STAGE") {
            view.material_view = crate::shadow_stage(&stage)? as usize;
            return Ok(view);
        }
        if std::env::var_os("PLUSD_VK_MOSTRAR_SONDAS").is_some() {
            view.material_view = 11;
        } else if std::env::var_os("PLUSD_VK_MOSTRAR_REBOTE").is_some() {
            view.material_view = 9;
        } else if std::env::var_os("PLUSD_VK_SIN_REBOTE").is_some() {
            view.material_view = 10;
        } else if std::env::var_os("PLUSD_VK_MOSTRAR_NIEBLA").is_some() {
            view.material_view = 8;
        } else if std::env::var_os("PLUSD_VK_MOSTRAR_REFLEJOS").is_some() {
            view.material_view = 7;
        } else if std::env::var_os("PLUSD_VK_MOSTRAR_AO").is_some() {
            view.material_view = 6;
        } else if std::env::var_os("PLUSD_PIEL_SIN_DIFUSION").is_some() {
            view.material_view = 5;
        }

        Ok(view)
    }

    fn from_scene(scene: coast::Coast, project: Option<Project>) -> Self {
        let mut session = Self::new(0);
        let controller = project
            .as_ref()
            .and_then(|p| p.controller)
            .unwrap_or_else(|| {
                if scene.outbreak.is_some() {
                    Controller::default()
                } else {
                    Controller::walking()
                }
            });
        session.controller = controller;
        if let Some(p) = &project {
            session.night_vision =
                crate::night_vision::NightVision::new(p.night_vision, p.night_vision_initial);
        }
        session.project = project;
        session.coast = Some(scene);
        session.reset_camera();
        session
    }

    fn reset_camera(&mut self) {
        self.run = Default::default();
        let Some(c) = &self.coast else { return };
        self.pitch = self.controller.pitch;
        if c.world_walk {
            self.xz = [c.actor_position[0], c.actor_position[2]];
            self.orbit_distance = self.controller.distance;
            self.yaw = if c.facing_water {
                std::f32::consts::PI
            } else {
                0.0
            };
            self.actor_delta = [0.0, 0.0, 0.0, self.yaw];
        }
        self.velocity = [0.0; 2];
        self.walk_weight = 0.0;
        self.pose_clock.reset();
        self.walk_time = 0.0;
        self.idle_time = 0.0;
        self.authored_elapsed = 0.0;
        self.tick = None;
        self.held.fill(false);
        self.run_held = false;
        self.hold_pose = false;
        self.follow_eye = None;
        self.free_eye = None;
    }

    fn toggle_free_camera(&mut self) -> bool {
        if self.free_eye.take().is_none() {
            self.free_eye = self.follow_eye;
        }
        self.free_eye.is_some()
    }

    pub(super) fn upload(
        &self,
        present: &mut Present<Window>,
        window: &Window,
    ) -> Result<(), Box<dyn Error>> {
        present.set_material_view(self.material_view as u32);
        present.set_night_vision_amount(self.night_vision.amount());
        if let Some(project) = &self.project {
            present.set_planar_reflections(project.graphics().planar_reflections);
        }
        if let Some(coast) = &self.coast {
            coast.upload(present)?;
        } else {
            present.configure_glass(false);
            let mesh = plusd_terrain::generate(self.seed);
            let end = mesh.chunks.last().ok_or("valle sin terreno")?.indices.end as usize;
            present.set_terrain(&mesh.vertices, &mesh.indices[..end])?;
            eprintln!(
                "plusd-vulkan: terreno indexado · semilla {} · {} vértices · {} triángulos",
                self.seed,
                mesh.vertices.len(),
                end / 3
            );
        }
        window.set_title(if let Some(project) = &self.project {
            &project.name
        } else if self.coast.as_ref().is_some_and(|c| c.world_walk) {
            "PlusD · Leonida · WASD: caminar · Flechas: cámara · H: mantener pose · F6: comparar"
        } else if self.coast.as_ref().and_then(|c| c.camera_target).is_some() {
            "PlusD · Actor Vulkan · Flechas: orbitar · W/S: acercar o alejar"
        } else {
            "Game PlusD · Vulkan nativo · WASD: mover · ←/→: girar · ↑/↓: mirar"
        });
        self.night_vision_title(window);

        Ok(())
    }

    pub(super) fn prepare_frame(
        &mut self,
        present: &mut Present<Window>,
        window: &Window,
        replay: Option<u32>,
        lifecycle_fixture: bool,
    ) -> Result<TerrainView, Box<dyn Error>> {
        let view = if lifecycle_fixture {
            // This fixture has no walking actor or authored animation. The
            // lifecycle script changes its geometry and camera by frame number.
            // Repeating an OutOfDate frame must not advance its session clock.
            self.advance(0.0)
        } else if let Some(frames) = replay {
            if self.night_vision.diagnostic_due(
                self.project
                    .as_ref()
                    .and_then(|p| p.night_vision_toggle_frame),
                frames,
            ) {
                eprintln!("Neuronal Web diagnostic M press at frame={frames}");
                self.night_vision_event(true, false, window);
                self.night_vision_event(true, true, window);
                self.night_vision_event(false, false, window);
            }
            let mut hz = 60.0;
            if self.project.is_some() {
                if frames == 0
                    && let Some(m) = self.coast.as_mut().and_then(|c| c.outbreak.as_mut())
                {
                    m.input(Key::P, true);
                }
                self.held[3] = frames < 42;
                if self
                    .coast
                    .as_ref()
                    .and_then(|c| c.outbreak.as_ref())
                    .is_some_and(|m| m.has_front())
                {
                    // The longer prologue replay visits the relay after first contact.
                    hz = 30.0;
                    self.held[3] = frames < 30 || (532..553).contains(&frames);
                    self.held[0] = frames < 11;
                    self.held[1] = (503..529).contains(&frames);
                }
                let scene = std::env::var("PLUSD_VK_ENCUENTRO").unwrap_or_default();
                let practice = std::env::var("PLUSD_PULSE_PRACTICE").as_deref() == Ok("1");
                if practice && matches!(scene.as_str(), "companion-study" | "companion-call") {
                    self.held.fill(false);
                    hz = 60.;
                    self.held[3] =
                        frames < 43 || (scene == "companion-study" && (370..575).contains(&frames));
                    self.held[0] = scene == "companion-study" && (374..432).contains(&frames);
                    self.held[1] = scene == "companion-study" && (746..815).contains(&frames);
                    if matches!(frames, 50 | 62) {
                        self.click();
                    }
                    if let Some(m) = self.coast.as_mut().and_then(|c| c.outbreak.as_mut()) {
                        if frames == 73 {
                            m.input(Key::R, true);
                        }
                        if frames == 172 || (scene == "companion-call" && frames == 405) {
                            m.input(Key::B, true);
                        }
                    }
                } else if practice && scene == "pulse-study" {
                    self.held.fill(false);
                    hz = 120.;
                    self.held[3] = frames < 86;
                    if frames == 120
                        && let Some(m) = self.coast.as_mut().and_then(|c| c.outbreak.as_mut())
                    {
                        m.input(Key::B, true);
                    }
                } else if matches!(frames, 362 | 380 | 398) {
                    self.click();
                }
                if frames == 866
                    && std::env::var("PLUSD_VK_ENCUENTRO").as_deref() == Ok("resonance")
                    && let Some(m) = self.coast.as_mut().and_then(|c| c.outbreak.as_mut())
                {
                    m.input(Key::B, true);
                }
            } else {
                self.held[3] = frames < 72;
                self.held[4] = (24..92).contains(&frames);
            }
            // Explicit bounded replay exercises the eight navigation states; it also
            // runs with the same input when the director is disabled for A/B.
            if std::env::var_os("PLUSD_DIRECTOR_REPLAY").is_some()
                && std::env::var_os("PLUSD_VK_ENTRADA_FIJA").is_some()
            {
                self.held.fill(false);
                hz = 60.;
                self.held[3] = (20..130).contains(&frames);
                self.run_held = (70..130).contains(&frames);
                self.held[0] = (140..185).contains(&frames);
                self.held[1] = (195..240).contains(&frames);
                self.held[2] = (250..295).contains(&frames);
                self.held[4] = (305..335).contains(&frames);
                self.held[5] = (345..375).contains(&frames);
                // Extend QA with mixed forward/side inputs, only beyond the old replay.
                self.held[3] |= (390..490).contains(&frames);
                self.held[0] |= (390..435).contains(&frames);
                self.held[1] |= (435..490).contains(&frames);
                self.held[4] |= (510..660).contains(&frames);
                self.held[5] |= (680..830).contains(&frames);
            }
            // Only in an explicitly bounded fixed-input loading QA project.
            if std::env::var_os("PLUSD_LOADING_REPLAY").is_some()
                && std::env::var_os("PLUSD_VK_ENTRADA_FIJA").is_some()
                && self
                    .project
                    .as_ref()
                    .is_some_and(|p| p.name == "QA-Loading-Corridor")
            {
                self.held.fill(false);
                if std::env::var("PLUSD_LOADING_REPLAY").as_deref() == Ok("stress") {
                    self.held[3] = (120..400).contains(&frames) || (950..1260).contains(&frames);
                    self.held[2] = (450..900).contains(&frames);
                } else {
                    self.held[3] = (120..300).contains(&frames);
                    self.held[2] = (360..540).contains(&frames);
                }
                hz = 60.0;
            }
            if self
                .coast
                .as_ref()
                .is_some_and(|c| c.training_tower.is_some())
            {
                self.held.fill(false);
                let route = std::env::var("PLUSD_VK_ENCUENTRO").unwrap_or_default();
                let orbit = matches!(route.as_str(), "tower" | "kick" | "left");
                self.held[3] = frames < 354;
                self.held[usize::from(route != "left")] = orbit && (149..315).contains(&frames);
                self.run.grab = frames < if route == "kick" { 201 } else { 354 };
            }
            self.advance(1.0 / hz)
        } else {
            self.view()
        };
        present.set_night_vision_amount(self.night_vision.amount());
        if let Some(c) = &mut self.coast {
            c.update_lights(view.basis, view.focal, present)?;
            c.listen_world_life(view.basis[0], view.basis[1], replay.is_some());
            let pos = [view.basis[0][0], view.basis[0][2]];
            let forecast = core::array::from_fn(|i| pos[i] + self.velocity[i] * 2.0);
            c.stream(pos, forecast, present)?;
            if let Some(mission) = &mut c.outbreak {
                mission.hud(window);
            }
        }
        let (action, meter) = self
            .coast
            .as_ref()
            .and_then(|c| c.outbreak.as_ref())
            .map_or((None, None), |m| m.actor_presentation());
        let traversal = self.run.pose();
        present.set_actor_presentation(traversal.or(action), meter);
        present.set_ink_impact(
            self.coast
                .as_ref()
                .and_then(|c| c.outbreak.as_ref())
                .and_then(|m| m.ink_phase()),
        );
        let charge = self
            .coast
            .as_ref()
            .and_then(|c| c.outbreak.as_ref())
            .map_or(0., |m| m.charge());
        if self.coast.as_ref().is_some_and(|c| c.outbreak.is_some()) {
            present.set_charge_art(charge, self.pose_style);
        }
        if let Some(trail) = self.smoke_trail {
            present.set_smoke_trail(Some(trail))?;
        }
        let mut travel_weight = 1.;
        let mut director_actor = None;
        if let Some(time) = self
            .coast
            .as_ref()
            .and_then(|c| c.authored_time(self.authored_elapsed))
        {
            present.set_actor_walk([0.0; 4], time);
        } else if self.coast.as_ref().is_some_and(|c| c.world_walk) {
            let body = self.presentation_body(
                traversal.is_some() || (action.is_some() && charge < 0.45),
                charge,
            );
            // The Director controls only displayed orientation; gameplay facing,
            // movement, collision, and camera retain their original values.
            let mut visual_actor = self.actor_delta;
            if self.free_eye.is_none()
                && traversal.is_none()
                && let Some(director) = self
                    .coast
                    .as_mut()
                    .filter(|c| c.training_tower.is_none())
                    .and_then(|c| c.animation_director.as_mut())
            {
                visual_actor[3] = director.visual_facing(self.yaw);
            }
            travel_weight = body.weight;
            director_actor = Some(visual_actor);
            present.set_actor_locomotion(visual_actor, body.travel, body.weight, body.idle);
        }

        if let Some(c) = self.coast.as_mut() {
            let gallery = replay.filter(|_| {
                std::env::var_os("PLUSD_ANIMATION_GALLERY").is_some()
                    && std::env::var_os("PLUSD_VK_ENTRADA_FIJA").is_some()
            });
            c.queue_director(
                present,
                traversal.or(action),
                travel_weight,
                gallery,
                traversal,
                director_actor,
                self.free_eye.is_none().then_some([self.yaw, self.pitch]),
            )?;
        }
        Ok(view)
    }

    /// Render-only: authored actions, root, view and physics stay native.
    fn presentation_body(&mut self, contact: bool, charge: f32) -> BodyClock {
        let input = BodyClock {
            travel: self.walk_time,
            idle: self.idle_time,
            weight: self.walk_weight,
        };
        if !self.pose_style {
            return input;
        }
        let mode = if contact {
            Cadence::Contact
        } else if charge >= 0.6 && input.weight <= 0.08 {
            Cadence::DramaticHold
        } else {
            Cadence::Expressive
        };
        self.pose_clock.sample(input, mode).unwrap_or(input)
    }

    fn night_vision_title(&self, window: &Window) {
        if self.night_vision.available()
            && let Some(project) = &self.project
        {
            let state = if self.night_vision.enabled() {
                "ON"
            } else {
                "OFF"
            };
            window.set_title(&format!("{} | Neuronal Web M: {state}", project.name));
        }
    }

    fn night_vision_event(&mut self, pressed: bool, repeat: bool, window: &Window) {
        if self.night_vision.input(pressed, repeat) {
            eprintln!(
                "Neuronal Web: vision nocturna {}",
                if self.night_vision.enabled() {
                    "ON"
                } else {
                    "OFF"
                }
            );
            self.night_vision_title(window);
        }
    }
    pub(super) fn click(&mut self) {
        if let Some(m) = self.coast.as_mut().and_then(|c| c.outbreak.as_mut()) {
            m.click();
        }
    }

    pub(super) fn input(
        &mut self,
        key: Key,
        pressed: bool,
        repeat: bool,
        window: &Window,
        present: Option<&mut Present<Window>>,
    ) {
        if matches!(key, Key::F3) && self.coast.as_ref().is_some_and(|c| c.world_walk) {
            if pressed && !repeat && std::env::var_os("PLUSD_VK_ENTRADA_FIJA").is_none() {
                let free = self.toggle_free_camera();
                eprintln!(
                    "PlusD camera F3: {}",
                    if free { "fixed eye" } else { "follow" }
                );
            }
            return;
        }
        if matches!(key, Key::M) && self.night_vision.available() {
            if std::env::var_os("PLUSD_VK_ENTRADA_FIJA").is_none() {
                self.night_vision_event(pressed, repeat, window);
            }
            return;
        }
        if self.project.is_none()
            && matches!(key, Key::F6)
            && pressed
            && !repeat
            && self.coast.as_ref().is_some_and(|c| c.world_walk)
            && let Some(current) = present
        {
            const VIEWS: [&str; 12] = [
                "Compuesto",
                "Color base",
                "Normales",
                "Luz difusa",
                "Reflejo especular",
                "Piel sin difusión",
                "Oclusión ambiental",
                "Confianza de reflejos",
                "Transmitancia de niebla",
                "Rebote indirecto",
                "Compuesto sin rebote",
                "Sondas de irradiancia",
            ];
            self.material_view = (self.material_view + 1) % VIEWS.len();
            current.set_material_view(self.material_view as u32);
            let label = VIEWS[self.material_view];
            window.set_title(&format!(
                "PlusD · {label} · F6: comparar · H: mantener pose"
            ));
            eprintln!("Vista de material: {label}");
        }

        if self
            .coast
            .as_ref()
            .is_some_and(|c| c.training_tower.is_some())
            && !repeat
        {
            match key {
                Key::F => self.run.grab = pressed,
                Key::E if pressed => self.reset_camera(),
                _ => {}
            }
        }
        if !repeat && let Some(m) = self.coast.as_mut().and_then(|c| c.outbreak.as_mut()) {
            m.input(key, pressed);
            if pressed && matches!(key, Key::E) {
                m.restart();
                self.reset_camera();
            }
        }
        self.key(key, pressed);
    }

    pub(super) fn focus_lost(&mut self) {
        self.run.grab = false;
        self.night_vision.focus_lost();
        self.held.fill(false);
        self.run_held = false;
        self.hold_pose = false;
        self.velocity = [0.0; 2];
        self.tick = None;
        if let Some(mission) = self.coast.as_mut().and_then(|c| c.outbreak.as_mut()) {
            mission.pause();
        }
    }

    pub(super) fn new(seed: u32) -> Self {
        Self {
            run: Default::default(),
            project: None,
            night_vision: Default::default(),
            controller: Controller::walking(),
            coast: None,
            seed,
            xz: [0.0, 9.0],
            yaw: 0.0,
            pitch: 0.11,
            orbit_distance: 3.0,
            follow_eye: None,
            free_eye: None,
            actor_delta: [0.0; 4],
            walk_weight: 0.0,
            pose_style: std::env::var_os("PLUSD_POSE_STYLE").is_some_and(|v| v == "1"),
            pose_clock: Default::default(),
            idle_time: 0.0,
            authored_elapsed: 0.0,
            smoke_trail: None,
            smoke_fixed: false,
            hold_pose: false,
            material_view: 0,
            velocity: [0.0; 2],
            walk_time: 0.0,
            held: [false; 8],
            run_held: false,
            tick: None,
        }
    }

    fn key(&mut self, key: Key, pressed: bool) {
        if !cfg!(test) && std::env::var_os("PLUSD_VK_ENTRADA_FIJA").is_some() {
            return;
        }
        if self.project.is_none() && matches!(key, Key::H) {
            self.hold_pose = pressed;
            return;
        }
        if matches!(key, Key::Shift) {
            self.run_held = pressed;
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
            _ => return,
        };
        if self.project.is_none()
            && index < 4
            && self.held[index]
            && !pressed
            && let Some(c) = &self.coast
            && c.world_walk
        {
            eprintln!(
                "Leonida · posición local [{:.2}, {:.2}, {:.2}] · marcha {:.2} s",
                self.xz[0],
                c.walk_height(self.xz),
                self.xz[1],
                self.walk_time
            );
        }
        self.held[index] = pressed;
    }

    fn view(&mut self) -> TerrainView {
        let now = Instant::now();
        let dt = self
            .tick
            .replace(now)
            .map_or(0.0, |last| (now - last).as_secs_f32().min(0.05));
        self.advance(dt)
    }

    fn advance(&mut self, dt: f32) -> TerrainView {
        self.night_vision.advance(dt);
        if !self.smoke_fixed
            && let Some(trail) = &mut self.smoke_trail
        {
            trail.seconds = (trail.seconds + dt.max(0.0)).rem_euclid(4.0);
        }
        if let Some(c) = &mut self.coast {
            c.advance_ambient(dt);
        }
        if let Some(view) = self.coast.as_ref().and_then(coast::Coast::authored_view) {
            self.authored_elapsed += dt.max(0.0);
            return view;
        }
        let axis = |positive: usize, negative: usize| {
            f32::from(u8::from(self.held[positive])) - f32::from(u8::from(self.held[negative]))
        };
        self.yaw = (self.yaw + axis(4, 5) * dt * self.controller.turn_speed)
            .rem_euclid(std::f32::consts::TAU);
        self.pitch = (self.pitch + axis(7, 6) * dt * self.controller.turn_speed).clamp(-1.52, 1.52);
        if let Some(tower) = self.coast.as_ref().and_then(|c| c.training_tower) {
            return self.tower_view(tower, dt, axis(1, 0), axis(3, 2));
        }
        if let Some(c) = &mut self.coast {
            c.advance_world_life(dt);
        }
        if let Some(c) = &mut self.coast
            && c.world_walk
        {
            let facing = if self.free_eye.is_some() {
                self.actor_delta[3]
            } else {
                self.yaw
            };
            c.fight(dt, self.xz, facing);
            let dt = if self.hold_pose || c.outbreak.as_ref().is_some_and(|m| !m.moving()) {
                0.0
            } else {
                dt
            };
            self.idle_time += dt;
            let flat = View::from_eye([0.0; 3], self.yaw, 0.0);
            let (side, front) = (axis(1, 0), axis(3, 2));
            let norm = side.hypot(front).max(1.0);
            let dx = (flat.right[0] * side + flat.forward[0] * front) / norm;
            let dz = (flat.right[2] * side + flat.forward[2] * front) / norm;
            // Ease acceleration, braking and changes of direction in world space.
            let response = 1.0 - (-10.0 * dt).exp();
            let pace = self.controller.walk_speed;
            for (speed, target) in self.velocity.iter_mut().zip([dx * pace, dz * pace]) {
                *speed += (target - *speed) * response;
                if target == 0.0 && speed.abs() < 0.01 {
                    *speed = 0.0;
                }
            }
            let previous = self.xz;
            self.xz[0] =
                (self.xz[0] + self.velocity[0] * dt).clamp(-c.half_extent(0), c.half_extent(0));
            self.xz[1] =
                (self.xz[1] + self.velocity[1] * dt).clamp(-c.half_extent(1), c.half_extent(1));
            if !c.can_step(previous, [self.xz[0], previous[1]]) {
                self.xz[0] = previous[0];
            }
            if !c.can_step([self.xz[0], previous[1]], self.xz) {
                self.xz[1] = previous[1];
            }
            let distance = (self.xz[0] - previous[0]).hypot(self.xz[1] - previous[1]);
            if dt > 0.0 {
                self.walk_weight = (distance / (pace * dt)).min(1.0);
                if let Some(d) = c.animation_director.as_mut() {
                    d.tick(coast::director::MotionInput {
                        dt,
                        side,
                        front,
                        turn: axis(4, 5),
                        speed: self.walk_weight,
                        run: self.run_held,
                        turn_delta: axis(4, 5) * dt * self.controller.turn_speed,
                    });
                }
            }
            if distance > 0.0 {
                self.walk_time += distance / pace;
                let heading = (previous[0] - self.xz[0]).atan2(previous[1] - self.xz[1]);
                let difference = heading - self.actor_delta[3];
                let shortest = difference.sin().atan2(difference.cos());
                self.actor_delta[3] += shortest * (1.0 - (-12.0 * dt).exp());
            }
            let y = c.walk_height(self.xz);
            self.actor_delta[..3].copy_from_slice(&[
                self.xz[0] - c.actor_position[0],
                y - c.actor_position[1],
                self.xz[1] - c.actor_position[2],
            ]);
            let mut view = View::from_eye([0.0; 3], self.yaw, self.pitch);
            let mut target = [self.xz[0], y + self.controller.height, self.xz[1]];
            let [back, lift, pan] = c.outbreak.as_ref().map_or([0.; 3], |m| m.framing());
            target[1] += lift;
            if let Some(m) = &c.outbreak
                && self.free_eye.is_none()
            {
                if !c.face_travel || m.actor_presentation().0.is_some() {
                    self.actor_delta[3] = self.yaw;
                } else if distance == 0. {
                    let d = self.yaw - self.actor_delta[3];
                    self.actor_delta[3] += d.sin().atan2(d.cos()) * (1. - (-9. * dt).exp());
                }
            }
            if let Some(eye) = self.free_eye {
                view.eye = eye;
                return TerrainView {
                    basis: [view.eye, view.right, view.up, view.forward],
                    focal: 1.0 / (self.controller.vertical_fov_deg.to_radians() * 0.5).tan(),
                    near: 0.08,
                    far: 3000.0,
                };
            }
            if self.controller.shoulder != 0.0 {
                let shoulder = [
                    target[0] + view.right[0] * (self.controller.shoulder + pan),
                    target[2] + view.right[2] * (self.controller.shoulder + pan),
                ];
                if !c.occupied(shoulder, 0.12) {
                    target[0] = shoulder[0];
                    target[2] = shoulder[1];
                }
            }
            view.eye = core::array::from_fn(|i| {
                target[i] - view.forward[i] * (self.orbit_distance + back)
            });
            for i in 1..=16 {
                let k = i as f32 / 16.0;
                let probe: [f32; 3] =
                    core::array::from_fn(|j| target[j] + k * (view.eye[j] - target[j]));
                if c.occupied([probe[0], probe[2]], 0.08) {
                    view.eye = core::array::from_fn(|j| {
                        target[j] + (k - 0.0625) * (view.eye[j] - target[j])
                    });
                    break;
                }
            }
            view.eye[1] = view.eye[1].max(c.walk_height([view.eye[0], view.eye[2]]) + 0.3);
            self.follow_eye = Some(view.eye);
            return TerrainView {
                basis: [view.eye, view.right, view.up, view.forward],
                focal: 1.0 / (self.controller.vertical_fov_deg.to_radians() * 0.5).tan(),
                near: 0.08,
                far: 3000.0,
            };
        }
        if let Some(target) = self.coast.as_ref().and_then(|c| c.camera_target) {
            self.orbit_distance = (self.orbit_distance - axis(3, 2) * dt * 2.0).clamp(0.45, 12.0);
            let mut view = View::from_eye([0.0; 3], self.yaw, self.pitch);
            view.eye = core::array::from_fn(|i| target[i] - view.forward[i] * self.orbit_distance);
            return TerrainView {
                basis: [view.eye, view.right, view.up, view.forward],
                focal: 1.73,
                near: 0.05,
                far: 750.0,
            };
        }
        let plan = View::from_eye([0.0; 3], self.yaw, 0.0);
        let (side, front) = (axis(1, 0), axis(3, 2));
        let speed = dt * 6.0 / side.hypot(front).max(1.0);

        for (axis, component) in [0, 2].into_iter().enumerate() {
            let limit = self
                .coast
                .as_ref()
                .map_or(plusd_terrain::WORLD_SIZE as f32 * 0.5 - 1.0, |c| {
                    c.half_extent(axis)
                });
            self.xz[axis] = (self.xz[axis]
                + speed * (plan.right[component] * side + plan.forward[component] * front))
                .clamp(-limit, limit);
        }
        let [x, z] = self.xz;
        let y = self.coast.as_ref().map_or_else(
            || plusd_terrain::ground_at(self.seed, x, z).unwrap_or(0.0),
            |c| c.eye_height(self.xz),
        ) + 1.75;
        let View {
            eye,
            right,
            up,
            forward,
        } = View::from_eye([x, y, z], self.yaw, self.pitch);
        TerrainView {
            basis: [eye, right, up, forward],
            focal: 1.73,
            near: 0.10,
            far: 750.0,
        }
    }
}

#[cfg(test)]
#[test]
fn project_controller_survives_reset_and_changes_the_view() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("projects/Zona Cero");
    let (mut project, scene) =
        Project::open(&root, crate::project::graphics::Settings::default()).unwrap();
    project.controller = Some(Controller {
        height: 1.55,
        distance: 3.2,
        shoulder: -0.35,
        pitch: 0.0,
        vertical_fov_deg: 90.0,
        walk_speed: 3.0,
        ..Controller::default()
    });
    let mut s = Session::from_scene(scene, Some(project));
    s.pitch = 0.9;
    s.xz = [5.0, 9.0];
    s.reset_camera();
    let v = s.advance(0.0);
    assert_eq!(s.xz, [0.0, 12.0]);
    assert_eq!(s.pitch, 0.0);
    assert!((v.focal - 1.0).abs() < 0.001);
    assert!((v.basis[0][0] + 0.35).abs() < 0.001);
    assert!((v.basis[0][2] - 15.2).abs() < 0.001);
    s.click();
    s.held[3] = true;
    for _ in 0..10 {
        s.advance(0.05);
    }
    assert!((10.6..10.9).contains(&s.xz[1]));
}

#[cfg(test)]
#[test]
fn coastal_walk_reaches_the_pier_and_stops_at_the_drop() {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("projects/Costa PlusD/Assets/Paseo.scene.json");
    let coast = coast::Coast::load(&file).unwrap();
    assert!(coast.occupied([-17.0, -50.0], 0.18)); // Mirador
    let mut v = Session::new(0);
    v.xz = [coast.actor_position[0], coast.actor_position[2]];
    v.yaw = std::f32::consts::PI;
    v.coast = Some(coast);
    v.key(Key::W, true);
    for _ in 0..1800 {
        v.tick = Some(Instant::now() - std::time::Duration::from_secs_f32(1.0 / 60.0));
        v.view();
    }
    assert!((-10.0..-9.63).contains(&v.xz[1]), "pier end at {:?}", v.xz);
    assert!((v.coast.as_ref().unwrap().walk_height(v.xz) - 11.01).abs() < 0.001);
    assert_eq!(v.walk_weight, 0.0);
}

#[cfg(test)]
#[test]
fn fixed_eye_camera_moves_actor_independently_and_returns_to_follow() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("projects/Zona Cero");
    let (project, scene) =
        Project::open(&root, crate::project::graphics::Settings::default()).unwrap();
    let mut s = Session::from_scene(scene, Some(project));
    let initial = s.advance(0.0).basis[0];
    assert!(s.toggle_free_camera());
    s.click();
    let position = s.xz;
    s.held[1] = true;
    for _ in 0..8 {
        let v = s.advance(0.05);
        assert_eq!(v.basis[0], initial);
    }
    assert_ne!(s.xz, position);
    assert!(s.actor_delta[3].abs() > 0.1);
    s.held[1] = false;
    assert!(!s.toggle_free_camera());
    assert_ne!(s.advance(0.05).basis[0], initial);
    s.reset_camera();
    assert!(s.free_eye.is_none());
}

#[cfg(test)]
#[test]
fn expressive_presentation_keeps_root_controls_and_camera_exact() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("projects/Zona Cero");
    let load = || {
        let (project, scene) =
            Project::open(&root, crate::project::graphics::Settings::default()).unwrap();
        Session::from_scene(scene, Some(project))
    };
    let mut a = load();
    let mut b = load();
    a.pose_style = false;
    b.pose_style = true;
    a.click();
    b.click();
    let mut changed = 0;
    for i in 0..240 {
        let mut keys = [false; 8];
        if i < 60 {
            keys[3] = true;
        }
        if (60..120).contains(&i) {
            keys[1] = true;
            keys[4] = true;
        }
        if (180..210).contains(&i) {
            keys[2] = true;
        }
        a.held = keys;
        b.held = keys;
        let va = a.advance(1. / 120.);
        let vb = b.advance(1. / 120.);
        let base = a.presentation_body(false, 0.);
        let upper = b.presentation_body(false, if (120..180).contains(&i) { 0.9 } else { 0. });
        assert_eq!(a.xz, b.xz);
        assert_eq!(a.actor_delta, b.actor_delta);
        assert_eq!(a.velocity, b.velocity);
        assert_eq!(a.walk_time, b.walk_time);
        assert_eq!(a.idle_time, b.idle_time);
        assert_eq!(va.basis, vb.basis);
        assert_eq!(va.focal, vb.focal);
        if base != upper {
            changed += 1;
        }
    }
    assert!(changed > 60);
    b.reset_camera();
    let pose = b.presentation_body(false, 0.);
    assert_eq!(pose, BodyClock::default());
}
