//! Seeded fracture and fixed-step rigid bodies with box and convex prism proxies.
//! Renderer-independent: a piece has a stable ID, material, bounds and translation.
pub mod activation;
pub mod beam;
mod checkpoint;
pub use checkpoint::RigidCheckpoint;
mod geometry;
mod materials;
mod prism;
mod recipe;
mod rigid3;
mod rigid_hull;
pub mod rubble_role;
pub mod solid;
mod support;
mod tumble;
pub use support::{SupportFailure, SupportLinkProbe, SupportProbe};

pub use geometry::{Face, chipped_faces, clip_convex};
pub use materials::{Debris, Joint, Material, Profile, Profiles};
use plusd_physics::collision::{CONTACT_EPSILON as EPS, sweep_axis, terrain_support};
pub use plusd_physics::{Bounds, Impulse};
pub use prism::PrismHull;
pub use rigid_hull::RigidHull;

pub const MAX_PIECES: usize = 64;
pub const STEP_HZ: u32 = 120;
const DT: f32 = 1.0 / STEP_HZ as f32;
const LEGACY_SLEEP_TICKS: u8 = 30;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub id: usize,
    pub original: Bounds,
    pub material: Material,
    pub free_prop: bool,
    pub tone: f32,
    pub dynamic: bool,
    pub chipped: bool,
    pub translation: [f32; 3],
    pub roll: f32,
}

impl Piece {
    pub fn bounds(self) -> Bounds {
        tumble::bounds(self)
    }
}

#[derive(Clone, Copy)]
struct Body {
    piece: Piece,
    anchored: bool,
    volume: f32,
    velocity: [f32; 3],
    spin: f32,
    orientation: [f32; 4],
    angular: [f32; 3],
    quiet: u8,
    sleep_on: Option<SleepSupport>,
    retired: Option<rubble_role::RetiredRole>,
    hull: Option<PrismHull>,
}

impl Body {
    fn wake(&mut self) {
        self.quiet = 0;
        self.sleep_on = None;
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SleepSupport {
    Terrain,
    Body(usize),
}

#[derive(Clone, Copy)]
struct Bond {
    a: usize,
    b: usize,
    strength: f32,
    intact: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FractureCue {
    pub point: [f32; 3],
    pub debris: Debris,
    pub strength: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BreakReport {
    pub broken_bonds: usize,
    pub detached: usize,
    pub chipped: usize,
    pub cue: Option<FractureCue>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct StepStats {
    pub moving: usize,
    pub contacts: u32,
    pub angular_contacts: u32,
    pub transfers: u32,
    pub support_released: usize,
}

pub struct Structure {
    bodies: Vec<Body>,
    bonds: Vec<Bond>,
    profiles: Profiles,
    allow_chips: bool,
    impact_seed: Option<u32>,
    tumble: bool,
    rigid3: Option<rigid3::RigidState>,
    support: Option<support::Support>,
}

/// A prefractured piece with a conservative collision proxy and real mesh volume.
#[derive(Clone, Copy, Debug)]
pub struct CookedPiece {
    pub bounds: Bounds,
    pub volume: f32,
    pub anchored: bool,
}

impl Structure {
    /// Builds a small maintenance shelter with masonry rows, timber roof and a metal prop.
    pub fn shelter(seed: u32, origin: [f32; 3]) -> Option<Self> {
        Self::shelter_with_profiles(seed, origin, Profiles::default())
    }

    pub fn shelter_with_profiles(seed: u32, origin: [f32; 3], profiles: Profiles) -> Option<Self> {
        if origin.iter().any(|p| !(-1.0e6..=1.0e6).contains(p)) {
            return None;
        }
        Some(recipe::shelter(seed, origin, profiles))
    }

    /// Instantiate a validated cooked asset; the renderer owns its triangle data.
    pub fn from_cooked(
        parts: &[CookedPiece],
        links: &[[usize; 2]],
        material: Material,
        profiles: Profiles,
        origin: [f32; 3],
    ) -> Option<Self> {
        if !(2..=MAX_PIECES).contains(&parts.len())
            || links.len() > parts.len() * 8
            || !origin.iter().all(|v| (-1e6..=1e6).contains(v))
            || !parts.iter().any(|p| p.anchored)
        {
            return None;
        }
        let mut bodies = Vec::with_capacity(parts.len());
        for (id, part) in parts.iter().enumerate() {
            let bounds = part.bounds.translated(origin);
            if !(0..3).all(|i| {
                bounds.min[i].is_finite()
                    && bounds.max[i].is_finite()
                    && bounds.max[i] - bounds.min[i] > 0.002
            }) || !part.volume.is_finite()
                || part.volume <= 0.0
                || part.volume > part.bounds.volume() * 1.01
                || bodies
                    .iter()
                    .any(|b: &Body| bounds.overlaps(b.piece.original))
            {
                return None;
            }
            bodies.push(Body {
                piece: Piece {
                    id,
                    original: bounds,
                    material,
                    free_prop: false,
                    tone: ((id * 43 + 11) % 97) as f32 / 97.0,
                    dynamic: false,
                    chipped: false,
                    translation: [0.0; 3],
                    roll: 0.0,
                },
                anchored: part.anchored,
                volume: part.volume,
                velocity: [0.0; 3],
                spin: 0.0,
                orientation: rigid_hull::IDENTITY,
                angular: [0.0; 3],
                quiet: 0,
                sleep_on: None,
                retired: None,
                hull: None,
            });
        }
        let mut bonds: Vec<Bond> = Vec::with_capacity(links.len());
        for &[a, b] in links {
            if a >= b || b >= bodies.len() || bonds.iter().any(|link| link.a == a && link.b == b) {
                return None;
            }
            bonds.push(Bond {
                a,
                b,
                strength: profiles.bond(material, material, bodies[a].piece.tone),
                intact: true,
            });
        }
        let mut supported: Vec<_> = parts.iter().map(|p| p.anchored).collect();
        for _ in parts {
            for b in &bonds {
                if supported[b.a] || supported[b.b] {
                    supported[b.a] = true;
                    supported[b.b] = true;
                }
            }
        }
        supported.into_iter().all(|yes| yes).then_some(Self {
            bodies,
            bonds,
            profiles,
            allow_chips: false,
            impact_seed: None,
            tumble: false,
            rigid3: None,
            support: None,
        })
    }

    /// Enable a local, reproducible irregular stress field for a generated structure.
    pub fn with_impact_field(mut self, seed: u32) -> Self {
        self.impact_seed = Some(seed);
        self
    }

    /// Allow brittle solids to spall on hard hits while leaving low-energy bond failures whole.
    pub fn with_material_spall(mut self) -> Self {
        self.allow_chips = true;
        self
    }

    pub fn with_tumble(mut self) -> Self {
        if self.rigid3.is_none() {
            self.tumble = true;
        }
        self
    }

    /// Replace one already detached collider with two watertight fragments.
    /// The left child keeps the original slot, the right child receives a new ID.
    /// The renderer commits its meshes only when this succeeds.
    pub fn split_detached(
        &mut self,
        id: usize,
        children: [CookedPiece; 2],
        axis: usize,
        separation: f32,
    ) -> Option<usize> {
        let &parent = self.bodies.get(id)?;
        let old = parent.piece.original;
        let [lo, hi] = children;
        let total = lo.volume + hi.volume;
        if self.rigid3.is_some()
            || !parent.piece.dynamic
            || (self.tumble && parent.piece.roll.abs() > 0.012)
            || self.bodies.len() == MAX_PIECES
            || axis > 1
            || !(0.0..=2.0).contains(&separation)
            || !total.is_finite()
            || (total - parent.volume).abs() > parent.volume * 0.001
            || lo.bounds.overlaps(hi.bounds)
            || (lo.bounds.max[axis] - hi.bounds.min[axis]).abs() > EPS
            || children.iter().any(|part| {
                part.anchored
                    || !part.volume.is_finite()
                    || part.volume < parent.volume * 0.08
                    || part.volume > part.bounds.volume() * 1.01
                    || (0..3).any(|i| {
                        !(old.min[i] - EPS..=old.max[i] + EPS).contains(&part.bounds.min[i])
                            || !(old.min[i] - EPS..=old.max[i] + EPS).contains(&part.bounds.max[i])
                            || part.bounds.max[i] - part.bounds.min[i] < 0.04
                    })
            })
        {
            return None;
        }
        let next = self.bodies.len();
        let make = |slot, part: CookedPiece, side, other_volume| {
            let mut child = parent;
            child.piece.id = slot;
            child.piece.original = part.bounds;
            child.piece.free_prop = false;
            child.anchored = false;
            child.volume = part.volume;
            child.wake();
            child.velocity[axis] += side * separation * other_volume / total;
            child
        };
        self.bodies[id] = make(id, lo, -1.0, hi.volume);
        self.bodies.push(make(next, hi, 1.0, lo.volume));
        for bond in &mut self.bonds {
            if bond.a == id || bond.b == id {
                bond.intact = false;
            }
        }
        Some(next)
    }

    /// Install irregular children with separate convex prism colliders. The shared
    /// faces can have overlapping AABBs, but their actual hulls must not overlap.
    pub fn split_prisms(
        &mut self,
        id: usize,
        parts: &[(CookedPiece, PrismHull)],
        impact: [f32; 3],
        separation: f32,
    ) -> Option<Vec<usize>> {
        let &old = self.bodies.get(id)?;
        if !self.tumble
            || !old.piece.dynamic
            || old.hull.is_some()
            || old.piece.roll.abs() > 0.0001
            || !(3..=5).contains(&parts.len())
            || self.bodies.len() + parts.len() - 1 > MAX_PIECES
            || !(0.0..=2.0).contains(&separation)
            || impact.iter().any(|v| !v.is_finite())
        {
            return None;
        }
        let total = parts.iter().map(|(p, _)| p.volume).sum::<f32>();
        if !total.is_finite() || (total - old.volume).abs() > old.volume * 0.001 {
            return None;
        }
        let b = old.piece.original;
        let mut children: Vec<Body> = Vec::with_capacity(parts.len());
        let mut kicks = Vec::with_capacity(parts.len());
        let mut mean = [0.0; 2];
        let mut ids = Vec::with_capacity(parts.len());
        for &(p, hull) in parts {
            if p.anchored
                || !p.volume.is_finite()
                || p.volume < old.volume * 0.035
                || p.volume > p.bounds.volume() * 1.01
                || (0..3).any(|i| {
                    !(b.min[i] - EPS..=b.max[i] + EPS).contains(&p.bounds.min[i])
                        || !(b.min[i] - EPS..=b.max[i] + EPS).contains(&p.bounds.max[i])
                        || p.bounds.max[i] - p.bounds.min[i] < 0.025
                })
            {
                return None;
            }
            let mut body = old;
            let slot = if children.is_empty() {
                id
            } else {
                self.bodies.len() + children.len() - 1
            };
            body.piece.id = slot;
            body.piece.original = p.bounds;
            body.piece.free_prop = false;
            body.piece.roll = 0.0;
            body.hull = Some(hull);
            body.anchored = false;
            body.volume = p.volume;
            body.wake();
            if children
                .iter()
                .any(|b| prism::overlaps(body.piece, body.hull, b))
            {
                return None;
            }
            let c = p.bounds.translated(old.piece.translation).center();
            let d = [c[0] - impact[0], c[1] - impact[1]];
            let len = d[0].hypot(d[1]).max(0.07);
            let kick = d.map(|v| v / len * separation);
            for i in 0..2 {
                mean[i] += kick[i] * p.volume / total;
            }
            kicks.push(kick);
            children.push(body);
            ids.push(slot);
        }
        for (body, kick) in children.iter_mut().zip(kicks) {
            for i in 0..2 {
                body.velocity[i] += kick[i] - mean[i];
            }
        }
        self.bodies[id] = children[0];
        self.bodies.extend_from_slice(&children[1..]);
        for b in &mut self.bonds {
            if b.a == id || b.b == id {
                b.intact = false;
            }
        }
        Some(ids)
    }

    pub fn prism_count(&self) -> usize {
        self.bodies.iter().filter(|b| b.hull.is_some()).count()
    }

    pub fn collider_bounds(&self, id: usize) -> Option<Bounds> {
        let b = self.bodies.get(id)?;
        if b.retired == Some(rubble_role::RetiredRole::Visual) {
            return None;
        }
        self.rigid_bounds(id)
            .or_else(|| Some(prism::bounds(b.piece, b.hull)))
    }

    pub fn raycast_prism(&self, id: usize, eye: [f32; 3], dir: [f32; 3], max: f32) -> Option<f32> {
        self.raycast_collider(id, eye, dir, max)
    }

    pub fn pieces(&self) -> impl ExactSizeIterator<Item = Piece> + '_ {
        self.bodies.iter().map(|body| body.piece)
    }

    pub fn intact_bonds(&self) -> usize {
        self.bonds.iter().filter(|b| b.intact).count()
    }

    /// A sleeping body remains detached, rendered, pickable and collidable.
    pub fn is_sleeping(&self, id: usize) -> bool {
        self.bodies
            .get(id)
            .is_some_and(|b| b.retired.is_none() && self.body_is_sleeping(b))
    }

    pub fn sleeping(&self) -> usize {
        self.bodies
            .iter()
            .filter(|b| b.retired.is_none() && self.body_is_sleeping(b))
            .count()
    }

    fn body_is_sleeping(&self, b: &Body) -> bool {
        b.piece.dynamic
            && if self.tumble || self.rigid3.is_some() {
                b.sleep_on.is_some()
            } else {
                b.quiet >= LEGACY_SLEEP_TICKS
            }
    }

    pub fn moving(&self) -> usize {
        self.bodies
            .iter()
            .filter(|b| b.piece.dynamic && !self.body_is_sleeping(b))
            .count()
    }

    /// Move a loose prop or detached piece. This modifies velocity
    /// only and cannot change the bond graph or fail a material.
    pub fn push(&mut self, id: usize, impulse: Impulse) -> bool {
        let Some(b) = self.bodies.get_mut(id) else {
            return false;
        };
        if b.retired.is_some() || !b.piece.free_prop && !b.piece.dynamic {
            return false;
        }
        let mass = b.volume * self.profiles.for_material(b.piece.material).density;
        let Some(dv) = impulse.delta_velocity(mass) else {
            return false;
        };
        b.velocity = std::array::from_fn(|i| (b.velocity[i] + dv[i]).clamp(-9.0, 9.0));
        b.piece.dynamic = true;
        b.anchored = false;
        b.wake();
        true
    }

    /// Releases supports in a local material-dependent stress field. The
    /// debug interaction is independent of any weapon or real-world model.
    pub fn fracture(&mut self, point: [f32; 3], energy: f32) -> BreakReport {
        if self.support.is_some()
            || !point.iter().all(|v| v.is_finite())
            || !(0.05..=8.0).contains(&energy)
        {
            return BreakReport::default();
        }
        let field = self.impact_seed;
        let weight = |id: usize| -> f32 {
            let Some(seed) = field else {
                return 1.0;
            };
            let mut v = seed ^ (id as u32).wrapping_mul(0x9e37_79b9);
            v = (v ^ (v >> 16)).wrapping_mul(0x7feb_352d);
            v = (v ^ (v >> 15)).wrapping_mul(0x846c_a68b);
            0.79 + 0.42 * ((v ^ (v >> 16)) >> 24) as f32 / 255.0
        };
        let axes = if field.is_some() {
            [1.72, 0.89, 1.12]
        } else {
            [1.0; 3]
        };
        let mut near = [false; MAX_PIECES];
        let mut newly_chipped = 0;
        for (id, body) in self.bodies.iter_mut().enumerate() {
            if body.retired.is_some() {
                continue;
            }
            let b = if let Some(s) = &self.rigid3 {
                rigid3::physical_bounds(body, &s.hulls[id])
            } else {
                body.piece.bounds()
            };
            let distance2 = if field.is_some() {
                (0..3)
                    .map(|i| (point[i] - point[i].clamp(b.min[i], b.max[i])).powi(2) * axes[i])
                    .sum()
            } else {
                b.distance_sq(point)
            };
            let score = energy * weight(id) / (0.75 + distance2);
            let profile = self.profiles.for_material(body.piece.material);
            near[id] = score >= profile.cohesion;
            if self.allow_chips
                && near[id]
                && score >= profile.chip_at
                && profile.cuts > 0
                && !body.piece.chipped
            {
                body.piece.chipped = true;
                newly_chipped += 1;
            }
            if near[id] {
                body.anchored = false;
            }
            if near[id] && body.piece.dynamic {
                body.wake();
                Self::kick(body, point, 0.55 * energy);
                if let Some(s) = &self.rigid3 {
                    rigid3::kick(body, point, energy * 0.55, &s.hulls[id]);
                } else if self.tumble {
                    tumble::kick(body, point, energy * 0.55);
                }
            }
        }
        let mut report = BreakReport {
            chipped: newly_chipped,
            ..Default::default()
        };
        for link in &mut self.bonds {
            let a = self.bodies[link.a].piece.bounds().center();
            let b = self.bodies[link.b].piece.bounds().center();
            let distance2 = (0..3)
                .map(|i| ((a[i] + b[i]) * 0.5 - point[i]).powi(2) * axes[i])
                .sum::<f32>();
            if link.intact
                && (near[link.a]
                    || near[link.b]
                    || energy * weight(link.a + MAX_PIECES * link.b) / (1.3 + distance2)
                        > link.strength)
            {
                link.intact = false;
                report.broken_bonds += 1;
            }
        }
        let mut supported = [false; MAX_PIECES];
        for (id, b) in self.bodies.iter().enumerate() {
            supported[id] = b.anchored && !b.piece.dynamic;
        }
        for _ in 0..self.bodies.len() {
            let mut dirty = false;
            for link in &self.bonds {
                if link.intact
                    && !self.bodies[link.a].piece.dynamic
                    && !self.bodies[link.b].piece.dynamic
                    && supported[link.a] != supported[link.b]
                {
                    supported[link.a] = true;
                    supported[link.b] = true;
                    dirty = true;
                }
            }
            if !dirty {
                break;
            }
        }
        for (i, b) in self.bodies.iter_mut().enumerate() {
            if !b.piece.dynamic && !supported[i] {
                b.piece.dynamic = true;
                if near[i] {
                    Self::kick(b, point, energy);
                    if let Some(s) = &self.rigid3 {
                        rigid3::kick(b, point, energy, &s.hulls[i]);
                    } else if self.tumble {
                        tumble::kick(b, point, energy);
                    }
                }
                report.detached += 1;
            }
        }
        if report.broken_bonds > 0 || report.detached > 0 || report.chipped > 0 {
            let nearest = self
                .bodies
                .iter()
                .zip(near)
                .filter(|(_, selected)| *selected)
                .min_by(|(a, _), (b, _)| {
                    a.piece
                        .bounds()
                        .distance_sq(point)
                        .total_cmp(&b.piece.bounds().distance_sq(point))
                });
            if let Some((body, _)) = nearest {
                let debris = body.piece.material.debris();
                if debris != Debris::None {
                    report.cue = Some(FractureCue {
                        point,
                        debris,
                        strength: (energy / 6.0).clamp(0.12, 1.0),
                    });
                }
            }
        }
        report
    }

    fn kick(body: &mut Body, point: [f32; 3], energy: f32) {
        let [x, y, z] = body.piece.bounds().center();
        let direction = [x - point[0], z - point[2]];
        let len = direction[0].hypot(direction[1]).max(0.23);
        let breakup = 0.71 + 0.33 * body.piece.tone + 0.15 * (y - point[1]).clamp(-0.8, 1.5);
        let push = (energy * 2.7 * breakup / (0.75 + len)).min(9.0);
        body.velocity = [
            (body.velocity[0] + push * direction[0] / len).clamp(-9.0, 9.0),
            (0.8 + (y - point[1]) * 0.44 + body.piece.tone * 0.2).clamp(0.0, 2.3),
            (body.velocity[2] + push * direction[1] / len).clamp(-9.0, 9.0),
        ];
    }

    /// Advance one tick. Resolve swept translations separately on each axis;
    /// matter keeps a matching collider before, during and after fracture.
    pub fn step(
        &mut self,
        ground: impl Fn([f32; 2]) -> Option<f32>,
        static_obstacles: &[Bounds],
    ) -> StepStats {
        let support_released = self.step_support();
        if self.rigid3.is_some() {
            let mut stats = self.step_rigid(ground, static_obstacles);
            stats.support_released = support_released;
            return stats;
        }
        if self.tumble {
            let mut stats = self.step_tumbling(ground, static_obstacles);
            stats.support_released = support_released;
            return stats;
        }
        let mut stats = StepStats {
            support_released,
            ..Default::default()
        };
        for i in 0..self.bodies.len() {
            if !self.bodies[i].piece.dynamic || self.bodies[i].quiet >= LEGACY_SLEEP_TICKS {
                continue;
            }
            stats.moving += 1;
            self.bodies[i].velocity[1] = (self.bodies[i].velocity[1] - 9.81 * DT).max(-18.0);
            let mut settled = false;
            for axis in [0, 2, 1] {
                let bounds = self.bodies[i].piece.bounds();
                let velocity = self.bodies[i].velocity[axis];
                let desired = velocity * DT;
                if desired == 0.0 {
                    continue;
                }
                let colliders = self
                    .bodies
                    .iter()
                    .enumerate()
                    .filter(|(j, _)| *j != i)
                    .map(|(_, body)| body.piece.bounds())
                    .chain(static_obstacles.iter().copied());
                let mut shift = sweep_axis(bounds, axis, desired, colliders);
                if axis != 1 {
                    // Uphill translations must leave room for the terrain at the swept endpoint.
                    let mut next = bounds;
                    next.min[axis] += shift;
                    next.max[axis] += shift;
                    if terrain_support(next, &ground) > bounds.min[1] + 0.09 {
                        shift = 0.0;
                    }
                } else if shift < 0.0 {
                    shift = shift.max((terrain_support(bounds, &ground) - bounds.min[1]).min(0.0));
                }
                self.bodies[i].piece.translation[axis] += shift;
                if (shift - desired).abs() > EPS {
                    stats.contacts += 1;
                    let b = &mut self.bodies[i];
                    b.velocity[axis] = if velocity.abs() > 0.5 {
                        -0.16 * velocity
                    } else {
                        0.0
                    };
                    if axis == 1 && velocity < 0.0 {
                        settled = true;
                        b.velocity[0] *= 0.972;
                        b.velocity[2] *= 0.972;
                    }
                }
            }
            let b = &mut self.bodies[i];
            if settled && b.velocity.iter().all(|v| v.abs() < 0.065) {
                b.quiet = b.quiet.saturating_add(1);
            } else {
                b.wake();
            }
        }
        stats
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deterministic_recipe_keeps_ids_and_materials() {
        let build = |seed| {
            Structure::shelter(seed, [0.0; 3])
                .unwrap()
                .pieces()
                .collect::<Vec<_>>()
        };
        let a = build(7);
        assert_eq!(a, build(7));
        assert_ne!(a, build(8));
        assert!(a.len() >= 40 && a.len() <= MAX_PIECES);
        assert!(a.iter().enumerate().all(|(id, p)| p.id == id && !p.dynamic));
    }

    #[test]
    fn fracture_propagates_and_keeps_real_colliders() {
        let mut s = Structure::shelter(21, [0.0; 3]).unwrap();
        let report = s.fracture([-0.9, 0.85, 2.9], 5.5);
        assert!(report.broken_bonds > 0 && report.detached > 1);
        assert!(s.pieces().any(|p| !p.dynamic));
        let mut contacts = 0;
        for _ in 0..900 {
            contacts += s.step(|_| Some(0.0), &[]).contacts;
        }
        assert!(contacts > 0);
        assert!(
            s.pieces()
                .filter(|p| p.dynamic)
                .any(|p| p.translation[2].abs() > 0.1)
        );
        assert!(s.pieces().all(|p| p.bounds().min[1] >= -0.001));
        let pieces = s.pieces().collect::<Vec<_>>();
        assert!(!pieces.iter().enumerate().any(|(i, p)| {
            pieces[i + 1..]
                .iter()
                .any(|b| p.bounds().overlaps(b.bounds()))
        }));
    }

    #[test]
    fn push_moves_free_props_and_cannot_change_the_bond_graph() {
        let mut structure = Structure::shelter(21, [0.0; 3]).unwrap();
        let loose = structure
            .pieces()
            .find(|p| p.free_prop && p.material == Material::Timber)
            .unwrap();
        let wall = structure.pieces().find(|p| !p.free_prop).unwrap();
        let impulse = Impulse::new([1.0, 0.0, 0.0], 430.0).unwrap();
        let links = structure.intact_bonds();
        assert!(!structure.push(wall.id, impulse));
        assert!(structure.push(loose.id, impulse));
        for _ in 0..180 {
            structure.step(|_| Some(0.0), &[]);
        }
        assert!(structure.pieces().nth(loose.id).unwrap().translation[0] > 0.25);
        assert_eq!(structure.intact_bonds(), links);
        assert_eq!(structure.pieces().nth(wall.id), Some(wall));
    }

    #[test]
    fn mixed_material_and_fracture_events_are_independent() {
        assert_eq!(Material::Masonry.joint(Material::Masonry), Joint::Mortar);
        assert_eq!(Material::Masonry.joint(Material::Stone), Joint::Bedding);
        assert_eq!(Material::Masonry.joint(Material::Timber), Joint::Fastener);
        let mut site = Structure::shelter(21, [0.0; 3]).unwrap();
        let hit = site.fracture([-0.9, 0.85, 2.9], 5.5);
        assert_eq!(hit.cue.unwrap().debris, Debris::BrickDust);
        for (material, debris) in [
            (Material::Stone, Some(Debris::StoneDust)),
            (Material::Timber, Some(Debris::WoodFibres)),
            (Material::Steel, None),
        ] {
            let mut site = Structure::shelter(21, [0.0; 3]).unwrap();
            let prop = site
                .pieces()
                .find(|p| p.free_prop && p.material == material)
                .unwrap();
            let hit = site.fracture(prop.original.center(), 2.0);
            assert!(hit.detached > 0);
            assert_eq!(hit.cue.map(|c| c.debris), debris);
        }
    }

    #[test]
    fn far_or_invalid_stress_does_not_break_the_structure() {
        let mut s = Structure::shelter(17, [0.0; 3]).unwrap();
        assert_eq!(s.fracture([100.0; 3], 4.0), BreakReport::default());
        assert_eq!(s.fracture([f32::NAN; 3], 1.0), BreakReport::default());
        assert_eq!(s.moving(), 0);
    }
}
