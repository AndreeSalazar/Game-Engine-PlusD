//! Optional, camera-independent world process. Authored boxes are gameplay proxies,
//! not structural engineering data. Physical state survives render streaming.
use plusd_destruction::{Bounds, CookedPiece, Debris, Material, Profiles, STEP_HZ, Structure};
use plusd_vulkan::{FractureBurst, Present};
use plusd_window::Window;
use serde::Deserialize;
use std::{
    collections::{HashSet, VecDeque},
    error::Error,
};

mod effects;
mod kaiju;
mod rigid;
type V = [f32; 3];
fn default_version() -> u8 {
    1
}
const DT: f64 = 1.0 / STEP_HZ as f64;
const SLOT: usize = super::LIFE_BASE;
const FX_SLOT: usize = SLOT + 1;
const MAX_EVENTS: usize = 128;
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Recipe {
    #[serde(default = "default_version")]
    version: u8,
    structures: Vec<Asset>,
    actors: Vec<Actor>,
    #[serde(default)]
    kaiju: Option<kaiju::Spec>,
    #[serde(default)]
    effects: Option<effects::Spec>,
    #[serde(skip)]
    root: Option<std::path::PathBuf>,
}
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Asset {
    id: u32,
    origin: V,
    material: Kind,
    pieces: Vec<Part>,
    links: Vec<[usize; 2]>,
    #[serde(default)]
    support_strength: Option<f64>,
}
#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Masonry,
    Stone,
    Timber,
    Steel,
}
impl Kind {
    fn material(self) -> Material {
        match self {
            Self::Masonry => Material::Masonry,
            Self::Stone => Material::Stone,
            Self::Timber => Material::Timber,
            Self::Steel => Material::Steel,
        }
    }
}
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Part {
    center: V,
    half: V,
    anchored: bool,
}
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Actor {
    id: u32,
    start: V,
    end: V,
    half: V,
    period: f32,
    load: f32,
    #[serde(default)]
    weight_n: f64,
}

struct Building {
    id: u32,
    body: Structure,
    peak_ratio: f64,
    peak_load: f64,
    rotated: [bool; 64],
    angular_contacts: u64,
}
#[derive(Clone, Debug, PartialEq)]
struct Event {
    tick: u64,
    actor: Option<u32>,
    cause: &'static str,
    structure: u32,
    point: V,
    debris: Debris,
    strength: f32,
    detached: usize,
}
#[derive(Default)]
pub(super) struct World {
    version: u8,
    kaiju: Option<kaiju::Kaiju>,
    effects: Option<effects::Effects>,
    buildings: Vec<Building>,
    actors: Vec<Actor>,
    contacts: HashSet<(u32, u32)>,
    debris_contacts: HashSet<(u32, u32, usize)>,
    debris_pushes: u64,
    events: VecDeque<Event>,
    tick: u64,
    accumulator: f64,
    total_contacts: u64,
    total_fractures: u64,
    upload_tick: Option<u64>,
    fx_uploaded: bool,
    solids_uploaded: bool,
}
fn valid_pos(v: V) -> bool {
    v.iter().all(|n| (-100_000.0..=100_000.0).contains(n))
}
fn valid_half(v: V) -> bool {
    v.iter().all(|n| (0.025..=128.0).contains(n))
}
impl Actor {
    fn position(&self, tick: u64) -> V {
        let t = (tick as f64 * DT / f64::from(self.period)).rem_euclid(2.0);
        let t = (1.0 - (t - 1.0).abs()) as f32;
        std::array::from_fn(|i| self.start[i] + (self.end[i] - self.start[i]) * t)
    }
}
impl Recipe {
    pub(super) fn has_creature(&self) -> bool {
        self.kaiju.is_some()
    }
    pub(super) fn set_root(&mut self, path: &std::path::Path) {
        self.root = Some(path.to_path_buf());
    }
    pub(super) fn build(&self) -> Result<World, Box<dyn Error>> {
        if !(1..=4).contains(&self.version)
            || self.structures.is_empty()
            || self.structures.len() > 16
            || self.actors.len() > 16
        {
            return Err("world_life: budget exceeded".into());
        }
        if (self.version >= 3) != self.kaiju.is_some()
            || (self.version >= 3 && !self.actors.is_empty())
            || (self.version == 4) != self.effects.is_some()
        {
            return Err("world_life: V3/V4 requires one kaiju; V4 also requires effects".into());
        }
        let mut ids = HashSet::new();
        let mut world = World {
            version: self.version,
            ..Default::default()
        };
        for a in &self.structures {
            if !ids.insert(a.id)
                || !valid_pos(a.origin)
                || a.pieces.len() > 64
                || a.pieces
                    .iter()
                    .any(|p| !valid_pos(p.center) || !valid_half(p.half))
            {
                return Err("world_life: invalid structure".into());
            }
            let parts: Vec<_> = a
                .pieces
                .iter()
                .map(|p| {
                    let bounds = Bounds::from_center(p.center, p.half);
                    CookedPiece {
                        bounds,
                        volume: bounds.volume(),
                        anchored: p.anchored,
                    }
                })
                .collect();
            let body = Structure::from_cooked(
                &parts,
                &a.links,
                a.material.material(),
                Profiles::default(),
                a.origin,
            )
            .ok_or("world_life: disconnected or invalid pieces")?;
            let body = if self.version >= 2 {
                body.with_rigid3()
            } else {
                body
            };
            let body = if let Some(strength) = a.support_strength {
                if self.version < 2 {
                    return Err("world_life: support requires version 2".into());
                }
                body.with_support_load(strength)
                    .ok_or("world_life: invalid support geometry or strength")?
            } else {
                body
            };
            world.buildings.push(Building {
                id: a.id,
                body,
                peak_ratio: 0.0,
                peak_load: 0.0,
                rotated: [false; 64],
                angular_contacts: 0,
            });
        }
        for a in &self.actors {
            if !ids.insert(a.id)
                || !valid_pos(a.start)
                || !valid_pos(a.end)
                || !valid_half(a.half)
                || !(0.25..=3600.).contains(&a.period)
                || !(0.01..=1000.).contains(&a.load)
                || !(0.0..=500_000.0).contains(&a.weight_n)
                || (self.version == 1 && a.weight_n != 0.0)
                || distance(a.start, a.end) / a.period > 120.
            {
                return Err("world_life: invalid actor".into());
            }
        }
        world.actors.clone_from(&self.actors);
        if let Some(spec) = &self.kaiju {
            let k = spec.open(
                self.root
                    .as_deref()
                    .ok_or("world_life: missing scene root")?,
            )?;
            if !ids.insert(k.id()) {
                return Err("world_life: duplicated kaiju id".into());
            }
            world.kaiju = Some(k);
        }
        if let Some(spec) = &self.effects {
            world.effects = Some(
                spec.open(
                    self.root
                        .as_deref()
                        .ok_or("world_life: effects root missing")?,
                    &world,
                )?,
            );
        }
        Ok(world)
    }
}
fn distance(a: V, b: V) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
}
// Continuous segment vs. Minkowski-expanded collision proxy.
fn sweep(start: V, end: V, half: V, b: Bounds) -> Option<f32> {
    let (mut enter, mut leave) = (0.0_f32, 1.0_f32);
    for i in 0..3 {
        let lo = b.min[i] - half[i];
        let hi = b.max[i] + half[i];
        let d = end[i] - start[i];
        if d.abs() < 1e-7 {
            if start[i] < lo || start[i] > hi {
                return None;
            }
        } else {
            let a = (lo - start[i]) / d;
            let z = (hi - start[i]) / d;
            enter = enter.max(a.min(z));
            leave = leave.min(a.max(z));
            if enter > leave {
                return None;
            }
        }
    }
    Some(enter)
}
impl World {
    pub(super) fn anchor_xz(&self) -> Option<[f32; 2]> {
        self.kaiju.as_ref().map(kaiju::Kaiju::anchor_xz)
    }
    pub(super) fn advance(&mut self, dt: f32, ground: impl Fn([f32; 2]) -> Option<f32>) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        self.accumulator += f64::from(dt.min(0.05));
        while self.accumulator + 1e-9 >= DT {
            self.accumulator = (self.accumulator - DT).max(0.);
            self.step(&ground);
        }
    }
    fn step(&mut self, ground: impl Fn([f32; 2]) -> Option<f32>) {
        self.tick += 1;
        let mut touching = HashSet::new();
        let mut debris_touching = HashSet::new();
        if self.version == 2 {
            rigid::apply_weights(&mut self.buildings, &self.actors, self.tick);
        }
        for a in &self.actors {
            let start = a.position(self.tick - 1);
            let end = a.position(self.tick);
            // Normalized GAME energy, not SI fracture prediction.
            let speed = distance(start, end) * STEP_HZ as f32;
            let energy = (0.5 * a.load * speed * speed / 100.).min(8.);
            for b in &mut self.buildings {
                if self.version >= 2 {
                    self.debris_pushes += rigid::push_debris(
                        b,
                        a,
                        start,
                        end,
                        speed,
                        &self.debris_contacts,
                        &mut debris_touching,
                    );
                }
                let hit = b
                    .body
                    .pieces()
                    .filter(|p| !p.dynamic)
                    .filter_map(|p| {
                        let bounds = b.body.collider_bounds(p.id)?;
                        sweep(start, end, a.half, bounds).map(|t| (t, bounds, p.id))
                    })
                    .min_by(|a, b| a.0.total_cmp(&b.0));
                let Some((t, bounds, piece_id)) = hit else {
                    continue;
                };
                let pair = (a.id, b.id);
                if b.body.pieces().any(|p| {
                    !p.dynamic
                        && b.body
                            .collider_bounds(p.id)
                            .is_some_and(|bounds| sweep(end, end, a.half, bounds).is_some())
                }) {
                    touching.insert(pair);
                }
                if self.contacts.contains(&pair) {
                    continue;
                }
                self.total_contacts += 1;
                if energy < 0.05 {
                    continue;
                }
                let point = std::array::from_fn(|i| {
                    (start[i] + (end[i] - start[i]) * t).clamp(bounds.min[i], bounds.max[i])
                });
                if b.body.support_probe().is_some() {
                    b.body.support_contact(piece_id, energy);
                    continue;
                }
                let result = b.body.fracture(point, energy);
                if let Some(cue) = result.cue {
                    self.total_fractures += 1;
                    if self.events.len() == MAX_EVENTS {
                        self.events.pop_front();
                    }
                    self.events.push_back(Event {
                        tick: self.tick,
                        actor: Some(a.id),
                        cause: "impact",
                        structure: b.id,
                        point: cue.point,
                        debris: cue.debris,
                        strength: cue.strength,
                        detached: result.detached,
                    });
                }
            }
        }
        self.contacts = touching;
        self.debris_contacts = debris_touching;
        if let Some(mut k) = self.kaiju.take() {
            k.step(self, &ground);
            self.kaiju = Some(k);
        }
        let blockers = if self.version >= 2 {
            rigid::static_neighbors(&self.buildings)
        } else {
            vec![Vec::new(); self.buildings.len()]
        };
        for (b, obstacles) in self.buildings.iter_mut().zip(blockers) {
            let previous_failures = b.body.support_failures().len();
            if b.body.moving() > 0 || b.body.support_active() {
                let stats = b.body.step(&ground, &obstacles);
                b.angular_contacts += u64::from(stats.angular_contacts);
            }
            if let Some(probe) = b.body.support_probe() {
                b.peak_ratio = b.peak_ratio.max(probe.peak_ratio);
                b.peak_load = b.peak_load.max(probe.applied_load_n);
            }
            for p in b.body.pieces() {
                if let Some(q) = b.body.orientation_3d(p.id) {
                    b.rotated[p.id] |= q[..3].iter().any(|v| v.abs() > 0.005);
                }
            }
            for failure in &b.body.support_failures()[previous_failures..] {
                let Some(a) = b.body.pieces().nth(failure.ids[0]) else {
                    continue;
                };
                let Some(c) = b.body.pieces().nth(failure.ids[1]) else {
                    continue;
                };
                let point = std::array::from_fn(|i| {
                    (a.original.center()[i] + c.original.center()[i]) * 0.5
                });
                self.total_fractures += 1;
                if self.events.len() == MAX_EVENTS {
                    self.events.pop_front();
                }
                self.events.push_back(Event {
                    tick: self.tick,
                    actor: None,
                    cause: if failure.impact_assisted {
                        "support_contact"
                    } else {
                        "support_overload"
                    },
                    structure: b.id,
                    point,
                    debris: c.material.debris(),
                    strength: (failure.ratio as f32).clamp(0.15, 1.0),
                    detached: failure.released,
                });
            }
        }
        if let Some(mut fx) = self.effects.take() {
            fx.tick(self);
            self.effects = Some(fx);
        }
    }
    pub(super) fn listen(&mut self, eye: V, right: V, replay: bool) {
        if let Some(mut fx) = self.effects.take() {
            fx.runtime(self, eye, right, replay);
            self.effects = Some(fx);
        }
    }
    pub(super) fn start_offline(&mut self) -> Result<(), Box<dyn Error>> {
        if let Some(fx) = &mut self.effects {
            fx.start_offline()?;
        }
        Ok(())
    }
    pub(super) fn offline_frame(&mut self, eye: V, right: V) {
        if let Some(mut fx) = self.effects.take() {
            fx.offline_frame(self, eye, right);
            self.effects = Some(fx);
        }
    }
    pub(super) fn save_offline(&self, path: &std::path::Path) -> Result<(), Box<dyn Error>> {
        if let Some(fx) = &self.effects {
            fx.save_offline(path)?;
        }
        Ok(())
    }
    pub(super) fn walk_surface(&self, pos: [f32; 2], base: f32) -> f32 {
        self.buildings
            .iter()
            .flat_map(|b| {
                b.body.pieces().filter_map(move |p| {
                    let bounds = b.body.collider_bounds(p.id)?;
                    if !(bounds.min[0]..=bounds.max[0]).contains(&pos[0])
                        || !(bounds.min[2]..=bounds.max[2]).contains(&pos[1])
                        || bounds.min[1] > base + 0.32
                        || bounds.max[1] < base
                    {
                        return None;
                    }
                    if self.version >= 2 {
                        let top = base + 0.32;
                        // Start above the piece, so a tall wall is not mistaken for a floor.
                        let eye = [pos[0], bounds.max[1] + 0.01, pos[1]];
                        let t = b.body.raycast_collider(
                            p.id,
                            eye,
                            [0., -1., 0.],
                            (eye[1] - base).max(0.01),
                        )?;
                        let h = eye[1] - t;
                        (h <= top && h >= base).then_some(h)
                    } else {
                        (bounds.max[1] <= base + 0.32).then_some(bounds.max[1])
                    }
                })
            })
            .fold(base, f32::max)
    }
    pub(super) fn occupied(&self, pos: [f32; 2], foot: f32, radius: f32) -> bool {
        let player = Bounds::from_center([pos[0], foot + 0.85, pos[1]], [radius, 0.8, radius]);
        self.kaiju.as_ref().is_some_and(|k| k.occupied(player))
            || self
                .buildings
                .iter()
                .any(|b| b.body.pieces().any(|p| b.body.overlaps_box(p.id, player)))
    }
    pub(super) fn validate_model(&mut self) -> Result<Option<serde_json::Value>, Box<dyn Error>> {
        self.kaiju
            .as_mut()
            .map(kaiju::Kaiju::validate_pose)
            .transpose()
    }
    pub(super) fn report(&self) -> serde_json::Value {
        serde_json::json!({"version":self.version,"effects":self.effects.as_ref().map(effects::Effects::report),"kaiju":self.kaiju.as_ref().map(kaiju::Kaiju::report),"tick":self.tick,"debris_pushes":self.debris_pushes,"contacts":self.total_contacts,"fractures":self.total_fractures,
            "structures":self.buildings.iter().map(|b|serde_json::json!({"id":b.id,"pieces":b.body.pieces().len(),
                "detached":b.body.pieces().filter(|p|p.dynamic).count(),"intact_bonds":b.body.intact_bonds(),
                "sleeping":b.body.sleeping(),"rotated":b.rotated.iter().filter(|x|**x).count(),"angular_contacts":b.angular_contacts,
                "support":b.body.support_probe().map(|s|serde_json::json!({"peak_ratio":b.peak_ratio,"peak_load_n":b.peak_load,"load_n":s.applied_load_n,"foundation_n":s.foundation_reaction_n,"overload_breaks":s.overload_breaks,"contact_breaks":s.contact_breaks,"failures":b.body.support_failures().len()}))})).collect::<Vec<_>>(),
            "events":self.events.iter().map(|e|serde_json::json!({"tick":e.tick,"actor":e.actor,"cause":e.cause,
                "structure":e.structure,"point":e.point,"debris":format!("{:?}",e.debris),"strength":e.strength,
                "detached":e.detached})).collect::<Vec<_>>()})
    }
    fn geometry(&self, observer: Option<[f32; 2]>) -> (Mesh, Mesh) {
        let near = |p: V| observer.is_none_or(|o| (p[0] - o[0]).hypot(p[2] - o[1]) <= 96.0);
        let mut solids = Mesh::default();
        let mut fx = Mesh::default();
        for b in &self.buildings {
            for p in b.body.pieces() {
                let Some(bounds) = b.body.collider_bounds(p.id) else {
                    continue;
                };
                if !near(bounds.center()) {
                    continue;
                }
                let c = match p.material {
                    Material::Masonry => [0.37, 0.24, 0.18],
                    Material::Stone => [0.38, 0.42, 0.45],
                    Material::Timber => [0.35, 0.21, 0.1],
                    Material::Steel => [0.29, 0.34, 0.36],
                };
                let color = c.map(|x| x * (0.85 + p.tone * 0.3));
                if let Some(q) = b.body.orientation_3d(p.id) {
                    solids.add_rotated(p.original.translated(p.translation), q, color);
                } else {
                    solids.add(bounds, color);
                }
            }
        }
        for a in &self.actors {
            if !near(a.position(self.tick)) {
                continue;
            }
            solids.add(
                Bounds::from_center(a.position(self.tick), a.half),
                [0.065, 0.085, 0.09],
            );
        }
        for event in self
            .events
            .iter()
            .filter(|e| self.tick - e.tick < 90 && e.debris != Debris::None && near(e.point))
        {
            let t = (self.tick - event.tick) as f32 / 90.;
            let color = match event.debris {
                Debris::BrickDust => [0.43, 0.29, 0.22],
                Debris::StoneDust => [0.42, 0.43, 0.42],
                Debris::WoodFibres => [0.42, 0.30, 0.17],
                Debris::None => unreachable!(),
            };
            for i in 0..5 {
                let a = (i as f32 * 2.4).sin();
                let b = (i as f32 * 2.4).cos();
                let p = [
                    event.point[0] + a * t * 1.2,
                    event.point[1] + t * 1.4,
                    event.point[2] + b * t * 1.2,
                ];
                let r = (0.06 + 0.23 * t) * (1. - t).max(0.05);
                fx.add(Bounds::from_center(p, [r; 3]), color);
            }
        }
        (solids, fx)
    }
    pub(super) fn upload(
        &mut self,
        observer: [f32; 2],
        present: &mut Present<Window>,
        ground: impl Fn([f32; 2]) -> f32,
    ) -> Result<(), Box<dyn Error>> {
        if let Some(k) = &mut self.kaiju {
            k.upload(self.tick, observer, present)?;
        }
        let burst = self
            .events
            .iter()
            .rev()
            .find(|e| {
                self.tick - e.tick < 300
                    && e.debris != Debris::None
                    && (e.point[0] - observer[0]).hypot(e.point[2] - observer[1]) < 96.0
            })
            .map(|e| {
                let (tint, fibres) = match e.debris {
                    Debris::BrickDust => ([0.47, 0.35, 0.26], false),
                    Debris::StoneDust => ([0.51, 0.53, 0.56], false),
                    Debris::WoodFibres => ([0.63, 0.41, 0.20], true),
                    Debris::None => unreachable!(),
                };
                FractureBurst {
                    origin: e.point,
                    ground: ground([e.point[0], e.point[2]]).min(e.point[1] - 0.05),
                    snow_cover: None,
                    boot_hardness: 0.0,
                    tint,
                    seconds: (self.tick - e.tick) as f32 / STEP_HZ as f32,
                    strength: e.strength.clamp(0.01, 1.0),
                    fibres,
                }
            });
        if let Some(fx) = &self.effects {
            present.set_fracture_burst(None);
            present.set_world_bursts(&fx.visuals(
                self.tick,
                [observer[0], 0., observer[1]],
                &ground,
            ))?;
        } else {
            present.set_fracture_burst(burst);
            present.set_world_bursts(&[])?;
        }
        if self.upload_tick.is_some_and(|t| self.tick - t < 4) {
            return Ok(());
        }
        let (solids, fx) = self.geometry(Some(observer));
        if !solids.i.is_empty() {
            present.load_world_layer(SLOT, &solids.v, &solids.i)?;
            self.solids_uploaded = true;
        } else if self.solids_uploaded {
            present.release_world_layer(SLOT)?;
            self.solids_uploaded = false;
        }
        if !fx.i.is_empty() {
            present.load_world_layer(FX_SLOT, &fx.v, &fx.i)?;
            self.fx_uploaded = true;
        } else if self.fx_uploaded {
            present.release_world_layer(FX_SLOT)?;
            self.fx_uploaded = false;
        }
        self.upload_tick = Some(self.tick);
        Ok(())
    }
}
#[derive(Default)]
struct Mesh {
    v: Vec<[f32; 10]>,
    i: Vec<u32>,
}
impl Mesh {
    fn add(&mut self, b: Bounds, color: V) {
        self.add_rotated(b, [0., 0., 0., 1.], color);
    }
    fn add_rotated(&mut self, b: Bounds, q: [f32; 4], color: V) {
        for axis in 0..3 {
            let a = (axis + 1) % 3;
            let z = (axis + 2) % 3;
            for sign in [-1., 1.] {
                let mut n = [0.; 3];
                n[axis] = sign;
                let base = self.v.len() as u32;
                for (x, y) in [(false, false), (true, false), (true, true), (false, true)] {
                    let mut p = b.center();
                    p[axis] = if sign > 0. { b.max[axis] } else { b.min[axis] };
                    p[a] = if x { b.max[a] } else { b.min[a] };
                    p[z] = if y == (sign > 0.) { b.max[z] } else { b.min[z] };
                    let center = b.center();
                    let rotated = rigid::rotate(q, std::array::from_fn(|i| p[i] - center[i]));
                    let p: V = std::array::from_fn(|i| center[i] + rotated[i]);
                    let normal = rigid::rotate(q, n);
                    self.v.push([
                        p[0], p[1], p[2], normal[0], normal[1], normal[2], 9., color[0], color[1],
                        color[2],
                    ]);
                }
                self.i.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn recipe(load: f32, z: f32) -> Recipe {
        Recipe {
            version: 1,
            kaiju: None,
            effects: None,
            root: None,
            structures: vec![Asset {
                id: 1,
                origin: [0.; 3],
                material: Kind::Masonry,
                pieces: vec![
                    Part {
                        center: [0., 0.5, 0.],
                        half: [0.5; 3],
                        anchored: true,
                    },
                    Part {
                        center: [0., 1.5, 0.],
                        half: [0.5; 3],
                        anchored: false,
                    },
                ],
                links: vec![[0, 1]],
                support_strength: None,
            }],
            actors: vec![Actor {
                id: 2,
                start: [-4., 1.5, z],
                end: [4., 1.5, z],
                half: [0.3; 3],
                period: 1.,
                load,
                weight_n: 0.0,
            }],
        }
    }
    #[test]
    fn mass_matters_and_miss_never_fractures() {
        let mut light = recipe(0.01, 0.).build().unwrap();
        let mut heavy = recipe(100., 0.).build().unwrap();
        let mut miss = recipe(100., 2.).build().unwrap();
        for _ in 0..240 {
            light.step(|_| Some(0.));
            heavy.step(|_| Some(0.));
            miss.step(|_| Some(0.));
        }
        assert_eq!(light.total_fractures, 0);
        assert!(light.total_contacts > 0);
        assert_eq!(miss.total_contacts, 0);
        assert!(heavy.total_fractures > 0);
        assert!(heavy.buildings[0].body.pieces().any(|p| p.dynamic));
        assert_eq!(heavy.events[0].actor, Some(2));
    }
    #[test]
    fn camera_queries_do_not_alter_world_and_events_expire_visually() {
        let mut a = recipe(100., 0.).build().unwrap();
        let mut b = recipe(100., 0.).build().unwrap();
        for tick in 0..300 {
            a.step(|_| Some(0.));
            b.step(|_| Some(0.));
            if tick % 5 == 0 {
                assert!(a.geometry(Some([1000., 1000.])).0.i.is_empty());
                let _ = a.occupied([1000., 1000.], 0., 0.2);
            }
        }
        assert_eq!(a.report(), b.report());
        assert_eq!(
            a.buildings[0].body.pieces().collect::<Vec<_>>(),
            b.buildings[0].body.pieces().collect::<Vec<_>>()
        );
        assert!(a.geometry(None).1.i.is_empty());
    }
    #[test]
    fn continuous_contact_and_recipe_validation() {
        let b = Bounds::from_center([0.; 3], [0.1; 3]);
        assert!(sweep([-10., 0., 0.], [10., 0., 0.], [0.1; 3], b).is_some());
        assert!(sweep([-10., 1., 0.], [10., 1., 0.], [0.1; 3], b).is_none());
        let mut r = recipe(10., 0.);
        r.actors[0].id = 1;
        assert!(r.build().is_err());
        r.actors[0].id = 2;
        r.structures[0].links.clear();
        assert!(r.build().is_err());
    }
    #[test]
    fn walkable_floor_and_collision_use_live_piece_bounds() {
        let mut r = recipe(100., 0.);
        r.structures[0].pieces = vec![
            Part {
                center: [0., 0.05, 0.],
                half: [0.25, 0.05, 0.25],
                anchored: true,
            },
            Part {
                center: [0., 0.2, 0.],
                half: [0.5, 0.1, 0.5],
                anchored: false,
            },
        ];
        r.actors[0].start = [0., 2., 0.];
        r.actors[0].end = [0., 0.1, 0.];
        let mut w = r.build().unwrap();
        let h = w.walk_surface([0., 0.], 0.);
        assert!((h - 0.3).abs() < 0.0001);
        assert!(!w.occupied([0., 0.], h, 0.15));
        for _ in 0..240 {
            w.step(|_| Some(0.));
        }
        assert!(w.total_fractures > 0);
        assert!(w.buildings[0].body.pieces().any(|p| p.dynamic));
    }
    fn roof(weight: f64) -> Recipe {
        let mut r = recipe(0.01, 0.);
        r.version = 2;
        r.structures[0].pieces = vec![
            Part {
                center: [-0.5, 0.5, 0.],
                half: [0.5; 3],
                anchored: true,
            },
            Part {
                center: [0.5, 0.5, 0.],
                half: [0.5; 3],
                anchored: true,
            },
            Part {
                center: [0., 1.5, 0.],
                half: [1., 0.5, 0.5],
                anchored: false,
            },
        ];
        r.structures[0].links = vec![[0, 2], [1, 2]];
        r.structures[0].support_strength = Some(35_000.);
        r.actors[0].start = [0., 2.3, 0.];
        r.actors[0].end = r.actors[0].start;
        r.actors[0].weight_n = weight;
        r
    }
    #[test]
    fn real_load_is_conserved_and_failure_is_progressive() {
        let mut light = roof(500.).build().unwrap();
        let mut heavy = roof(55_000.).build().unwrap();
        light.step(|_| Some(0.));
        heavy.step(|_| Some(0.));
        let probe = light.buildings[0].body.support_probe().unwrap();
        assert!((probe.applied_load_n - 500.).abs() < 1e-8);
        assert!(
            (probe.foundation_reaction_n - (probe.attached_mass_kg * 9.81 + 500.)).abs() < 1e-6
        );
        assert_eq!(heavy.buildings[0].body.intact_bonds(), 2);
        for _ in 0..360 {
            light.step(|_| Some(0.));
            heavy.step(|_| Some(0.));
        }
        assert_eq!(light.total_fractures, 0);
        let b = &heavy.buildings[0];
        assert_eq!(b.body.support_failures().len(), 2);
        assert!(b.body.support_failures()[0].tick < b.body.support_failures()[1].tick);
        assert_eq!(b.body.intact_bonds(), 0);
        assert_eq!(heavy.events.len(), 2);
        assert_eq!(heavy.events[0].cause, "support_overload");
        assert!(b.body.pieces().nth(2).unwrap().dynamic);
    }
    #[test]
    fn unloading_clears_force_and_does_not_reset_damage() {
        let mut r = roof(500.);
        r.actors[0].end = [4., 2.3, 0.];
        let mut w = r.build().unwrap();
        w.step(|_| Some(0.));
        assert!((w.buildings[0].body.support_probe().unwrap().applied_load_n - 500.).abs() < 1e-8);
        for _ in 0..119 {
            w.step(|_| Some(0.));
        }
        assert_eq!(
            w.buildings[0].body.support_probe().unwrap().applied_load_n,
            0.
        );
        assert_eq!(w.total_fractures, 0);
    }
    #[test]
    fn rigid_rotation_mesh_and_collision_share_pose() {
        let mut r = recipe(100., 0.1);
        r.version = 2;
        let mut w = r.build().unwrap();
        for _ in 0..90 {
            w.step(|_| Some(0.));
        }
        assert!(w.buildings[0].rotated.iter().any(|x| *x));
        let b = &w.buildings[0].body;
        let mesh = w.geometry(None).0;
        for piece in b.pieces() {
            let verts = &mesh.v[piece.id * 24..(piece.id + 1) * 24];
            let bounds = b.collider_bounds(piece.id).unwrap();
            for i in 0..3 {
                let (lo, hi) = verts
                    .iter()
                    .map(|v| v[i])
                    .fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), v| {
                        (a.min(v), b.max(v))
                    });
                assert!((lo - bounds.min[i]).abs() < 0.0001 && (hi - bounds.max[i]).abs() < 0.0001);
            }
            assert!(
                verts
                    .iter()
                    .all(|v| ((v[3] * v[3] + v[4] * v[4] + v[5] * v[5]) - 1.).abs() < 0.0001)
            );
        }
    }
    #[test]
    fn supported_contact_is_local_and_releases_one_joint_per_tick() {
        let mut r = roof(0.);
        r.actors.clear();
        let mut w = r.build().unwrap();
        assert!(w.buildings[0].body.support_contact(2, 8.));
        assert_eq!(w.buildings[0].body.intact_bonds(), 2);
        w.step(|_| Some(0.));
        assert_eq!(w.buildings[0].body.intact_bonds(), 1);
        w.step(|_| Some(0.));
        assert_eq!(w.buildings[0].body.intact_bonds(), 0);
        assert_eq!(w.events.len(), 2);
        assert_eq!(w.events[0].cause, "support_contact");
    }
    #[test]
    fn version_and_invalid_support_are_rejected() {
        let mut r = roof(0.);
        r.version = 3;
        assert!(r.build().is_err());
        r.version = 1;
        assert!(r.build().is_err());
        r.version = 2;
        r.structures[0].pieces[2].center[1] += 0.2;
        assert!(r.build().is_err());
    }
    #[test]
    fn rotating_rubble_is_pushed_once_per_contact_and_not_fractured_again() {
        let mut r = recipe(100., 0.1);
        r.version = 2;
        let mut w = r.build().unwrap();
        for _ in 0..65 {
            w.step(|_| Some(0.));
        }
        let b = &mut w.buildings[0];
        let id = b.body.pieces().find(|p| p.dynamic).unwrap().id;
        let center = b.body.collider_bounds(id).unwrap().center();
        let mut actor = r.actors[0].clone();
        actor.half = [0.2; 3];
        let start = [center[0] - 0.01, center[1], center[2]];
        let mut next = HashSet::new();
        let n = rigid::push_debris(b, &actor, start, center, 3., &HashSet::new(), &mut next);
        assert!(n > 0);
        let mut after = HashSet::new();
        assert_eq!(
            rigid::push_debris(b, &actor, start, center, 3., &next, &mut after),
            0
        );
        assert_eq!(next, after);
    }
    #[test]
    fn actor_route_can_trigger_supported_contact_without_manual_break() {
        let mut r = roof(0.);
        r.actors[0].start = [-4., 1.5, 0.];
        r.actors[0].end = [4., 1.5, 0.];
        r.actors[0].load = 100.;
        let mut w = r.build().unwrap();
        for _ in 0..240 {
            w.step(|_| Some(0.));
        }
        assert!(w.events.iter().any(|e| e.cause == "support_contact"));
    }
    #[test]
    fn v2_camera_independence_includes_support_and_rotation() {
        let r = roof(55_000.);
        let mut a = r.build().unwrap();
        let mut b = r.build().unwrap();
        for _ in 0..240 {
            a.step(|_| Some(0.));
            b.step(|_| Some(0.));
            assert!(a.geometry(Some([1000., 1000.])).0.i.is_empty());
            let _ = a.walk_surface([0., 0.], 0.);
        }
        assert_eq!(a.report(), b.report());
        for p in a.buildings[0].body.pieces() {
            assert_eq!(
                a.buildings[0].body.orientation_3d(p.id),
                b.buildings[0].body.orientation_3d(p.id)
            );
        }
    }
    #[test]
    fn fixed_tick_is_independent_of_frame_rate() {
        let mut a = recipe(100., 0.).build().unwrap();
        let mut b = recipe(100., 0.).build().unwrap();
        for _ in 0..120 {
            a.advance(1. / 60., |_| Some(0.));
        }
        for _ in 0..60 {
            b.advance(1. / 30., |_| Some(0.));
        }
        assert_eq!(a.report(), b.report());
    }
}
