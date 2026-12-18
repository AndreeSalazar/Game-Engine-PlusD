//! Single-axis rigid-body tumble for the wall demo. Translation is swept against
//! conservative rotated boxes. Angular sweeps keep those boxes out of other bodies.
use super::{Body, Bounds, DT, EPS, Piece, StepStats, Structure, sweep_axis, terrain_support};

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
    if s.abs() < 0.005 || c.abs() < 0.005 {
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
fn overlaps_others(s: &Structure, id: usize, b: Bounds, obstacles: &[Bounds]) -> bool {
    s.bodies
        .iter()
        .enumerate()
        .any(|(j, other)| j != id && b.overlaps(other.piece.bounds()))
        || obstacles.iter().any(|&o| b.overlaps(o))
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
        let mut out = StepStats::default();
        for i in 0..self.bodies.len() {
            if !self.bodies[i].piece.dynamic || self.bodies[i].quiet >= 30 {
                continue;
            }
            out.moving += 1;
            self.bodies[i].velocity[1] = (self.bodies[i].velocity[1] - 9.81 * DT).max(-18.0);
            let mut grounded = false;
            for axis in [0, 2, 1] {
                let b = self.bodies[i].piece.bounds();
                let v = self.bodies[i].velocity[axis];
                let desired = v * DT;
                if desired.abs() < 1e-7 {
                    continue;
                }
                let mut shift = desired;
                let mut hit = None;
                for (j, other) in self.bodies.iter().enumerate().filter(|(j, _)| *j != i) {
                    let next = sweep_axis(b, axis, shift, std::iter::once(other.piece.bounds()));
                    if (next - shift).abs() > 1e-7 {
                        shift = next;
                        hit = Some(j);
                    }
                    if shift == 0.0 {
                        break;
                    }
                }
                let static_shift = sweep_axis(b, axis, shift, obstacles.iter().copied());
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
                    low_corner_x(self.bodies[i].piece)
                } else {
                    0.0
                };
                if let Some(j) = hit {
                    let other = self.bodies[j].piece.bounds();
                    if axis < 2 {
                        arm = contact_arm(b, other, axis);
                    }
                    if self.bodies[j].piece.dynamic {
                        let relative = v - self.bodies[j].velocity[axis];
                        if relative * v.signum() > 0.30 {
                            let mass = |p: &Body| {
                                p.volume * self.profiles.for_material(p.piece.material).density
                            };
                            let a = mass(&self.bodies[i]);
                            let m = mass(&self.bodies[j]);
                            let change = (1.0 + bounce) * relative * a / (a + m);
                            next_v = v - (1.0 + bounce) * relative * m / (a + m);
                            let other_arm = if axis < 2 {
                                contact_arm(other, b, axis)
                            } else {
                                0.0
                            };
                            let receiver = &mut self.bodies[j];
                            receiver.velocity[axis] =
                                (receiver.velocity[axis] + change).clamp(-12.0, 12.0);
                            receiver.quiet = 0;
                            if add_spin(receiver, axis, change, other_arm) {
                                out.angular_contacts += 1;
                            }
                            out.transfers += 1;
                        }
                    }
                }
                let body = &mut self.bodies[i];
                body.velocity[axis] = next_v;
                if add_spin(body, axis, next_v - v, arm) {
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
            let b = self.bodies[i].piece.bounds();
            let floor = terrain_support(b, &ground);
            grounded |= (b.min[1] - floor).abs() < 0.018 && self.bodies[i].velocity[1].abs() < 0.35;
            let mut part = self.bodies[i].piece;
            {
                let body = &mut self.bodies[i];
                body.spin *= if grounded { 0.93 } else { 0.996 };
                if grounded && body.velocity[1].abs() < 0.35 {
                    body.spin = (body.spin
                        + 9.81 * low_corner_x(body.piece) / inertia(body) * DT * 0.42)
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
                    let candidate = part.bounds();
                    let candidate_floor = terrain_support(candidate, &ground);
                    if grounded && candidate_floor.is_finite() {
                        // Roll over the contact edge rather than rotating through the terrain.
                        part.translation[1] +=
                            (candidate_floor - candidate.min[1]).clamp(-0.037, 0.037);
                    } else if candidate.min[1] < candidate_floor - EPS {
                        continue;
                    }
                    let proposed = part.bounds();
                    if proposed.min[1] >= candidate_floor - EPS
                        && !overlaps_others(self, i, proposed, obstacles)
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
            let body = &mut self.bodies[i];
            if body.spin.abs() < 0.009 {
                body.spin = 0.0;
            }
            if grounded && body.spin.abs() < 0.12 && body.velocity.iter().all(|v| v.abs() < 0.10) {
                body.quiet = body.quiet.saturating_add(1);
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
