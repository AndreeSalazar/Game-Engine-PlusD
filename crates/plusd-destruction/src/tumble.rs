//! Single-axis rigid-body tumble for the wall demo. Translation is swept against
//! conservative boxes or convex prisms. Rotation is validated against nearby proxies.
use super::{
    Body, Bounds, DT, EPS, Piece, SleepSupport, StepStats, Structure, prism, terrain_support,
};

const REST_TICKS: u8 = 42;
const SUPPORT_GAP: f32 = 0.016;
const WAKE_COLLISION_SPEED: f32 = 0.85;
const WAKE_COLLISION_DELTA: f32 = 0.24;

fn footprint_overlap(upper: Bounds, lower: Bounds) -> bool {
    upper.overlap_on(lower, 0) && upper.overlap_on(lower, 2)
}

fn stable_body(body: &Body) -> bool {
    !body.piece.dynamic || body.sleep_on.is_some()
}

fn rests_on(upper: Bounds, lower: Bounds) -> bool {
    footprint_overlap(upper, lower) && (upper.min[1] - lower.max[1]).abs() <= SUPPORT_GAP
}

fn pair_supports(upper: &Body, lower: &Body, ub: Bounds, lb: Bounds) -> bool {
    if upper.hull.is_none() && lower.hull.is_none() {
        return rests_on(ub, lb);
    }
    if ub.center()[1] <= lb.center()[1] || !footprint_overlap(ub, lb) {
        return false;
    }
    prism::sweep(upper, lower, ub, lb, 1, -SUPPORT_GAP) > -SUPPORT_GAP + 0.00015
}
fn physical_bounds(b: &Body) -> Bounds {
    prism::bounds(b.piece, b.hull)
}
fn lever_ground(b: &Body) -> f32 {
    prism::lowest_arm(b).unwrap_or_else(|| low_corner_x(b.piece))
}

fn support_for(world: &Structure, id: usize, b: Bounds, floor: f32) -> Option<SleepSupport> {
    if (b.min[1] - floor).abs() <= SUPPORT_GAP {
        return Some(SleepSupport::Terrain);
    }
    world
        .bodies
        .iter()
        .enumerate()
        .find(|(j, other)| {
            *j != id
                && stable_body(other)
                && pair_supports(&world.bodies[id], other, b, physical_bounds(other))
        })
        .map(|(j, _)| SleepSupport::Body(j))
}

pub(super) fn bounds(piece: Piece) -> Bounds {
    let mut b = piece.original.translated(piece.translation);
    if piece.roll == 0.0 {
        return b;
    }
    let [x, y, z] = b.center();
    let [hx, hy, hz] = std::array::from_fn(|i| (b.max[i] - b.min[i]) * 0.5);
    let (s, c) = piece.roll.sin_cos();
    let w = c.abs() * hx + s.abs() * hy;
    let h = s.abs() * hx + c.abs() * hy;
    b.min = [x - w, y - h, z - hz];
    b.max = [x + w, y + h, z + hz];
    b
}

fn low_corner_x(p: Piece) -> f32 {
    let (s, c) = p.roll.sin_cos();
    // Contact switches corners on crossing an axis; avoid tiny flips around
    // flat rest feeding gravity back into the projected angular motion.
    if s.abs() < 0.019 || c.abs() < 0.019 {
        return 0.0;
    }
    let hx = (p.original.max[0] - p.original.min[0]) * 0.5;
    let hy = (p.original.max[1] - p.original.min[1]) * 0.5;
    -c * s.signum() * hx + s * c.signum() * hy
}
fn inertia(b: &Body) -> f32 {
    let x = b.piece.original.max[0] - b.piece.original.min[0];
    let y = b.piece.original.max[1] - b.piece.original.min[1];
    ((x * x + y * y) / 12.0).max(0.009)
}
fn add_spin(b: &mut Body, axis: usize, dv: f32, lever: f32) -> bool {
    let delta = if axis == 1 {
        dv * lever / inertia(b)
    } else if axis == 0 {
        -dv * lever / inertia(b)
    } else {
        0.0
    };
    if delta.abs() < 0.035 {
        return false;
    }
    b.spin = (b.spin + delta * 0.48).clamp(-10.0, 10.0);
    true
}
fn contact_arm(a: Bounds, b: Bounds, axis: usize) -> f32 {
    let i = 1 - axis;
    ((a.min[i].max(b.min[i]) + a.max[i].min(b.max[i])) * 0.5 - a.center()[i]).clamp(-0.70, 0.70)
}
fn overlaps_others(s: &Structure, id: usize, p: Piece, obstacles: &[Bounds]) -> bool {
    let hull = s.bodies[id].hull;
    s.bodies
        .iter()
        .enumerate()
        .any(|(j, other)| j != id && prism::overlaps(p, hull, other))
        || obstacles
            .iter()
            .any(|&o| prism::intersects_static(p, hull, o))
}

pub(super) fn kick(body: &mut Body, point: [f32; 3], strength: f32) {
    let c = body.piece.bounds().center();
    let offset = (point[0] - c[0]).clamp(-0.7, 0.7);
    let bias = if body.piece.tone < 0.5 { -0.11 } else { 0.11 };
    let vertical = (c[1] - point[1]).clamp(-1.0, 1.0);
    let spin = (offset + bias) * strength * 1.9 + vertical * 0.65;
    body.spin = (body.spin + spin).clamp(-8.0, 8.0);
}

impl Structure {
    pub(super) fn step_tumbling(
        &mut self,
        ground: impl Fn([f32; 2]) -> Option<f32>,
        obstacles: &[Bounds],
    ) -> StepStats {
        // Terrain is static within this solver. For piles, lose sleep when a
        // supporting proxy is displaced/released; wake propagates upwards.
        for i in 0..self.bodies.len() {
            if let Some(SleepSupport::Body(j)) = self.bodies[i].sleep_on
                && (!stable_body(&self.bodies[j])
                    || !pair_supports(
                        &self.bodies[i],
                        &self.bodies[j],
                        physical_bounds(&self.bodies[i]),
                        physical_bounds(&self.bodies[j]),
                    ))
            {
                self.bodies[i].wake();
            }
        }

        let mut out = StepStats::default();
        for i in 0..self.bodies.len() {
            if !self.bodies[i].piece.dynamic || self.bodies[i].sleep_on.is_some() {
                continue;
            }
            out.moving += 1;
            let previous = self.bodies[i].piece;
            self.bodies[i].velocity[1] = (self.bodies[i].velocity[1] - 9.81 * DT).max(-18.0);
            let mut grounded = false;
            for axis in [0, 2, 1] {
                let b = physical_bounds(&self.bodies[i]);
                let v = self.bodies[i].velocity[axis];
                let desired = v * DT;
                if desired.abs() < 1e-7 {
                    continue;
                }
                let mut shift = desired;
                let mut hit = None;
                for (j, other) in self.bodies.iter().enumerate().filter(|(j, _)| *j != i) {
                    let next = prism::sweep(
                        &self.bodies[i],
                        other,
                        b,
                        physical_bounds(other),
                        axis,
                        shift,
                    );
                    if (next - shift).abs() > 1e-7 {
                        shift = next;
                        hit = Some(j);
                    }
                    if shift == 0.0 {
                        break;
                    }
                }
                let static_shift = obstacles.iter().fold(shift, |d, &o| {
                    prism::sweep_static(&self.bodies[i], b, o, axis, d)
                });
                if (static_shift - shift).abs() > 1e-7 {
                    shift = static_shift;
                    hit = None;
                }
                if axis == 1 && shift < 0.0 {
                    let rest = (terrain_support(b, &ground) - b.min[1]).min(0.0);
                    if shift < rest {
                        shift = rest;
                        hit = None;
                        grounded = true;
                    }
                } else if axis != 1 && shift != 0.0 {
                    let mut next = b;
                    next.min[axis] += shift;
                    next.max[axis] += shift;
                    if terrain_support(next, &ground) > b.min[1] + 0.075 {
                        shift = 0.0;
                        hit = None;
                    }
                }
                self.bodies[i].piece.translation[axis] += shift;
                if (shift - desired).abs() <= EPS {
                    continue;
                }
                out.contacts += 1;
                let bounce = match self.bodies[i].piece.material {
                    super::Material::Masonry => 0.12,
                    super::Material::Stone => 0.08,
                    super::Material::Timber => 0.28,
                    super::Material::Steel => 0.21,
                };
                let mut next_v = if v.abs() > 0.5 { -bounce * v } else { 0.0 };
                let mut arm = if axis == 1 && grounded {
                    lever_ground(&self.bodies[i])
                } else {
                    0.0
                };
                if let Some(j) = hit {
                    let other = physical_bounds(&self.bodies[j]);
                    if axis < 2 {
                        arm = contact_arm(b, other, axis);
                    }
                    if self.bodies[j].piece.dynamic {
                        let relative = v - self.bodies[j].velocity[axis];
                        let receiver_asleep = self.bodies[j].sleep_on.is_some();
                        let closing_speed = relative * v.signum();
                        if closing_speed > 0.30 {
                            let mass = |p: &Body| {
                                p.volume * self.profiles.for_material(p.piece.material).density
                            };
                            let a = mass(&self.bodies[i]);
                            let m = mass(&self.bodies[j]);
                            let change = (1.0 + bounce) * relative * a / (a + m);
                            // Gravity's support impulses and minor brushes treat a sleeping
                            // proxy as static. A sufficiently strong hit moves it again.
                            if !receiver_asleep
                                || (closing_speed >= WAKE_COLLISION_SPEED
                                    && change.abs() >= WAKE_COLLISION_DELTA)
                            {
                                next_v = v - (1.0 + bounce) * relative * m / (a + m);
                                let other_arm = if axis < 2 {
                                    contact_arm(other, b, axis)
                                } else {
                                    0.0
                                };
                                let receiver = &mut self.bodies[j];
                                receiver.velocity[axis] =
                                    (receiver.velocity[axis] + change).clamp(-12.0, 12.0);
                                receiver.wake();
                                if add_spin(receiver, axis, change, other_arm) {
                                    out.angular_contacts += 1;
                                }
                                out.transfers += 1;
                            }
                        }
                    }
                }
                let body = &mut self.bodies[i];
                body.velocity[axis] = next_v;
                if (next_v - v).abs() >= 0.32 && add_spin(body, axis, next_v - v, arm) {
                    out.angular_contacts += 1;
                }
                if axis == 1 && v < 0.0 {
                    let slip = match body.piece.material {
                        super::Material::Stone => 0.927,
                        super::Material::Timber => 0.973,
                        _ => 0.955,
                    };
                    body.velocity[0] *= slip;
                    body.velocity[2] *= slip;
                }
            }
            let b = physical_bounds(&self.bodies[i]);
            let floor = terrain_support(b, &ground);
            let support = support_for(self, i, b, floor);
            grounded |= support.is_some() && self.bodies[i].velocity[1].abs() < 0.35;
            let body_support = match support {
                Some(SleepSupport::Body(j))
                    if self.bodies[i].hull.is_none() && self.bodies[j].hull.is_none() =>
                {
                    Some(physical_bounds(&self.bodies[j]))
                }
                _ => None,
            };
            let mut part = self.bodies[i].piece;
            {
                let body = &mut self.bodies[i];
                body.spin *= if grounded { 0.93 } else { 0.996 };
                if grounded && body.velocity[1].abs() < 0.35 {
                    body.spin = (body.spin + 9.81 * lever_ground(body) / inertia(body) * DT * 0.42)
                        .clamp(-9.0, 9.0);
                }
            }
            let spin = self.bodies[i].spin;
            let delta = spin * DT;
            if delta.abs() > 0.00010 {
                let mut applied = false;
                for scale in [1.0, 0.5, 0.25] {
                    part.roll = (self.bodies[i].piece.roll + delta * scale + std::f32::consts::PI)
                        .rem_euclid(std::f32::consts::TAU)
                        - std::f32::consts::PI;
                    part.translation = self.bodies[i].piece.translation;
                    let hull = self.bodies[i].hull;
                    let candidate = prism::bounds(part, hull);
                    let mut candidate_floor = terrain_support(candidate, &ground);
                    if let Some(lower) = body_support.filter(|&b| footprint_overlap(candidate, b)) {
                        candidate_floor = candidate_floor.max(lower.max[1]);
                    }
                    if grounded && candidate_floor.is_finite() {
                        // Roll over the contact edge rather than rotating through the terrain.
                        part.translation[1] +=
                            (candidate_floor - candidate.min[1]).clamp(-0.037, 0.037);
                    } else if candidate.min[1] < candidate_floor - EPS {
                        continue;
                    }
                    let proposed = prism::bounds(part, hull);
                    if proposed.min[1] >= candidate_floor - EPS
                        && !overlaps_others(self, i, part, obstacles)
                    {
                        self.bodies[i].piece = part;
                        applied = true;
                        break;
                    }
                }
                if !applied {
                    self.bodies[i].spin *= 0.23;
                }
            }
            // Debounce only genuine support. Airborne bodies that happen to
            // reach a slow apex cannot be frozen, and a previous support
            // cannot pin a piece that rolled out of reach during this tick.
            let current = self.bodies[i].piece;
            let moved2 = current
                .translation
                .iter()
                .zip(previous.translation)
                .map(|(a, b)| (a - b).powi(2))
                .sum::<f32>();
            let roll_delta = current.roll - previous.roll;
            let moved_angle = roll_delta.sin().abs();
            let settled = self.bodies[i].velocity.iter().all(|v| v.abs() < 0.095)
                && moved2 < (0.105 * DT).powi(2)
                && moved_angle < 0.0018;
            let final_support = if settled {
                let hull = physical_bounds(&self.bodies[i]);
                if hull == b {
                    support
                } else {
                    support_for(self, i, hull, terrain_support(hull, &ground))
                }
            } else {
                None
            };
            let body = &mut self.bodies[i];
            if body.spin.abs() < 0.009 {
                body.spin = 0.0;
            }
            if let Some(support) = final_support {
                body.quiet = body.quiet.saturating_add(1);
                if body.quiet >= REST_TICKS {
                    body.sleep_on = Some(support);
                    body.velocity = [0.0; 3];
                    body.spin = 0.0;
                }
            } else {
                body.quiet = 0;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CookedPiece, Material, Profiles};
    fn dormant_fixture(a: [f32; 3], b: [f32; 3]) -> Structure {
        let plate = |center| CookedPiece {
            bounds: Bounds::from_center(center, [0.25, 0.25, 0.24]),
            volume: 0.12,
            anchored: true,
        };
        let mut site = Structure::from_cooked(
            &[plate(a), plate(b)],
            &[],
            Material::Timber,
            Profiles::default(),
            [0.0; 3],
        )
        .unwrap()
        .with_tumble();
        for body in &mut site.bodies {
            body.piece.dynamic = true;
            body.anchored = false;
        }
        site
    }

    #[test]
    fn rubble_falls_before_sleeping_and_keeps_its_pose_and_proxy() {
        let mut site = dormant_fixture([0.0, 1.65, 0.0], [3.0, 0.25, 0.0]);
        // An unsupported low instantaneous speed is not a sleeping state.
        for _ in 0..12 {
            site.step(|_| Some(0.0), &[]);
            assert!(!site.is_sleeping(0));
        }
        assert!(site.pieces().next().unwrap().translation[1] < 0.0);
        for _ in 0..500 {
            site.step(|_| Some(0.0), &[]);
        }
        assert_eq!(site.sleeping(), 2);
        assert_eq!(site.moving(), 0);
        let snapshot = site.pieces().collect::<Vec<_>>();
        assert!(snapshot.iter().all(|p| p.dynamic));
        for _ in 0..180 {
            assert_eq!(site.step(|_| Some(0.0), &[]).contacts, 0);
        }
        assert_eq!(site.pieces().collect::<Vec<_>>(), snapshot);
        assert!(!site.is_sleeping(999));
        // Direct point hits wake settled pieces even when no bonds remain.
        site.fracture(snapshot[0].bounds().center(), 4.0);
        assert!(!site.is_sleeping(0) && site.is_sleeping(1));
    }

    #[test]
    fn weak_contact_does_not_wake_but_strong_contact_moves_a_sleeper() {
        let mut site = dormant_fixture([0.0, 0.25, 0.0], [0.535, 0.25, 0.0]);
        for _ in 0..75 {
            site.step(|_| Some(0.0), &[]);
        }
        assert_eq!(site.sleeping(), 2);
        let stationary = site.pieces().nth(1).unwrap();
        site.bodies[0].wake();
        site.bodies[0].velocity[0] = 0.60;
        for _ in 0..105 {
            site.step(|_| Some(0.0), &[]);
        }
        assert!(site.is_sleeping(1));
        assert_eq!(site.pieces().nth(1).unwrap(), stationary);
        // The source did reach the sleeping collision proxy.
        assert!((site.bodies[0].piece.bounds().max[0] - stationary.bounds().min[0]).abs() < 0.005);
        let impulse = crate::Impulse::new([1.0, 0.0, 0.0], 210.0).unwrap();
        assert!(site.push(0, impulse) && !site.is_sleeping(0));
        assert!(site.step(|_| Some(0.0), &[]).transfers > 0);
        assert!(!site.is_sleeping(1));
        assert!(site.pieces().nth(1).unwrap().translation[0] > 0.0);
    }

    #[test]
    fn piled_rubble_sleeps_and_loses_support_when_its_base_wakes() {
        let mut site = dormant_fixture([0.0, 0.25, 0.0], [0.0, 0.75, 0.0]);
        for _ in 0..80 {
            site.step(|_| Some(0.0), &[]);
        }
        assert!(site.is_sleeping(0));
        assert!(
            !site.is_sleeping(1),
            "upper must debounce on stable base first"
        );
        for _ in 0..75 {
            site.step(|_| Some(0.0), &[]);
        }
        assert_eq!(site.sleeping(), 2);
        assert!(matches!(
            site.bodies[1].sleep_on,
            Some(SleepSupport::Body(0))
        ));
        let push = crate::Impulse::new([1.0, 0.0, 0.0], 530.0).unwrap();
        assert!(site.push(0, push));
        site.step(|_| Some(0.0), &[]);
        assert!(!site.is_sleeping(1));
        for _ in 0..820 {
            site.step(|_| Some(0.0), &[]);
        }
        assert_eq!(site.sleeping(), 2);
        assert!(site.pieces().nth(1).unwrap().translation[1] < -0.45);
    }

    #[test]
    fn rolled_proxy_and_contacts_settle_without_entering_ground() {
        let box_at = |x, y| CookedPiece {
            bounds: Bounds::from_center([x, y, 0.0], [0.49, 0.48, 0.20]),
            volume: 0.37632,
            anchored: true,
        };
        let mut s = Structure::from_cooked(
            &[box_at(0.0, 1.45), box_at(2.0, 0.48)],
            &[],
            Material::Masonry,
            Profiles::default(),
            [0.0; 3],
        )
        .unwrap()
        .with_tumble();
        s.fracture([-0.36, 1.64, 0.3], 4.6);
        let mut changed = false;
        let mut torques = 0;
        for _ in 0..720 {
            torques += s.step(|_| Some(0.0), &[]).angular_contacts;
            changed |= s.pieces().any(|p| p.roll.abs() > 0.30);
        }
        assert!(changed && torques > 0);
        assert!(s.sleeping() > 0 && s.moving() == 0);
        assert!(s.pieces().all(|p| p.bounds().min[1] >= -0.003));
    }
    #[test]
    fn rubble_can_transmit_linear_impulse_to_other_rubble() {
        let a = CookedPiece {
            bounds: Bounds::from_center([0.0, 0.29, 0.0], [0.25, 0.29, 0.26]),
            volume: 0.15,
            anchored: true,
        };
        let b = CookedPiece {
            bounds: a.bounds.translated([0.84, 0.0, 0.0]),
            ..a
        };
        let mut s = Structure::from_cooked(
            &[a, b],
            &[],
            Material::Timber,
            Profiles::default(),
            [0.0; 3],
        )
        .unwrap()
        .with_tumble();
        s.bodies[0].piece.dynamic = true;
        s.bodies[1].piece.dynamic = true;
        s.bodies[0].velocity[0] = 5.0;
        let exchanges = (0..36)
            .map(|_| s.step(|_| Some(0.0), &[]).transfers)
            .sum::<u32>();
        assert!(exchanges > 0 && s.bodies[1].piece.translation[0] > 0.10);
    }
}
