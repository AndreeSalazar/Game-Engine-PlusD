//! Opt-in 3D convex rigid bodies. Outer 120 Hz tick; bounded collision substeps.
//! SAT uses face normals and edge crosses, a small projected manifold and
//! sequential Coulomb impulses. Terrain is sampled height, not triangle CCD.
use super::rigid_hull::{
    self as math, IDENTITY, Q, RigidHull, V, X, Y, add, advance, cap, cross, dot, rotate, scale,
    sub, unit,
};
use super::rubble_role::RetiredRole;
use super::{
    Body, Bounds, CookedPiece, DT, MAX_PIECES, Material, SleepSupport, StepStats, Structure,
};

const SKIN: f32 = 0.0032;
const SLOP: f32 = 0.00085;
const SLEEP_STEPS: u8 = 46;
const WAKE_SPEED: f32 = 0.64;

#[derive(Default)]
struct Shape {
    vertices: Vec<V>,
    axes: Vec<V>,
    edges: Vec<V>,
    bound: Option<Bounds>,
    key: Option<(V, Q)>,
}
impl Shape {
    fn refresh(&mut self, hull: &RigidHull, pivot: V, q: Q) {
        if self.key == Some((pivot, q)) {
            return;
        }
        self.key = Some((pivot, q));
        self.vertices.clear();
        self.axes.clear();
        self.edges.clear();
        self.vertices
            .extend(hull.vertices.iter().map(|&p| add(pivot, rotate(q, p))));
        self.axes.extend(hull.axes.iter().map(|&p| rotate(q, p)));
        self.edges.extend(hull.edges.iter().map(|&p| rotate(q, p)));
        self.bound = Some(math::bounds(self.vertices.iter().copied()));
    }
}

pub(super) struct RigidState {
    pub(super) hulls: Vec<RigidHull>,
    split: Vec<bool>,
    shapes: Vec<Shape>,
}
impl RigidState {
    fn new(bodies: &[Body]) -> Self {
        Self {
            hulls: bodies
                .iter()
                .map(|b| RigidHull::cuboid(b.piece.original))
                .collect(),
            split: vec![false; bodies.len()],
            shapes: bodies.iter().map(|_| Shape::default()).collect(),
        }
    }
}

fn pivot(b: &Body) -> V {
    add(b.piece.original.center(), b.piece.translation)
}
fn com(b: &Body, h: &RigidHull) -> V {
    add(pivot(b), rotate(b.orientation, h.center))
}
fn awake(b: &Body) -> bool {
    b.piece.dynamic && b.sleep_on.is_none()
}
fn stable(b: &Body) -> bool {
    !awake(b)
}
pub(super) fn physical_bounds(b: &Body, h: &RigidHull) -> Bounds {
    let center = pivot(b);
    math::bounds(
        h.vertices
            .iter()
            .map(|&p| add(center, rotate(b.orientation, p))),
    )
}
fn aabb_near(a: Bounds, b: Bounds) -> bool {
    (0..3).all(|i| a.min[i] <= b.max[i] + SKIN && b.min[i] <= a.max[i] + SKIN)
}
fn projection(v: &[V], n: V) -> (f32, f32) {
    v.iter()
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), &v| {
            let d = dot(v, n);
            (a.min(d), b.max(d))
        })
}
fn sat(a: &Shape, b: &Shape) -> Option<(V, f32)> {
    if !aabb_near(a.bound?, b.bound?) {
        return None;
    }
    let mut best = (Y, f32::INFINITY);
    let mut axis = |n: V| {
        let (amin, amax) = projection(&a.vertices, n);
        let (bmin, bmax) = projection(&b.vertices, n);
        let forward = amax - bmin;
        let back = bmax - amin;
        let (n, depth) = if forward <= back {
            (n, forward)
        } else {
            (scale(n, -1.0), back)
        };
        if depth < best.1 {
            best = (n, depth);
        }
        depth >= -SKIN
    };
    for &n in a.axes.iter().chain(&b.axes) {
        if !axis(n) {
            return None;
        }
    }
    for &x in &a.edges {
        for &y in &b.edges {
            let Some(n) = unit(cross(x, y)) else {
                continue;
            };
            if a.axes
                .iter()
                .chain(&b.axes)
                .any(|&q| dot(q, n).abs() > 0.999995)
            {
                continue;
            }
            if !axis(n) {
                return None;
            }
        }
    }
    Some(best)
}

type V2 = [f32; 2];
fn left(a: V2, b: V2, p: V2) -> f32 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}
fn outline(mut x: Vec<V2>) -> Vec<V2> {
    x.sort_unstable_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    x.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-5 && (a[1] - b[1]).abs() < 1e-5);
    if x.len() < 3 {
        return x;
    }
    let mut h = Vec::with_capacity(x.len());
    for &v in &x {
        while h.len() >= 2 && left(h[h.len() - 2], h[h.len() - 1], v) <= 1e-8 {
            h.pop();
        }
        h.push(v);
    }
    let k = h.len() - 1;
    for &v in x[..x.len() - 1].iter().rev() {
        while h.len() >= k + 2 && left(h[h.len() - 2], h[h.len() - 1], v) <= 1e-8 {
            h.pop();
        }
        h.push(v);
    }
    h.pop();
    h
}
fn intersect(mut p: Vec<V2>, q: &[V2]) -> Vec<V2> {
    for (i, &a) in q.iter().enumerate() {
        let b = q[(i + 1) % q.len()];
        let input = std::mem::take(&mut p);
        let Some(&mut_last) = input.last() else {
            break;
        };
        let mut from = mut_last;
        let mut d = left(a, b, from);
        for to in input {
            let e = left(a, b, to);
            if (d >= 0.0) != (e >= 0.0) {
                let s = d / (d - e);
                p.push([
                    from[0] + (to[0] - from[0]) * s,
                    from[1] + (to[1] - from[1]) * s,
                ]);
            }
            if e >= 0.0 {
                p.push(to);
            }
            from = to;
            d = e;
        }
    }
    p
}
fn centroid(p: &[V2]) -> V2 {
    let n = p.len().max(1) as f32;
    [
        p.iter().map(|v| v[0]).sum::<f32>() / n,
        p.iter().map(|v| v[1]).sum::<f32>() / n,
    ]
}
fn xy(a: &Shape, b: &Shape, n: V) -> Vec<V> {
    let u = unit(cross(n, if n[0].abs() < 0.84 { X } else { Y })).unwrap_or(X);
    let v = cross(n, u);
    let a_max = projection(&a.vertices, n).1;
    let b_min = projection(&b.vertices, n).0;
    let to2 = |p: V| [dot(p, u), dot(p, v)];
    let ax = outline(
        a.vertices
            .iter()
            .copied()
            .filter(|&p| a_max - dot(p, n) < 0.0019)
            .map(to2)
            .collect(),
    );
    let bx = outline(
        b.vertices
            .iter()
            .copied()
            .filter(|&p| dot(p, n) - b_min < 0.0019)
            .map(to2)
            .collect(),
    );
    let amid = centroid(&ax);
    let bmid = centroid(&bx);
    let polygon = if bx.len() >= 3 {
        intersect(ax, &bx)
    } else if ax.len() >= 3 {
        intersect(bx, &ax)
    } else {
        Vec::new()
    };

    let mix = |a: V2, b: V2| [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
    let surface = scale(n, (a_max + b_min) * 0.5);
    let world = |p: V2| add(surface, add(scale(u, p[0]), scale(v, p[1])));
    if polygon.is_empty() {
        return vec![world(mix(amid, bmid))];
    }
    if polygon.len() == 1 {
        return vec![world(polygon[0])];
    }

    let mid = centroid(&polygon);
    let mut out = Vec::<V>::with_capacity(4);
    for [sx, sy] in [[1.0, 0.7], [-0.7, 1.0], [-1.0, -0.7], [0.7, -1.0]] {
        let &p = polygon
            .iter()
            .max_by(|a, b| (a[0] * sx + a[1] * sy).total_cmp(&(b[0] * sx + b[1] * sy)))
            .unwrap_or(&mid);
        let p = world(mix(p, mid));
        if out.iter().all(|&o| dot(sub(o, p), sub(o, p)) > 1e-8) {
            out.push(p);
        }
    }
    out
}

#[derive(Clone, Copy)]
struct PointContact {
    p: V,
    n: V,
    depth: f32,
    normal: f32,
    tangent: V,
    bounce: f32,
}
impl PointContact {
    fn new(p: V, n: V, depth: f32) -> Self {
        Self {
            p,
            n,
            depth,
            normal: 0.0,
            tangent: [0.0; 3],
            bounce: 0.0,
        }
    }
}

#[derive(Clone, Copy)]
enum ContactWith {
    Body(usize),
    Ground,
    Static,
}
struct Contact {
    a: usize,
    b: ContactWith,
    points: Vec<PointContact>,
    friction: f32,
    restitution: f32,
}
fn coefficients(m: Material) -> (f32, f32) {
    match m {
        Material::Masonry => (0.77, 0.11),
        Material::Stone => (0.81, 0.09),
        Material::Timber => (0.58, 0.22),
        Material::Steel => (0.54, 0.18),
    }
}

fn floor_normal(p: V, floor: f32, ground: &impl Fn([f32; 2]) -> Option<f32>) -> V {
    let probe = |x, z| {
        ground([p[0] + x, p[2] + z])
            .filter(|h| h.is_finite())
            .unwrap_or(floor)
    };
    unit([
        ((probe(0.08, 0.0) - probe(-0.08, 0.0)) / 0.16).clamp(-2.0, 2.0),
        -1.0,
        ((probe(0.0, 0.08) - probe(0.0, -0.08)) / 0.16).clamp(-2.0, 2.0),
    ])
    .unwrap_or(scale(Y, -1.0))
}
fn ground_points(a: &Shape, ground: &impl Fn([f32; 2]) -> Option<f32>) -> Vec<PointContact> {
    let mut result = Vec::with_capacity(4);

    let mut samples = Vec::new();
    for &p in &a.vertices {
        let Some(y) = ground([p[0], p[2]]).filter(|f| f.is_finite()) else {
            continue;
        };
        if p[1] <= y + SKIN {
            samples.push((p, y));
        }
    }
    samples.sort_unstable_by(|(a, ha), (b, hb)| (hb - b[1]).total_cmp(&(ha - a[1])));
    // Choose spread-out support points; nearby clipped triangles do not drown
    // the actual support polygon in duplicates.
    for (p, y) in samples {
        if result
            .iter()
            .any(|c: &PointContact| dot(sub(c.p, p), sub(c.p, p)) < 0.0003)
        {
            continue;
        }
        let n = floor_normal(p, y, ground);
        result.push(PointContact::new(
            [p[0], 0.5 * (p[1] + y), p[2]],
            n,
            (y - p[1]) * (-n[1]),
        ));
        if result.len() == 4 {
            break;
        }
    }
    result
}
fn linear(state: &RigidState, b: &Body, i: usize, p: V) -> V {
    add(
        b.velocity,
        cross(b.angular, sub(p, com(b, &state.hulls[i]))),
    )
}
fn at(body: &[Body], state: &RigidState, i: Option<usize>, p: V) -> V {
    if let Some(i) = i {
        if awake(&body[i]) {
            linear(state, &body[i], i, p)
        } else {
            [0.0; 3]
        }
    } else {
        [0.0; 3]
    }
}
fn inv_mass(body: &[Body], i: Option<usize>, density: &[f32; MAX_PIECES]) -> f32 {
    i.filter(|&i| awake(&body[i])).map_or(0.0, |i| density[i])
}
fn response(
    body: &[Body],
    state: &RigidState,
    i: Option<usize>,
    m: f32,
    p: V,
    direction: V,
) -> f32 {
    if let Some(i) = i.filter(|_| m > 0.0) {
        let b = &body[i];
        let h = &state.hulls[i];
        let arm = cross(sub(p, com(b, h)), direction);
        m + dot(arm, h.inertia_world(b.orientation, m, arm))
    } else {
        0.0
    }
}
fn apply(body: &mut [Body], state: &RigidState, i: Option<usize>, m: f32, p: V, imp: V) {
    if let Some(i) = i.filter(|_| m > 0.0) {
        let b = &mut body[i];
        let h = &state.hulls[i];
        let r = sub(p, com(b, h));
        b.velocity = cap(add(b.velocity, scale(imp, m)), 20.0);
        let ang = h.inertia_world(b.orientation, m, cross(r, imp));
        b.angular = cap(add(b.angular, ang), 20.0);
    }
}
fn solve(
    c: &mut Contact,
    bodies: &mut [Body],
    state: &RigidState,
    density: &[f32; MAX_PIECES],
    h: f32,
) {
    let a = Some(c.a);
    let b = match c.b {
        ContactWith::Body(j) => Some(j),
        _ => None,
    };
    let ma = inv_mass(bodies, a, density);
    let mb = inv_mass(bodies, b, density);
    if ma + mb <= 0.0 {
        return;
    }
    for point in &mut c.points {
        let n = point.n;
        let p = point.p;
        let mut rel = sub(at(bodies, state, b, p), at(bodies, state, a, p));
        let mut eff = response(bodies, state, a, ma, p, n) + response(bodies, state, b, mb, p, n);
        let depth = point.depth;
        let target = if depth < 0.0 {
            (depth / h).max(-1.0)
        } else {
            ((depth - SLOP) * 0.14 / h).clamp(0.0, 0.60)
        };
        let delta = (target + point.bounce - dot(rel, n)) / eff.max(1e-6);
        let updated = (point.normal + delta).max(0.0);
        let d = updated - point.normal;
        point.normal = updated;
        apply(bodies, state, a, ma, p, scale(n, -d));
        apply(bodies, state, b, mb, p, scale(n, d));
        rel = sub(at(bodies, state, b, p), at(bodies, state, a, p));
        let vt = sub(rel, scale(n, dot(rel, n)));
        if let Some(t) = unit(vt) {
            eff = response(bodies, state, a, ma, p, t) + response(bodies, state, b, mb, p, t);
            let next = cap(
                sub(point.tangent, scale(vt, eff.max(1e-6).recip())),
                c.friction * point.normal,
            );
            let delta = sub(next, point.tangent);
            point.tangent = next;
            apply(bodies, state, a, ma, p, scale(delta, -1.0));
            apply(bodies, state, b, mb, p, delta);
        }
    }
}
fn keep_contact(c: &Contact, bodies: &[Body], supports: &mut [Option<SleepSupport>; MAX_PIECES]) {
    for p in &c.points {
        if p.normal < 0.00001 || p.depth < -0.0015 {
            continue;
        }
        match c.b {
            ContactWith::Ground if p.n[1] < -0.55 => supports[c.a] = Some(SleepSupport::Terrain),
            ContactWith::Body(j) => {
                if p.n[1] < -0.55 && stable(&bodies[j]) && supports[c.a].is_none() {
                    supports[c.a] = Some(SleepSupport::Body(j));
                }
                if p.n[1] > 0.55 && stable(&bodies[c.a]) && supports[j].is_none() {
                    supports[j] = Some(SleepSupport::Body(c.a));
                }
            }
            _ => {}
        }
    }
}
fn prepare(c: &mut Contact, bodies: &mut [Body], state: &RigidState, density: &[f32; MAX_PIECES]) {
    let b = match c.b {
        ContactWith::Body(j) => Some(j),
        _ => None,
    };
    if let Some(j) = b {
        for p in &c.points {
            let speed = dot(
                sub(at(bodies, state, Some(c.a), p.p), at(bodies, state, b, p.p)),
                p.n,
            );
            for (i, k) in [(c.a, j), (j, c.a)] {
                // A lightweight splinter cannot easily wake a heavy block.
                let predicted = speed * density[i] / (density[i] + density[k]).max(1e-7);
                if bodies[i].retired.is_none()
                    && bodies[i].sleep_on.is_some()
                    && speed > WAKE_SPEED
                    && predicted > 0.20
                {
                    bodies[i].wake();
                }
            }
        }
    }
    for p in &mut c.points {
        let approach = dot(
            sub(at(bodies, state, Some(c.a), p.p), at(bodies, state, b, p.p)),
            p.n,
        );
        if approach > 1.0 {
            p.bounce = (approach - 0.4) * c.restitution;
        }
    }
}
fn correct(c: &Contact, bodies: &mut [Body], density: &[f32; MAX_PIECES]) {
    let Some(p) = c.points.iter().max_by(|a, b| a.depth.total_cmp(&b.depth)) else {
        return;
    };
    let a = c.a;
    let b = match c.b {
        ContactWith::Body(j) => Some(j),
        _ => None,
    };
    let ma = inv_mass(bodies, Some(a), density);
    let mb = inv_mass(bodies, b, density);
    if ma + mb <= 0.0 {
        return;
    }
    let v = scale(p.n, ((p.depth - SLOP) * 0.42).clamp(0.0, 0.024) / (ma + mb));
    bodies[a].piece.translation = sub(bodies[a].piece.translation, scale(v, ma));
    if let Some(j) = b {
        bodies[j].piece.translation = add(bodies[j].piece.translation, scale(v, mb));
    }
}

impl Structure {
    /// A free rectangular fragment with its final world pose already assigned.
    /// The caller uses the same rest bounds, translation and quaternion to draw it.
    pub fn free_rigid_block(
        bounds: Bounds,
        material: super::Material,
        profiles: super::Profiles,
        rotation_z: f32,
        vertical_m_s: f32,
        spin_rad_s: f32,
    ) -> Option<Self> {
        if !rotation_z.is_finite()
            || !(-24.0..=24.0).contains(&vertical_m_s)
            || !(-45.0..=45.0).contains(&spin_rad_s)
            || (0..3).any(|i| {
                !(-1.0e6..=1.0e6).contains(&bounds.min[i])
                    || !(-1.0e6..=1.0e6).contains(&bounds.max[i])
                    || !(0.02..=30.0).contains(&(bounds.max[i] - bounds.min[i]))
            })
        {
            return None;
        }
        let (sin, cos) = (0.5 * rotation_z).sin_cos();
        Some(
            Self {
                bodies: vec![super::Body {
                    piece: super::Piece {
                        id: 0,
                        original: bounds,
                        material,
                        free_prop: false,
                        tone: 0.5,
                        dynamic: true,
                        chipped: false,
                        translation: [0.0; 3],
                        roll: 0.0,
                    },
                    anchored: false,
                    volume: bounds.volume(),
                    velocity: [0.0, vertical_m_s, 0.0],
                    spin: 0.0,
                    orientation: [0.0, 0.0, sin, cos],
                    angular: [0.0, 0.0, spin_rad_s],
                    quiet: 0,
                    sleep_on: None,
                    retired: None,
                    hull: None,
                }],
                bonds: Vec::new(),
                profiles,
                allow_chips: false,
                impact_seed: None,
                tumble: false,
                rigid3: None,
                support: None,
            }
            .with_rigid3(),
        )
    }

    pub fn with_rigid3(mut self) -> Self {
        self.tumble = false;
        self.rigid3 = Some(RigidState::new(&self.bodies));
        self
    }

    pub fn set_rigid_hull(&mut self, id: usize, hull: RigidHull) -> bool {
        let Some((state, b)) = self.rigid3.as_mut().zip(self.bodies.get(id)) else {
            return false;
        };
        if !hull.fits(b.piece.original) || (hull.volume - b.volume).abs() > b.volume * 0.002 {
            return false;
        }
        state.hulls[id] = hull;
        state.shapes[id] = Shape::default();
        true
    }

    /// Exact convex-vs-box overlap after broad phase, using the same SAT as the
    /// rigid solver. Legacy structures keep their conservative bounds query.
    pub fn overlaps_box(&self, id: usize, query: Bounds) -> bool {
        let Some(bounds) = self.collider_bounds(id) else {
            return false;
        };
        if !bounds.overlaps(query) {
            return false;
        }
        let Some(state) = &self.rigid3 else {
            return true;
        };
        let b = &self.bodies[id];
        let mut a = Shape::default();
        let mut other = Shape::default();
        a.refresh(&state.hulls[id], pivot(b), b.orientation);
        other.refresh(&RigidHull::cuboid(query), query.center(), IDENTITY);
        sat(&a, &other).is_some_and(|(_, depth)| depth > 0.0004)
    }

    /// Apply a bounded off-centre impulse to an existing movable rigid fragment.
    /// Uses actual mass and inertia, never changes the fracture graph.
    pub fn push_rigid_at(&mut self, id: usize, point: V, impulse: super::Impulse) -> bool {
        let Some(state) = self.rigid3.as_ref() else {
            return false;
        };
        let Some(b) = self.bodies.get_mut(id) else {
            return false;
        };
        if !b.piece.dynamic || b.retired.is_some() || !point.iter().all(|v| v.is_finite()) {
            return false;
        }
        let mass = b.volume * self.profiles.for_material(b.piece.material).density;
        let Some(dv) = impulse.delta_velocity(mass) else {
            return false;
        };
        let hull = &state.hulls[id];
        let arm = cap(sub(point, com(b, hull)), hull.radius);
        let torque = cross(arm, scale(dv, mass));
        b.velocity = cap(add(b.velocity, dv), 18.0);
        b.angular = cap(
            add(
                b.angular,
                hull.inertia_world(b.orientation, mass.recip(), torque),
            ),
            14.0,
        );
        b.wake();
        true
    }

    /// Surface triangle vs the actual rotated convex body, not its AABB.
    pub fn triangle_contact_rigid(&self, id: usize, triangle: [V; 3]) -> Option<V> {
        let b = self.bodies.get(id)?;
        if b.retired == Some(RetiredRole::Visual) {
            return None;
        }
        let state = self.rigid3.as_ref()?;
        state
            .hulls
            .get(id)?
            .clip_triangle(pivot(b), b.orientation, triangle)
    }
    pub fn orientation_3d(&self, id: usize) -> Option<[f32; 4]> {
        self.rigid3.as_ref()?;
        Some(self.bodies.get(id)?.orientation)
    }

    pub fn volume_count(&self) -> usize {
        self.rigid3
            .as_ref()
            .map_or(0, |state| state.split.iter().filter(|v| **v).count())
    }

    pub(super) fn rigid_bounds(&self, id: usize) -> Option<Bounds> {
        let state = self.rigid3.as_ref()?;
        Some(physical_bounds(self.bodies.get(id)?, state.hulls.get(id)?))
    }

    pub fn raycast_collider(&self, id: usize, eye: V, dir: V, max: f32) -> Option<f32> {
        let body = self.bodies.get(id)?;
        if body.retired == Some(RetiredRole::Visual) {
            return None;
        }
        if let Some(state) = &self.rigid3 {
            state.hulls[id].ray(pivot(body), body.orientation, eye, dir, max)
        } else {
            super::prism::ray(body, eye, dir, max)
        }
    }

    /// Rest-space children inherit the parent's world-space orientation/pose.
    /// Axis-independent SAT rejects actual overlap even when AABBs overlap.
    pub fn split_volumes(
        &mut self,
        id: usize,
        parts: &[(CookedPiece, RigidHull)],
        impact: V,
        separation: f32,
    ) -> Option<Vec<usize>> {
        let state = self.rigid3.as_mut()?;
        let old = *self.bodies.get(id)?;
        if old.retired.is_some()
            || !old.piece.dynamic
            || !(2..=8).contains(&parts.len())
            || self.bodies.len() + parts.len() - 1 > MAX_PIECES
            || !impact.iter().all(|v| v.is_finite())
            || !(0.0..=2.0).contains(&separation)
        {
            return None;
        }
        let total = parts.iter().map(|(p, _)| p.volume).sum::<f32>();
        if !total.is_finite() || (total - old.volume).abs() > 0.0015 * old.volume {
            return None;
        }
        let parent = &state.hulls[id];
        let old_center = com(&old, parent);
        let old_rest = old.piece.original.center();
        let mut children = Vec::with_capacity(parts.len());
        let mut impulses = Vec::with_capacity(parts.len());
        let mut mean = [0.0; 3];
        let mut shapes = Vec::<Shape>::with_capacity(parts.len());
        let mut roots = Vec::with_capacity(parts.len());
        for (p, hull) in parts {
            if p.anchored
                || !p.volume.is_finite()
                || p.volume < old.volume * 0.02
                || !hull.fits(p.bounds)
                || (hull.volume - p.volume).abs() > p.volume * 0.002
                || hull
                    .vertices
                    .iter()
                    .any(|&v| !parent.contains(add(sub(p.bounds.center(), old_rest), v), 0.0015))
            {
                return None;
            }
            let id = if children.is_empty() {
                id
            } else {
                self.bodies.len() + children.len() - 1
            };
            let dc = sub(p.bounds.center(), old_rest);
            let mut b = old;
            b.piece.id = id;
            b.piece.original = p.bounds;
            b.piece.free_prop = false;
            b.piece.roll = 0.0;
            b.piece.translation = add(old.piece.translation, sub(rotate(old.orientation, dc), dc));
            b.volume = p.volume;
            b.hull = None;
            b.anchored = false;
            b.wake();
            let c = com(&b, hull);
            b.velocity = add(old.velocity, cross(old.angular, sub(c, old_center)));
            let dv = scale(unit(sub(c, impact)).unwrap_or(X), separation);
            mean = add(mean, scale(dv, p.volume / total));
            let mut shape = Shape::default();
            shape.refresh(hull, pivot(&b), b.orientation);
            if shapes
                .iter()
                .any(|s| sat(s, &shape).is_some_and(|(_, d)| d > 0.0013))
            {
                return None;
            }
            children.push(b);
            impulses.push(dv);
            shapes.push(shape);
            roots.push(id);
        }
        for (b, kick) in children.iter_mut().zip(impulses) {
            b.velocity = cap(add(b.velocity, sub(kick, mean)), 18.0);
        }
        self.bodies[id] = children[0];
        self.bodies.extend_from_slice(&children[1..]);
        for (slot, (_, hull)) in roots.iter().copied().zip(parts) {
            if slot == state.hulls.len() {
                state.hulls.push(hull.clone());
                state.split.push(true);
                state.shapes.push(Shape::default());
            } else {
                state.hulls[slot] = hull.clone();
                state.split[slot] = true;
                state.shapes[slot] = Shape::default();
            }
        }
        for b in &mut self.bonds {
            if b.a == id || b.b == id {
                b.intact = false;
            }
        }
        Some(roots)
    }

    pub(super) fn step_rigid(
        &mut self,
        ground: impl Fn([f32; 2]) -> Option<f32>,
        obstacles: &[Bounds],
    ) -> StepStats {
        let Some(mut state) = self.rigid3.take() else {
            return StepStats::default();
        };
        let mut stats = StepStats::default();
        let count = self.bodies.len();
        for i in 0..count {
            if let Some(SleepSupport::Body(j)) = self.bodies[i].sleep_on
                && (j >= count || !stable(&self.bodies[j]))
            {
                self.bodies[i].wake();
            }
        }
        stats.moving = self.bodies.iter().filter(|b| awake(b)).count();
        if stats.moving == 0 {
            self.rigid3 = Some(state);
            return stats;
        }
        let mut density = [0.0; MAX_PIECES];
        let mut travel = 0.0_f32;
        for (i, b) in self.bodies.iter().enumerate() {
            density[i] = 1.0 / (b.volume * self.profiles.for_material(b.piece.material).density);
            if awake(b) {
                let speed = dot(b.velocity, b.velocity).sqrt()
                    + dot(b.angular, b.angular).sqrt() * state.hulls[i].radius;
                travel = travel.max(speed * DT);
            }
        }
        let substeps = (travel / 0.075).ceil().clamp(1.0, 4.0) as usize;
        let h = DT / (substeps as f32);
        let mut blockers = Vec::with_capacity(obstacles.len());
        for &b in obstacles {
            if b.volume() <= 0.0 || !b.volume().is_finite() {
                continue;
            }
            let mut s = Shape::default();
            s.refresh(&RigidHull::cuboid(b), b.center(), IDENTITY);
            blockers.push(s);
        }
        let mut contacts = Vec::new();
        let mut support = [None; MAX_PIECES];
        for _ in 0..substeps {
            support.fill(None);
            for (i, b) in self.bodies.iter_mut().enumerate() {
                if b.retired == Some(RetiredRole::Visual) {
                    continue;
                }
                let hull = &state.hulls[i];
                if awake(b) {
                    b.velocity[1] = (b.velocity[1] - 9.81 * h).max(-18.0);
                    b.velocity = scale(b.velocity, 1.0 - 0.18 * h);
                    b.angular = scale(b.angular, 1.0 - 0.51 * h);
                    let rotated = advance(b.orientation, b.angular, h);
                    b.piece.translation = add(
                        b.piece.translation,
                        add(
                            scale(b.velocity, h),
                            sub(
                                rotate(b.orientation, hull.center),
                                rotate(rotated, hull.center),
                            ),
                        ),
                    );
                    b.orientation = rotated;
                }
                state.shapes[i].refresh(hull, pivot(b), b.orientation);
            }
            contacts.clear();
            for i in 0..count {
                if self.bodies[i].retired == Some(RetiredRole::Visual) {
                    continue;
                }
                let a = &state.shapes[i];
                let (f, r) = coefficients(self.bodies[i].piece.material);
                let live = awake(&self.bodies[i]);
                if live {
                    for static_b in &blockers {
                        if let Some((normal, depth)) = sat(a, static_b) {
                            contacts.push(Contact {
                                a: i,
                                b: ContactWith::Static,
                                friction: f,
                                restitution: r,
                                points: xy(a, static_b, normal)
                                    .into_iter()
                                    .map(|p| PointContact::new(p, normal, depth))
                                    .collect(),
                            });
                        }
                    }
                    let points = ground_points(a, &ground);
                    if !points.is_empty() {
                        contacts.push(Contact {
                            a: i,
                            b: ContactWith::Ground,
                            friction: f,
                            restitution: r,
                            points,
                        });
                    }
                }
                for j in i + 1..count {
                    if self.bodies[j].retired == Some(RetiredRole::Visual)
                        || !live && !awake(&self.bodies[j])
                    {
                        continue;
                    }
                    let b = &state.shapes[j];
                    if let Some((normal, depth)) = sat(a, b) {
                        let (other_f, other_r) = coefficients(self.bodies[j].piece.material);
                        contacts.push(Contact {
                            a: i,
                            b: ContactWith::Body(j),
                            friction: (f * other_f).sqrt(),
                            restitution: (r + other_r) * 0.5,
                            points: xy(a, b, normal)
                                .into_iter()
                                .map(|p| PointContact::new(p, normal, depth))
                                .collect(),
                        });
                    }
                }
            }
            for c in &mut contacts {
                prepare(c, &mut self.bodies, &state, &density);
            }
            for _ in 0..7 {
                for c in &mut contacts {
                    solve(c, &mut self.bodies, &state, &density, h);
                }
            }
            for c in &contacts {
                if c.points.iter().any(|p| p.normal > 0.00001) {
                    stats.contacts += 1;
                    if c.points.iter().any(|p| {
                        p.normal > 0.1
                            && dot(
                                cross(sub(p.p, com(&self.bodies[c.a], &state.hulls[c.a])), p.n),
                                cross(sub(p.p, com(&self.bodies[c.a], &state.hulls[c.a])), p.n),
                            ) > 1e-6
                    }) {
                        stats.angular_contacts += 1;
                    }
                    if matches!(c.b,ContactWith::Body(j) if self.bodies[c.a].piece.dynamic && self.bodies[j].piece.dynamic)
                    {
                        stats.transfers += 1;
                    }
                }
                correct(c, &mut self.bodies, &density);
                keep_contact(c, &self.bodies, &mut support);
            }
        }
        // Debounce resting supported configurations, keep all geometry live.
        for (i, b) in self.bodies.iter_mut().enumerate() {
            if !awake(b) {
                continue;
            }
            if let Some(s) = support[i] {
                b.velocity = scale(b.velocity, 0.972);
                b.angular = scale(b.angular, 0.91);
                if dot(b.velocity, b.velocity) < 0.010 && dot(b.angular, b.angular) < 0.050 {
                    b.quiet = b.quiet.saturating_add(1);
                    if b.quiet >= SLEEP_STEPS {
                        b.sleep_on = Some(s);
                        b.velocity = [0.0; 3];
                        b.angular = [0.0; 3];
                    }
                } else {
                    b.quiet = 0;
                }
            } else {
                b.quiet = 0;
            }
        }
        self.rigid3 = Some(state);
        stats
    }
}

pub(super) fn kick(b: &mut Body, point: V, energy: f32, hull: &RigidHull) {
    let center = com(b, hull);
    let arm = cap(sub(point, center), hull.radius);
    let away = unit(add(sub(center, point), [0.06, 0.28, -0.07])).unwrap_or(Y);
    let impulse = scale(add(away, [0.04, 0.42, 0.03]), energy * 0.48);
    let inv = inertia_kick(hull, b.orientation, cross(arm, impulse));
    b.angular = cap(add(b.angular, inv), 14.0);
}
fn inertia_kick(h: &RigidHull, q: Q, torque: V) -> V {
    h.inertia_world(q, 1.0, torque)
}

#[cfg(test)]
mod tests;
