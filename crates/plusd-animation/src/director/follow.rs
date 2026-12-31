//! Presentation-only, bounded rotational follow-through for authored joints.
use super::{Director, resolve_pose};
use alloc::vec::Vec;
use glam::Quat;

#[derive(Clone, Copy, Debug)]
#[cfg_attr(
    feature = "recipe",
    derive(serde::Deserialize),
    serde(deny_unknown_fields)
)]
pub struct FollowJoint {
    pub joint: usize,
    /// Seconds to halve the error when the target rotation is fixed.
    pub half_life: f32,
    /// Maximum residual angular lag, radians.
    pub max_lag: f32,
}
#[cfg_attr(
    feature = "recipe",
    derive(serde::Deserialize),
    serde(deny_unknown_fields)
)]
pub struct FollowRecipe {
    pub joints: Vec<FollowJoint>,
    #[cfg_attr(feature = "recipe", serde(default))]
    pub protected: Vec<usize>,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct FollowReport {
    pub filtered: u32,
    pub max_lag: f32,
}
struct JointState {
    spec: FollowJoint,
    value: Option<Quat>,
}
/// Tracks local rotations only. The explicitly protected joint and its entire
/// ancestor path may not be filtered. No translation, scale, hierarchy, input,
/// simulation, or clip-clock changes. All scratch allocated on construction.
pub struct SecondaryPose {
    nodes: usize,
    states: Vec<JointState>,
}
impl SecondaryPose {
    pub fn new(d: &Director, recipe: FollowRecipe) -> Result<Self, &'static str> {
        let nodes = d.model.nodes.len();
        if recipe.joints.len() > 64
            || recipe.protected.len() > 512
            || recipe.protected.iter().any(|i| *i >= nodes)
        {
            return Err("invalid secondary pose budget");
        }
        let mut states: Vec<JointState> = Vec::with_capacity(recipe.joints.len());
        for j in recipe.joints {
            if j.joint >= nodes
                || d.model.nodes[j.joint].parent.is_none()
                || !(0.005..=0.4).contains(&j.half_life)
                || !(0.001..=0.65).contains(&j.max_lag)
                || states.iter().any(|s| s.spec.joint == j.joint)
            {
                return Err("invalid secondary joint");
            }
            for &p in &recipe.protected {
                let mut cursor = Some(p);
                while let Some(i) = cursor {
                    if i == j.joint {
                        return Err("secondary joint affects protected contact");
                    }
                    cursor = d.model.nodes[i].parent;
                }
            }
            states.push(JointState {
                spec: j,
                value: None,
            });
        }
        Ok(Self { nodes, states })
    }
    /// Discard history after an explicit discontinuity. First sample is exact.
    pub fn reset(&mut self) {
        for s in &mut self.states {
            s.value = None;
        }
    }
    /// Call on the freshly evaluated local target, before IK. Large tick gaps
    /// snap to the target instead of transporting stale decorative rotations.
    pub fn apply(&mut self, d: &mut Director, dt: f32) -> Result<FollowReport, &'static str> {
        if !dt.is_finite() || dt < 0. || d.mixed.transforms.len() != self.nodes {
            return Err("invalid secondary tick");
        }
        if dt >= 0.25 {
            self.reset();
        }
        let mut report = FollowReport::default();
        for s in &mut self.states {
            let original = d.mixed.transforms[s.spec.joint].rotation;
            let target = Quat::from_array(original).normalize();
            let Some(mut previous) = s.value else {
                s.value = Some(target);
                continue;
            };
            if target.dot(previous) < 0. {
                previous = -previous;
            }
            let weight = libm::exp2f(-dt / s.spec.half_life);
            let mut value = target.slerp(previous, weight).normalize();
            let mut delta = value * target.conjugate();
            if delta.w < 0. {
                delta = -delta;
            }
            let angle = delta.to_scaled_axis().length();
            if angle < 0.0001 {
                s.value = Some(target);
                continue;
            }
            if angle > s.spec.max_lag {
                value = target.slerp(value, s.spec.max_lag / angle).normalize();
            }
            s.value = Some(value);
            d.mixed.transforms[s.spec.joint].rotation = value.to_array();
            report.filtered += 1;
            report.max_lag = report.max_lag.max(angle.min(s.spec.max_lag));
        }
        if report.filtered > 0 {
            resolve_pose(
                &d.model.nodes,
                &d.model.order,
                &d.mixed.transforms,
                &d.mixed.scales,
                &mut d.model.pose,
            );
        }
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Animator, Interpolation, Keys, Node, PhasePolicy, Playback, Track, Transform};
    use alloc::vec;
    fn fixture() -> Director {
        let rest = Transform {
            translation: [0.; 3],
            rotation: [0., 0., 0., 1.],
            scale: 1.,
        };
        let nodes = vec![
            Node { parent: None, rest },
            Node {
                parent: Some(0),
                rest,
            },
            Node {
                parent: Some(0),
                rest,
            },
            Node {
                parent: Some(1),
                rest,
            },
        ];
        let tr = |i, x| Track {
            node: i,
            times: vec![0., 1.],
            keys: Keys::Rotation(vec![Quat::from_rotation_y(x).to_array(); 2]),
            interpolation: Interpolation::Linear,
        };
        Director::new(
            Animator::new(
                nodes,
                vec![vec![tr(1, 0.), tr(2, 0.)], vec![tr(1, 1.), tr(2, 0.4)]],
            )
            .unwrap(),
        )
    }
    fn spec(i: usize) -> FollowJoint {
        FollowJoint {
            joint: i,
            half_life: 0.1,
            max_lag: 0.5,
        }
    }
    fn target(d: &mut Director) {
        d.play_base(1, Playback::Once, 1., 0., PhasePolicy::Restart)
            .unwrap();
        d.compose_phase_layers(&[]).unwrap();
    }
    #[test]
    fn protects_contacts_and_rejects_invalid_recipe() {
        let d = fixture();
        for recipe in [
            FollowRecipe {
                joints: vec![spec(0)],
                protected: vec![],
            },
            FollowRecipe {
                joints: vec![spec(1)],
                protected: vec![3],
            },
            FollowRecipe {
                joints: vec![spec(1), spec(1)],
                protected: vec![],
            },
            FollowRecipe {
                joints: vec![FollowJoint {
                    joint: 1,
                    half_life: f32::NAN,
                    max_lag: 0.5,
                }],
                protected: vec![],
            },
        ] {
            assert!(SecondaryPose::new(&d, recipe).is_err());
        }
        assert!(
            SecondaryPose::new(
                &d,
                FollowRecipe {
                    joints: vec![spec(1)],
                    protected: vec![2]
                }
            )
            .is_ok()
        );
    }
    #[test]
    fn bounded_lag_preserves_root_contact_and_clock_then_converges() {
        let mut d = fixture();
        let mut f = SecondaryPose::new(
            &d,
            FollowRecipe {
                joints: vec![spec(1)],
                protected: vec![2],
            },
        )
        .unwrap();
        assert_eq!(f.apply(&mut d, 0.016).unwrap().filtered, 0);
        target(&mut d);
        let expected = d.pose().to_vec();
        let phase = d.base_phase();
        let r = f.apply(&mut d, 0.016).unwrap();
        assert_eq!(r.filtered, 1);
        assert!(r.max_lag <= 0.5);
        assert_eq!(d.pose()[0], expected[0]);
        assert_eq!(d.pose()[2], expected[2]);
        assert_ne!(d.pose()[1], expected[1]);
        assert_eq!(d.base_phase(), phase);
        for _ in 0..200 {
            target(&mut d);
            let _ = f.apply(&mut d, 0.02).unwrap();
        }
        target(&mut d);
        assert_eq!(f.apply(&mut d, 0.02).unwrap().filtered, 0);
        assert_eq!(d.pose(), expected);
        assert!(f.apply(&mut d, f32::NAN).is_err());
        f.reset();
        target(&mut d);
        assert_eq!(f.apply(&mut d, 0.0).unwrap().filtered, 0);
    }
}
