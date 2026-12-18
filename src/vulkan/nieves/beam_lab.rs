//! Playable cantilever fixture for native Vulkan. Geometry stays resident
//! during bending; node poses (and the diagnostic heat map) update by UBO.
use super::{
    fracture_lab,
    scene::{AnyError, Scene},
    walk::Obstacle,
};
use plusd_destruction::{
    Bounds, MAX_PIECES, Material, Profile, Profiles, STEP_HZ, Structure,
    beam::{Beam, BeamDamage, BeamLoad, BeamSolution, BeamSpec, DynamicBeam},
};
use plusd_vulkan::Present;
use plusd_window::Window;
use serde_json::{Value, json};
use std::time::Instant;

const LAYER: usize = 820;
const N: usize = 12;
const POINTER_SLOT: usize = 30;
const GAUGE_SLOT: usize = 31;
const DEBRIS_SLOT: usize = 32;
const HZ: f64 = STEP_HZ as f64;
const RAMP: f64 = 96.0;
const LENGTH: f64 = 4.8;

#[derive(Clone, Copy, Debug, Default)]
pub(super) enum Surface {
    #[default]
    Timber,
    Stone,
    Steel,
}

impl Surface {
    fn spec(self) -> BeamSpec {
        let (young, strength, density) = match self {
            Self::Timber => (1.8e9, 6.8e6, 480.0),
            Self::Stone => (4.0e9, 10.0e6, 2080.0),
            Self::Steel => (12.0e9, 54.0e6, 7200.0),
        };
        BeamSpec {
            length_m: LENGTH,
            width_m: 0.28,
            height_m: 0.22,
            young_pa: young,
            strength_pa: strength,
            density_kg_m3: density,
            elements: N,
        }
    }
    fn material(self) -> Material {
        match self {
            Self::Timber => Material::Timber,
            Self::Stone => Material::Stone,
            Self::Steel => Material::Steel,
        }
    }
    fn tone(self) -> [f32; 3] {
        match self {
            Self::Timber => [0.34, 0.17, 0.075],
            Self::Stone => [0.38, 0.44, 0.52],
            Self::Steel => [0.39, 0.42, 0.45],
        }
    }
    fn family(self) -> f32 {
        match self {
            Self::Timber => 3.,
            Self::Stone => 1.,
            Self::Steel => 2.,
        }
    }
    fn profiles(self) -> Profiles {
        let d = Profiles::default();
        let entries = [
            Material::Masonry,
            Material::Stone,
            Material::Timber,
            Material::Steel,
        ]
        .map(|m| {
            let p = d.for_material(m);
            if m == self.material() {
                Profile {
                    density: self.spec().density_kg_m3 as f32,
                    ..p
                }
            } else {
                p
            }
        });
        Profiles::new(entries, [1.; 3]).expect("demo profiles")
    }
}

#[derive(Clone, Copy)]
pub(super) struct Config {
    pub force_n: f64,
    pub spread_n_m: f64,
    pub at: f64,
    pub surface: Surface,
    pub overlay: bool,
    pub notch: bool,
    pub dynamic: bool,
    pub pulse: bool,
}

struct Rupture {
    body: Structure,
    bounds: Bounds,
    stub: BeamSolution,
    split: usize,
}

pub(super) struct Lab {
    config: Config,
    beam: Beam,
    dynamics: Option<DynamicBeam>,
    kinetic_j: f64,
    pulse_start: Option<u32>,
    release_tick: Option<u32>,
    previous_ring_m: Option<f64>,
    first_crossing_s: Option<f64>,
    last_crossing_s: Option<f64>,
    crossings: u32,
    damage: BeamDamage,
    full: BeamSolution,
    fracture: Option<Rupture>,
    origin: [f32; 3],
    ground: f32,
    tick: u32,
    ramp: f64,
    active: bool,
    dirty: bool,
    timer: Option<Instant>,
    debt: f64,
    contacts: u32,
    max_solve_us: f64,
}

impl Lab {
    pub fn camera(scene: &Scene) -> ([f32; 2], [f32; 2]) {
        let [x, z] = fracture_lab::Lab::anchor(scene, 0);
        ([x - 0.32, z + 7.0], [x - 0.20, z + 1.7])
    }
    pub fn new(scene: &Scene, config: Config) -> Result<Self, AnyError> {
        let [x, z] = fracture_lab::Lab::anchor(scene, 0);
        let start = [x - 2.70, z + 1.6];
        let mut ground = f32::NEG_INFINITY;
        for i in 0..=N {
            for side in [-0.4, 0.0, 0.4] {
                ground = ground.max(
                    scene
                        .floor([
                            start[0] + i as f32 * (LENGTH as f32 / N as f32),
                            start[1] + side,
                        ])
                        .ok_or("beam pad missing floor")?,
                );
            }
        }
        Self::at([start[0], ground + 1.48, start[1]], ground, config)
    }
    fn at(origin: [f32; 3], ground: f32, config: Config) -> Result<Self, AnyError> {
        let spec = config.surface.spec();
        let beam = Beam::new(spec).ok_or("invalid beam fixture")?;
        let preload = BeamLoad {
            point_m: 0.0,
            point_n: 0.0,
            line_n_m: spec.weight_n_m(),
        };
        let full = beam.solve(preload).ok_or("beam assembly failed")?;
        let dynamics = if config.dynamic {
            Some(
                DynamicBeam::new(spec, 1.0 / HZ, 0.8, preload)
                    .ok_or("beam dynamic assembly failed")?,
            )
        } else {
            None
        };
        let damage = BeamDamage::new(spec, config.notch.then_some((2, 0.62)))
            .ok_or("beam damage setup failed")?;
        Ok(Self {
            config,
            beam,
            dynamics,
            kinetic_j: 0.0,
            pulse_start: None,
            release_tick: None,
            previous_ring_m: None,
            first_crossing_s: None,
            last_crossing_s: None,
            crossings: 0,
            damage,
            full,
            fracture: None,
            origin,
            ground,
            tick: 0,
            ramp: 0.,
            active: false,
            dirty: true,
            timer: None,
            debt: 0.,
            contacts: 0,
            max_solve_us: 0.,
        })
    }
    pub fn toggle_load(&mut self) {
        if self.fracture.is_none() {
            self.active = !self.active;
            self.pulse_start = (self.active && self.config.pulse).then_some(self.tick);
            self.release_tick = None;
            self.previous_ring_m = None;
            self.first_crossing_s = None;
            self.last_crossing_s = None;
            self.crossings = 0;
        }
    }
    pub fn toggle_overlay(&mut self) {
        self.config.overlay = !self.config.overlay;
    }
    pub fn reset(&mut self, player: [f32; 2]) -> Result<(), AnyError> {
        let [x, _, z] = self.origin;
        if (x - 0.9..=x + LENGTH as f32 + 0.3).contains(&player[0]) && (player[1] - z).abs() < 0.65
        {
            return Ok(());
        }
        *self = Self::at(self.origin, self.ground, self.config)?;
        Ok(())
    }
    fn load(&self) -> BeamLoad {
        BeamLoad {
            point_m: self.beam.spec().length_m * self.config.at,
            point_n: self.config.force_n * self.ramp,
            line_n_m: self.beam.spec().weight_n_m() + self.config.spread_n_m * self.ramp,
        }
    }
    pub fn step(&mut self, scene: &Scene, player: [f32; 2]) -> Result<(), AnyError> {
        self.tick = self.tick.saturating_add(1);
        let clamp = self.clamp();
        if let Some(f) = &mut self.fracture {
            if f.body.moving() > 0 {
                let stats = f
                    .body
                    .step(|p| scene.floor(p), &[clamp, avatar(scene, player)]);
                self.contacts = self.contacts.saturating_add(stats.contacts);
            }
            return Ok(());
        }
        let last = self.ramp;
        let released = self
            .pulse_start
            .is_some_and(|t| self.tick.saturating_sub(t) >= 160);
        if released {
            self.active = false;
            self.pulse_start = None;
            self.release_tick = Some(self.tick);
            self.ramp = 0.;
        } else {
            self.ramp =
                (self.ramp + if self.active { 1.0 / RAMP } else { -1.0 / RAMP }).clamp(0., 1.);
        }
        let load = self.load();
        let start = Instant::now();
        if let Some(sim) = &mut self.dynamics {
            if released {
                sim.abrupt_load(load)
                    .ok_or("beam release load was invalid")?;
            }
            let sample = sim.step(load).ok_or("beam dynamics failed")?;
            self.full = sample.flex;
            self.kinetic_j = sample.kinetic_j;
            self.max_solve_us = self.max_solve_us.max(start.elapsed().as_secs_f64() * 1e6);
            if self.release_tick.is_some() {
                let ring = self.full.nodes.last().unwrap().down_m - self.static_tip(load);
                if let Some(prev) = self.previous_ring_m
                    && prev > 0.0
                    && ring <= 0.0
                    && (prev - ring) > 1.0e-7
                {
                    let t = (f64::from(self.tick) - 1.0 + prev / (prev - ring)) / HZ;
                    if self.first_crossing_s.is_none() {
                        self.first_crossing_s = Some(t);
                    }
                    self.last_crossing_s = Some(t);
                    self.crossings += 1;
                }
                self.previous_ring_m = Some(ring);
            }
        } else if last != self.ramp {
            self.full = self.beam.solve(load).ok_or("beam solve failed")?;
            self.max_solve_us = self.max_solve_us.max(start.elapsed().as_secs_f64() * 1e6);
        }
        if let Some(event) = self.damage.advance(&self.full, self.tick, 1.0 / HZ) {
            let spec = self.beam.spec();
            let a = self.full.nodes[event.node];
            let b = *self.full.nodes.last().unwrap();
            let span = b.x_m - a.x_m;
            let [x, y, z] = self.origin;
            let chord_slope = (b.down_m - a.down_m) / span;
            let angle = -chord_slope.atan() as f32;
            // State transfer to a single convex chord. Keep rest length and mass;
            // a small seam clearance avoids measuring overlap as fracture impulse.
            let mid = [
                x + ((a.x_m + b.x_m) * 0.5) as f32 + 0.008,
                y - ((a.down_m + b.down_m) * 0.5) as f32,
                z,
            ];
            let half = [
                (span * 0.5) as f32,
                (spec.height_m * 0.5) as f32,
                (spec.width_m * 0.5) as f32,
            ];
            let bounds = box_at(mid, half);
            let (speed, spin) = self.dynamics.as_ref().map_or((0., 0.), |model| {
                let va = model.node_vertical_speed(event.node).unwrap_or_default();
                let vb = model.node_vertical_speed(spec.elements).unwrap_or_default();
                let dy = (-0.5 * (va + vb)).clamp(-24.0, 24.0) as f32;
                let omega = (-(vb - va) / (span * (1. + chord_slope * chord_slope)))
                    .clamp(-45.0, 45.0) as f32;
                (dy, omega)
            });
            let body = Structure::free_rigid_block(
                bounds,
                self.config.surface.material(),
                self.config.surface.profiles(),
                angle,
                speed,
                spin,
            )
            .ok_or("beam fragment collision could not start")?;
            let stub = Beam::new(BeamSpec {
                length_m: a.x_m,
                elements: event.node,
                // The linear theory's slenderness check applies to the full specimen.
                // The short stub instead keeps the reference undamaged root pose if
                // its aspect ratio is outside the beam solver's domain.
                ..spec
            })
            .and_then(|b| {
                b.solve(BeamLoad {
                    point_m: 0.,
                    point_n: 0.,
                    line_n_m: spec.weight_n_m(),
                })
            })
            .unwrap_or_else(|| BeamSolution {
                nodes: self.full.nodes[..=event.node]
                    .iter()
                    .map(|n| plusd_destruction::beam::BeamNode {
                        x_m: n.x_m,
                        ..Default::default()
                    })
                    .collect(),
                root_reaction_n: spec.weight_n_m() * a.x_m,
                root_moment_nm: 0.5 * spec.weight_n_m() * a.x_m * a.x_m,
                energy_j: 0.,
            });
            self.fracture = Some(Rupture {
                body,
                bounds,
                stub,
                split: event.node,
            });
            self.dirty = true;
        }
        Ok(())
    }
    pub fn advance(
        &mut self,
        scene: &Scene,
        player: [f32; 2],
        now: Instant,
    ) -> Result<(), AnyError> {
        let time = self
            .timer
            .replace(now)
            .map_or(0., |old| now.saturating_duration_since(old).as_secs_f64());
        self.debt = (self.debt + time).min(0.05);
        while self.debt >= 1.0 / HZ {
            self.step(scene, player)?;
            self.debt -= 1.0 / HZ;
        }
        Ok(())
    }
    fn clamp(&self) -> Bounds {
        let [x, y, z] = self.origin;
        Bounds {
            min: [x - 0.59, self.ground - 0.05, z - 0.33],
            max: [x + 0.018, y + 0.25, z + 0.33],
        }
    }
    pub fn obstacles(&self, scene: &Scene, player: [f32; 2], out: &mut Vec<Obstacle>) {
        let floor = scene.floor(player).unwrap_or_default();
        let mut add = |b: Bounds| {
            if b.max[1] > floor + 0.19 && b.min[1] < floor + 1.81 {
                out.push(Obstacle {
                    min: [b.min[0], b.min[2]],
                    max: [b.max[0], b.max[2]],
                });
            }
        };
        add(self.clamp());
        let nodes = self
            .fracture
            .as_ref()
            .map_or(&self.full.nodes, |r| &r.stub.nodes);
        for w in nodes.windows(2) {
            let [a, b] = [w[0], w[1]];
            let [x, y, z] = self.origin;
            let h = (self.beam.spec().height_m * 0.5) as f32;
            let d = (self.beam.spec().width_m * 0.5) as f32;
            add(Bounds {
                min: [
                    x + a.x_m as f32 - 0.018,
                    y - a.down_m.max(b.down_m) as f32 - h,
                    z - d,
                ],
                max: [
                    x + b.x_m as f32 + 0.018,
                    y - a.down_m.min(b.down_m) as f32 + h,
                    z + d,
                ],
            });
        }
        if let Some(b) = self
            .fracture
            .as_ref()
            .and_then(|r| r.body.collider_bounds(0))
        {
            add(b);
        }
    }
    pub fn upload(&mut self, gpu: &mut Present<Window>) -> Result<(), AnyError> {
        let [x, y, z] = self.origin;
        let spec = self.beam.spec();
        let count = self.fracture.as_ref().map_or(spec.elements, |r| r.split);
        if self.dirty {
            let mut mesh = Mesh::default();
            mesh.box_mesh(self.clamp(), [0.31, 0.37, 0.42], |_| 12.);
            let plate = box_at([x - 0.15, y, z], [0.18, 0.17, 0.365]);
            mesh.box_mesh(plate, [0.42, 0.48, 0.53], |_| 12.);
            let step = spec.length_m / spec.elements as f64;
            let [sy, sz] = [(spec.height_m * 0.5) as f32, (spec.width_m * 0.5) as f32];
            for i in 0..count {
                let [a, b] = [
                    x + (i as f64 * step) as f32,
                    x + ((i + 1) as f64 * step) as f32,
                ];
                let bounds = Bounds {
                    min: [a, y - sy, z - sz],
                    max: [b, y + sy, z + sz],
                };
                let tint = self.config.surface.tone();
                let base = 296. + self.config.surface.family() * 0.25;
                // Never emit an internal face between intact elements.
                mesh.prism(
                    bounds,
                    tint,
                    |end| base + (i + usize::from(end)) as f32,
                    i == 0,
                    i + 1 == count,
                );
            }
            if let Some(r) = &self.fracture {
                mesh.box_mesh(r.bounds, self.config.surface.tone(), |_| {
                    296. + DEBRIS_SLOT as f32 + self.config.surface.family() * 0.25
                });
            }
            let gauge_x = x + spec.length_m as f32 + 0.34;
            let base_tag = 296.0 + GAUGE_SLOT as f32;
            let datum = self.static_tip(BeamLoad {
                point_m: 0.,
                point_n: 0.,
                line_n_m: spec.weight_n_m(),
            }) as f32;
            let gauge_y = y - datum;
            mesh.box_mesh(
                box_at([gauge_x, gauge_y - 0.07, z + 0.03], [0.010, 0.34, 0.016]),
                [0.11, 0.21, 0.25],
                |_| base_tag,
            );
            for mark in -3..=7 {
                let ym = gauge_y - mark as f32 * 0.05;
                let major = mark % 2 == 0;
                let color = if mark == 0 {
                    [0.10, 0.88, 0.96]
                } else {
                    [0.62, 0.72, 0.80]
                };
                let half = if major { 0.103 } else { 0.055 };
                mesh.box_mesh(
                    box_at([gauge_x, ym, z + 0.068], [half, 0.005, 0.021]),
                    color,
                    |_| base_tag,
                );
            }
            if self.fracture.is_none() {
                let tip_tag = 296.0 + POINTER_SLOT as f32;
                // Non-colliding horizontal pointer, follows the tip displacement.
                let p = box_at(
                    [x + spec.length_m as f32 + 0.11, y, z + 0.042],
                    [0.11, 0.012, 0.024],
                );
                mesh.box_mesh(p, [0.99, 0.54, 0.06], |_| tip_tag);
            }
            gpu.load_world_layer(LAYER, &mesh.vertices, &mesh.indices)?;
            self.dirty = false;
        }
        let mut poses = [[0.; 4]; MAX_PIECES];
        let mut rolls = [[0.; 4]; MAX_PIECES];
        let mut rigid = [[[0.; 4]; 2]; MAX_PIECES];
        let solution = self.fracture.as_ref().map_or(&self.full, |r| &r.stub);
        for (i, n) in solution.nodes.iter().enumerate() {
            let (s, c) = (-n.slope.atan() as f32 * 0.5).sin_cos();
            poses[i] = [0., -n.down_m as f32, 0., 1.];
            rigid[i] = [[x + n.x_m as f32, y, z, 1.], [0., 0., s, c]];
        }
        if self.config.overlay {
            poses[GAUGE_SLOT] = [0., 0., 0., 1.];
            if self.fracture.is_none() {
                poses[POINTER_SLOT] = [0., -solution.nodes.last().unwrap().down_m as f32, 0., 1.];
            }
            for (i, r) in self.damage.ratios(solution).enumerate() {
                rolls[i] = [r as f32, self.damage.accumulated()[i] as f32, 0., 1.];
            }
        }
        if let Some(r) = &self.fracture {
            let p = r
                .body
                .pieces()
                .next()
                .ok_or("beam debris has no collider")?;
            let c = r.bounds.center();
            poses[DEBRIS_SLOT] = [p.translation[0], p.translation[1], p.translation[2], 1.];
            rigid[DEBRIS_SLOT] = [
                [c[0], c[1], c[2], 1.],
                r.body
                    .orientation_3d(0)
                    .ok_or("no beam fragment orientation")?,
            ];
        }
        gpu.set_fracture_poses(&poses);
        gpu.set_fracture_rigid(&rigid);
        gpu.set_fracture_rolls(&rolls);
        Ok(())
    }
    fn static_tip(&self, l: BeamLoad) -> f64 {
        let s = self.beam.spec();
        l.point_n * l.point_m.powi(2) * (3. * s.length_m - l.point_m)
            / (6. * s.young_pa * s.inertia_m4())
            + l.line_n_m * s.length_m.powi(4) / (8. * s.young_pa * s.inertia_m4())
    }
    pub fn data(&self) -> Value {
        let s = self.beam.spec();
        let l = self.load();
        let tip = self.full.nodes.last().unwrap().down_m;
        let exact = self.static_tip(l);
        let measured = self
            .first_crossing_s
            .zip(self.last_crossing_s)
            .filter(|(a, b)| b - a > 0.0)
            .map(|(a, b)| f64::from(self.crossings.saturating_sub(1)) / (b - a));
        let event = self.damage.failure().map(|f| {
            json!({"node":f.node,"tick":f.tick,
            "station_m":self.full.nodes[f.node].x_m,"ratio":f.ratio,"stress_pa":f.stress_pa})
        });
        let nodes: Vec<_>=self.full.nodes.iter().zip(self.damage.ratios(&self.full)).enumerate().map(|(i,(n,r))|
            json!({"x_m":n.x_m,"down_m":n.down_m,"slope":n.slope,"stress_pa":n.stress_pa,"ratio":r,
                "damage":self.damage.accumulated()[i]})).collect();
        let part=self.fracture.as_ref().and_then(|r|{
            let p=r.body.pieces().next()?;
            let b=r.body.collider_bounds(0)?;
            Some(json!({"offset_m":p.translation,"collision_min_m":b.min,"collision_max_m":b.max,
                       "sleeping":r.body.is_sleeping(0),"orientation_xyzw":r.body.orientation_3d(0)}))
        });
        json!({"type":"nieves_beam","surface":format!("{:?}",self.config.surface),"ticks":self.tick,
            "source_weight_n_m":s.weight_n_m(),"point_n":l.point_n,"point_m":l.point_m,"line_n_m":l.line_n_m,
            "full_span_tip_down_m":tip,"exact_tip_down_m":exact,
            "absolute_error_m":(!self.config.dynamic).then_some((exact-tip).abs()),
            "dynamic":self.config.dynamic,"release_tick":self.release_tick,"kinetic_j":self.kinetic_j,
            "fundamental_hz":self.config.dynamic.then(||DynamicBeam::fundamental_hz(s)),
            "measured_ring_hz":measured,"same_direction_crossings":self.crossings,
            "root_reaction_n":self.full.root_reaction_n,"root_moment_nm":self.full.root_moment_nm,
            "strain_energy_j":self.full.energy_j,"sections":nodes,"failure":event,"fragment":part,
            "debris_contacts":self.contacts,"peak_cpu_solve_us":self.max_solve_us})
    }
}
fn avatar(scene: &Scene, p: [f32; 2]) -> Bounds {
    let floor = scene.floor(p).unwrap_or_default();
    Bounds {
        min: [p[0] - 0.23, floor, p[1] - 0.23],
        max: [p[0] + 0.23, floor + 1.81, p[1] + 0.23],
    }
}
fn box_at(p: [f32; 3], h: [f32; 3]) -> Bounds {
    Bounds {
        min: std::array::from_fn(|i| p[i] - h[i]),
        max: std::array::from_fn(|i| p[i] + h[i]),
    }
}

#[derive(Default)]
struct Mesh {
    vertices: Vec<[f32; 10]>,
    indices: Vec<u32>,
}
impl Mesh {
    fn box_mesh(&mut self, b: Bounds, color: [f32; 3], tag: impl Fn(bool) -> f32) {
        self.prism(b, color, tag, true, true);
    }
    fn prism(
        &mut self,
        b: Bounds,
        color: [f32; 3],
        tag: impl Fn(bool) -> f32,
        left: bool,
        right: bool,
    ) {
        for axis in 0..3 {
            let [u, v] = [(axis + 1) % 3, (axis + 2) % 3];
            for plus in [false, true] {
                if axis == 0 && if plus { !right } else { !left } {
                    continue;
                }
                let first = self.vertices.len() as u32;
                let mut normal = [0.; 3];
                normal[axis] = if plus { 1. } else { -1. };
                for [a, c] in [[false, false], [true, false], [true, true], [false, true]] {
                    let mut p = b.min;
                    p[axis] = if plus { b.max[axis] } else { b.min[axis] };
                    if a {
                        p[u] = b.max[u];
                    }
                    if c {
                        p[v] = b.max[v];
                    }
                    self.vertices.push([
                        p[0],
                        p[1],
                        p[2],
                        normal[0],
                        normal[1],
                        normal[2],
                        tag(p[0] == b.max[0]),
                        color[0],
                        color[1],
                        color[2],
                    ]);
                }
                let order = if plus {
                    [0, 1, 2, 0, 2, 3]
                } else {
                    [0, 2, 1, 0, 3, 2]
                };
                self.indices.extend(order.map(|i| first + i));
            }
        }
    }
}
