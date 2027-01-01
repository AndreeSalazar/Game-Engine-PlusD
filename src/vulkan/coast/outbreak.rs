//! Optional short survival encounter in a flat, walkable sector.
//! The app owns simulation and transforms, Present owns the resident mesh.
mod behavior;
mod contact_objects;
mod fall;
use behavior::Behavior;
mod front;
mod models;
mod relay;
mod resonance;
mod rig;
mod shell;
mod visual_fx;
use super::Coast;
use crate::project::Combat;
use plusd_physics::gravity::WorldGravity;
use plusd_vulkan::Present;
use plusd_window::{Key, Window};
use serde::Deserialize;
use std::{error::Error, path::Path};

type Point = [f32; 2];
type Wall = [f32; 4];
const CROWD: usize = super::ENCOUNTER_BASE;
// Four visibility nodes per wall, at most 512. Shared across the whole wave.
const MAX_WALLS: usize = 128;
const STEP: f32 = 1.0 / 15.0;

#[derive(Deserialize)]
pub struct Mission {
    relay: Option<relay::Relay>,
    resonance: Option<resonance::Pulse>,
    front: Option<front::Front>,
    mesh: String,
    animation: Option<String>,
    #[serde(default)]
    variants: Vec<models::Variant>,
    #[serde(default)]
    behavior: Option<Behavior>,
    ragdoll: Option<fall::Profile>,
    #[serde(default)]
    shell_contract: Option<String>,
    #[serde(default)]
    contact_objects: Vec<contact_objects::Spec>,
    #[serde(default)]
    persist_shell_debris: bool,
    #[serde(default)]
    gravity_m_s2: Option<f32>,
    #[serde(skip)]
    models: Vec<models::Model>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    pickup: Option<Point>,
    waves: Vec<Vec<[f32; 3]>>,
    exit: Point,
    #[serde(skip)]
    game: Game,
    #[serde(skip)]
    rules: Combat,
    #[serde(skip)]
    render_vertices: Vec<[f32; 10]>,
    #[serde(skip)]
    render_indices: Vec<u32>,
    #[serde(skip)]
    render_rest: Vec<[f32; 3]>,
    #[serde(skip)]
    visual_fx: visual_fx::VisualFxLayer,
}

#[derive(Default)]
struct Game {
    enemies: Vec<Enemy>,
    fallen: Vec<Enemy>,
    debris: Vec<shell::Debris>,
    objects: Vec<contact_objects::Object>,
    persist_shell_debris: bool,
    gravity: WorldGravity,
    model_count: usize,
    behaviors: Vec<Behavior>,
    wave: usize,
    life: u8,
    ammo: u8,
    trigger: bool,
    single: bool,
    fired: bool,
    cooldown: f32,
    reload: f32,
    hurt: f32,
    delay: f32,
    clock: f32,
    accumulator: f32,
    running: bool,
    collected: bool,
    won: bool,
    dirty: bool,
    visible: bool,
    last_title: String,
    paths: Vec<(Point, Vec<usize>)>,
}

#[derive(Clone)]
struct Enemy {
    model: usize,
    encounter_id: usize,
    behavior: Behavior,
    pos: Point,
    size: f32,
    angle: f32,
    health: u8,
    hit: bool,
    stride: f32,
    attack: f32,
    blend: f32,
    recoil: f32,
    recoil_duration: f32,
    fall: f32,
    physics: Option<fall::Fall>,
    shell: Vec<shell::State>,
    shell_contact: bool,
}

fn distance(a: Point, b: Point) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

// Horizontal line of sight. Native cover blocks the whole height.
fn clear(a: Point, b: Point, walls: &[Wall], radius: f32) -> bool {
    !walls.iter().any(|r| {
        let (mut near, mut far) = (0.0_f32, 1.0_f32);
        for i in 0..2 {
            let d = b[i] - a[i];
            let lo = r[i] - radius - a[i];
            let hi = r[i + 2] + radius - a[i];
            if d.abs() < 1e-6 {
                if lo > 0.0 || hi < 0.0 {
                    return false;
                }
            } else {
                near = near.max((lo / d).min(hi / d));
                far = far.min((lo / d).max(hi / d));
            }
        }
        near <= far
    })
}

impl Coast {
    pub(crate) fn inspect_infected(
        directory: &Path,
        args: impl Iterator<Item = std::ffi::OsString>,
    ) -> Result<serde_json::Value, Box<dyn Error>> {
        models::inspect(directory, args)
    }
}

impl Mission {
    pub(super) fn initialize(&mut self, path: &Path, coast: &Coast) -> Result<(), Box<dyn Error>> {
        let inside = |p: Point| {
            (0..2).all(|i| p[i].is_finite() && p[i].abs() <= coast.half_extent(i))
                && !coast.occupied(p, 0.18)
        };
        if !coast.world_walk
            || coast.motion.is_empty()
            || coast.obstacles.len() > MAX_WALLS
            || !inside(self.exit)
            || self.pickup.is_some_and(|p| !inside(p))
            || self.title.as_ref().is_some_and(|s| {
                s.trim().is_empty() || s.len() > 96 || s.chars().any(char::is_control)
            })
            || !inside([coast.actor_position[0], coast.actor_position[2]])
            || !(1..=8).contains(&self.waves.len())
            || self.waves.iter().any(|w| {
                !(1..=8).contains(&w.len())
                    || w.iter()
                        .any(|&[x, z, s]| !inside([x, z]) || !(0.5..=2.0).contains(&s))
            })
        {
            return Err("configuración de oleadas inválida".into());
        }
        if let Some(r) = &self.relay {
            if self.front.is_some()
                || self.waves.len() != 2
                || !coast.world_life.as_ref().is_some_and(|w| w.has_creature())
            {
                return Err(
                    "relay requires two waves and a roaming creature, without a front".into(),
                );
            }
            r.validate(self.pickup.ok_or("relay requires a pickup")?, inside)?;
        }
        let directory = path
            .canonicalize()?
            .parent()
            .ok_or("sector sin carpeta")?
            .to_owned();
        if let Some(r) = &mut self.relay {
            r.load_audio(&directory)?;
        }
        if let Some(pulse) = &mut self.resonance {
            pulse.load(&directory)?;
            pulse.bind_motion(&coast.motion)?;
        }
        self.models = models::load(
            &directory,
            &self.mesh,
            self.animation.as_deref(),
            self.behavior,
            &self.variants,
            self.ragdoll.as_ref(),
            models::LoadOptions {
                explicit_human_check: false,
                shell_contract: self.shell_contract.as_deref(),
            },
        )?;
        let budget = models::report(&self.models, &self.waves)?;
        let mut ids = std::collections::BTreeSet::new();
        let persistence_budget = if self.persist_shell_debris {
            shell::MAX_DEBRIS_VERTICES as u64
        } else {
            0
        };
        if self.contact_objects.len() > contact_objects::MAX_OBJECTS
            || self.contact_objects.iter().any(|o| {
                !o.valid() || !inside([o.position[0], o.position[2]]) || !ids.insert(&o.id)
            })
            || budget["max_batch_vertices"].as_u64().unwrap_or(96000)
                + 24 * self.contact_objects.len() as u64
                + persistence_budget
                > 96000
            || budget["max_batch_indices"].as_u64().unwrap_or(288000)
                + 24 * self.contact_objects.len() as u64
                + persistence_budget
                > 288000
        {
            return Err("invalid or excessive generic contact objects".into());
        }
        eprintln!(
            "PlusD infected model bank: models={} cpu_bytes={} batch_gpu_bytes_estimate={}",
            budget["model_count"], budget["cpu_model_bytes"], budget["estimated_batch_gpu_bytes"]
        );
        let g = &mut self.game;
        g.model_count = self.models.len();
        g.behaviors = self.models.iter().map(|m| m.behavior).collect();
        g.persist_shell_debris = self.persist_shell_debris;
        g.gravity = match self.gravity_m_s2 {
            Some(v) => WorldGravity::new(v).ok_or("invalid encounter gravity")?,
            None => WorldGravity::default(),
        };
        g.objects = self
            .contact_objects
            .iter()
            .cloned()
            .map(contact_objects::Object::new)
            .collect();
        // Share one visibility graph between all pursuers.
        for &[x, z, xx, zz] in &coast.obstacles {
            for a in [x - 0.32, xx + 0.32] {
                for b in [z - 0.32, zz + 0.32] {
                    if inside([a, b]) && !coast.occupied([a, b], 0.21) {
                        g.paths.push(([a, b], Vec::new()));
                    }
                }
            }
        }
        for i in 0..g.paths.len() {
            for j in 0..i {
                if clear(g.paths[i].0, g.paths[j].0, &coast.obstacles, 0.17) {
                    g.paths[i].1.push(j);
                    g.paths[j].1.push(i);
                }
            }
        }
        g.life = self.rules.max_health;
        g.ammo = self.rules.magazine;
        if let Some(f) = &mut self.front {
            f.validate()?;
            if self.pickup.is_none() || !inside(f.signal) {
                return Err("frente sin punto de contacto accesible".into());
            }
            f.reset(g, &self.waves);
        } else {
            g.spawn(&self.waves[0]);
        }
        Ok(())
    }

    pub(crate) fn bind_front(&mut self, root: &Path) {
        if let Some(f) = &mut self.front {
            f.rehearsal = self.resonance.is_some()
                && std::env::var("PLUSD_PULSE_PRACTICE").as_deref() == Ok("1");
            if !f.rehearsal {
                f.bind(root);
            }
        }
    }

    pub(crate) fn has_front(&self) -> bool {
        self.front.is_some()
    }

    pub(super) fn inspect_models(&self) -> Result<serde_json::Value, Box<dyn Error>> {
        let mut r = models::inspect_project(&self.models, &self.waves)?;
        r["contact_objects"] = serde_json::json!({"configured":self.contact_objects.len(),"limit":contact_objects::MAX_OBJECTS,"contact":"sphere vs skinned exterior shell triangles","persist_shell_debris_within_encounter":self.persist_shell_debris,"persistent_vertex_limit":shell::MAX_DEBRIS_VERTICES,"encounter_world_gravity_m_s2":self.game.gravity.acceleration()});
        if self.gravity_m_s2.is_some() {
            r["contact_objects"]["gravity_drop_probe"] =
                contact_objects::drop_probe(self.game.gravity);
        }
        Ok(r)
    }

    pub(super) fn inspect_front(&mut self) -> Option<serde_json::Value> {
        self.front.as_mut().map(front::Front::profile)
    }

    pub(crate) fn configure(&mut self, title: &str, rules: Combat) {
        self.title = Some(title.to_owned());
        self.rules = rules;
        self.restart();
    }

    pub fn input(&mut self, key: Key, pressed: bool) {
        let g = &mut self.game;
        match key {
            Key::B if pressed && g.playing() => {
                if let Some(pulse) = &mut self.resonance
                    && (pulse.away()
                        || (!g.enemies.is_empty() && (!pulse.autonomous() || g.reload <= 0.)))
                {
                    pulse.start();
                }
            }
            Key::F => {
                g.trigger = pressed;
                if pressed {
                    self.click();
                }
            }
            Key::P if pressed => {
                g.running = !g.running;
                g.trigger = false;
                g.single = false;
            }
            Key::R
                if pressed
                    && g.ammo < self.rules.magazine
                    && g.reload <= 0.0
                    && !self
                        .resonance
                        .as_ref()
                        .is_some_and(resonance::Pulse::unavailable) =>
            {
                g.reload = self.rules.reload_seconds
            }
            _ => {}
        }
    }

    pub fn restart(&mut self) {
        if let Some(r) = &mut self.relay {
            r.reset();
        }
        if let Some(pulse) = &mut self.resonance {
            pulse.reset();
        }
        self.game = Game {
            life: self.rules.max_health,
            ammo: self.rules.magazine,
            paths: std::mem::take(&mut self.game.paths),
            visible: self.game.visible,
            model_count: self.models.len(),
            persist_shell_debris: self.persist_shell_debris,
            gravity: self
                .gravity_m_s2
                .and_then(WorldGravity::new)
                .unwrap_or_default(),
            behaviors: self.models.iter().map(|m| m.behavior).collect(),
            objects: self
                .contact_objects
                .iter()
                .cloned()
                .map(contact_objects::Object::new)
                .collect(),
            ..Game::default()
        };
        if let Some(f) = &mut self.front {
            f.reset(&mut self.game, &self.waves);
        } else {
            self.game.spawn(&self.waves[0]);
        }
    }

    pub fn click(&mut self) {
        self.game.running = true;
        self.game.single = true;
    }

    pub fn pause(&mut self) {
        self.game.running = false;
        self.game.trigger = false;
        self.game.single = false;
    }

    pub fn moving(&self) -> bool {
        self.game.playing()
    }

    pub(crate) fn framing(&self) -> [f32; 3] {
        self.resonance
            .as_ref()
            .map_or([0.; 3], |p| p.framing(self.game.accumulator / STEP))
    }

    pub(super) fn track_world(&mut self, anchor: Option<Point>) {
        if let (Some(r), Some(p)) = (&mut self.relay, self.pickup) {
            r.track(anchor, p);
        }
    }

    pub fn advance(&mut self, dt: f32, player: Point, yaw: f32, walls: &[Wall]) {
        let g = &mut self.game;
        if !g.playing() {
            return;
        }
        g.accumulator += dt;
        while g.accumulator >= STEP && g.playing() {
            g.accumulator -= STEP;
            g.clock += STEP;
            if !g.debris.is_empty() {
                for d in &mut g.debris {
                    g.dirty |= d.step_with_gravity(walls, g.gravity);
                }
            }
            if !g.fallen.is_empty() {
                g.fallen.retain_mut(|e| {
                    e.fall += STEP;
                    if let Some(fall) = &mut e.physics {
                        for _ in 0..4 {
                            fall.body.step_with_gravity(walls, g.gravity)
                        }
                    }
                    e.fall < 1.65
                });
                g.dirty = true;
            }
            if !g.objects.is_empty() {
                contact_objects::advance(
                    &mut g.objects,
                    &mut g.enemies,
                    &mut g.fallen,
                    &self.models,
                    walls,
                    &mut g.debris,
                    g.gravity,
                );
                g.dirty = true;
            }
            if self
                .pickup
                .is_some_and(|p| distance(player, p) < self.rules.pickup_radius)
            {
                g.collected = true;
            }
            if let Some(r) = &mut self.relay {
                r.visit(player, g.collected);
            }
            if let Some(f) = &mut self.front {
                g.dirty = true;
                if !f.step(g, player, &self.waves) {
                    continue;
                }
            }
            let before = g.fallen.len();
            if let Some(pulse) = &mut self.resonance {
                pulse.tick(g, player, yaw, walls, self.rules.wave_delay);
                if pulse.autonomous() {
                    if g.enemies.is_empty() {
                        g.advance_ammo(self.rules);
                    }
                    pulse.advance_companion(g, self.rules);
                }
            }
            if g.enemies.is_empty() && before == g.fallen.len() {
                if self.relay.is_some() && !g.collected {
                    continue;
                }
                if g.wave + 1 == self.waves.len()
                    || self.relay.as_ref().is_some_and(relay::Relay::quiet)
                {
                    g.won = (self.pickup.is_none() || g.collected)
                        && distance(player, self.exit) < self.rules.exit_radius;
                } else {
                    g.delay -= STEP;
                    if g.delay <= 0.0 {
                        g.wave += 1;
                        g.spawn(&self.waves[g.wave]);
                    }
                }
                continue;
            }
            let animated = self.models.first().is_some_and(|m| m.rig.is_some());
            if !g.enemies.is_empty() {
                g.fight(player, yaw, walls, self.rules, animated);
            }
            if let Some(pulse) = &mut self.resonance
                && pulse.autonomous()
            {
                pulse.observe(g, before);
            }
            for e in g.enemies.iter_mut().chain(&mut g.fallen[before..]) {
                if std::mem::take(&mut e.shell_contact)
                    && let Some(id) = self
                        .models
                        .get(e.model)
                        .and_then(|m| shell::contact(e, m, player, &mut g.debris))
                {
                    eprintln!(
                        "PlusD shell detached: actor={} model={} id={id}",
                        e.encounter_id, e.model
                    );
                }
            }
            for e in &mut g.fallen[before..] {
                let Some((rig, profile)) = self
                    .models
                    .get(e.model)
                    .and_then(|m| m.rig.as_ref().zip(m.ragdoll.as_ref()))
                else {
                    continue;
                };
                let mut live = e.clone();
                live.health = 1;
                if self.models.len() == 1 {
                    live.recoil = 0.;
                }
                e.physics = profile.start(
                    &live,
                    &rig.pose(&live),
                    rig.skin.len(),
                    player,
                    self.models.len() > 1,
                );
                if e.physics.is_some() {
                    eprintln!(
                        "PlusD ragdoll: model={} anchors={}",
                        e.model,
                        profile.anchors.len()
                    );
                }
            }
            g.dirty = true;
        }
    }

    pub(crate) fn ink_phase(&self) -> Option<f32> {
        if !self.game.playing() {
            return None;
        }
        self.resonance
            .as_ref()?
            .ink_phase(self.game.accumulator / STEP)
    }
    pub(crate) fn charge(&self) -> f32 {
        if !self.game.playing() {
            return 0.;
        }
        self.resonance
            .as_ref()
            .map_or(0., |p| p.charge(self.game.accumulator / STEP))
    }
    pub(crate) fn actor_presentation(&self) -> (Option<f32>, Option<f32>) {
        self.resonance
            .as_ref()
            .map_or((None, None), |p| p.presentation(&self.game))
    }
    pub fn hud(&mut self, window: &Window) {
        let g = &mut self.game;
        let label = if g.life == 0 {
            "Fin · E reiniciar"
        } else if g.won {
            "Extracción completada · E reiniciar"
        } else if !g.running {
            "Clic o F para jugar"
        } else if let Some(label) = self.front.as_ref().and_then(front::Front::label) {
            label
        } else if let Some(r) = &self.relay {
            r.label(g)
        } else if self.pickup.is_some() && !g.collected {
            "Recoge la unidad en la señal violeta"
        } else if g.enemies.is_empty() && g.wave + 1 == self.waves.len() {
            "Ve al portón norte"
        } else if g.reload > 0.0 {
            "Recargando"
        } else {
            "F disparar · R recargar · P pausa · Flechas girar"
        };
        let cue = self
            .resonance
            .as_ref()
            .filter(|p| g.playing() && (!g.enemies.is_empty() || p.presentation_enabled()))
            .map_or_else(String::new, |p| p.hud_cue(g.ammo));
        let wave = if self.relay.is_some() {
            String::new()
        } else {
            format!(" · Oleada {}/{}", g.wave + 1, self.waves.len())
        };
        let text = format!(
            "{}{cue} · {label} · Vida {} · Munición {}{wave} · {} infectados",
            self.title.as_deref().unwrap_or("PlusD"),
            g.life,
            g.ammo,
            g.enemies.len()
        );
        if text != g.last_title {
            window.set_title(&text);
            g.last_title = text;
        }
    }

    pub(super) fn visual_socket(&mut self, rows: &[[f32; 12]], origin: [f32; 3], yaw: f32) {
        if let Some(p) = self.resonance.as_mut() {
            self.visual_fx.dirty |= p.update_visual_socket(rows, origin, yaw, self.game.ammo);
        }
    }
    pub(super) fn upload(&mut self, present: &mut Present<Window>) -> Result<(), Box<dyn Error>> {
        if let (Some(r), Some(p)) = (&mut self.relay, self.pickup) {
            r.upload(&self.game, present, p, self.exit)?;
        }
        let separate = self
            .resonance
            .as_ref()
            .is_some_and(resonance::Pulse::separates_visuals);
        if let Some(pulse) = self.resonance.as_ref().filter(|_| separate) {
            self.visual_fx.upload(pulse, &self.game, present)?;
        }
        let g = &mut self.game;
        if !g.dirty {
            return Ok(());
        }
        if let Some(f) = &mut self.front {
            f.upload(g.clock, present)?;
        }
        if g.enemies.is_empty()
            && g.fallen.is_empty()
            && g.debris.is_empty()
            && g.objects.is_empty()
            && (separate
                || self
                    .resonance
                    .as_ref()
                    .is_none_or(|p| !p.has_visuals(g.ammo)))
        {
            if g.visible {
                present.release_world_layer(CROWD)?;
            }
            g.visible = false;
        } else {
            let (mut nv, mut ni) = (0, 0);
            for e in g.enemies.iter().chain(&g.fallen) {
                let model = self
                    .models
                    .get(e.model)
                    .ok_or("modelo de infectado inexistente")?;
                nv += model.mesh.vertices.len();
                ni += model.mesh.indices.len();
            }
            let mut vertices = std::mem::take(&mut self.render_vertices);
            let mut indices = std::mem::take(&mut self.render_indices);
            vertices.clear();
            indices.clear();
            vertices.reserve(nv);
            indices.reserve(ni);
            for (i, e) in g.enemies.iter().chain(&g.fallen).enumerate() {
                let model = self
                    .models
                    .get(e.model)
                    .ok_or("modelo de infectado inexistente")?;
                let mesh = &model.mesh;
                let base = vertices.len() as u32;
                let (s, c) = e.angle.sin_cos();
                let phase = g.clock * 8.0 + i as f32;
                let pose = model.rig.as_ref().map(|rig| rig.pose(e));
                let palette = e
                    .physics
                    .as_ref()
                    .zip(model.ragdoll.as_ref())
                    .map(|(fall, profile)| fall.palette(profile, e));
                for (index, &[x, y, z, nx, ny, nz, r, v, b]) in mesh.vertices.iter().enumerate() {
                    let [x, up, z, nx, ny, nz] = if let Some(p) = &pose {
                        let vertex = p.vertex(index);
                        if let (Some(t), Some(rig)) = (&palette, &model.rig) {
                            fall::deform(t, &rig.skin[index], vertex)
                        } else {
                            vertex
                        }
                    } else {
                        let stride = if y < 0.92 {
                            phase.sin() * 0.32 * x.signum() * (0.92 - y)
                        } else {
                            0.0
                        };
                        [x, y + 0.037 * phase.cos().abs(), z + stride, nx, ny, nz]
                    };
                    let tint = if e.hit { [1.0, 0.16, 0.04] } else { [r, v, b] };
                    vertices.push([
                        e.pos[0] + (x * c + z * s) * e.size,
                        up * e.size,
                        e.pos[1] + (z * c - x * s) * e.size,
                        nx * c + nz * s,
                        ny,
                        nz * c - nx * s,
                        9.0,
                        tint[0],
                        tint[1],
                        tint[2],
                    ]);
                }
                let start = indices.len();
                shell::indices(model, e, base, &mut indices);
                if let Some(pulse) = &mut self.resonance {
                    pulse.fracture(
                        e,
                        &model.mesh.vertices,
                        base,
                        start,
                        &mut vertices,
                        &mut indices,
                    );
                }
            }
            let mut rest = std::mem::take(&mut self.render_rest);
            rest.clear();
            if let Some(pulse) = self.resonance.as_ref().filter(|_| !separate) {
                pulse.draw(g, &mut vertices, &mut indices, &mut rest);
            }
            for d in &g.debris {
                d.upload(&mut vertices, &mut indices);
            }
            for o in &g.objects {
                o.upload(&mut vertices, &mut indices);
            }
            if self
                .resonance
                .as_ref()
                .is_some_and(resonance::Pulse::organic_enabled)
            {
                rest.resize(vertices.len(), [-1., -1., 0.]);
                present.load_world_layer_with_uv(CROWD, &vertices, &indices, Some(&rest))?;
            } else {
                present.load_world_layer(CROWD, &vertices, &indices)?;
            }
            self.render_vertices = vertices;
            self.render_indices = indices;
            self.render_rest = rest;
            g.visible = true;
        }
        g.dirty = false;
        Ok(())
    }
}

impl Game {
    fn playing(&self) -> bool {
        self.running && self.life > 0 && !self.won
    }

    fn spawn(&mut self, wave: &[[f32; 3]]) {
        self.fallen.clear();
        if !self.persist_shell_debris {
            self.debris.clear();
        }
        self.enemies = wave
            .iter()
            .enumerate()
            .map(|(i, &[x, z, size])| {
                let model = models::select(self.wave, i, self.model_count);
                let behavior = self.behaviors.get(model).copied().unwrap_or_default();
                Enemy {
                    model,
                    encounter_id: self.wave * 8 + i,
                    behavior,
                    pos: [x, z],
                    size,
                    angle: std::f32::consts::PI,
                    health: behavior.health(size),
                    hit: false,
                    stride: (0.23 + i as f32 * 0.38197).fract(),
                    attack: 0.,
                    blend: 0.,
                    recoil: 0.,
                    recoil_duration: 0.27,
                    fall: 0.,
                    physics: None,
                    shell: Vec::new(),
                    shell_contact: false,
                }
            })
            .collect();
        self.dirty = true;
    }

    // Dijkstra from the player to all obstacle corners, shared by the whole wave.
    fn distances(&self, player: Point, walls: &[Wall]) -> Vec<f32> {
        let mut costs: Vec<_> = self
            .paths
            .iter()
            .map(|&(p, _)| {
                if clear(p, player, walls, 0.17) {
                    distance(p, player)
                } else {
                    f32::INFINITY
                }
            })
            .collect();
        let mut visited = vec![false; costs.len()];
        while let Some(i) = (0..costs.len())
            .filter(|&i| !visited[i] && costs[i].is_finite())
            .min_by(|&i, &j| costs[i].total_cmp(&costs[j]))
        {
            visited[i] = true;
            for &j in &self.paths[i].1 {
                costs[j] = costs[j].min(costs[i] + distance(self.paths[i].0, self.paths[j].0));
            }
        }
        costs
    }

    fn advance_ammo(&mut self, rules: Combat) {
        self.cooldown -= STEP;
        if self.reload > 0.0 {
            self.reload -= STEP;
            if self.reload <= 0.0 {
                self.ammo = rules.magazine;
            }
        }
    }
    fn fight(&mut self, p: Point, yaw: f32, walls: &[Wall], rules: Combat, animated: bool) {
        self.hurt -= STEP;
        self.advance_ammo(rules);
        self.fired = false;
        for e in &mut self.enemies {
            e.hit = false;
            e.recoil = (e.recoil - STEP).max(0.);
        }
        if (self.trigger || self.single) && self.cooldown <= 0.0 && self.reload <= 0.0 {
            self.single = false;
            self.fired = true;
            self.cooldown = rules.shot_interval;
            self.ammo -= 1;
            if self.ammo == 0 {
                self.reload = rules.reload_seconds;
            }
            // Horizontal aim assist for the native keyboard camera.
            let (s, c) = yaw.sin_cos();
            let target = self
                .enemies
                .iter_mut()
                .filter(|e| {
                    let d = distance(p, e.pos);
                    let forward = (p[0] - e.pos[0]) * s + (p[1] - e.pos[1]) * c;
                    forward >= d * 0.965 && clear(p, e.pos, walls, 0.0)
                })
                .min_by(|a, b| distance(p, a.pos).total_cmp(&distance(p, b.pos)));
            if let Some(e) = target {
                e.hit = true;
                e.shell_contact = true;
                e.health -= 1;
                if animated && e.health == 0 {
                    let mut body = e.clone();
                    body.hit = false;
                    self.fallen.push(body);
                }
                e.recoil = 0.27;
                e.recoil_duration = e.recoil;
            }
            self.enemies.retain(|e| e.health > 0);
            if self.enemies.is_empty() {
                self.delay = rules.wave_delay;
                return;
            }
        }
        // In a clear street no enemy needs the shared corner graph.
        let costs = if self.enemies.iter().any(|e| !clear(e.pos, p, walls, 0.17)) {
            self.distances(p, walls)
        } else {
            Vec::new()
        };
        for (i, e) in self.enemies.iter_mut().enumerate() {
            let direct = clear(e.pos, p, walls, 0.17);
            if direct && distance(e.pos, p) < 0.95 * e.size * e.behavior.attack_reach {
                e.angle = (e.pos[0] - p[0]).atan2(e.pos[1] - p[1]);
                e.blend = (e.blend + STEP / 0.20).min(1.);
                let before = e.attack;
                e.attack = (e.attack + STEP * e.behavior.attack_rate) % 0.94;
                // Deliver damage at the forward reach. Leaving range cancels the swing.
                if self.hurt <= 0.0
                    && (!animated || (before < 0.44 && e.attack >= 0.44 && e.recoil <= 0.))
                {
                    self.life = self.life.saturating_sub(if e.size > 1.0 {
                        rules.heavy_damage
                    } else {
                        rules.damage
                    });
                    self.hurt = 0.87;
                }
                continue;
            }
            e.blend = (e.blend - STEP / 0.20).max(0.);
            if e.blend == 0. {
                e.attack = 0.;
            }
            let dest = if direct {
                p
            } else {
                let path = self
                    .paths
                    .iter()
                    .enumerate()
                    .filter(|(j, (v, _))| {
                        costs[*j].is_finite()
                            && distance(e.pos, *v) > 0.001
                            && clear(e.pos, *v, walls, 0.17)
                    })
                    .map(|(j, (v, _))| (costs[j] + distance(e.pos, *v), *v))
                    .min_by(|a, b| a.0.total_cmp(&b.0));
                let Some((_, next)) = path else { continue };
                next
            };
            let d = distance(e.pos, dest);
            let step = ((1.1 + self.wave as f32 * 0.28 + (i % 3) as f32 * 0.17)
                * STEP
                * e.behavior.move_speed)
                .min(d);
            e.stride = (e.stride + step / (1.148 * e.size)).fract();
            e.angle = (e.pos[0] - dest[0]).atan2(e.pos[1] - dest[1]);
            for (x, to) in e.pos.iter_mut().zip(dest) {
                *x += (to - *x) * step / d;
            }
        }
    }
}

#[cfg(test)]
mod tests;
