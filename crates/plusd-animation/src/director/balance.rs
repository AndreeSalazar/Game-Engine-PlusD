//! Art-directed whole-body response to bounded presentation signals.
use super::{Director, resolve_pose};
use alloc::vec::Vec;
use glam::{Quat, Vec3};

#[derive(Clone, Copy, Debug)]
#[cfg_attr(
    feature = "recipe",
    derive(serde::Deserialize),
    serde(deny_unknown_fields)
)]
pub struct BalanceJoint {
    pub joint: usize,
    /// Local scaled-axis vectors (radians): for each of three host signals.
    pub response: [[f32; 3]; 3],
    pub half_life: f32,
    pub max_angle: f32,
}
#[cfg_attr(
    feature = "recipe",
    derive(serde::Deserialize),
    serde(deny_unknown_fields)
)]
pub struct BodyBalanceRecipe {
    pub joints: Vec<BalanceJoint>,
    #[cfg_attr(feature = "recipe", serde(default))]
    pub protected: Vec<usize>,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct BalanceReport {
    pub driven: u32,
    pub max_angle: f32,
}
struct JointState {
    spec: BalanceJoint,
    value: Vec3,
}
/// Independent author response per joint, with bounded exponential decay.
/// The host owns signal semantics; this layer only edits local rotations.
/// Apply once per freshly composed pose, before contact IK, not as physics.
pub struct BodyBalance {
    nodes: usize,
    states: Vec<JointState>,
}
impl BodyBalance {
    pub fn new(d: &Director, recipe: BodyBalanceRecipe) -> Result<Self, &'static str> {
        let nodes = d.model.nodes.len();
        if recipe.joints.is_empty()
            || recipe.joints.len() > 64
            || recipe.protected.len() > nodes
            || recipe.protected.iter().any(|&j| j >= nodes)
        {
            return Err("invalid body balance budget");
        }
        let mut states: Vec<JointState> = Vec::with_capacity(recipe.joints.len());
        for spec in recipe.joints {
            if spec.joint >= nodes
                || d.model.nodes[spec.joint].parent.is_none()
                || !(0.01..=1.).contains(&spec.half_life)
                || !(0.001..=0.45).contains(&spec.max_angle)
                || spec.response.iter().any(|v| {
                    let v = Vec3::from_array(*v);
                    !v.is_finite() || v.length() > 0.45
                })
                || states.iter().any(|s| s.spec.joint == spec.joint)
            {
                return Err("invalid body balance joint");
            }
            for &protected in &recipe.protected {
                let mut current = Some(protected);
                while let Some(j) = current {
                    if j == spec.joint {
                        return Err("body balance affects protected path");
                    }
                    current = d.model.nodes[j].parent;
                }
            }
            states.push(JointState {
                spec,
                value: Vec3::ZERO,
            });
        }
        Ok(Self { nodes, states })
    }
    pub fn reset(&mut self) {
        for s in &mut self.states {
            s.value = Vec3::ZERO;
        }
    }
    /// Signal elements in [-1,1], weight in [0,1]. Time is seconds.
    /// A large gap drops stale pose response and leaves this pose untouched.
    pub fn apply(
        &mut self,
        d: &mut Director,
        dt: f32,
        signals: [f32; 3],
        weight: f32,
    ) -> Result<BalanceReport, &'static str> {
        if d.model.nodes.len() != self.nodes
            || !dt.is_finite()
            || dt < 0.
            || signals.iter().any(|s| !(-1. ..=1.).contains(s))
            || !(0. ..=1.).contains(&weight)
        {
            return Err("invalid body balance frame");
        }
        if dt >= 0.25 {
            self.reset();
            return Ok(BalanceReport::default());
        }
        let mut report = BalanceReport::default();
        for s in &mut self.states {
            let mut target = Vec3::ZERO;
            for (response, signal) in s.spec.response.into_iter().zip(signals) {
                target += Vec3::from_array(response) * signal * weight;
            }
            target = target.clamp_length_max(s.spec.max_angle);
            let blend = 1. - libm::exp2f(-dt / s.spec.half_life);
            s.value = s
                .value
                .lerp(target, blend)
                .clamp_length_max(s.spec.max_angle);
            let angle = s.value.length();
            if angle < 0.00001 {
                if target.length() < 0.00001 {
                    s.value = Vec3::ZERO;
                }
                continue;
            }
            let dst = &mut d.mixed.transforms[s.spec.joint].rotation;
            *dst = (Quat::from_array(*dst).normalize() * Quat::from_scaled_axis(s.value))
                .normalize()
                .to_array();
            report.driven += 1;
            report.max_angle = report.max_angle.max(angle);
        }
        if report.driven > 0 {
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
    use crate::{Animator, Interpolation, Keys, Node, Track, Transform};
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
                parent: Some(1),
                rest,
            },
            Node {
                parent: Some(0),
                rest,
            },
        ];
        let track = Track {
            node: 0,
            times: vec![0., 1.],
            keys: Keys::Translation(vec![[0.; 3]; 2]),
            interpolation: Interpolation::Linear,
        };
        Director::new(Animator::new(nodes, vec![vec![track]]).unwrap())
    }
    fn recipe() -> BodyBalanceRecipe {
        BodyBalanceRecipe {
            joints: vec![
                BalanceJoint {
                    joint: 1,
                    response: [[0.2, 0., 0.], [0., 0.2, 0.], [0., 0., 0.2]],
                    half_life: 0.1,
                    max_angle: 0.25,
                },
                BalanceJoint {
                    joint: 2,
                    response: [[-0.1, 0., 0.], [0., -0.1, 0.], [0., 0., -0.1]],
                    half_life: 0.2,
                    max_angle: 0.15,
                },
            ],
            protected: vec![3],
        }
    }
    #[test]
    fn whole_chain_tilts_and_releases_with_exact_protected_paths() {
        let mut d = fixture();
        let mut body = BodyBalance::new(&d, recipe()).unwrap();
        let before = d.pose().to_vec();
        for _ in 0..60 {
            d.compose_phase_layers(&[]).unwrap();
            let r = body.apply(&mut d, 1. / 60., [1., 1., 1.], 1.).unwrap();
            assert_eq!(r.driven, 2);
            assert!(r.max_angle <= 0.250001);
            assert_eq!(d.pose()[0], before[0]);
            assert_eq!(d.pose()[3], before[3]);
        }
        assert_ne!(d.pose()[1], before[1]);
        assert_ne!(d.pose()[2], before[2]);
        for _ in 0..300 {
            d.compose_phase_layers(&[]).unwrap();
            body.apply(&mut d, 1. / 60., [0.; 3], 0.).unwrap();
        }
        assert_eq!(d.pose(), before);
    }
    #[test]
    fn cadence_is_stable_and_invalid_or_discontinuous_frames_preserve_pose() {
        let mut a = fixture();
        let mut b = fixture();
        let mut aa = BodyBalance::new(&a, recipe()).unwrap();
        let mut bb = BodyBalance::new(&b, recipe()).unwrap();
        for _ in 0..60 {
            a.compose_phase_layers(&[]).unwrap();
            aa.apply(&mut a, 1. / 60., [0.3, 0.4, 0.1], 1.).unwrap();
        }
        for _ in 0..120 {
            b.compose_phase_layers(&[]).unwrap();
            bb.apply(&mut b, 1. / 120., [0.3, 0.4, 0.1], 1.).unwrap();
        }
        for (x, y) in a
            .pose()
            .iter()
            .flatten()
            .flatten()
            .zip(b.pose().iter().flatten().flatten())
        {
            assert!((x - y).abs() < 2e-6);
        }
        let before = a.pose().to_vec();
        assert!(aa.apply(&mut a, 0., [f32::NAN, 0., 0.], 1.).is_err());
        assert_eq!(a.pose(), before);
        a.compose_phase_layers(&[]).unwrap();
        let clean = a.pose().to_vec();
        assert_eq!(aa.apply(&mut a, 0.25, [1.; 3], 1.).unwrap().driven, 0);
        assert_eq!(a.pose(), clean);
    }
    #[test]
    fn rejects_root_duplicate_or_protected_chain_configuration() {
        let d = fixture();
        let mut r = recipe();
        r.joints[0].joint = 0;
        assert!(BodyBalance::new(&d, r).is_err());
        let mut r = recipe();
        r.joints[1].joint = 1;
        assert!(BodyBalance::new(&d, r).is_err());
        let mut r = recipe();
        r.protected.push(2);
        assert!(BodyBalance::new(&d, r).is_err());
    }
}
