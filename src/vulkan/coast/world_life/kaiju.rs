//! Version 3: one frozen, shared-skin creature per independent lab.
//! Mass is authored game data. Bone proxies are conservative contact envelopes,
//! while render vertices use the real GLB skin, including anisotropic tracks.
use super::{Bounds, DT, Event, MAX_EVENTS, V, World, sweep};
use plusd_animation::{
    Animator, Interpolation, Keys, Matrix, Node, Playback, Skin, Track, Transform,
};
use plusd_assets::{Values, load_glb_shared_skin};
use plusd_vulkan::Present;
use plusd_window::Window;
use serde::Deserialize;
use std::{
    collections::HashSet,
    error::Error,
    path::{Path, PathBuf},
};
mod surface;
const SLOT: usize = super::SLOT + 2;
const GAME_FORCE_SCALE: f64 = 0.001;
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Spec {
    id: u32,
    file: PathBuf,
    clip: String,
    origin: V,
    travel: V,
    period: f32,
    mass_tonnes: f64,
    support_fraction: f64,
    #[serde(default)]
    skin_contact: Option<surface::Config>,
}
struct Proxy {
    joint: usize,
    label: String,
    local: Bounds,
    prev: Bounds,
    now: Bounds,
}
pub(super) struct Kaiju {
    spec: Spec,
    animator: Animator,
    skin: Skin,
    surface: Option<surface::Surface>,
    joints: Vec<usize>,
    inverse: Vec<Matrix>,
    proxies: Vec<Proxy>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
    anchor: V,
    bind_bounds: Bounds,
    offset: V,
    frames: u64,
    max_force: f64,
    max_speed: f32,
    contacts: HashSet<(u32, usize)>,
    rubble: HashSet<(u32, usize)>,
    total_contacts: u64,
    impacts: u64,
    peak_weight: f64,
    current_load: f64,
    contact_point: Option<V>,
    cycle_ticks: u64,
    combined: Bounds,
    last_upload: Option<u64>,
    resident: bool,
    has_motion: bool,
}
fn empty() -> Bounds {
    Bounds {
        min: [f32::INFINITY; 3],
        max: [f32::NEG_INFINITY; 3],
    }
}
fn grow(b: &mut Bounds, p: V) {
    for (i, x) in p.into_iter().enumerate() {
        b.min[i] = b.min[i].min(x);
        b.max[i] = b.max[i].max(x);
    }
}
fn union(a: &mut Bounds, b: Bounds) {
    grow(a, b.min);
    grow(a, b.max);
}
fn transform(m: &Matrix, p: V) -> V {
    std::array::from_fn(|i| m[3][i] + m[0][i] * p[0] + m[1][i] * p[1] + m[2][i] * p[2])
}
fn multiply(a: &Matrix, b: &Matrix) -> Matrix {
    std::array::from_fn(|c| std::array::from_fn(|r| (0..4).map(|k| a[k][r] * b[c][k]).sum()))
}
fn transformed(b: Bounds, m: &Matrix, offset: V) -> Bounds {
    let mut out = empty();
    for mask in 0..8 {
        let p = std::array::from_fn(|i| {
            if mask & (1 << i) == 0 {
                b.min[i]
            } else {
                b.max[i]
            }
        });
        let p = transform(m, p);
        grow(&mut out, std::array::from_fn(|i| p[i] + offset[i]));
    }
    out
}
fn half(b: Bounds) -> V {
    std::array::from_fn(|i| (b.max[i] - b.min[i]) * 0.5)
}
fn force(mass: f64, support: f64) -> f64 {
    mass * 1000.0 * 9.81 * support * GAME_FORCE_SCALE
}
impl Spec {
    pub(super) fn open(&self, root: &Path) -> Result<Kaiju, Box<dyn Error>> {
        if !super::valid_pos(self.origin)
            || !super::valid_pos(self.travel)
            || !(0.25..=3600.).contains(&self.period)
            || !(0.001..=2_000_000.).contains(&self.mass_tonnes)
            || !(0.0..=1.0).contains(&self.support_fraction)
            || force(self.mass_tonnes, self.support_fraction) > 1.0e7
            || self.file.is_absolute()
            || self
                .file
                .components()
                .any(|c| !matches!(c, std::path::Component::Normal(_)))
            || super::distance([0.; 3], self.travel) / self.period > 120.0
        {
            return Err("world_life: invalid kaiju specification".into());
        }
        let root = root.canonicalize()?;
        let path = root.join(&self.file).canonicalize()?;
        if !path.starts_with(&root) {
            return Err("world_life: kaiju model outside scene".into());
        }
        let model = load_glb_shared_skin(&path)?;
        let sk = model
            .skin
            .as_ref()
            .ok_or("world_life: kaiju requires real skin")?;
        if sk.joints.len() > 64 || model.vertices.len() > 300_000 {
            return Err("world_life: kaiju rig budget".into());
        }
        let nodes: Vec<_> = model
            .nodes
            .iter()
            .map(|n| Node {
                parent: n.parent,
                rest: Transform {
                    translation: n.translation,
                    rotation: n.rotation,
                    scale: n.scale,
                },
            })
            .collect();
        let rest = plusd_animation::rest_pose(&nodes)?;
        let mut skin = Skin::new(
            model.vertices.clone(),
            sk.influences.clone(),
            sk.joints.clone(),
            sk.inverse_bind.clone(),
        )?;
        let mut bind_bounds = empty();
        for v in skin.deform(&rest)? {
            grow(&mut bind_bounds, [v[0], v[1], v[2]]);
        }
        let center = bind_bounds.center();
        let anchor = [center[0], bind_bounds.min[1], center[2]];
        let mut local = vec![empty(); sk.joints.len()];
        // Every positively weighted vertex contributes to the relevant bone's
        // local envelope. These boxes track the same palette used by skinning.
        for (v, (ids, weights)) in model.vertices.iter().zip(&sk.influences) {
            for (&id, &w) in ids.iter().zip(weights) {
                if w > 0.00001 {
                    grow(&mut local[id as usize], [v[0], v[1], v[2]]);
                }
            }
        }
        let mut proxies = Vec::new();
        for (i, mut b) in local.into_iter().enumerate() {
            if !b.min[0].is_finite() {
                continue;
            }
            for axis in 0..3 {
                if b.max[axis] - b.min[axis] < 0.05 {
                    b.min[axis] -= 0.025;
                    b.max[axis] += 0.025;
                }
            }
            let label = model.nodes[sk.joints[i]].name.clone();
            proxies.push(Proxy {
                joint: i,
                label,
                local: b,
                prev: b,
                now: b,
            });
        }
        if proxies.is_empty() {
            return Err("world_life: no usable bone proxies".into());
        }
        let clip = model
            .clips
            .iter()
            .find(|c| c.name == self.clip)
            .ok_or("world_life: kaiju clip not found")?;
        let duration = clip
            .channels
            .iter()
            .flat_map(|c| c.times.iter().copied())
            .fold(0.0_f32, f32::max);
        let cycle_ticks = (duration * super::STEP_HZ as f32).ceil().max(1.) as u64;
        let tracks = clip
            .channels
            .iter()
            .map(|t| Track {
                node: t.node,
                times: t.times.clone(),
                keys: match &t.values {
                    Values::Translation(v) => Keys::Translation(v.clone()),
                    Values::Rotation(v) => Keys::Rotation(v.clone()),
                    Values::Scale(v) => Keys::Scale(v.clone()),
                },
                interpolation: if t.step {
                    Interpolation::Step
                } else {
                    Interpolation::Linear
                },
            })
            .collect();
        let mut animator = Animator::new(nodes, vec![tracks])?;
        animator.play(0, Playback::Loop)?;
        let mut colors = vec![[0.3, 0.3, 0.3, 9.]; model.vertices.len()];
        for part in &model.parts {
            let emissive = part.emissive.iter().any(|v| *v > 0.01);
            let c = if emissive {
                std::array::from_fn(|i| part.color[i] + part.emissive[i])
            } else {
                part.color
            };
            for &id in &model.indices[part.indices.start as usize..part.indices.end as usize] {
                colors[id as usize] = [c[0], c[1], c[2], if emissive { 436. } else { 9. }];
            }
        }
        let surface = self
            .skin_contact
            .as_ref()
            .map(|cfg| surface::Surface::new(cfg, &model, &rest))
            .transpose()?;
        let mut k = Kaiju {
            spec: self.clone(),
            animator,
            skin,
            surface,
            joints: sk.joints.clone(),
            inverse: sk.inverse_bind.clone(),
            proxies,
            colors,
            indices: model.indices,
            anchor,
            bind_bounds,
            offset: [0.; 3],
            frames: 0,
            max_force: 0.,
            max_speed: 0.,
            contacts: HashSet::new(),
            rubble: HashSet::new(),
            total_contacts: 0,
            impacts: 0,
            peak_weight: 0.,
            current_load: 0.,
            contact_point: None,
            cycle_ticks,
            combined: empty(),
            last_upload: None,
            resident: false,
            has_motion: false,
        };
        k.update_boxes(0);
        if let Some(surface) = &mut k.surface {
            surface.prepare(k.animator.pose(), k.offset);
        }
        for proxy in &mut k.proxies {
            proxy.prev = proxy.now;
        }
        Ok(k)
    }
}
impl Kaiju {
    pub(super) fn cycle_ticks(&self) -> u64 {
        self.cycle_ticks
    }
    pub(super) fn contact_load(&self) -> f64 {
        self.current_load
    }
    pub(super) fn contact_origin(&self) -> Option<V> {
        self.contact_point
    }
    pub(super) fn bone_position(&self, label: &str) -> Option<V> {
        self.proxies
            .iter()
            .find(|p| p.label == label)
            .map(|p| p.now.center())
    }
    pub(super) fn bone_surface(&self, label: &str, offset: V) -> Option<V> {
        self.proxies.iter().find(|p| p.label == label).map(|p| {
            std::array::from_fn(|i| {
                p.now.center()[i] + offset[i] * (p.now.max[i] - p.now.min[i]) * 0.5
            })
        })
    }
    pub(super) fn occupied(&self, player: Bounds) -> bool {
        if let Some(surface) = &self.surface {
            if !self.combined.overlaps(player) {
                return false;
            }
            return !matches!(surface.hit(player), surface::Hit::Miss);
        }
        self.proxies.iter().any(|p| p.now.overlaps(player))
    }
    pub(super) fn id(&self) -> u32 {
        self.spec.id
    }
    pub(super) fn anchor_xz(&self) -> [f32; 2] {
        [
            self.anchor[0] + self.offset[0],
            self.anchor[2] + self.offset[2],
        ]
    }
    fn update_boxes(&mut self, tick: u64) {
        let t = (tick as f64 * DT / f64::from(self.spec.period)).rem_euclid(2.);
        let t = (1. - (t - 1.).abs()) as f32;
        self.offset =
            std::array::from_fn(|i| self.spec.origin[i] + self.spec.travel[i] * t - self.anchor[i]);
        self.combined = empty();
        for proxy in &mut self.proxies {
            proxy.prev = proxy.now;
            let m = multiply(
                &self.animator.pose()[self.joints[proxy.joint]],
                &self.inverse[proxy.joint],
            );
            proxy.now = transformed(proxy.local, &m, self.offset);
            union(&mut self.combined, proxy.now);
        }
    }
    pub(super) fn step(&mut self, w: &mut World, ground: impl Fn([f32; 2]) -> Option<f32>) {
        self.animator.advance(DT as f32);
        self.frames += 1;
        self.update_boxes(w.tick);
        if self.surface.is_some() {
            self.step_surface(w, ground);
            return;
        }
        // Select the strongest new contact per structure, not one full creature
        // impact for every overlapping bone. An actor's load is never duplicated.
        let mut next = HashSet::new();
        let mut next_rubble = HashSet::new();
        for b in &mut w.buildings {
            let moving: Vec<_> = b
                .body
                .pieces()
                .filter(|p| p.dynamic)
                .map(|p| p.id)
                .collect();
            for id in moving {
                let Some(bounds) = b.body.collider_bounds(id) else {
                    continue;
                };
                let hit = self
                    .proxies
                    .iter()
                    .filter(|p| b.body.overlaps_box(id, p.now))
                    .max_by(|a, c| {
                        super::distance(a.prev.center(), a.now.center())
                            .total_cmp(&super::distance(c.prev.center(), c.now.center()))
                    });
                let Some(p) = hit else {
                    continue;
                };
                let key = (b.id, id);
                next_rubble.insert(key);
                if self.rubble.contains(&key) {
                    continue;
                }
                let c0 = p.prev.center();
                let c1 = p.now.center();
                let dir = std::array::from_fn(|i| c1[i] - c0[i]);
                let speed = super::distance(c0, c1) * super::STEP_HZ as f32;
                let point = std::array::from_fn(|i| c1[i].clamp(bounds.min[i], bounds.max[i]));
                if let Some(impulse) = plusd_destruction::Impulse::new(
                    dir,
                    (self.spec.mass_tonnes as f32 * speed / 100.).clamp(0.01, 4000.),
                ) && b.body.push_rigid_at(id, point, impulse)
                {
                    w.debris_pushes += 1;
                }
            }
            let mut best: Option<(f32, usize, V)> = None;
            for p in &self.proxies {
                let c0 = p.prev.center();
                let c1 = p.now.center();
                let speed = super::distance(c0, c1) * super::STEP_HZ as f32;
                self.max_speed = self.max_speed.max(speed);
                self.has_motion |= speed > 0.001;
                let h0 = half(p.prev);
                let h1 = half(p.now);
                let h = std::array::from_fn(|i| h0[i].max(h1[i]));
                let key = (b.id, p.joint);
                for part in b.body.pieces().filter(|p| !p.dynamic) {
                    let Some(bounds) = b.body.collider_bounds(part.id) else {
                        continue;
                    };
                    if p.now.overlaps(bounds) {
                        next.insert(key);
                    }
                    let Some(t) = sweep(c0, c1, h, bounds) else {
                        continue;
                    };
                    if self.contacts.contains(&key) || speed < 0.015 {
                        continue;
                    }
                    let energy = (0.5 * (self.spec.mass_tonnes as f32 / 100.) * speed * speed
                        / 100.)
                        .clamp(0., 8.);
                    if energy < 0.05 {
                        continue;
                    }
                    let point = std::array::from_fn(|i| {
                        (c0[i] + (c1[i] - c0[i]) * t).clamp(bounds.min[i], bounds.max[i])
                    });
                    if best.is_none_or(|v| energy > v.0) {
                        best = Some((energy, part.id, point));
                    }
                }
            }
            if let Some((energy, id, point)) = best {
                self.total_contacts += 1;
                w.total_contacts += 1;
                if b.body.support_probe().is_some() {
                    b.body.support_contact(id, energy);
                } else if let Some(cue) = {
                    let result = b.body.fracture(point, energy);
                    result.cue.map(|cue| (cue, result.detached))
                } {
                    self.impacts += 1;
                    w.total_fractures += 1;
                    if w.events.len() == MAX_EVENTS {
                        w.events.pop_front();
                    }
                    w.events.push_back(Event {
                        tick: w.tick,
                        actor: Some(self.spec.id),
                        cause: "kaiju_contact",
                        structure: b.id,
                        point: cue.0.point,
                        debris: cue.0.debris,
                        strength: cue.0.strength,
                        detached: cue.1,
                    });
                }
            }
        }
        self.contacts = next;
        self.rubble = next_rubble;
        self.apply_weight(w);
    }
    fn apply_weight(&mut self, w: &mut World) {
        self.current_load = 0.;
        self.contact_point = None;
        let total_force = force(self.spec.mass_tonnes, self.spec.support_fraction);
        self.max_force = self.max_force.max(total_force);
        if total_force <= 0.0 {
            return;
        }
        // Contact can occur at feet, underside or a low body segment. Deduplicate
        // each contacted top surface using the greatest overlapping proxy area.
        let mut contacts = Vec::<(usize, usize, f64)>::new();
        for (bi, b) in w.buildings.iter().enumerate() {
            if b.body.support_probe().is_none() {
                continue;
            }
            for piece in b.body.pieces().filter(|p| !p.dynamic) {
                let Some(bounds) = b.body.collider_bounds(piece.id) else {
                    continue;
                };
                let area = self
                    .proxies
                    .iter()
                    .filter(|p| (p.now.min[1] - bounds.max[1]).abs() < 0.35)
                    .map(|p| {
                        [0, 2]
                            .into_iter()
                            .map(|i| {
                                (p.now.max[i].min(bounds.max[i]) - p.now.min[i].max(bounds.min[i]))
                                    .max(0.0)
                            })
                            .product::<f32>()
                    })
                    .fold(0., f32::max);
                if area > 0.0001 {
                    contacts.push((bi, piece.id, f64::from(area)));
                }
            }
        }
        // Reset loads once at the same tick (no transient dirty/solve).
        let total = contacts.iter().map(|p| p.2).sum::<f64>();
        let mut applied = 0.;
        for (bi, b) in w.buildings.iter_mut().enumerate() {
            if b.body.support_probe().is_none() {
                continue;
            }
            let count = b.body.pieces().len();
            for id in 0..count {
                let f = if total > 0. {
                    contacts
                        .iter()
                        .find(|c| c.0 == bi && c.1 == id)
                        .map_or(0., |c| total_force * c.2 / total)
                } else {
                    0.
                };
                if b.body.set_support_force(id, f) {
                    applied += f;
                }
            }
        }
        self.peak_weight = self.peak_weight.max(applied);
        self.current_load = applied;
        if applied > 0. {
            self.contact_point = contacts
                .iter()
                .max_by(|a, b| a.2.total_cmp(&b.2))
                .and_then(|(bi, id, _)| w.buildings[*bi].body.collider_bounds(*id))
                .map(|b| [b.center()[0], b.max[1], b.center()[2]]);
        }
    }
    pub(super) fn validate_pose(&mut self) -> Result<serde_json::Value, Box<dyn Error>> {
        let vertices = self.skin.deform(self.animator.pose())?;
        let mut actual = empty();
        for v in vertices {
            grow(
                &mut actual,
                [
                    v[0] + self.offset[0],
                    v[1] + self.offset[1],
                    v[2] + self.offset[2],
                ],
            );
        }
        let contained = (0..3).all(|i| {
            actual.min[i] >= self.combined.min[i] - 0.05
                && actual.max[i] <= self.combined.max[i] + 0.05
        });
        if !contained {
            return Err("world_life: posed skin exceeds combined collider envelope".into());
        }
        Ok(
            serde_json::json!({"vertices":vertices.len(),"bounds":[actual.min,actual.max],"inside_combined_envelope":contained,"skin_contact_audit":self.surface.as_ref().map(|s|s.audit(vertices))}),
        )
    }
    pub(super) fn report(&self) -> serde_json::Value {
        serde_json::json!({"id":self.spec.id,"clip":self.spec.clip,"skin_contact":self.surface.as_ref().map(surface::Surface::report),"mass_tonnes_authored":self.spec.mass_tonnes,
            "raw_weight_n":self.spec.mass_tonnes*1000.*9.81,"support_fraction":self.spec.support_fraction,
            "scene_force_n":self.max_force,"peak_applied_n":self.peak_weight,"bone_proxies":self.proxies.len(),
            "proxy_labels":self.proxies.iter().map(|p|&p.label).collect::<Vec<_>>(), "lowest_proxies":({let mut proxies:Vec<_>=self.proxies.iter().collect();proxies.sort_by(|a,b|a.now.min[1].total_cmp(&b.now.min[1]));proxies.iter().take(5).map(|p|serde_json::json!({"bone":p.label,"min":p.now.min,"max":p.now.max})).collect::<Vec<_>>() }),"vertices":self.colors.len(),"triangles":self.indices.len()/3,
            "bind_dimensions_m":std::array::from_fn::<_,3,_>(|i|self.bind_bounds.max[i]-self.bind_bounds.min[i]),
            "anchor":self.anchor,"animated_bounds":[self.combined.min,self.combined.max],"ticks":self.frames,
            "animated":self.has_motion,"max_proxy_speed":self.max_speed,"contacts":self.total_contacts,"fractures":self.impacts})
    }
    pub(super) fn upload(
        &mut self,
        tick: u64,
        observer: [f32; 2],
        present: &mut Present<Window>,
    ) -> Result<(), Box<dyn Error>> {
        let distance = (observer[0]
            - observer[0].clamp(self.combined.min[0], self.combined.max[0]))
        .hypot(observer[1] - observer[1].clamp(self.combined.min[2], self.combined.max[2]));
        if distance > 1000. {
            if self.resident {
                present.release_world_layer(SLOT)?;
                self.resident = false;
            }
            return Ok(());
        }
        if self.resident && self.last_upload.is_some_and(|t| tick - t < 8) {
            return Ok(());
        }
        let deformed = self.skin.deform(self.animator.pose())?;
        let mesh: Vec<[f32; 10]> = deformed
            .iter()
            .zip(&self.colors)
            .map(|(v, c)| {
                [
                    v[0] + self.offset[0],
                    v[1] + self.offset[1],
                    v[2] + self.offset[2],
                    v[3],
                    v[4],
                    v[5],
                    c[3],
                    c[0],
                    c[1],
                    c[2],
                ]
            })
            .collect();
        present.load_world_layer(SLOT, &mesh, &self.indices)?;
        self.resident = true;
        self.last_upload = Some(tick);
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mass_and_buoyancy_are_independent() {
        assert_eq!(force(100., 1.), 981.);
        assert_eq!(force(100., 0.5), 490.5);
        assert_eq!(force(999_000., 0.), 0.);
    }
    #[test]
    fn transformed_proxy_follows_affine_pose() {
        let b = Bounds::from_center([0.; 3], [1., 2., 3.]);
        let m = [
            [0., 2., 0., 0.],
            [-1., 0., 0., 0.],
            [0., 0., 1., 0.],
            [0., 0., 0., 1.],
        ];
        let x = transformed(b, &m, [5., 0., 0.]);
        assert_eq!(x.min, [3., -2., -3.]);
        assert_eq!(x.max, [7., 2., 3.]);
    }
}
