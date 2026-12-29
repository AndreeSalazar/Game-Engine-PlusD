//! Optional short survival encounter in a flat, walkable sector.
//! The app owns simulation and transforms, Present owns the resident mesh.
mod behavior;
mod contact_objects;
mod fall;
use behavior::Behavior;
mod front;
mod models;
mod rig;
mod shell;
use super::Coast;
use crate::project::Combat;
use plusd_vulkan::Present;
use plusd_window::{Key, Window};
use serde::Deserialize;
use std::{error::Error, path::Path};

type Point = [f32; 2];
type Wall = [f32; 4];
const CROWD: usize = 258; // 0..256 sector layers, then grass and palms; front is 259.
const STEP: f32 = 1.0 / 15.0;

#[derive(Deserialize)]
pub struct Mission {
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
}

#[derive(Default)]
struct Game {
    enemies: Vec<Enemy>,
    fallen: Vec<Enemy>,
    debris: Vec<shell::Debris>,
    objects: Vec<contact_objects::Object>,
    persist_shell_debris: bool,
    model_count: usize,
    behaviors: Vec<Behavior>,
    wave: usize,
    life: u8,
    ammo: u8,
    trigger: bool,
    single: bool,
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
            || coast.obstacles.len() > 48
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
        let directory = path
            .canonicalize()?
            .parent()
            .ok_or("sector sin carpeta")?
            .to_owned();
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
            f.bind(root);
        }
    }

    pub(crate) fn has_front(&self) -> bool {
        self.front.is_some()
    }

    pub(super) fn inspect_models(&self) -> Result<serde_json::Value, Box<dyn Error>> {
        let mut r = models::inspect_project(&self.models, &self.waves)?;
        r["contact_objects"] = serde_json::json!({"configured":self.contact_objects.len(),"limit":contact_objects::MAX_OBJECTS,"contact":"sphere vs skinned exterior shell triangles","persist_shell_debris_within_encounter":self.persist_shell_debris,"persistent_vertex_limit":shell::MAX_DEBRIS_VERTICES});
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
            Key::R if pressed && g.ammo < self.rules.magazine && g.reload <= 0.0 => {
                g.reload = self.rules.reload_seconds
            }
            _ => {}
        }
    }

    pub fn restart(&mut self) {
        self.game = Game {
            life: self.rules.max_health,
            ammo: self.rules.magazine,
            paths: std::mem::take(&mut self.game.paths),
            visible: self.game.visible,
            model_count: self.models.len(),
            persist_shell_debris: self.persist_shell_debris,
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
                    g.dirty |= d.step(walls);
                }
            }
            if !g.fallen.is_empty() {
                g.fallen.retain_mut(|e| {
                    e.fall += STEP;
                    if let Some(fall) = &mut e.physics {
                        for _ in 0..4 {
                            fall.body.step(walls)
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
                );
                g.dirty = true;
            }
            if self
                .pickup
                .is_some_and(|p| distance(player, p) < self.rules.pickup_radius)
            {
                g.collected = true;
            }
            if let Some(f) = &mut self.front {
                g.dirty = true;
                if !f.step(g, player, &self.waves) {
                    continue;
                }
            }
            if g.enemies.is_empty() {
                if g.wave + 1 == self.waves.len() {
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
            let before = g.fallen.len();
            let animated = self.models.first().is_some_and(|m| m.rig.is_some());
            g.fight(player, yaw, walls, self.rules, animated);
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
        } else if self.pickup.is_some() && !g.collected {
            "Recoge la unidad en la señal violeta"
        } else if g.enemies.is_empty() && g.wave + 1 == self.waves.len() {
            "Ve al portón norte"
        } else if g.reload > 0.0 {
            "Recargando"
        } else {
            "F disparar · R recargar · P pausa · Flechas girar"
        };
        let text = format!(
            "{} · {label} · Vida {} · Munición {} · Oleada {}/{} · {} infectados",
            self.title.as_deref().unwrap_or("PlusD"),
            g.life,
            g.ammo,
            g.wave + 1,
            self.waves.len(),
            g.enemies.len()
        );
        if text != g.last_title {
            window.set_title(&text);
            g.last_title = text;
        }
    }

    pub(super) fn upload(&mut self, present: &mut Present<Window>) -> Result<(), Box<dyn Error>> {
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
            let mut vertices = Vec::with_capacity(nv);
            let mut indices = Vec::with_capacity(ni);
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
                shell::indices(model, e, base, &mut indices);
            }
            for d in &g.debris {
                d.upload(&mut vertices, &mut indices);
            }
            for o in &g.objects {
                o.upload(&mut vertices, &mut indices);
            }
            present.load_world_layer(CROWD, &vertices, &indices)?;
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

    fn fight(&mut self, p: Point, yaw: f32, walls: &[Wall], rules: Combat, animated: bool) {
        self.hurt -= STEP;
        self.cooldown -= STEP;
        if self.reload > 0.0 {
            self.reload -= STEP;
            if self.reload <= 0.0 {
                self.ammo = rules.magazine;
            }
        }
        for e in &mut self.enemies {
            e.hit = false;
            e.recoil = (e.recoil - STEP).max(0.);
        }
        if (self.trigger || self.single) && self.cooldown <= 0.0 && self.reload <= 0.0 {
            self.single = false;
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
            }
            self.enemies.retain(|e| e.health > 0);
            if self.enemies.is_empty() {
                self.delay = rules.wave_delay;
                return;
            }
        }
        let costs = self.distances(p, walls);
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
mod tests {
    use super::*;

    fn sector() -> Coast {
        let file = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("projects/Zona Cero/Assets/Muelle.scene.json");
        Coast::load(&file).unwrap()
    }

    fn specialist(behavior: Behavior, position: Point) -> Game {
        let mut game = Game {
            life: 100,
            ammo: 30,
            model_count: 1,
            behaviors: vec![behavior],
            ..Game::default()
        };
        game.spawn(&[[position[0], position[1], 1.]]);
        game
    }
    #[test]
    fn specialist_movement_and_reach_use_existing_line_of_sight() {
        let slow = Behavior {
            move_speed: 0.62,
            attack_reach: 1.35,
            ..Behavior::default()
        };
        let fast = Behavior {
            move_speed: 1.28,
            attack_reach: 0.9,
            ..Behavior::default()
        };
        let rules = Combat::default();
        let mut a = specialist(slow, [0., -6.]);
        let mut b = specialist(fast, [0., -6.]);
        for _ in 0..15 {
            a.fight([0., 0.], 0., &[], rules, true);
            b.fight([0., 0.], 0., &[], rules, true);
        }
        let da = a.enemies[0].pos[1] + 6.;
        let db = b.enemies[0].pos[1] + 6.;
        assert!((da - 1.1 * 0.62).abs() < 1e-4 && (db - 1.1 * 1.28).abs() < 1e-4);
        let mut a = specialist(slow, [0., -1.15]);
        let mut b = specialist(fast, [0., -1.15]);
        a.fight([0., 0.], 0., &[], rules, true);
        b.fight([0., 0.], 0., &[], rules, true);
        assert!(a.enemies[0].attack > 0. && b.enemies[0].attack == 0.);
        let mut blocked = specialist(slow, [0., -1.15]);
        let wall = [[-1., -0.65, 1., -0.55]];
        for _ in 0..30 {
            blocked.fight([0., 0.], 0., &wall, rules, true);
        }
        assert_eq!(blocked.life, 100);
        assert_eq!(blocked.enemies[0].attack, 0.);
    }
    #[test]
    fn attack_rate_changes_first_hit_window_not_damage_and_health_is_opt_in() {
        let rules = Combat::default();
        let latency = |rate: f32| {
            let mut g = specialist(
                Behavior {
                    attack_rate: rate,
                    ..Behavior::default()
                },
                [0., -0.75],
            );
            for tick in 1..30 {
                g.fight([0., 0.], 0., &[], rules, true);
                if g.life < 100 {
                    assert_eq!(g.life, 100 - rules.damage);
                    return tick;
                }
            }
            panic!("no first hit");
        };
        assert_eq!(latency(0.72), 10);
        assert_eq!(latency(1.), 7);
        assert_eq!(latency(1.22), 6);
        let g = specialist(
            Behavior {
                health: Some(8),
                ..Behavior::default()
            },
            [0., -2.],
        );
        assert_eq!(g.enemies[0].health, 8);
        assert_eq!(
            specialist(Behavior::default(), [0., -2.]).enemies[0].health,
            3
        );
    }
    #[test]
    fn model_identity_survives_fall_and_changes_only_on_spawn() {
        let mut g = Game {
            life: 100,
            ammo: 30,
            model_count: 3,
            behaviors: vec![
                Behavior::default(),
                Behavior {
                    move_speed: 0.62,
                    health: Some(8),
                    ..Behavior::default()
                },
                Behavior {
                    move_speed: 1.28,
                    ..Behavior::default()
                },
            ],
            wave: 1,
            ..Game::default()
        };
        g.spawn(&[[0., -0.8, 1.], [2., -2., 1.], [-2., -2., 1.]]);
        assert_eq!(
            g.enemies.iter().map(|e| e.model).collect::<Vec<_>>(),
            [1, 2, 0]
        );
        assert_eq!(g.enemies[0].health, 8);
        assert_eq!(g.enemies[0].behavior.move_speed, 0.62);
        assert_eq!(g.enemies[1].behavior.move_speed, 1.28);
        g.enemies[0].health = 1;
        g.single = true;
        g.fight([0., 0.], 0., &[], Combat::default(), true);
        assert_eq!(g.fallen[0].model, 1);
        assert_eq!(g.fallen[0].behavior.move_speed, 0.62);
        assert_eq!(g.enemies[0].behavior.move_speed, 1.28);
        assert_eq!(
            g.enemies.iter().map(|e| e.model).collect::<Vec<_>>(),
            [2, 0]
        );
        g.wave = 2;
        g.spawn(&[[0., -0.8, 1.], [2., -2., 1.], [-2., -2., 1.]]);
        assert!(g.fallen.is_empty());
        assert_eq!(
            g.enemies.iter().map(|e| e.model).collect::<Vec<_>>(),
            [2, 0, 1]
        );
        assert_eq!(CROWD, 258);
    }
    #[test]
    fn rigged_enemies_commit_damage_only_at_reach_and_fall_out_of_play() {
        let mut g = Game {
            life: 100,
            ammo: 30,
            ..Game::default()
        };
        let rules = Combat::default();
        g.spawn(&[[0., -0.8, 1.]]);
        for _ in 0..6 {
            g.fight([0., 0.], 0., &[], rules, true);
        }
        assert_eq!(g.life, 100);
        g.fight([0., 0.], 0., &[], rules, true);
        assert_eq!(g.life, 100 - rules.damage);
        g.enemies[0].health = 1;
        g.single = true;
        g.fight([0., 0.], 0., &[], rules, true);
        assert!(g.enemies.is_empty());
        assert_eq!(g.fallen.len(), 1);
        g.spawn(&[[0., -2., 1.]]);
        assert!(g.fallen.is_empty());
        let phase = g.enemies[0].stride;
        g.fight([0., 0.], 0., &[], rules, true);
        assert_ne!(phase, g.enemies[0].stride);
    }

    #[test]
    fn custom_magazine_reload_and_restart_use_the_project() {
        let mut c = sector();
        let m = c.outbreak.as_mut().unwrap();
        m.configure(
            "Demo",
            Combat {
                magazine: 5,
                max_health: 75,
                reload_seconds: 0.3,
                ..Combat::default()
            },
        );
        m.click();
        m.advance(STEP, [0.0, 12.0], 0.0, &c.obstacles);
        assert_eq!(m.game.ammo, 4);
        m.input(Key::R, true);
        m.advance(0.4, [0.0, 12.0], 0.0, &c.obstacles);
        assert_eq!(m.game.ammo, 5);
        m.game.life = 1;
        m.restart();
        assert_eq!((m.game.ammo, m.game.life), (5, 75));
    }

    #[test]
    fn sector_has_locomotion_cover_and_reload() {
        let mut c = sector();
        assert_eq!(
            c.motion[1] as usize,
            c.props.as_ref().unwrap().vertices.len()
        );
        assert!(!clear([5.0, 10.0], [5.0, 0.0], &c.obstacles, 0.0));
        let m = c.outbreak.as_mut().unwrap();
        let p = [0.0, 12.0];
        m.input(Key::F, true);
        m.advance(0.39, p, 0.0, &c.obstacles);
        assert_eq!(m.game.enemies.len(), 4);
        assert_eq!(m.game.ammo, 27);
        m.input(Key::F, false);
        m.input(Key::R, true);
        m.advance(1.6, p, 0.0, &c.obstacles);
        assert_eq!(m.game.ammo, 30);
        m.pause();
        m.advance(18.0, p, 0.0, &c.obstacles);
        assert_eq!(m.game.life, 100);
        m.input(Key::P, true);
        m.advance(30.0, p, 0.0, &c.obstacles);
        assert_eq!(m.game.life, 0);
        m.restart();
        assert_eq!(m.game.life, 100);
        assert_eq!(m.game.enemies.len(), 5);
    }

    #[test]
    fn optional_pickup_blocks_extraction_until_approached_and_resets() {
        let mut c = sector();
        let m = c.outbreak.as_mut().unwrap();
        m.pickup = Some([0.0, 9.0]);
        m.game.running = true;
        m.game.enemies.clear();
        m.game.wave = m.waves.len() - 1;
        m.advance(STEP, m.exit, 0.0, &c.obstacles);
        assert!(!m.game.won);
        m.advance(STEP, [0.0, 9.0], 0.0, &c.obstacles);
        assert!(m.game.collected);
        m.advance(STEP, m.exit, 0.0, &c.obstacles);
        assert!(m.game.won);
        m.restart();
        assert!(!m.game.collected);
    }

    #[test]
    fn enemies_navigate_to_the_guard_and_exit_unlocks_after_three_waves() {
        let mut c = sector();
        let m = c.outbreak.as_mut().unwrap();
        m.input(Key::F, true);
        let p = [0.0, 12.0];
        for _ in 0..1200 {
            let yaw = m
                .game
                .enemies
                .iter()
                .filter(|e| clear(e.pos, p, &c.obstacles, 0.0))
                .min_by(|a, b| distance(a.pos, p).total_cmp(&distance(b.pos, p)))
                .map_or(0.0, |e| (p[0] - e.pos[0]).atan2(p[1] - e.pos[1]));
            m.advance(STEP, p, yaw, &c.obstacles);
            if m.game.wave == 2 && m.game.enemies.is_empty() {
                break;
            }
        }
        assert_eq!(m.game.wave, 2);
        assert!(m.game.enemies.is_empty());
        assert!(!m.game.won);
        m.advance(STEP, m.exit, 0.0, &c.obstacles);
        assert!(m.game.won);
    }
}
