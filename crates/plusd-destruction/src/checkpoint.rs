//! Serializable live state for bounded authored 3D rigid destruction.
use super::{
    Body, Bond, CookedPiece, MAX_PIECES, Material, Piece, Profiles, RigidHull, SleepSupport,
    Structure,
};
use crate::rubble_role::RetiredRole;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RigidCheckpoint {
    bodies: Vec<BodyState>,
    joints: Vec<JointState>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct BodyState {
    translation: [f32; 3],
    orientation: [f32; 4],
    velocity: [f32; 3],
    angular: [f32; 3],
    tone: f32,
    quiet: u8,
    sleep: Option<Support>,
    anchored: bool,
    dynamic: bool,
    chipped: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    retired: Option<RetiredRole>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Support {
    Terrain,
    Body(usize),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct JointState {
    ends: [usize; 2],
    strength: f32,
    intact: bool,
}

impl Structure {
    pub fn rigid_checkpoint(&self) -> Option<RigidCheckpoint> {
        if self.rigid3.is_none()
            || self.support.is_some()
            || self.bodies.iter().any(|b| b.piece.free_prop)
        {
            return None;
        }
        Some(RigidCheckpoint {
            bodies: self
                .bodies
                .iter()
                .map(|b| BodyState {
                    translation: b.piece.translation,
                    orientation: b.orientation,
                    velocity: b.velocity,
                    angular: b.angular,
                    tone: b.piece.tone,
                    quiet: b.quiet,
                    anchored: b.anchored,
                    dynamic: b.piece.dynamic,
                    chipped: b.piece.chipped,
                    retired: b.retired,
                    sleep: b.sleep_on.map(|s| match s {
                        SleepSupport::Terrain => Support::Terrain,
                        SleepSupport::Body(i) => Support::Body(i),
                    }),
                })
                .collect(),
            joints: self
                .bonds
                .iter()
                .map(|j| JointState {
                    ends: [j.a, j.b],
                    strength: j.strength,
                    intact: j.intact,
                })
                .collect(),
        })
    }

    /// Restore using the exact revised mesh's bounds and convex hulls, without impulses or stepping.
    /// The base joint keys bind saved joint state to the authored wall; revised hulls may overlap in rest AABB.
    pub fn from_rigid_checkpoint(
        saved: &RigidCheckpoint,
        parts: Vec<(CookedPiece, RigidHull)>,
        joints: &[[usize; 2]],
        material: Material,
        profiles: Profiles,
        impact_seed: u32,
    ) -> Option<Self> {
        let count = parts.len();
        if !(2..=MAX_PIECES).contains(&count)
            || saved.bodies.len() != count
            || saved.joints.len() != joints.len()
            || joints.len() > count * 8
        {
            return None;
        }
        let mut bodies = Vec::with_capacity(count);
        let mut hulls = Vec::with_capacity(count);
        for (id, ((part, hull), b)) in parts.into_iter().zip(&saved.bodies).enumerate() {
            let q = b.orientation.iter().map(|x| x * x).sum::<f32>();
            if !(0.999..=1.001).contains(&q)
                || !b
                    .translation
                    .iter()
                    .all(|x| (-10_000.0..=10_000.0).contains(x))
                || !b
                    .velocity
                    .iter()
                    .chain(&b.angular)
                    .all(|x| (-100.0..=100.0).contains(x))
                || !(0.0..=1.0).contains(&b.tone)
                || (b.anchored && (!part.anchored || b.dynamic))
                || b.sleep.is_some() && !b.dynamic
                || b.retired.is_some() && !matches!(b.sleep, Some(Support::Terrain))
                || !part.volume.is_finite()
                || part.volume <= 0.0
                || !hull.fits(part.bounds)
                || (hull.volume - part.volume).abs() > part.volume * 0.002
            {
                return None;
            }
            let sleep_on = match b.sleep {
                None => None,
                Some(Support::Terrain) => Some(SleepSupport::Terrain),
                Some(Support::Body(other)) if other < count && other != id => {
                    Some(SleepSupport::Body(other))
                }
                _ => return None,
            };
            bodies.push(Body {
                piece: Piece {
                    id,
                    original: part.bounds,
                    material,
                    free_prop: false,
                    tone: b.tone,
                    dynamic: b.dynamic,
                    chipped: b.chipped,
                    translation: b.translation,
                    roll: 0.0,
                },
                anchored: b.anchored,
                volume: part.volume,
                velocity: b.velocity,
                angular: b.angular,
                spin: 0.0,
                orientation: b.orientation,
                quiet: b.quiet,
                sleep_on,
                retired: b.retired,
                hull: None,
            });
            hulls.push(hull);
        }
        for id in 0..count {
            let mut current = id;
            for _ in 0..=count {
                if let Some(SleepSupport::Body(next)) = bodies[current].sleep_on {
                    if bodies[next].retired == Some(RetiredRole::Visual)
                        || bodies[next].piece.dynamic && bodies[next].sleep_on.is_none()
                    {
                        return None;
                    }
                    current = next;
                } else {
                    break;
                }
            }
            if matches!(bodies[current].sleep_on, Some(SleepSupport::Body(_))) {
                return None;
            }
        }
        let mut bonds = Vec::with_capacity(joints.len());
        for (j, &[a, b]) in saved.joints.iter().zip(joints) {
            if j.ends != [a, b]
                || a >= b
                || b >= count
                || !(0.0..=10.0).contains(&j.strength)
                || j.strength == 0.0
            {
                return None;
            }
            bonds.push(Bond {
                a,
                b,
                strength: j.strength,
                intact: j.intact,
            });
        }
        let mut body = Self {
            bodies,
            bonds,
            profiles,
            allow_chips: true,
            impact_seed: Some(impact_seed),
            tumble: false,
            rigid3: None,
            support: None,
        }
        .with_rigid3();
        body.rigid3.as_mut()?.hulls = hulls;
        Some(body)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::Bounds;

    #[test]
    fn resumes_a_moving_part_and_rejects_invalid_support() {
        let parts = [
            CookedPiece {
                bounds: Bounds {
                    min: [0.0; 3],
                    max: [1.0; 3],
                },
                volume: 1.0,
                anchored: true,
            },
            CookedPiece {
                bounds: Bounds {
                    min: [0.0, 2.0, 0.0],
                    max: [1.0, 3.0, 1.0],
                },
                volume: 1.0,
                anchored: true,
            },
        ];
        let material = Material::Stone;
        let profiles = Profiles::default();
        let mut original = Structure::from_cooked(&parts, &[], material, profiles, [0.0; 3])
            .unwrap()
            .with_rigid3()
            .with_material_spall()
            .with_impact_field(4);
        original.bodies[1].piece.dynamic = true;
        original.bodies[1].anchored = false;
        original.bodies[1].velocity = [0.2, -1.25, 0.15];
        original.bodies[1].angular = [0.2, 0.3, 0.7];
        let build = |held: &RigidCheckpoint| {
            Structure::from_rigid_checkpoint(
                held,
                parts.map(|p| (p, RigidHull::cuboid(p.bounds))).to_vec(),
                &[],
                material,
                profiles,
                4,
            )
        };
        let held = original.rigid_checkpoint().unwrap();
        let mut copy = build(&held).unwrap();
        assert_eq!(copy.moving(), 1);
        for _ in 0..160 {
            original.step(|_| Some(0.0), &[]);
            copy.step(|_| Some(0.0), &[]);
            assert_eq!(copy.collider_bounds(1), original.collider_bounds(1));
            assert_eq!(copy.orientation_3d(1), original.orientation_3d(1));
        }
        let mut broken = held;
        broken.bodies[1].sleep = Some(Support::Body(1));
        assert!(build(&broken).is_none());
        broken.bodies[1].sleep = None;
        broken.bodies[1].orientation = [0.0; 4];
        assert!(build(&broken).is_none());
    }
}
