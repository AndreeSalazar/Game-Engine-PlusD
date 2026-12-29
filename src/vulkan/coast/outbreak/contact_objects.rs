//! Optional generic game-object contact: sphere vs actual skinned shell triangles.
//! Fixed step, bounded number of objects, broad phase in actor space. No weapon physics.
use super::{Enemy, Wall, models::Model, shell};
use plusd_physics::gravity::WorldGravity;
use serde::Deserialize;
type V = [f32; 3];
type Vertex = [f32; 10];
pub(super) const MAX_OBJECTS: usize = 8;
const DT: f32 = 1. / 60.;
const EPS: f32 = 1e-6;
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Spec {
    pub id: String,
    pub position: V,
    radius: f32,
    mass_kg_design: f32,
    color: V,
    #[serde(default)]
    velocity: V,
}
impl Spec {
    pub fn valid(&self) -> bool {
        !self.id.is_empty()
            && self.id.len() <= 64
            && !self.id.chars().any(char::is_control)
            && self
                .position
                .iter()
                .all(|v| v.is_finite() && v.abs() < 10000.)
            && (0.06..=0.5).contains(&self.radius)
            && (self.radius..=8.).contains(&self.position[1])
            && (0.1..=100.).contains(&self.mass_kg_design)
            && self.velocity.iter().all(|v| v.is_finite() && v.abs() <= 4.)
            && self.color.iter().all(|v| (0.0..=1.).contains(v))
    }
}
#[derive(Clone)]
pub(super) struct Object {
    spec: Spec,
    position: V,
    velocity: V,
    cooldown: u8,
    first_floor_energy_j: Option<f32>,
}
fn add(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] + b[i])
}
fn sub(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] - b[i])
}
fn mul(a: V, s: f32) -> V {
    a.map(|v| v * s)
}
fn dot(a: V, b: V) -> f32 {
    a.into_iter().zip(b).map(|(a, b)| a * b).sum()
}
fn normsq(v: V) -> f32 {
    dot(v, v)
}
fn len(v: V) -> f32 {
    normsq(v).sqrt()
}
fn unit(v: V) -> V {
    mul(v, 1. / len(v).max(EPS))
}
fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn segment(p: V, a: V, b: V) -> V {
    let ab = sub(b, a);
    add(
        a,
        mul(ab, (dot(sub(p, a), ab) / normsq(ab).max(EPS)).clamp(0., 1.)),
    )
}
/// Closest point on closed triangular surface, including edges and vertices.
fn triangle(p: V, [a, b, c]: [V; 3]) -> V {
    let u = sub(b, a);
    let v = sub(c, a);
    let n = cross(u, v);
    let nn = normsq(n);
    if nn > 1e-14 {
        let q = sub(p, mul(n, dot(sub(p, a), n) / nn));
        let w = sub(q, a);
        let aa = dot(u, u);
        let bb = dot(u, v);
        let cc = dot(v, v);
        let d = aa * cc - bb * bb;
        if d > 1e-14 {
            let x = (cc * dot(w, u) - bb * dot(w, v)) / d;
            let y = (aa * dot(w, v) - bb * dot(w, u)) / d;
            if x >= 0. && y >= 0. && x + y <= 1. {
                return q;
            }
        }
    }
    [segment(p, a, b), segment(p, b, c), segment(p, c, a)]
        .into_iter()
        .min_by(|&a, &b| normsq(sub(p, a)).total_cmp(&normsq(sub(p, b))))
        .unwrap()
}
impl Object {
    pub fn new(spec: Spec) -> Self {
        Self {
            position: spec.position,
            velocity: spec.velocity,
            spec,
            cooldown: 0,
            first_floor_energy_j: None,
        }
    }
    fn integrate(&mut self, walls: &[Wall], gravity: WorldGravity) {
        self.cooldown = self.cooldown.saturating_sub(1);
        self.velocity[1] = (self.velocity[1] - gravity.acceleration() * DT).max(-9.);
        self.position = add(self.position, mul(self.velocity, DT));
        let r = self.spec.radius;
        if self.position[1] < r {
            // The measured normal kinetic energy is distinct from static weight and from pressure.
            if self.first_floor_energy_j.is_none() {
                let energy = 0.5 * self.spec.mass_kg_design * self.velocity[1].powi(2);
                self.first_floor_energy_j = Some(energy);
                eprintln!(
                    "PlusD generic floor contact: id={} mass_kg_design={} g={} normal_energy_j={} speed_m_s={}",
                    self.spec.id,
                    self.spec.mass_kg_design,
                    gravity.acceleration(),
                    energy,
                    self.velocity[1].abs()
                );
            }
            self.position[1] = r;
            self.velocity[1] = (-self.velocity[1] * 0.18).max(0.);
            self.velocity[0] *= 0.7;
            self.velocity[2] *= 0.7;
        }
        for &[x, z, xx, zz] in walls {
            let g = [
                self.position[0] - x + r,
                xx - self.position[0] + r,
                self.position[2] - z + r,
                zz - self.position[2] + r,
            ];
            if g.iter().all(|v| *v > 0.) {
                let i = (0..4).min_by(|&a, &b| g[a].total_cmp(&g[b])).unwrap();
                self.position[i & 2] = [x - r, xx + r, z - r, zz + r][i];
                self.velocity[i & 2] *= -0.2;
            }
        }
    }
    /// Geometry proxy is an octahedron inside the collision sphere, not an imported prop mesh.
    pub(super) fn upload(&self, vertices: &mut Vec<Vertex>, indices: &mut Vec<u32>) {
        let r = self.spec.radius;
        let q = [
            [r, 0., 0.],
            [-r, 0., 0.],
            [0., r, 0.],
            [0., -r, 0.],
            [0., 0., r],
            [0., 0., -r],
        ];
        for [a, b, c] in [
            [2, 4, 0],
            [2, 1, 4],
            [2, 5, 1],
            [2, 0, 5],
            [3, 0, 4],
            [3, 4, 1],
            [3, 1, 5],
            [3, 5, 0],
        ] {
            let n = unit(cross(sub(q[b], q[a]), sub(q[c], q[a])));
            for v in [q[a], q[b], q[c]] {
                let p = add(self.position, v);
                indices.push(vertices.len() as u32);
                vertices.push([
                    p[0],
                    p[1],
                    p[2],
                    n[0],
                    n[1],
                    n[2],
                    9.,
                    self.spec.color[0],
                    self.spec.color[1],
                    self.spec.color[2],
                ]);
            }
        }
    }
}
struct Hit {
    fragment: usize,
    point: V,
    normal: V,
    depth: f32,
    vertices: Vec<Vertex>,
}
fn find(o: &Object, e: &Enemy, m: &Model) -> Option<Hit> {
    if m.shell.is_empty()
        || (o.position[0] - e.pos[0]).hypot(o.position[2] - e.pos[1]) > 2.2 * e.size + o.spec.radius
        || o.position[1] > 2.5 * e.size + o.spec.radius
    {
        return None;
    }
    let mut best: Option<Hit> = None;
    for (i, _) in m.shell.iter().enumerate() {
        if e.shell.get(i).is_some_and(|s| s.detached) {
            continue;
        }
        let Some(verts) = shell::surface(e, m, i) else {
            continue;
        };
        let mut part: Option<(V, V, f32)> = None;
        for t in verts.as_chunks::<3>().0 {
            let tri = [t[0], t[1], t[2]].map(|p| [p[0], p[1], p[2]]);
            let q = triangle(o.position, tri);
            let delta = sub(o.position, q);
            let dist = len(delta);
            let depth = o.spec.radius - dist;
            if depth > 0. && part.as_ref().is_none_or(|p| depth > p.2) {
                let n = if dist > EPS {
                    mul(delta, 1. / dist)
                } else {
                    unit(cross(sub(tri[1], tri[0]), sub(tri[2], tri[0])))
                };
                part = Some((q, n, depth));
            }
        }
        if let Some((point, normal, depth)) = part
            && best.as_ref().is_none_or(|b| depth > b.depth)
        {
            best = Some(Hit {
                fragment: i,
                point,
                normal,
                depth,
                vertices: verts,
            });
        }
    }
    best
}
fn respond(
    o: &mut Object,
    e: &mut Enemy,
    m: &Model,
    hit: Hit,
    debris: &mut Vec<shell::Debris>,
) -> Option<String> {
    let inward = -dot(o.velocity, hit.normal);
    o.position = add(o.position, mul(hit.normal, hit.depth + 0.001));
    if inward <= 0.03 {
        return None;
    }
    o.velocity = add(o.velocity, mul(hit.normal, 1.20 * inward));
    if o.cooldown > 0 {
        return None;
    }
    o.cooldown = 12;
    let wear = ((o.spec.mass_kg_design / 4.).sqrt() * inward).clamp(0.15, 3.);
    let result = shell::surface_contact(
        e,
        m,
        hit.fragment,
        hit.vertices,
        mul(hit.normal, -1.),
        wear,
        debris,
    );
    eprintln!(
        "PlusD geometric contact: object={} actor={} fragment={} point={:?} detached={}",
        o.spec.id,
        e.encounter_id,
        m.shell[hit.fragment].id,
        hit.point,
        result.is_some()
    );
    result
}
pub(super) fn advance(
    objects: &mut [Object],
    enemies: &mut [Enemy],
    fallen: &mut [Enemy],
    models: &[Model],
    walls: &[Wall],
    debris: &mut Vec<shell::Debris>,
    gravity: WorldGravity,
) {
    for _ in 0..4 {
        for o in &mut *objects {
            o.integrate(walls, gravity);
            if o.cooldown > 0 && len(o.velocity) < 0.03 {
                continue;
            }
            let mut best: Option<(usize, Hit)> = None;
            for (i, e) in enemies.iter().chain(&*fallen).enumerate() {
                if let Some(m) = models.get(e.model)
                    && let Some(h) = find(o, e, m)
                    && best.as_ref().is_none_or(|(_, b)| h.depth > b.depth)
                {
                    best = Some((i, h));
                }
            }
            if let Some((i, h)) = best {
                let e = if i < enemies.len() {
                    &mut enemies[i]
                } else {
                    &mut fallen[i - enemies.len()]
                };
                let m = &models[e.model];
                respond(o, e, m, h, debris);
            }
        }
    }
}
/// Isolated fixture using actual deformed triangles and a generic slow moving prop.
pub(super) fn probe(m: &Model) -> serde_json::Value {
    let mut g = super::Game::default();
    g.spawn(&[[0., 0., 1.]]);
    let e = &mut g.enemies[0];
    let Some(verts) = shell::surface(e, m, 0) else {
        return serde_json::Value::Null;
    };
    let t = [verts[0], verts[1], verts[2]].map(|v| [v[0], v[1], v[2]]);
    let q = mul(t.into_iter().fold([0.; 3], add), 1. / 3.);
    let n = unit(cross(sub(t[1], t[0]), sub(t[2], t[0])));
    let spec = Spec {
        id: "generic-probe".into(),
        position: add(q, mul(n, 0.045)),
        radius: 0.08,
        mass_kg_design: 10.,
        color: [0.5, 0.6, 0.6],
        velocity: mul(n, -0.8),
    };
    let mut o = Object::new(spec);
    let near = find(&o, e, m);
    let mut debris = vec![];
    let mut hit_id = None;
    let mut detached = None;
    if let Some(h) = near {
        hit_id = Some(m.shell[h.fragment].id.clone());
        detached = respond(&mut o, e, m, h, &mut debris);
    }
    let mut miss = o.clone();
    miss.position = [10., 1., 10.];
    serde_json::json!({"geometric_fixture":true,"contact_found":hit_id.is_some(),"contact_fragment":hit_id,"detached":detached,"far_control_rejected":find(&miss,e,m).is_none(),"finite":o.position.iter().all(|v|v.is_finite()),"probe_center":q,"probe_normal":n})
}
/// Actual fixed-step generic object drop, isolated from gameplay. Same object and
/// area, different heights. The terminal clamp is part of this game proxy.
pub(super) fn drop_probe(gravity: WorldGravity) -> serde_json::Value {
    let mut values = vec![];
    for height in [0.25, 1., 3.] {
        let spec = Spec {
            id: "drop-probe".into(),
            position: [0., height + 0.1, 0.],
            radius: 0.1,
            mass_kg_design: 10.,
            color: [0.5; 3],
            velocity: [0.; 3],
        };
        let mut o = Object::new(spec);
        let mut steps = 0;
        while o.first_floor_energy_j.is_none() && steps < 600 {
            o.integrate(&[], gravity);
            steps += 1;
        }
        let ideal = gravity.load(10., 1., height).unwrap();
        values.push(serde_json::json!({"height_m":height,"mass_kg_design":10.,"static_weight_n":ideal.weight_n,"ideal_drop_energy_j":ideal.drop_energy_j,"measured_normal_energy_j":o.first_floor_energy_j,"time_s":steps as f32*DT}));
    }
    serde_json::json!({"gravity_m_s2":gravity.acceleration(),"isolated_fixed_step":true,"drops":values})
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_drop_height_changes_energy_and_local_gravity_changes_time() {
        let a = drop_probe(WorldGravity::default());
        let b = drop_probe(WorldGravity::new(4.905).unwrap());
        let vals =
            |v: &serde_json::Value, i: usize, key: &str| v["drops"][i][key].as_f64().unwrap();
        assert!(
            vals(&a, 2, "measured_normal_energy_j") > vals(&a, 1, "measured_normal_energy_j")
                && vals(&a, 1, "measured_normal_energy_j")
                    > vals(&a, 0, "measured_normal_energy_j")
        );
        assert_eq!(
            vals(&a, 0, "static_weight_n"),
            vals(&a, 2, "static_weight_n")
        );
        assert!(vals(&b, 2, "time_s") > vals(&a, 2, "time_s"));
    }
    #[test]
    fn face_edge_vertex_and_degenerate() {
        let t = [[0., 0., 0.], [2., 0., 0.], [0., 2., 0.]];
        assert_eq!(triangle([0.5, 0.5, 1.], t), [0.5, 0.5, 0.]);
        assert_eq!(triangle([1.5, 1.5, 1.], t), [1., 1., 0.]);
        assert_eq!(triangle([-1., -1., 1.], t), [0., 0., 0.]);
        assert!(
            triangle([0., 1., 0.], [[0.; 3]; 3])
                .iter()
                .all(|v| v.is_finite())
        );
    }
}
