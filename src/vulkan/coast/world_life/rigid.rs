//! Glue between authored world actors, the load solver, and rigid render poses.
use super::{Actor, Building, V};
use plusd_destruction::{Bounds, Impulse};
use std::collections::HashSet;
type Pair = (u32, u32, usize);

pub(super) fn rotate(q: [f32; 4], p: V) -> V {
    let cross = |a: V, b: V| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let v = [q[0], q[1], q[2]];
    let t = cross(v, p).map(|x| 2.0 * x);
    let u = cross(v, t);
    std::array::from_fn(|i| p[i] + t[i] * q[3] + u[i])
}

/// A stationary/slow actor applies a vertical game force only while its
/// authored footprint touches an intact top face. Share across the highest
/// supports by overlap area; never multiply one actor's weight per piece.
pub(super) fn apply_weights(buildings: &mut [Building], actors: &[Actor], tick: u64) {
    if !buildings.iter().any(|b| b.body.support_probe().is_some()) {
        return;
    }
    let mut weights = vec![[0.0_f64; 64]; buildings.len()];
    for a in actors.iter().filter(|a| a.weight_n > 0.0) {
        let p = a.position(tick);
        let foot = p[1] - a.half[1];
        let mut candidates = Vec::new();
        let mut highest = f32::NEG_INFINITY;
        for (bi, b) in buildings.iter().enumerate() {
            // Non-load-bearing geometry can still block a lower support; it
            // simply carries no external solver force.
            for part in b.body.pieces().filter(|p| !p.dynamic) {
                let Some(bounds) = b.body.collider_bounds(part.id) else {
                    continue;
                };
                if (bounds.max[1] - foot).abs() > 0.035 {
                    continue;
                }
                let area = [0, 2]
                    .into_iter()
                    .map(|i| {
                        (bounds.max[i].min(p[i] + a.half[i]) - bounds.min[i].max(p[i] - a.half[i]))
                            .max(0.0)
                    })
                    .product::<f32>();
                if area <= 1e-6 {
                    continue;
                }
                highest = highest.max(bounds.max[1]);
                candidates.push((bi, part.id, bounds.max[1], f64::from(area)));
            }
        }
        let total = candidates
            .iter()
            .filter(|c| highest - c.2 < 0.005)
            .map(|c| c.3)
            .sum::<f64>();
        if total <= 0.0 {
            continue;
        }
        for (bi, id, top, area) in candidates {
            if highest - top < 0.005 {
                weights[bi][id] += a.weight_n * area / total;
            }
        }
    }
    for (b, forces) in buildings.iter_mut().zip(weights) {
        if b.body.support_probe().is_none() {
            continue;
        }
        let count = b.body.pieces().len();
        for (id, force) in forces.into_iter().enumerate().take(count) {
            b.body.set_support_force(id, force);
        }
    }
}

/// Detached bodies are contacted using the real rotated convex shape, not
/// merely its enclosing AABB. A continuous push is debounced per fragment.
pub(super) fn push_debris(
    b: &mut Building,
    a: &Actor,
    start: V,
    end: V,
    speed: f32,
    old: &HashSet<Pair>,
    next: &mut HashSet<Pair>,
) -> u64 {
    let query = Bounds::from_center(end, a.half);
    let hits: Vec<_> = b
        .body
        .pieces()
        .filter(|p| p.dynamic && b.body.overlaps_box(p.id, query))
        .map(|p| p.id)
        .collect();
    let mut count = 0;
    for id in hits {
        let pair = (a.id, b.id, id);
        next.insert(pair);
        if old.contains(&pair) || speed < 0.01 {
            continue;
        }
        let Some(bounds) = b.body.collider_bounds(id) else {
            continue;
        };
        let point = std::array::from_fn(|i| end[i].clamp(bounds.min[i], bounds.max[i]));
        let direction = std::array::from_fn(|i| end[i] - start[i]);
        let Some(impulse) = Impulse::new(direction, (a.load * speed * 4.0).clamp(0.01, 4000.0))
        else {
            continue;
        };
        if b.body.push_rigid_at(id, point, impulse) {
            count += 1;
        }
    }
    count
}

/// Intact, adjacent structures are static obstacles for falling rubble.
/// Dynamic-dynamic contact remains inside a single authored structure island;
/// the bounded neighbor selection never treats another moving fragment as static.
pub(super) fn static_neighbors(buildings: &[Building]) -> Vec<Vec<Bounds>> {
    let statics: Vec<_> = buildings
        .iter()
        .flat_map(|b| {
            b.body
                .pieces()
                .filter(|p| !p.dynamic)
                .filter_map(move |p| b.body.collider_bounds(p.id).map(|bounds| (b.id, bounds)))
        })
        .collect();
    buildings
        .iter()
        .map(|b| {
            if b.body.moving() == 0 && !b.body.support_active() {
                return Vec::new();
            }
            let moving: Vec<_> = b
                .body
                .pieces()
                .filter(|p| p.dynamic)
                .filter_map(|p| b.body.collider_bounds(p.id))
                .collect();
            let mut candidates: Vec<_> = statics
                .iter()
                .filter(|(id, _)| *id != b.id)
                .filter_map(|(_, bounds)| {
                    let d = moving
                        .iter()
                        .map(|a| {
                            (0..3)
                                .map(|i| {
                                    (a.min[i] - bounds.max[i])
                                        .max(bounds.min[i] - a.max[i])
                                        .max(0.0)
                                        .powi(2)
                                })
                                .sum::<f32>()
                        })
                        .fold(f32::INFINITY, f32::min);
                    (d < 4.0).then_some((d, *bounds))
                })
                .collect();
            candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
            candidates.into_iter().take(64).map(|(_, b)| b).collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quaternion_applies_to_vertices_and_normals() {
        let q = [
            0.0,
            0.0,
            std::f32::consts::FRAC_1_SQRT_2,
            std::f32::consts::FRAC_1_SQRT_2,
        ];
        let v = rotate(q, [1., 0., 0.]);
        assert!(v[0].abs() < 1e-6 && (v[1] - 1.).abs() < 1e-6);
    }
}
