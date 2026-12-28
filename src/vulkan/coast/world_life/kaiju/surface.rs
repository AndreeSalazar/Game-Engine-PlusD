//! Skin contact: exact posed triangles against a query box after conservative
//! joint-group broad phase. The mesh is never copied or reskinned in full per
//! query. Root accommodation uses real, weighted sole samples, not an AABB.
use super::{Bounds, Matrix, V, World, empty, grow, multiply, transform, transformed, union};
use plusd_assets::Model;
use serde::Deserialize;
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet},
    error::Error,
};

const MAX_SOLES: usize = 1024;
const EPS: f32 = 0.001;
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Config {
    support_bones: Vec<String>,
    clearance_m: f32,
    max_step_m: f32,
    max_adjust_m: f32,
    settle_mps: f32,
    triangle_budget: usize,
}
#[derive(Clone, Copy)]
struct Vertex {
    p: V,
    ids: [u16; 4],
    weights: [f32; 4],
}
struct Group {
    triangles: Vec<[u32; 3]>,
    local: Vec<(usize, Bounds)>,
    bounds: Bounds,
}
#[derive(Clone, Copy)]
struct Cache {
    epoch: u64,
    p: V,
}
#[derive(Clone, Copy, Default)]
struct Counts {
    queries: u64,
    groups: u64,
    triangles: u64,
    vertices: u64,
    hits: u64,
    misses: u64,
    budget: u64,
}
#[derive(Clone, Copy, Debug)]
pub(super) enum Hit {
    Contact { point: V, velocity: V },
    Miss,
    Budget,
}
#[derive(Clone, Copy)]
struct Sole {
    point: V,
    level: f32,
    owner: Option<(usize, usize)>,
}
pub(super) struct Surface {
    config: Config,
    vertices: Vec<Vertex>,
    groups: Vec<Group>,
    samples: Vec<u32>,
    joints: Vec<usize>,
    inverse: Vec<Matrix>,
    palette: Vec<Matrix>,
    previous: Vec<Matrix>,
    offset: V,
    previous_offset: V,
    epoch: u64,
    cache: RefCell<Vec<Cache>>,
    counts: Cell<Counts>,
    correction: f32,
    min_correction: f32,
    max_correction: f32,
    min_gap: f32,
    max_penetration: f32,
    grounded_samples: usize,
    peak_grounded: usize,
    loads: Vec<(usize, usize, f64)>,
    direct_ground_share: f64,
    contact_origin: Option<V>,
    triangles: usize,
}
fn overlap(a: Bounds, b: Bounds) -> bool {
    (0..3).all(|i| a.min[i] <= b.max[i] + EPS && b.min[i] <= a.max[i] + EPS)
}
fn translated(mut b: Bounds, d: V) -> Bounds {
    for (i, x) in d.into_iter().enumerate() {
        b.min[i] += x;
        b.max[i] += x;
    }
    b
}
fn plus(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] + b[i])
}
fn lerp(a: V, b: V, t: f32) -> V {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}
fn deformed(v: &Vertex, palette: &[Matrix]) -> V {
    let mut p = [0.; 3];
    for (&id, &weight) in v.ids.iter().zip(&v.weights) {
        if weight > 0. {
            let x = transform(&palette[id as usize], v.p);
            for i in 0..3 {
                p[i] += x[i] * weight;
            }
        }
    }
    p
}
// Clip the real triangular skin polygon against all six query planes. The
// returned point is on the skin triangle and within the expanded query box.
fn triangle_box(tri: [V; 3], b: Bounds) -> Option<V> {
    let mut t = empty();
    for p in tri {
        grow(&mut t, p);
    }
    if !overlap(t, b) {
        return None;
    }
    let mut a = [[0.; 3]; 12];
    let mut next = [[0.; 3]; 12];
    a[..3].copy_from_slice(&tri);
    let mut n = 3;
    for axis in 0..3 {
        for high in [false, true] {
            let plane = if high {
                b.max[axis] + EPS
            } else {
                b.min[axis] - EPS
            };
            let distance = |p: V| {
                if high {
                    plane - p[axis]
                } else {
                    p[axis] - plane
                }
            };
            let mut m = 0;
            let mut prev = a[n - 1];
            let mut d0 = distance(prev);
            for &cur in &a[..n] {
                let d1 = distance(cur);
                if (d0 < 0. && d1 > 0.) || (d0 > 0. && d1 < 0.) {
                    next[m] = lerp(prev, cur, d0 / (d0 - d1));
                    m += 1;
                }
                if d1 >= 0. {
                    next[m] = cur;
                    m += 1;
                }
                prev = cur;
                d0 = d1;
            }
            if m == 0 {
                return None;
            }
            a[..m].copy_from_slice(&next[..m]);
            n = m;
        }
    }
    Some(std::array::from_fn(|i| {
        a[..n].iter().map(|p| p[i]).sum::<f32>() / n as f32
    }))
}
impl Surface {
    pub(super) fn new(
        cfg: &Config,
        model: &Model,
        rest: &[Matrix],
    ) -> Result<Self, Box<dyn Error>> {
        let sk = model.skin.as_ref().ok_or("surface requires skin")?;
        if cfg.support_bones.is_empty()
            || cfg.support_bones.len() > 24
            || !(0.005..=0.25).contains(&cfg.clearance_m)
            || !(0.1..=3.).contains(&cfg.max_step_m)
            || !(0.1..=8.).contains(&cfg.max_adjust_m)
            || !(0.5..=24.).contains(&cfg.settle_mps)
            || !(256..=32_768).contains(&cfg.triangle_budget)
            || sk.joints.len() > 64
        {
            return Err("invalid skin contact budget".into());
        }
        let mut support = BTreeSet::new();
        for label in &cfg.support_bones {
            let id = sk
                .joints
                .iter()
                .position(|&j| model.nodes[j].name == *label)
                .ok_or("skin contact support bone not found")?;
            if !support.insert(id) {
                return Err("duplicate support bone".into());
            }
        }
        let vertices: Vec<_> = model
            .vertices
            .iter()
            .zip(&sk.influences)
            .map(|(v, (ids, w))| {
                let sum = w.iter().sum::<f32>();
                Vertex {
                    p: [v[0], v[1], v[2]],
                    ids: *ids,
                    weights: w.map(|x| x / sum),
                }
            })
            .collect();
        let palette: Vec<_> = sk
            .joints
            .iter()
            .zip(&sk.inverse_bind)
            .map(|(&j, m)| multiply(&rest[j], m))
            .collect();
        let mut by_mask: BTreeMap<u64, Vec<[u32; 3]>> = BTreeMap::new();
        for t in model.indices.as_chunks::<3>().0 {
            let mut mask = 0u64;
            for &id in t {
                let v = &vertices[id as usize];
                for (&j, &w) in v.ids.iter().zip(&v.weights) {
                    if w > 0. {
                        mask |= 1u64 << j;
                    }
                }
            }
            if mask == 0 {
                return Err("unweighted skin triangle".into());
            }
            by_mask.entry(mask).or_default().push([t[0], t[1], t[2]]);
        }
        if by_mask.len() > 4096 || model.indices.len() / 3 > 250_000 {
            return Err("skin surface group or triangle budget exceeded".into());
        }
        let mut groups = Vec::with_capacity(by_mask.len());
        for (_mask, triangles) in by_mask {
            let mut extents = vec![empty(); sk.joints.len()];
            for &i in triangles.iter().flatten() {
                let v = &vertices[i as usize];
                for (&j, &w) in v.ids.iter().zip(&v.weights) {
                    if w > 0. {
                        grow(&mut extents[j as usize], v.p);
                    }
                }
            }
            let local = extents
                .into_iter()
                .enumerate()
                .filter(|(_, b)| b.min[0].is_finite())
                .collect();
            groups.push(Group {
                triangles,
                local,
                bounds: empty(),
            });
        }
        // Keep low parts of declared feet, toes or contact claws. Deduplicate
        // actual bind vertices by a small spatial cell; never substitute boxes.
        let mut low = vec![f32::INFINITY; sk.joints.len()];
        let mut candidates = Vec::new();
        for (i, v) in vertices.iter().enumerate() {
            let best = v
                .weights
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.total_cmp(b.1))
                .unwrap()
                .0;
            let j = v.ids[best] as usize;
            if support.contains(&j) {
                let p = deformed(v, &palette);
                low[j] = low[j].min(p[1]);
                candidates.push((i as u32, j, p));
            }
        }
        let mut cells = BTreeSet::new();
        let mut samples = Vec::new();
        for (i, j, p) in candidates {
            if p[1] <= low[j] + 0.32
                && cells.insert((
                    j,
                    (p[0] * 10.).round() as i32,
                    (p[1] * 10.).round() as i32,
                    (p[2] * 10.).round() as i32,
                ))
            {
                samples.push(i);
            }
        }
        if samples.is_empty() {
            return Err("no weighted sole points".into());
        }
        if samples.len() > MAX_SOLES {
            let n = samples.len();
            samples = (0..MAX_SOLES).map(|i| samples[i * n / MAX_SOLES]).collect();
        }
        let cache = RefCell::new(vec![
            Cache {
                epoch: 0,
                p: [0.; 3]
            };
            vertices.len()
        ]);
        Ok(Self {
            config: cfg.clone(),
            vertices,
            groups,
            samples,
            joints: sk.joints.clone(),
            inverse: sk.inverse_bind.clone(),
            palette: palette.clone(),
            previous: palette,
            offset: [0.; 3],
            previous_offset: [0.; 3],
            epoch: 0,
            cache,
            counts: Cell::new(Counts::default()),
            correction: 0.,
            min_correction: 0.,
            max_correction: 0.,
            min_gap: 0.,
            max_penetration: 0.,
            grounded_samples: 0,
            peak_grounded: 0,
            loads: Vec::new(),
            direct_ground_share: 0.,
            contact_origin: None,
            triangles: model.indices.len() / 3,
        })
    }
    pub(super) fn prepare(&mut self, pose: &[Matrix], offset: V) {
        self.previous.clone_from(&self.palette);
        self.previous_offset = self.offset;
        for (i, (&j, m)) in self.joints.iter().zip(&self.inverse).enumerate() {
            self.palette[i] = multiply(&pose[j], m);
        }
        self.offset = offset;
        self.epoch += 1;
        for g in &mut self.groups {
            g.bounds = empty();
            for (j, b) in &g.local {
                union(&mut g.bounds, transformed(*b, &self.palette[*j], offset));
            }
        }
    }
    fn local_cached(&self, id: u32, cache: &mut [Cache], counts: &mut Counts) -> V {
        let c = &mut cache[id as usize];
        if c.epoch != self.epoch {
            c.epoch = self.epoch;
            c.p = deformed(&self.vertices[id as usize], &self.palette);
            counts.vertices += 1;
        }
        c.p
    }
    pub(super) fn hit(&self, b: Bounds) -> Hit {
        self.hit_with(b, |_, point| Some(point))
    }
    fn hit_with(&self, b: Bounds, narrow: impl Fn([V; 3], V) -> Option<V>) -> Hit {
        let mut counts = self.counts.get();
        counts.queries += 1;
        let mut cache = self.cache.borrow_mut();
        let mut tested = 0;
        for g in &self.groups {
            if !overlap(g.bounds, b) {
                continue;
            }
            counts.groups += 1;
            for &tri in &g.triangles {
                if tested >= self.config.triangle_budget {
                    counts.budget += 1;
                    self.counts.set(counts);
                    return Hit::Budget;
                }
                tested += 1;
                counts.triangles += 1;
                let p =
                    tri.map(|id| plus(self.local_cached(id, &mut cache, &mut counts), self.offset));
                let Some(broad_point) = triangle_box(p, b) else {
                    continue;
                };
                let Some(point) = narrow(p, broad_point) else {
                    continue;
                };
                let prev = tri.map(|id| {
                    plus(
                        deformed(&self.vertices[id as usize], &self.previous),
                        self.previous_offset,
                    )
                });
                let velocity = std::array::from_fn(|i| {
                    (0..3).map(|j| p[j][i] - prev[j][i]).sum::<f32>() * super::super::STEP_HZ as f32
                        / 3.
                });
                counts.hits += 1;
                self.counts.set(counts);
                return Hit::Contact { point, velocity };
            }
        }
        counts.misses += 1;
        self.counts.set(counts);
        Hit::Miss
    }
    /// Top surface at a sole point. Dynamic pieces may support an animal, but
    /// tall walls do not become stairs. Terrain height is always the fallback.
    fn support_at(
        &self,
        w: &World,
        point: V,
        ground: impl Fn([f32; 2]) -> Option<f32>,
    ) -> Option<(f32, Option<(usize, usize)>)> {
        let base = ground([point[0], point[2]])?;
        if !base.is_finite() {
            return None;
        }
        let mut level = base;
        let mut owner = None;
        for (bi, b) in w.buildings.iter().enumerate() {
            for piece in b.body.pieces() {
                let Some(bounds) = b.body.collider_bounds(piece.id) else {
                    continue;
                };
                if bounds.max[1] < level
                    || bounds.max[1] > base + self.config.max_step_m
                    || !(bounds.min[0]..=bounds.max[0]).contains(&point[0])
                    || !(bounds.min[2]..=bounds.max[2]).contains(&point[2])
                {
                    continue;
                }
                let eye = [point[0], bounds.max[1] + 0.01, point[2]];
                let Some(t) =
                    b.body
                        .raycast_collider(piece.id, eye, [0., -1., 0.], eye[1] - base + 0.01)
                else {
                    continue;
                };
                let h = eye[1] - t;
                if h > level + EPS {
                    level = h;
                    owner = Some((bi, piece.id));
                }
            }
        }
        Some((level, owner))
    }
    pub(super) fn fit(&mut self, w: &World, ground: impl Fn([f32; 2]) -> Option<f32>) -> f32 {
        let mut cache = self.cache.borrow_mut();
        let mut counts = self.counts.get();
        let mut soles = Vec::with_capacity(self.samples.len());
        for &id in &self.samples {
            let point = plus(self.local_cached(id, &mut cache, &mut counts), self.offset);
            if let Some((level, owner)) = self.support_at(w, point, &ground) {
                soles.push(Sole {
                    point,
                    level,
                    owner,
                });
            }
        }
        drop(cache);
        self.counts.set(counts);
        let target = soles
            .iter()
            .map(|s| s.level + self.config.clearance_m - s.point[1])
            .fold(f32::NEG_INFINITY, f32::max);
        if target.is_finite() {
            let target = target.clamp(-self.config.max_adjust_m, self.config.max_adjust_m);
            self.correction =
                target.max(self.correction - self.config.settle_mps / super::super::STEP_HZ as f32);
        }
        let shift = [0., self.correction, 0.];
        self.offset = plus(self.offset, shift);
        for g in &mut self.groups {
            g.bounds = translated(g.bounds, shift);
        }
        self.min_correction = self.min_correction.min(self.correction);
        self.max_correction = self.max_correction.max(self.correction);
        self.min_gap = soles
            .iter()
            .map(|s| s.point[1] + self.correction - s.level)
            .fold(f32::INFINITY, f32::min);
        if !self.min_gap.is_finite() {
            self.min_gap = 0.;
        }
        self.max_penetration = self.max_penetration.max((-self.min_gap).max(0.));
        let mut owners = BTreeMap::<(usize, usize), usize>::new();
        self.grounded_samples = 0;
        self.contact_origin = None;
        let mut ground_count = 0;
        let mut best = f32::INFINITY;
        for s in soles {
            let gap = s.point[1] + self.correction - s.level;
            if gap < self.config.clearance_m + 0.16 && gap >= -0.10 {
                self.grounded_samples += 1;
                if let Some(owner) = s.owner {
                    *owners.entry(owner).or_default() += 1;
                    if gap < best {
                        best = gap;
                        self.contact_origin = Some([s.point[0], s.level, s.point[2]]);
                    }
                } else {
                    ground_count += 1;
                }
            }
        }
        self.peak_grounded = self.peak_grounded.max(self.grounded_samples);
        let total = self.grounded_samples.max(1) as f64;
        self.direct_ground_share = ground_count as f64 / total;
        self.loads = owners
            .into_iter()
            .map(|((b, id), n)| (b, id, n as f64 / total))
            .collect();
        self.correction
    }
    pub(super) fn loads(&self) -> &[(usize, usize, f64)] {
        &self.loads
    }
    pub(super) fn origin(&self) -> Option<V> {
        self.contact_origin
    }
    /// Independent audit at the current pose. Compare a sample of full skin
    /// vertices against the collision calculation and query solid/empty parts
    /// of the broad envelopes. Keep the physics counters unchanged.
    pub(super) fn audit(&self, render: &[[f32; 6]]) -> serde_json::Value {
        let before = self.counts.get();
        let mut max_error = 0.0_f32;
        for i in (0..render.len()).step_by((render.len() / 128).max(1)) {
            let v = render[i];
            let p = deformed(&self.vertices[i], &self.palette);
            max_error = max_error.max(super::super::distance([v[0], v[1], v[2]], p));
        }
        let mut confirmed = 0;
        let mut rejected = 0;
        let mut unknown = 0;
        for g in &self.groups {
            if confirmed < 8 {
                let tri = g.triangles[0].map(|id| {
                    plus(
                        deformed(&self.vertices[id as usize], &self.palette),
                        self.offset,
                    )
                });
                let point =
                    std::array::from_fn(|axis| tri.iter().map(|p| p[axis]).sum::<f32>() / 3.);
                match self.hit(Bounds::from_center(point, [0.035; 3])) {
                    Hit::Contact { .. } => confirmed += 1,
                    Hit::Budget => unknown += 1,
                    Hit::Miss => {}
                }
            }
            if rejected < 8 {
                for mask in 0..8 {
                    let center = std::array::from_fn(|i| {
                        if mask & (1 << i) == 0 {
                            g.bounds.min[i] + 0.03
                        } else {
                            g.bounds.max[i] - 0.03
                        }
                    });
                    let box_ = Bounds::from_center(center, [0.025; 3]);
                    if !overlap(g.bounds, box_) {
                        continue;
                    }
                    match self.hit(box_) {
                        Hit::Miss => rejected += 1,
                        Hit::Budget => unknown += 1,
                        Hit::Contact { .. } => {}
                    }
                    if rejected >= 8 {
                        break;
                    }
                }
            }
            if confirmed >= 8 && rejected >= 8 {
                break;
            }
        }
        self.counts.set(before);
        serde_json::json!({"render_vertex_max_error_m":max_error,"confirmed_surface_probes":confirmed,"empty_envelope_probes_rejected":rejected,"unknown":unknown})
    }
    pub(super) fn report(&self) -> serde_json::Value {
        let c = self.counts.get();
        serde_json::json!({"triangles":self.triangles,"groups":self.groups.len(),"sole_samples":self.samples.len(),
            "queries":c.queries,"groups_tested":c.groups,"triangles_tested":c.triangles,"vertices_deformed":c.vertices,
            "hits":c.hits,"misses":c.misses,"budget_exhausted":c.budget,"root_adjust_m":self.correction,
            "min_adjust_m":self.min_correction,"max_adjust_m":self.max_correction,"min_skin_gap_m":self.min_gap,
            "max_penetration_m":self.max_penetration,"grounded_samples":self.grounded_samples,"peak_grounded_samples":self.peak_grounded,
            "ground_load_fraction":self.direct_ground_share,"structure_load_fraction":self.loads.iter().map(|x|x.2).sum::<f64>()})
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn triangle_clipping_rejects_empty_aabb_corner() {
        let tri = [[0., 0., 0.], [4., 0., 0.], [0., 4., 0.]];
        let void = Bounds::from_center([3.5, 3.5, 0.], [0.2; 3]);
        assert!(triangle_box(tri, void).is_none());
        let solid = Bounds::from_center([1., 1., 0.], [0.2; 3]);
        let p = triangle_box(tri, solid).unwrap();
        assert!(p[0] >= 0.79 && p[0] <= 1.21 && p[1] >= 0.79 && p[1] <= 1.21 && p[2] == 0.);
    }
    #[test]
    fn tilted_triangle_intersects_a_box_without_vertex_inside() {
        let tri = [[-3., -1., -1.], [3., -1., 1.], [0., 3., 0.]];
        let b = Bounds::from_center([0.; 3], [0.15; 3]);
        assert!(triangle_box(tri, b).is_some());
    }
}

impl super::Kaiju {
    pub(super) fn step_surface(&mut self, w: &mut World, ground: impl Fn([f32; 2]) -> Option<f32>) {
        let surface = self.surface.as_mut().expect("surface mode");
        surface.prepare(self.animator.pose(), self.offset);
        let correction = surface.fit(w, &ground);
        self.offset[1] += correction;
        let shift = [0., correction, 0.];
        self.combined = translated(self.combined, shift);
        for p in &mut self.proxies {
            p.now = translated(p.now, shift);
        }
        let mut next = std::collections::HashSet::new();
        let mut next_rubble = std::collections::HashSet::new();
        for b in &mut w.buildings {
            let mut best: Option<(f32, usize, V)> = None;
            let pieces: Vec<_> = b.body.pieces().map(|p| (p.id, p.dynamic)).collect();
            for (id, dynamic) in pieces {
                let Some(bounds) = b.body.collider_bounds(id) else {
                    continue;
                };
                if !overlap(self.combined, bounds) {
                    continue;
                }
                let Hit::Contact { point, velocity } = surface.hit_with(bounds, |triangle, _| {
                    b.body.triangle_contact_rigid(id, triangle)
                }) else {
                    continue;
                };
                let speed = super::super::distance(velocity, [0.; 3]);
                self.max_speed = self.max_speed.max(speed);
                let pair = (b.id, id);
                if dynamic {
                    next_rubble.insert(pair);
                    if self.rubble.contains(&pair) || self.frames <= 1 || speed < 0.015 {
                        continue;
                    }
                    if let Some(impulse) = plusd_destruction::Impulse::new(
                        velocity,
                        (self.spec.mass_tonnes as f32 * speed / 100.).clamp(0.01, 4000.),
                    ) && b.body.push_rigid_at(id, point, impulse)
                    {
                        w.debris_pushes += 1;
                    }
                } else {
                    next.insert(pair);
                    if self.contacts.contains(&pair) || self.frames <= 1 || speed < 0.015 {
                        continue;
                    }
                    let energy = (0.5 * (self.spec.mass_tonnes as f32 / 100.) * speed * speed
                        / 100.)
                        .clamp(0., 8.);
                    if energy >= 0.05 && best.is_none_or(|e| energy > e.0) {
                        best = Some((energy, id, point));
                    }
                }
            }
            if let Some((energy, id, point)) = best {
                self.total_contacts += 1;
                w.total_contacts += 1;
                if b.body.support_probe().is_some() {
                    b.body.support_contact(id, energy);
                } else {
                    let result = b.body.fracture(point, energy);
                    if let Some(cue) = result.cue {
                        self.impacts += 1;
                        w.total_fractures += 1;
                        if w.events.len() == super::MAX_EVENTS {
                            w.events.pop_front();
                        }
                        w.events.push_back(super::Event {
                            tick: w.tick,
                            actor: Some(self.spec.id),
                            cause: "skin_contact",
                            structure: b.id,
                            point: cue.point,
                            debris: cue.debris,
                            strength: cue.strength,
                            detached: result.detached,
                        });
                    }
                }
            }
        }
        self.contacts = next;
        self.rubble = next_rubble;
        self.has_motion |= self
            .proxies
            .iter()
            .any(|p| super::super::distance(p.prev.center(), p.now.center()) > 0.001);
        self.current_load = 0.;
        self.contact_point = None;
        let total = super::force(self.spec.mass_tonnes, self.spec.support_fraction);
        self.max_force = self.max_force.max(total);
        for (bi, b) in w.buildings.iter_mut().enumerate() {
            if b.body.support_probe().is_none() {
                continue;
            }
            let count = b.body.pieces().len();
            for id in 0..count {
                let share = surface
                    .loads()
                    .iter()
                    .find(|p| p.0 == bi && p.1 == id)
                    .map_or(0., |p| p.2);
                let f = total * share;
                if b.body.set_support_force(id, f) {
                    self.current_load += f;
                }
            }
        }
        self.peak_weight = self.peak_weight.max(self.current_load);
        if self.current_load > 0. {
            self.contact_point = surface.origin();
        }
    }
}
