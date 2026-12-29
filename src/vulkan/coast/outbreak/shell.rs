//! Author-controlled external shell fragments. Game contacts are abstract events;
//! fixture resistance is mapped to game wear, not treated as physical weapon data.
use super::super::Props;
use super::{Enemy, Point, STEP, Wall, models::Model};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    io::Read,
    ops::Range,
    path::{Component, Path},
};
type V = [f32; 3];
type Vertex = [f32; 10];
const MAX_FRAGMENTS: usize = 24;
pub(super) const MAX_DEBRIS: usize = 8 * MAX_FRAGMENTS;
pub(super) const MAX_DEBRIS_VERTICES: usize = 4096;
#[derive(Deserialize)]
struct Bank {
    format: String,
    units: String,
    source_intact: bool,
    models: Vec<AuthoredModel>,
}
#[derive(Deserialize)]
struct AuthoredModel {
    model: String,
    fragments: Vec<Authored>,
}
#[derive(Deserialize)]
pub(super) struct Authored {
    id: String,
    bone_index: usize,
    bind_vertices_m: Vec<V>,
    triangles: Vec<[usize; 3]>,
    surface_color_linear: [f32; 4],
    mass_kg_design: f32,
    material_family: String,
    resistance_fixture_only: f32,
    thickness_m: f32,
    bind_centroid_m: V,
}
pub(super) struct Fragment {
    pub id: String,
    pub vertices: Range<usize>,
    pub indices: Range<usize>,
    mass: f32,
    resistance: f32,
    bone: usize,
    material: String,
}
fn sub(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] - b[i])
}
fn add(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] + b[i])
}
fn mul(a: V, s: f32) -> V {
    a.map(|x| x * s)
}
fn dot(a: V, b: V) -> f32 {
    a.into_iter().zip(b).map(|(a, b)| a * b).sum()
}
fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn len(a: V) -> f32 {
    dot(a, a).sqrt()
}
fn normal(a: V) -> V {
    mul(a, 1. / len(a).max(1e-6))
}
fn valid_name(s: &str) -> bool {
    !s.is_empty() && s.len() <= 128 && !s.chars().any(char::is_control)
}
impl Authored {
    fn valid(&self) -> bool {
        valid_name(&self.id)
            && valid_name(&self.material_family)
            && self.bone_index < 256
            && (3..=64).contains(&self.bind_vertices_m.len())
            && (1..=128).contains(&self.triangles.len())
            && self
                .bind_vertices_m
                .iter()
                .flatten()
                .all(|x| x.is_finite() && x.abs() <= 8.)
            && self
                .bind_centroid_m
                .iter()
                .all(|x| x.is_finite() && x.abs() <= 8.)
            && self
                .surface_color_linear
                .iter()
                .all(|x| (0.0..=1.).contains(x))
            && (0.001..=20.).contains(&self.mass_kg_design)
            && (0.01..=1000.).contains(&self.resistance_fixture_only)
            && (0.001..=0.2).contains(&self.thickness_m)
            && self.triangles.iter().all(|&[a, b, c]| {
                a < self.bind_vertices_m.len()
                    && b < self.bind_vertices_m.len()
                    && c < self.bind_vertices_m.len()
                    && a != b
                    && b != c
                    && c != a
                    && len(cross(
                        sub(self.bind_vertices_m[b], self.bind_vertices_m[a]),
                        sub(self.bind_vertices_m[c], self.bind_vertices_m[a]),
                    )) > 1e-7
            })
            && self
                .bind_vertices_m
                .iter()
                .all(|&v| len(sub(v, self.bind_centroid_m)) < 0.5)
    }
}
pub(super) fn read(
    dir: &Path,
    path: Option<&str>,
) -> Result<BTreeMap<String, Vec<Authored>>, Box<dyn Error>> {
    let Some(path) = path else {
        return Ok(BTreeMap::new());
    };
    let p = Path::new(path);
    if p.as_os_str().is_empty() || !p.components().all(|c| matches!(c, Component::Normal(_))) {
        return Err("shell contract path invalid".into());
    }
    let file = dir.join(p).canonicalize()?;
    if !file.starts_with(dir) || !file.is_file() {
        return Err("shell contract outside sector".into());
    }
    let mut data = vec![];
    std::fs::File::open(file)?
        .take(1_000_001)
        .read_to_end(&mut data)?;
    if data.len() > 1_000_000 {
        return Err("shell contract size".into());
    }
    let bank: Bank = serde_json::from_slice(&data)?;
    if bank.format != "VOID-SHELL-V1-CANDIDATE"
        || !bank
            .units
            .starts_with("meters in PlusD native axis convention")
        || !bank.source_intact
        || !(1..=4).contains(&bank.models.len())
    {
        return Err("shell contract header".into());
    }
    let mut result = BTreeMap::new();
    let mut ids = BTreeSet::new();
    for m in bank.models {
        if !valid_name(&m.model)
            || !(1..=MAX_FRAGMENTS).contains(&m.fragments.len())
            || !m
                .fragments
                .iter()
                .all(|f| f.valid() && ids.insert(f.id.clone()))
            || result.insert(m.model, m.fragments).is_some()
        {
            return Err("shell model or fragment invalid".into());
        }
    }
    Ok(result)
}
pub(super) fn append(mesh: &mut Props, authored: Vec<Authored>) -> (Vec<Fragment>, Vec<usize>) {
    let mut fragments = vec![];
    let mut skin = vec![];
    for f in authored {
        let vs = mesh.vertices.len();
        let is = mesh.indices.len();
        for [a, b, c] in f.triangles {
            let tri = [a, b, c].map(|i| f.bind_vertices_m[i]);
            let n = normal(cross(sub(tri[1], tri[0]), sub(tri[2], tri[0])));
            for p in tri {
                mesh.indices.push(mesh.vertices.len() as u32);
                mesh.vertices.push([
                    p[0],
                    p[1],
                    p[2],
                    n[0],
                    n[1],
                    n[2],
                    f.surface_color_linear[0],
                    f.surface_color_linear[1],
                    f.surface_color_linear[2],
                ]);
                skin.push(f.bone_index);
            }
        }
        fragments.push(Fragment {
            id: f.id,
            vertices: vs..mesh.vertices.len(),
            indices: is..mesh.indices.len(),
            mass: f.mass_kg_design,
            resistance: f.resistance_fixture_only,
            bone: f.bone_index,
            material: f.material_family,
        });
    }
    (fragments, skin)
}
pub(super) fn bytes(fragments: &[Fragment]) -> usize {
    std::mem::size_of_val(fragments)
        + fragments
            .iter()
            .map(|f| f.id.capacity() + f.material.capacity())
            .sum::<usize>()
}
pub(super) fn report(fragments: &[Fragment]) -> serde_json::Value {
    serde_json::json!({"fragments":fragments.len(),"mass_kg_design":fragments.iter().map(|f|f.mass).sum::<f32>(),"vertices":fragments.iter().map(|f|f.vertices.len()).sum::<usize>(),"ids":fragments.iter().map(|f|&f.id).collect::<Vec<_>>(),"material":fragments.iter().map(|f|&f.material).collect::<BTreeSet<_>>(),"bones":fragments.iter().map(|f|f.bone).collect::<BTreeSet<_>>()})
}
#[derive(Clone, Default)]
pub(super) struct State {
    wear: f32,
    pub detached: bool,
}
#[derive(Clone)]
pub(super) struct Debris {
    identity: Option<(usize, String)>,
    vertices: Vec<Vertex>,
    center: V,
    initial: V,
    velocity: V,
    radius: f32,
    spin: f32,
    angle: f32,
}
fn world(e: &Enemy, [x, y, z, nx, ny, nz]: [f32; 6], color: V) -> Vertex {
    let (s, c) = e.angle.sin_cos();
    [
        e.pos[0] + (x * c + z * s) * e.size,
        y * e.size,
        e.pos[1] + (z * c - x * s) * e.size,
        nx * c + nz * s,
        ny,
        nz * c - nx * s,
        9.,
        color[0],
        color[1],
        color[2],
    ]
}
impl Debris {
    fn new(vertices: Vec<Vertex>, direction: V, mass: f32) -> Self {
        let center = mul(
            vertices
                .iter()
                .fold([0.; 3], |s, v| add(s, [v[0], v[1], v[2]])),
            1. / vertices.len() as f32,
        );
        let radius = vertices
            .iter()
            .map(|v| len(sub([v[0], v[1], v[2]], center)))
            .fold(0.005, f32::max);
        let speed = (0.16 / mass.sqrt()).clamp(0.15, 1.7);
        Self {
            identity: None,
            vertices,
            center,
            initial: center,
            velocity: add(mul(direction, speed), [0., 0.2, 0.]),
            radius,
            spin: speed * 2.,
            angle: 0.,
        }
    }
    pub(super) fn step(&mut self, walls: &[Wall]) -> bool {
        self.step_with_gravity(walls, plusd_physics::gravity::WorldGravity::default())
    }
    pub(super) fn step_with_gravity(
        &mut self,
        walls: &[Wall],
        gravity: plusd_physics::gravity::WorldGravity,
    ) -> bool {
        if self.center[1] <= self.radius + 0.001
            && len(self.velocity) < 0.07
            && self.spin.abs() < 0.02
        {
            self.velocity = [0.; 3];
            self.spin = 0.;
            return false;
        }
        for _ in 0..4 {
            let dt = STEP / 4.;
            self.velocity[1] -= gravity.acceleration() * dt;
            self.center = add(self.center, mul(self.velocity, dt));
            self.angle += self.spin * dt;
            if self.center[1] < self.radius {
                self.center[1] = self.radius;
                self.velocity[1] = (-self.velocity[1] * 0.18).max(0.);
                self.velocity[0] *= 0.72;
                self.velocity[2] *= 0.72;
                self.spin *= 0.8;
            }
            for &[x, z, xx, zz] in walls {
                let r = self.radius;
                let g = [
                    self.center[0] - x + r,
                    xx - self.center[0] + r,
                    self.center[2] - z + r,
                    zz - self.center[2] + r,
                ];
                if g.iter().all(|&v| v > 0.) {
                    let i = (0..4).min_by(|&a, &b| g[a].total_cmp(&g[b])).unwrap();
                    self.center[i & 2] = [x - r, xx + r, z - r, zz + r][i];
                    self.velocity[i & 2] *= -0.18;
                }
            }
        }
        true
    }
    pub(super) fn upload(&self, v: &mut Vec<Vertex>, i: &mut Vec<u32>) {
        let base = v.len() as u32;
        let (s, c) = self.angle.sin_cos();
        for &old in &self.vertices {
            let mut p = old;
            let q = sub([p[0], p[1], p[2]], self.initial);
            p[0] = self.center[0] + q[0] * c + q[2] * s;
            p[1] = self.center[1] + q[1];
            p[2] = self.center[2] + q[2] * c - q[0] * s;
            p[3] = old[3] * c + old[5] * s;
            p[5] = old[5] * c - old[3] * s;
            v.push(p);
        }
        i.extend((0..self.vertices.len() as u32).map(|n| base + n));
    }
}
/// One abstract confirmed gameplay contact. There is no point hit in the legacy
/// encounter; choose the nearest attached shell in the source-facing direction.
pub(super) fn contact(
    e: &mut Enemy,
    m: &Model,
    source: Point,
    debris: &mut Vec<Debris>,
) -> Option<String> {
    if m.shell.is_empty() || debris.len() >= MAX_DEBRIS {
        return None;
    }
    let rig = m.rig.as_ref()?;
    if e.shell.len() != m.shell.len() {
        e.shell = vec![State::default(); m.shell.len()];
    }
    let mut live = e.clone();
    live.health = live.health.max(1);
    live.recoil = 0.;
    let pose = rig.pose(&live);
    let nearest = m
        .shell
        .iter()
        .enumerate()
        .filter(|(i, _)| !e.shell[*i].detached)
        .min_by(|(_, a), (_, b)| {
            let score = |f: &Fragment| {
                let p = world(e, pose.vertex(f.vertices.start), [0.; 3]);
                (p[0] - source[0]).hypot(p[2] - source[1])
            };
            score(a).total_cmp(&score(b))
        })
        .map(|(i, _)| i)?;
    let f = &m.shell[nearest];
    let vertices = f
        .vertices
        .clone()
        .map(|i| {
            let p = m.mesh.vertices[i];
            world(&live, pose.vertex(i), [p[6], p[7], p[8]])
        })
        .collect();
    let direction = normal([e.pos[0] - source[0], 0., e.pos[1] - source[1]]);
    surface_contact(e, m, nearest, vertices, direction, 1., debris)
}
/// Actual animated, optionally ragdolled, exterior triangles in world coordinates.
pub(super) fn surface(e: &Enemy, m: &Model, index: usize) -> Option<Vec<Vertex>> {
    let f = m.shell.get(index)?;
    let rig = m.rig.as_ref()?;
    let pose = rig.pose(e);
    let palette = e
        .physics
        .as_ref()
        .zip(m.ragdoll.as_ref())
        .map(|(fall, profile)| fall.palette(profile, e));
    Some(
        f.vertices
            .clone()
            .map(|i| {
                let p = m.mesh.vertices[i];
                let mut v = pose.vertex(i);
                if let Some(palette) = &palette {
                    v = super::fall::deform(palette, &rig.skin[i], v);
                }
                world(e, v, [p[6], p[7], p[8]])
            })
            .collect(),
    )
}
/// A generic contact carries the exact tested fragment and sampled triangle positions.
pub(super) fn surface_contact(
    e: &mut Enemy,
    m: &Model,
    index: usize,
    vertices: Vec<Vertex>,
    direction: V,
    wear: f32,
    debris: &mut Vec<Debris>,
) -> Option<String> {
    let f = m.shell.get(index)?;
    if debris.iter().map(|d| d.vertices.len()).sum::<usize>() + vertices.len() > MAX_DEBRIS_VERTICES
        || debris.iter().any(|d| {
            d.identity
                .as_ref()
                .is_some_and(|(actor, id)| *actor == e.encounter_id && id == &f.id)
        })
        || !wear.is_finite()
        || wear <= 0.
        || debris.len() >= MAX_DEBRIS
        || vertices.len() != f.vertices.len()
    {
        return None;
    }
    if e.shell.len() != m.shell.len() {
        e.shell = vec![State::default(); m.shell.len()];
    }
    let state = &mut e.shell[index];
    if state.detached {
        return None;
    }
    state.wear += wear;
    let limit = (f.resistance / 2.4).sqrt().clamp(1., 20.);
    if state.wear + 1e-6 < limit {
        return None;
    }
    state.detached = true;
    let mut d = Debris::new(vertices, direction, f.mass * e.size.powi(3));
    d.identity = Some((e.encounter_id, f.id.clone()));
    debris.push(d);
    Some(f.id.clone())
}
pub(super) fn indices(model: &Model, enemy: &Enemy, base: u32, out: &mut Vec<u32>) {
    let mut start = 0;
    for (i, f) in model.shell.iter().enumerate() {
        out.extend(
            model.mesh.indices[start..f.indices.start]
                .iter()
                .map(|i| base + i),
        );
        if !enemy.shell.get(i).is_some_and(|s| s.detached) {
            out.extend(
                model.mesh.indices[f.indices.clone()]
                    .iter()
                    .map(|i| base + i),
            );
        }
        start = f.indices.end;
    }
    out.extend(model.mesh.indices[start..].iter().map(|i| base + i));
}
pub(super) fn probe(model: &Model) -> serde_json::Value {
    let mut g = super::Game::default();
    g.spawn(&[[0., 0., 1.]]);
    let e = &mut g.enemies[0];
    let mut debris = vec![];
    let mut ids = BTreeSet::new();
    for _ in 0..12 {
        if let Some(id) = contact(e, model, [0., -2.], &mut debris) {
            ids.insert(id);
        }
    }
    let mut floor = f32::INFINITY;
    let mut finite = true;
    for _ in 0..30 {
        for d in &mut debris {
            d.step(&[[1., -4., 3., 4.]]);
            floor = floor.min(d.center[1] - d.radius);
            finite &= d.center.iter().all(|x| x.is_finite());
        }
    }
    let mut attached_indices = vec![];
    indices(model, e, 0, &mut attached_indices);
    let mut detached_vertices = vec![];
    let mut detached_indices = vec![];
    for d in &debris {
        d.upload(&mut detached_vertices, &mut detached_indices);
    }
    let indices_conserved =
        attached_indices.len() + detached_indices.len() == model.mesh.indices.len();
    serde_json::json!({"isolated_contact_fixture":true,"contacts":12,"detached":debris.len(),"unique_ids":ids.len(),"finite":finite,"indices_conserved":indices_conserved,"attached_indices":attached_indices.len(),"detached_indices":detached_indices.len(),"duplicate_events":debris.len()-ids.len(),"minimum_floor_clearance_m":if debris.is_empty(){0.}else{floor},"final_max_clearance_m":debris.iter().map(|d|d.center[1]-d.radius).fold(0.0_f32,f32::max)})
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn authored_contract_rejects_invalid_mass_index_and_degenerate_geometry() {
        let mut a = Authored {
            id: "shell.a".into(),
            bone_index: 0,
            bind_vertices_m: vec![[0., 1., 0.], [0.1, 1., 0.], [0., 1.1, 0.]],
            triangles: vec![[0, 1, 2]],
            surface_color_linear: [0.5, 0.5, 0.5, 1.],
            mass_kg_design: 0.2,
            material_family: "sample".into(),
            resistance_fixture_only: 2.4,
            thickness_m: 0.025,
            bind_centroid_m: [0., 1., 0.],
        };
        assert!(a.valid());
        a.mass_kg_design = f32::NAN;
        assert!(!a.valid());
        a.mass_kg_design = 0.2;
        a.triangles[0][2] = 3;
        assert!(!a.valid());
        a.triangles[0][2] = 2;
        a.bind_vertices_m[2] = a.bind_vertices_m[1];
        assert!(!a.valid());
    }
    #[test]
    fn persistent_fragments_survive_wave_change_but_explicit_default_clears() {
        let v = vec![
            [0., 1., 0., 0., 1., 0., 9., 1., 1., 1.],
            [0.05, 1., 0., 0., 1., 0., 9., 1., 1., 1.],
            [0., 1.05, 0., 0., 1., 0., 9., 1., 1., 1.],
        ];
        let mut d = Debris::new(v, [1., 0., 0.], 0.1);
        d.identity = Some((0, "piece".into()));
        let mut game = super::super::Game {
            persist_shell_debris: true,
            ..Default::default()
        };
        game.debris.push(d);
        game.wave = 1;
        game.spawn(&[[0., 0., 1.]]);
        assert_eq!(game.debris[0].identity, Some((0, "piece".into())));
        assert_eq!(game.enemies[0].encounter_id, 8);
        game.persist_shell_debris = false;
        game.wave = 2;
        game.spawn(&[[0., 0., 1.]]);
        assert!(game.debris.is_empty());
    }
    #[test]
    fn debris_floor_and_wall() {
        let v = vec![
            [0., 1., 0., 0., 1., 0., 9., 1., 1., 1.],
            [0.05, 1., 0., 0., 1., 0., 9., 1., 1., 1.],
            [0., 1.05, 0., 0., 1., 0., 9., 1., 1., 1.],
        ];
        let mut a = Debris::new(v, [1., 0., 0.], 0.01);
        for _ in 0..90 {
            a.step(&[[0.4, -2., 2., 2.]]);
            assert!(a.center[1] >= a.radius && a.center[0] <= 0.40001 - a.radius)
        }
        assert!(a.center[1] < a.radius + 0.001);
    }
}
