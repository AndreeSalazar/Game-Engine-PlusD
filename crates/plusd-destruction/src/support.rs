//! Quasi-static vertical load redistribution for the intact portion of a small
//! fracture graph. Independent of rendering and the detached-body contact solver.
use super::{Bond, Bounds, DT, MAX_PIECES, STEP_HZ, Structure};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SupportProbe {
    pub tick: u64,
    pub attached_mass_kg: f64,
    pub original_peak_ratio: f64,
    pub effective_stress_pa: f64,
    pub foundation_reaction_n: f64,
    pub applied_load_n: f64,
    pub peak_ratio: f64,
    pub hottest_bond: Option<[usize; 2]>,
    pub input_breaks: usize,
    pub withdrawn_support: Option<usize>,
    pub overload_breaks: usize,
    pub contact_breaks: usize,
    pub released_bodies: usize,
    pub released_links: usize,
    pub last_overload_tick: Option<u64>,
    pub last_overload_bond: Option<[usize; 2]>,
    pub last_overload_ratio: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SupportLinkProbe {
    pub ids: [usize; 2],
    pub area_m2: f64,
    pub force_n: f64,
    pub capacity_n: f64,
    pub damage: f64,
    pub alive: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SupportFailure {
    pub tick: u64,
    pub ids: [usize; 2],
    pub ratio: f64,
    pub released: usize,
    pub impact_assisted: bool,
}

#[derive(Clone, Copy, Debug)]
struct Link {
    area: f64,
    force: f64,
    stiffness: f64,
    capacity: f64,
    damage: f64,
    impact_damage: f64,
    ratio: f64,
}

pub(super) struct Support {
    links: Vec<Link>,
    probe: SupportProbe,
    external_n: [f64; MAX_PIECES],
    pending: Vec<usize>,
    failures: Vec<SupportFailure>,
    dirty: bool,
}

fn interface(a: Bounds, b: Bounds) -> Option<(usize, f64)> {
    (0..3).find_map(|normal| {
        let gap = (a.max[normal] - b.min[normal])
            .abs()
            .min((b.max[normal] - a.min[normal]).abs());
        if gap > 0.002 {
            return None;
        }
        let area = (0..3)
            .filter(|&axis| axis != normal)
            .map(|axis| {
                f64::from(a.max[axis].min(b.max[axis]) - a.min[axis].max(b.min[axis])).max(0.0)
            })
            .product::<f64>();
        (area > 1.0e-5).then_some((normal, area))
    })
}

fn ends(b: &Bond) -> [usize; 2] {
    [b.a, b.b]
}

impl Structure {
    /// Enable gravity load transfer on a validated, intact, axis-cut fixture.
    /// The stress scale is in scene N/m², not certified material data.
    pub fn with_support_load(self, strength_pa: f64) -> Option<Self> {
        self.with_support_areas(strength_pa, None)
    }

    /// Optional clipped face areas in the same order as the cooked links.
    pub fn with_support_areas(
        mut self,
        strength_pa: f64,
        areas_m2: Option<&[f64]>,
    ) -> Option<Self> {
        if !(100.0..=1.0e7).contains(&strength_pa)
            || self.bonds.is_empty()
            || areas_m2.is_some_and(|a| a.len() != self.bonds.len())
            || self.bodies.iter().any(|b| b.piece.dynamic)
        {
            return None;
        }
        let mut links = Vec::with_capacity(self.bonds.len());
        for (index, bond) in self.bonds.iter().enumerate() {
            let a = self.bodies[bond.a].piece.original;
            let b = self.bodies[bond.b].piece.original;
            let (axis, proxy) = interface(a, b)?;
            let area = areas_m2.map_or(proxy, |a| a[index]);
            if !(1.0e-5..=proxy * 1.005).contains(&area) {
                return None;
            }
            let length = f64::from((a.center()[axis] - b.center()[axis]).abs()).max(0.02);
            // A vertical seam moves weight in shear; a horizontal bed carries it
            // directly. Same bending-free scalar DOF, different joint parameters.
            let direction = if axis == 1 { 1.0 } else { 0.38 };
            links.push(Link {
                area,
                force: 0.0,
                stiffness: 5.0e6 * f64::from(bond.strength) * area / length * direction,
                capacity: strength_pa * f64::from(bond.strength) * area * direction,
                damage: 0.0,
                impact_damage: 0.0,
                ratio: 0.0,
            });
        }
        let mut support = Support {
            links,
            probe: SupportProbe {
                effective_stress_pa: strength_pa,
                ..Default::default()
            },
            external_n: [0.0; MAX_PIECES],
            pending: Vec::new(),
            failures: Vec::new(),
            dirty: false,
        };
        support.solve(&self)?;
        support.probe.original_peak_ratio = support.probe.peak_ratio;
        self.support = Some(support);
        Some(self)
    }

    pub fn support_probe(&self) -> Option<SupportProbe> {
        self.support.as_ref().map(|s| s.probe)
    }

    /// Normalize the starting reserve of a generated demonstration without
    /// changing gravity, areas, relative joint strengths or load distribution.
    /// Explicit material tests can skip this calibration.
    pub fn give_support_reserve(&mut self, limit: f64) {
        if !(0.2..=1.0).contains(&limit) {
            return;
        }
        let Some(s) = self.support.as_mut() else {
            return;
        };
        if s.probe.tick > 0 || s.dirty || s.probe.peak_ratio <= limit {
            return;
        }
        let scale = s.probe.peak_ratio / limit;
        for link in &mut s.links {
            link.capacity *= scale;
            link.ratio /= scale;
        }
        s.probe.effective_stress_pa *= scale;
        s.probe.peak_ratio = limit;
        s.probe.original_peak_ratio = limit;
        s.pending.clear();
    }

    pub fn support_links(&self) -> impl Iterator<Item = SupportLinkProbe> + '_ {
        self.support
            .iter()
            .flat_map(|s| self.bonds.iter().zip(&s.links))
            .map(|(b, l)| SupportLinkProbe {
                ids: ends(b),
                area_m2: l.area,
                force_n: l.force,
                capacity_n: l.capacity,
                damage: (l.damage + l.impact_damage).min(1.0),
                alive: b.intact,
            })
    }

    /// Apply an external vertical load to an attached piece. This is a force
    /// boundary condition, not extra mass or a rigid-body impulse.
    pub fn set_support_force(&mut self, id: usize, newtons: f64) -> bool {
        if !(0.0..=1.0e7).contains(&newtons)
            || !self
                .bodies
                .get(id)
                .is_some_and(|b| !b.anchored && !b.piece.dynamic)
        {
            return false;
        }
        let Some(s) = &mut self.support else {
            return false;
        };
        if s.external_n[id] != newtons {
            s.external_n[id] = newtons;
            s.dirty = true;
        }
        true
    }

    /// Game-only localized contact fatigue. Never releases a part instantly:
    /// the next support tick redistributes load before another joint can fail.
    pub fn support_contact(&mut self, id: usize, energy: f32) -> bool {
        if !(0.05..=8.0).contains(&energy) || !self.bodies.get(id).is_some_and(|b| !b.piece.dynamic)
        {
            return false;
        }
        let Some(s) = &mut self.support else {
            return false;
        };
        let mut changed = false;
        for (bond, link) in self.bonds.iter().zip(&mut s.links) {
            if bond.intact && (bond.a == id || bond.b == id) {
                // Dimensionless authored game response, not a material-strength calculation.
                link.impact_damage =
                    (link.impact_damage + f64::from(energy / (6.0 * bond.strength))).min(1.0);
                changed = true;
            }
        }
        changed
    }

    pub fn support_failures(&self) -> &[SupportFailure] {
        self.support.as_ref().map_or(&[], |s| &s.failures)
    }

    /// Disable the nearest still-connected foundation's interfaces without
    /// applying a kick, deleting the footing, or touching the distant links.
    pub fn remove_support_at(&mut self, point: [f32; 3]) -> usize {
        self.change_support(point, 0.0)
    }

    /// Release only the selected footing with a finite horizontal test pull;
    /// the parts it supported receive no scripted impulse.
    pub fn withdraw_support_at(&mut self, point: [f32; 3], speed_z: f32) -> usize {
        if !(0.1..=5.0).contains(&speed_z.abs()) {
            return 0;
        }
        self.change_support(point, speed_z)
    }

    fn change_support(&mut self, point: [f32; 3], speed_z: f32) -> usize {
        if point.iter().any(|p| !p.is_finite()) || self.support.is_none() {
            return 0;
        }
        let supported = |id| {
            let b: &super::Body = &self.bodies[id];
            b.anchored && !b.piece.dynamic
        };
        let mut candidates = [false; MAX_PIECES];
        for b in self.bonds.iter().filter(|b| b.intact) {
            if supported(b.a) != supported(b.b) {
                candidates[if supported(b.a) { b.a } else { b.b }] = true;
            }
        }
        let distance = |id: usize| {
            let b = self.bodies[id].piece.original;
            [0, 2]
                .into_iter()
                .map(|i| (point[i] - point[i].clamp(b.min[i], b.max[i])).powi(2))
                .sum::<f32>()
        };
        let Some(id) = (0..self.bodies.len())
            .filter(|&i| candidates[i])
            .min_by(|&a, &b| distance(a).total_cmp(&distance(b)))
        else {
            return 0;
        };
        let mut broken = 0;
        for b in &mut self.bonds {
            if b.intact && (b.a == id || b.b == id) {
                let other = if b.a == id { b.b } else { b.a };
                if !self.bodies[other].anchored {
                    b.intact = false;
                    broken += 1;
                }
            }
        }
        if let Some(s) = &mut self.support {
            s.dirty |= broken > 0;
            s.probe.input_breaks += broken;
            if broken > 0 && speed_z != 0.0 {
                let b = &mut self.bodies[id];
                b.piece.dynamic = true;
                b.anchored = false;
                b.velocity[2] = speed_z;
                b.wake();
                s.probe.withdrawn_support = Some(id);
            }
        }
        broken
    }

    /// True while overload damage or a topology change still needs a tick.
    pub fn support_active(&self) -> bool {
        self.support.as_ref().is_some_and(|s| {
            s.dirty
                || !s.pending.is_empty()
                || self
                    .bonds
                    .iter()
                    .zip(&s.links)
                    .any(|(b, l)| b.intact && l.damage + l.impact_damage >= 1.0)
        })
    }

    pub(super) fn step_support(&mut self) -> usize {
        let Some(mut s) = self.support.take() else {
            return 0;
        };
        s.probe.tick = s.probe.tick.saturating_add(1);
        let mut released = 0;
        if s.dirty {
            released += s.refresh(self);
        }
        // Bounded one failure per tick, with deterministic tie-breaking and
        // load redistribution before any subsequent edge is allowed to fail.
        for &i in &s.pending {
            let l = &mut s.links[i];
            l.damage += f64::from(DT) * ((l.ratio - 1.0) * 7.0).min(f64::from(STEP_HZ));
        }
        let failure = self
            .bonds
            .iter()
            .zip(&s.links)
            .enumerate()
            .filter(|(_, (b, l))| b.intact && l.damage + l.impact_damage >= 1.0)
            .max_by(|(i, (_, a)), (j, (_, b))| a.ratio.total_cmp(&b.ratio).then_with(|| j.cmp(i)))
            .map(|(i, _)| i);
        if let Some(i) = failure {
            let b = &mut self.bonds[i];
            let ids = ends(b);
            let ratio = s.links[i].ratio;
            let impact_assisted = s.links[i].impact_damage > 0.0;
            if impact_assisted {
                s.probe.contact_breaks += 1;
            }
            if ratio > 1.0 {
                s.probe.overload_breaks += 1;
                s.probe.last_overload_tick = Some(s.probe.tick);
                s.probe.last_overload_bond = Some(ids);
                s.probe.last_overload_ratio = ratio;
            }
            b.intact = false;
            let detached = s.refresh(self);
            s.failures.push(SupportFailure {
                tick: s.probe.tick,
                ids,
                ratio,
                released: detached,
                impact_assisted,
            });
            released += detached;
        }
        self.support = Some(s);
        released
    }
}

impl Support {
    fn refresh(&mut self, structure: &mut Structure) -> usize {
        let mut connected = [false; MAX_PIECES];
        for (i, b) in structure.bodies.iter().enumerate() {
            connected[i] = b.anchored && !b.piece.dynamic;
        }
        for _ in 0..structure.bodies.len() {
            let mut changed = false;
            for b in &structure.bonds {
                if b.intact
                    && connected[b.a] != connected[b.b]
                    && !structure.bodies[b.a].piece.dynamic
                    && !structure.bodies[b.b].piece.dynamic
                {
                    connected[b.a] = true;
                    connected[b.b] = true;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        let mut detached = 0;
        for (i, b) in structure.bodies.iter_mut().enumerate() {
            if !b.piece.dynamic && !connected[i] {
                b.piece.dynamic = true;
                b.wake();
                detached += 1;
            }
        }
        self.probe.released_bodies += detached;
        for b in &mut structure.bonds {
            if b.intact && (!connected[b.a] || !connected[b.b]) {
                b.intact = false;
                self.probe.released_links += 1;
            }
        }
        self.dirty = false;
        // Only the supported portion appears in the matrix; an input component
        // that loses its final pin becomes rigid debris, not a singular solve.
        self.solve(structure);
        detached
    }

    fn solve(&mut self, structure: &Structure) -> Option<()> {
        self.pending.clear();
        self.probe.peak_ratio = 0.0;
        self.probe.hottest_bond = None;
        self.probe.foundation_reaction_n = 0.0;
        self.probe.attached_mass_kg = 0.0;
        self.probe.applied_load_n = 0.0;
        for l in &mut self.links {
            l.force = 0.0;
            l.ratio = 0.0;
        }
        let mut ids = [None; MAX_PIECES];
        let mut force = Vec::new();
        for (i, b) in structure.bodies.iter().enumerate() {
            if !b.piece.dynamic && !b.anchored {
                let mass = f64::from(b.volume)
                    * f64::from(structure.profiles.for_material(b.piece.material).density);
                ids[i] = Some(force.len());
                self.probe.attached_mass_kg += mass;
                self.probe.applied_load_n += self.external_n[i];
                force.push(mass * 9.81 + self.external_n[i]);
            }
        }
        let n = force.len();
        if n == 0 {
            return Some(());
        }
        let mut mat = vec![0.0f64; n * n];
        for (b, link) in structure.bonds.iter().zip(&self.links) {
            if !b.intact
                || structure.bodies[b.a].piece.dynamic
                || structure.bodies[b.b].piece.dynamic
            {
                continue;
            }
            let [a, c] = ends(b).map(|i| ids[i]);
            let k = link.stiffness;
            for i in [a, c].into_iter().flatten() {
                mat[i * n + i] += k;
            }
            if let (Some(i), Some(j)) = (a, c) {
                mat[i * n + j] -= k;
                mat[j * n + i] -= k;
            }
        }
        // A grounded weighted Laplacian is SPD. Cholesky in f64, at most 64
        // unknowns; no matrices, heap allocations or sweeps on idle frames.
        for i in 0..n {
            for j in 0..=i {
                let pivot =
                    mat[i * n + j] - (0..j).map(|k| mat[i * n + k] * mat[j * n + k]).sum::<f64>();
                mat[i * n + j] = if i == j {
                    if !pivot.is_finite() || pivot <= 0.0 {
                        return None;
                    }
                    pivot.sqrt()
                } else {
                    pivot / mat[j * n + j]
                };
            }
        }
        for i in 0..n {
            force[i] = (force[i] - (0..i).map(|j| mat[i * n + j] * force[j]).sum::<f64>())
                / mat[i * n + i];
        }
        for i in (0..n).rev() {
            force[i] = (force[i] - (i + 1..n).map(|j| mat[j * n + i] * force[j]).sum::<f64>())
                / mat[i * n + i];
        }
        for (index, (b, l)) in structure.bonds.iter().zip(&mut self.links).enumerate() {
            l.ratio = 0.0;
            if !b.intact
                || structure.bodies[b.a].piece.dynamic
                || structure.bodies[b.b].piece.dynamic
            {
                continue;
            }
            let [a, c] = ends(b).map(|i| ids[i]);
            let shift = |i: Option<usize>| i.map_or(0.0, |i| force[i]);
            let f = l.stiffness * (shift(a) - shift(c));
            if a.is_none() != c.is_none() {
                self.probe.foundation_reaction_n += if a.is_some() { f } else { -f };
            }
            l.force = f;
            l.ratio = f.abs() / l.capacity;
            if l.ratio > self.probe.peak_ratio {
                self.probe.peak_ratio = l.ratio;
                self.probe.hottest_bond = Some(ends(b));
            }
            if l.ratio > 1.000001 {
                self.pending.push(index);
            }
        }
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CookedPiece, Material, Profiles};

    fn fixture(strength: f64, areas: Option<&[f64]>) -> Option<Structure> {
        let part = |lo, hi, y, anchored| CookedPiece {
            bounds: Bounds {
                min: [lo, y, 0.0],
                max: [hi, y + 1.0, 1.0],
            },
            volume: hi - lo,
            anchored,
        };
        Structure::from_cooked(
            &[
                part(0.0, 1.0, 0.0, true),
                part(1.0, 2.0, 0.0, true),
                part(0.0, 2.0, 1.0, false),
            ],
            &[[0, 2], [1, 2]],
            Material::Masonry,
            Profiles::default(),
            [0.0; 3],
        )?
        .with_rigid3()
        .with_support_areas(strength, areas)
    }

    #[test]
    fn pinned_beam_balances_weight_and_both_springs_carry_their_own_share() {
        let mut s = fixture(35_000.0, None).unwrap();
        let probe = s.support_probe().unwrap();
        let weight = 3500.0 * 9.81;
        assert!((probe.foundation_reaction_n - weight).abs() < 1.0e-7);
        assert_eq!(probe.attached_mass_kg, 3500.0);
        let links: Vec<_> = s.support_links().collect();
        let k_ratio =
            s.bonds[0].strength as f64 / (s.bonds[0].strength + s.bonds[1].strength) as f64;
        assert!((links[0].force_n.abs() / weight - k_ratio).abs() < 1.0e-7);
        assert!(!s.support_active());
        for _ in 0..360 {
            assert_eq!(s.step(|_| Some(0.0), &[]).support_released, 0);
        }
        assert_eq!(s.intact_bonds(), 2);
        assert!(s.support_failures().is_empty());
    }

    #[test]
    fn cutting_one_pin_doubles_demand_then_other_joint_fails_after_damage() {
        let run = || {
            let mut s = fixture(30_000.0, None).unwrap();
            assert_eq!(s.remove_support_at([0.4, 0.3, 0.5]), 1);
            assert_eq!(s.moving(), 0);
            s.step(|_| Some(0.0), &[]);
            let remaining = s.support_probe().unwrap();
            assert!(remaining.peak_ratio > 1.0);
            assert!((remaining.foundation_reaction_n - 3500.0 * 9.81).abs() < 1.0e-7);
            assert_eq!(remaining.overload_breaks, 0);
            assert_eq!(s.moving(), 0);
            let release: usize = (0..300)
                .map(|_| s.step(|_| Some(0.0), &[]).support_released)
                .sum();
            assert_eq!(release, 1);
            assert_eq!(s.intact_bonds(), 0);
            assert!(s.pieces().nth(2).unwrap().dynamic);
            assert_eq!(s.support_failures().len(), 1);
            assert_eq!(s.support_failures()[0].ids, [1, 2]);
            assert!(s.support_failures()[0].tick > 1);
            (
                s.support_failures().to_vec(),
                s.pieces().collect::<Vec<_>>(),
            )
        };
        assert_eq!(run(), run());
    }

    #[test]
    fn added_vertical_load_can_fail_joints_without_moving_a_foundation() {
        let mut s = fixture(32_000.0, None).unwrap();
        let weight = s.support_probe().unwrap().foundation_reaction_n;
        assert!(s.set_support_force(2, 20_000.0));
        assert!(!s.set_support_force(2, f64::NAN));
        assert!(!s.set_support_force(0, 1000.0));
        s.step(|_| Some(0.0), &[]);
        let p = s.support_probe().unwrap();
        assert!((p.foundation_reaction_n - weight - 20_000.0).abs() < 1.0e-7);
        assert!(p.peak_ratio > 1.0);
        assert!(s.set_support_force(2, 0.0));
        s.step(|_| Some(0.0), &[]);
        assert!(!s.support_active());
        assert!(s.set_support_force(2, 40_000.0));
        for _ in 0..360 {
            s.step(|_| Some(0.0), &[]);
        }
        let p = s.support_probe().unwrap();
        assert_eq!(
            (p.input_breaks, p.overload_breaks, p.released_bodies),
            (0, 2, 1)
        );
        assert_eq!(p.applied_load_n, 0.0);
    }

    #[test]
    fn stronger_joints_stay_connected_after_input_and_bad_areas_are_rejected() {
        let mut s = fixture(80_000.0, Some(&[0.4, 0.8])).unwrap();
        let shapes: Vec<_> = s.support_links().collect();
        assert!(shapes[1].force_n.abs() > shapes[0].force_n.abs());
        assert_eq!(s.remove_support_at([f32::NAN, 0.0, 0.0]), 0);
        assert_eq!(s.remove_support_at([0.4, 0.3, 0.5]), 1);
        s.step(|_| Some(0.0), &[]);
        assert!(!s.support_active());
        assert!(s.support_probe().unwrap().peak_ratio < 1.0);
        assert!(fixture(50_000.0, Some(&[0.0, 0.8])).is_none());
        assert!(fixture(50_000.0, Some(&[1.1, 0.8])).is_none());
        assert!(fixture(50_000.0, Some(&[f64::NAN, 0.8])).is_none());
    }
}
