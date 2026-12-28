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

type V = [f32; 3];
const DT: f64 = 1.0 / STEP_HZ as f64;
const SLOT: usize = 36;
const FX_SLOT: usize = 37;
const MAX_EVENTS: usize = 128;
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Recipe {
    structures: Vec<Asset>,
    actors: Vec<Actor>,
}
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Asset {
    id: u32,
    origin: V,
    material: Kind,
    pieces: Vec<Part>,
    links: Vec<[usize; 2]>,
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
}

struct Building {
    id: u32,
    body: Structure,
}
#[derive(Clone, Debug, PartialEq)]
struct Event {
    tick: u64,
    actor: u32,
    structure: u32,
    point: V,
    debris: Debris,
    strength: f32,
    detached: usize,
}
#[derive(Default)]
pub(super) struct World {
    buildings: Vec<Building>,
    actors: Vec<Actor>,
    contacts: HashSet<(u32, u32)>,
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
    pub(super) fn build(&self) -> Result<World, Box<dyn Error>> {
        if self.structures.is_empty() || self.structures.len() > 16 || self.actors.len() > 16 {
            return Err("world_life: budget exceeded".into());
        }
        let mut ids = HashSet::new();
        let mut world = World::default();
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
            // The translation solver retains exact box geometry and collision proxies.
            world.buildings.push(Building { id: a.id, body });
        }
        for a in &self.actors {
            if !ids.insert(a.id)
                || !valid_pos(a.start)
                || !valid_pos(a.end)
                || !valid_half(a.half)
                || !(0.25..=3600.).contains(&a.period)
                || !(0.01..=1000.).contains(&a.load)
                || distance(a.start, a.end) / a.period > 120.
            {
                return Err("world_life: invalid actor".into());
            }
        }
        world.actors.clone_from(&self.actors);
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
        for a in &self.actors {
            let start = a.position(self.tick - 1);
            let end = a.position(self.tick);
            // Normalized GAME energy, not SI fracture prediction.
            let speed = distance(start, end) * STEP_HZ as f32;
            let energy = (0.5 * a.load * speed * speed / 100.).min(8.);
            for b in &mut self.buildings {
                let hit = b
                    .body
                    .pieces()
                    .filter(|p| !p.dynamic)
                    .filter_map(|p| {
                        let bounds = p.bounds();
                        sweep(start, end, a.half, bounds).map(|t| (t, bounds))
                    })
                    .min_by(|a, b| a.0.total_cmp(&b.0));
                let Some((t, bounds)) = hit else {
                    continue;
                };
                let pair = (a.id, b.id);
                if b.body
                    .pieces()
                    .any(|p| !p.dynamic && sweep(end, end, a.half, p.bounds()).is_some())
                {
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
                let result = b.body.fracture(point, energy);
                if let Some(cue) = result.cue {
                    self.total_fractures += 1;
                    if self.events.len() == MAX_EVENTS {
                        self.events.pop_front();
                    }
                    self.events.push_back(Event {
                        tick: self.tick,
                        actor: a.id,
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
        for b in &mut self.buildings {
            if b.body.moving() > 0 {
                b.body.step(&ground, &[]);
            }
        }
    }
    pub(super) fn walk_surface(&self, pos: [f32; 2], base: f32) -> f32 {
        self.buildings
            .iter()
            .flat_map(|b| b.body.pieces())
            .map(|p| p.bounds())
            .filter(|b| {
                (b.min[0]..=b.max[0]).contains(&pos[0])
                    && (b.min[2]..=b.max[2]).contains(&pos[1])
                    && b.max[1] >= base
                    && b.max[1] <= base + 0.32
            })
            .fold(base, |height, b| height.max(b.max[1]))
    }
    pub(super) fn occupied(&self, pos: [f32; 2], foot: f32, radius: f32) -> bool {
        let player = Bounds::from_center([pos[0], foot + 0.85, pos[1]], [radius, 0.8, radius]);
        self.buildings
            .iter()
            .any(|b| b.body.pieces().any(|p| player.overlaps(p.bounds())))
    }
    pub(super) fn report(&self) -> serde_json::Value {
        serde_json::json!({"tick":self.tick,"contacts":self.total_contacts,"fractures":self.total_fractures,
            "structures":self.buildings.iter().map(|b|serde_json::json!({"id":b.id,"pieces":b.body.pieces().len(),
                "detached":b.body.pieces().filter(|p|p.dynamic).count(),"intact_bonds":b.body.intact_bonds(),
                "sleeping":b.body.sleeping()})).collect::<Vec<_>>(),
            "events":self.events.iter().map(|e|serde_json::json!({"tick":e.tick,"actor":e.actor,
                "structure":e.structure,"point":e.point,"debris":format!("{:?}",e.debris),"strength":e.strength,
                "detached":e.detached})).collect::<Vec<_>>()})
    }
    fn geometry(&self, observer: Option<[f32; 2]>) -> (Mesh, Mesh) {
        let near = |p: V| observer.is_none_or(|o| (p[0] - o[0]).hypot(p[2] - o[1]) <= 96.0);
        let mut solids = Mesh::default();
        let mut fx = Mesh::default();
        for b in &self.buildings {
            for p in b.body.pieces() {
                if !near(p.bounds().center()) {
                    continue;
                }
                let c = match p.material {
                    Material::Masonry => [0.37, 0.24, 0.18],
                    Material::Stone => [0.38, 0.42, 0.45],
                    Material::Timber => [0.35, 0.21, 0.1],
                    Material::Steel => [0.29, 0.34, 0.36],
                };
                solids.add(p.bounds(), c.map(|x| x * (0.85 + p.tone * 0.3)));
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
        present.set_fracture_burst(burst);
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
                    self.v.push([
                        p[0], p[1], p[2], n[0], n[1], n[2], 9., color[0], color[1], color[2],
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
            }],
            actors: vec![Actor {
                id: 2,
                start: [-4., 1.5, z],
                end: [4., 1.5, z],
                half: [0.3; 3],
                period: 1.,
                load,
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
        assert_eq!(heavy.events[0].actor, 2);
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
