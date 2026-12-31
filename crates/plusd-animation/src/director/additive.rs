//! Bounded pose-relative motion. A host chooses clips, phases and joint masks.
use super::{Cursor, Director, LocalPose, Matrix, Playback, resolve_pose};
use alloc::vec::Vec;
use glam::{Quat, Vec3};

#[derive(Clone, Copy)]
pub struct AdditiveLayer<'a> {
    pub clip: usize,
    pub phase: f32,
    /// Neutral sample from the same authored clip (not the current base pose).
    pub reference_phase: f32,
    pub weight: f32,
    pub mask: &'a [f32],
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AdditiveReport {
    pub layers: usize,
    /// A joint modified in two layers is counted twice.
    pub joint_updates: usize,
}

/// Reusable scratch, independent of playback clocks. Apply once to a fresh
/// composed pose, before IK/contact constraints. Deliberately different from
/// overriding a local pose: reference-relative motion is added to the base.
pub struct AdditiveComposer {
    staged: LocalPose,
    sample: LocalPose,
    reference: LocalPose,
    palette: Vec<Matrix>,
}
impl AdditiveComposer {
    pub fn new(d: &Director) -> Self {
        Self {
            staged: LocalPose::new(&d.model),
            sample: LocalPose::new(&d.model),
            reference: LocalPose::new(&d.model),
            palette: d.model.pose.clone(),
        }
    }

    /// Up to eight authored layers, applied in the supplied order. All storage
    /// was reserved in new(); invalid inputs/results leave the Director intact.
    pub fn apply(
        &mut self,
        d: &mut Director,
        layers: &[AdditiveLayer<'_>],
    ) -> Result<AdditiveReport, &'static str> {
        let n = d.model.nodes.len();
        if self.palette.len() != n
            || layers.len() > 8
            || layers.iter().any(|l| {
                l.clip >= d.clip_count()
                    || !(0. ..=1.).contains(&l.phase)
                    || !(0. ..=1.).contains(&l.reference_phase)
                    || !(0. ..=1.).contains(&l.weight)
                    || l.mask.len() != n
                    || l.mask.iter().any(|w| !(0. ..=1.).contains(w))
            })
        {
            return Err("invalid additive stack");
        }
        let mut report = AdditiveReport::default();
        self.staged.copy_from(&d.mixed);
        for l in layers {
            if l.weight == 0. || l.phase == l.reference_phase {
                continue;
            }
            let duration = d.model.clips[l.clip].duration;
            let cursor = |phase| Cursor {
                index: l.clip,
                time: phase * duration,
                rate: 1.,
                mode: Playback::Once,
            };
            self.sample.sample(&d.model, cursor(l.phase));
            self.reference.sample(&d.model, cursor(l.reference_phase));
            if let Some(correction) = &d.corrections[l.clip] {
                correction.apply(&mut self.sample, l.phase * duration, duration);
                correction.apply(&mut self.reference, l.reference_phase * duration, duration);
            }
            for j in 0..n {
                let w = l.mask[j] * l.weight;
                if w == 0. {
                    continue;
                }
                let base = &mut self.staged.transforms[j];
                let src = self.sample.transforms[j];
                let neutral = self.reference.transforms[j];
                let mut changed = false;
                if src.translation != neutral.translation {
                    for axis in 0..3 {
                        let x = f64::from(base.translation[axis])
                            + (f64::from(src.translation[axis])
                                - f64::from(neutral.translation[axis]))
                                * f64::from(w);
                        let x = x as f32;
                        if !x.is_finite() {
                            return Err("nonfinite additive translation");
                        }
                        base.translation[axis] = x;
                    }
                    changed = true;
                }
                if src.rotation != neutral.rotation {
                    let sample = Quat::from_array(src.rotation).normalize();
                    let reference = Quat::from_array(neutral.rotation).normalize();
                    let mut delta = (reference.conjugate() * sample).normalize();
                    if delta.w < 0. {
                        delta = -delta;
                    }
                    if delta.x != 0. || delta.y != 0. || delta.z != 0. {
                        let rotation = (Quat::from_array(base.rotation).normalize()
                            * Quat::IDENTITY.slerp(delta, w))
                        .normalize();
                        if !rotation.is_finite() {
                            return Err("nonfinite additive rotation");
                        }
                        base.rotation = rotation.to_array();
                        changed = true;
                    }
                }
                if self.sample.scales[j] != self.reference.scales[j] {
                    let relative = Vec3::from_array(self.sample.scales[j])
                        / Vec3::from_array(self.reference.scales[j]);
                    let scale =
                        Vec3::from_array(self.staged.scales[j]) * Vec3::ONE.lerp(relative, w);
                    if !scale.is_finite()
                        || scale.min_element() < 0.001
                        || scale.max_element() > 1000.
                    {
                        return Err("additive scale exceeds pose bounds");
                    }
                    self.staged.scales[j] = scale.to_array();
                    changed = true;
                }
                report.joint_updates += usize::from(changed);
            }
            report.layers += 1;
        }
        if report.joint_updates != 0 {
            resolve_pose(
                &d.model.nodes,
                &d.model.order,
                &self.staged.transforms,
                &self.staged.scales,
                &mut self.palette,
            );
            if self
                .palette
                .iter()
                .flatten()
                .flatten()
                .any(|f| !f.is_finite())
            {
                return Err("nonfinite additive hierarchy");
            }
            d.mixed.copy_from(&self.staged);
            d.model.pose.copy_from_slice(&self.palette);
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
                parent: Some(0),
                rest,
            },
        ];
        let track = |node, keys| Track {
            node,
            times: vec![0., 1.],
            keys,
            interpolation: Interpolation::Linear,
        };
        let base = vec![track(1, Keys::Translation(vec![[10., 0., 0.]; 2]))];
        let additive = vec![
            track(1, Keys::Translation(vec![[3., 0., 0.], [5., 0., 0.]])),
            track(
                1,
                Keys::Rotation(vec![
                    Quat::IDENTITY.to_array(),
                    Quat::from_rotation_z(1.).to_array(),
                ]),
            ),
            track(1, Keys::Scale(vec![[1.; 3], [2.; 3]])),
        ];
        let excessive = vec![track(1, Keys::Scale(vec![[0.001; 3], [1000.; 3]]))];
        Director::new(Animator::new(nodes, vec![base, additive, excessive]).unwrap())
    }
    #[test]
    fn relative_motion_adds_to_base_not_replaces_it() {
        let mut d = fixture();
        let mut a = AdditiveComposer::new(&d);
        let base = d.pose().to_vec();
        let l = AdditiveLayer {
            clip: 1,
            phase: 1.,
            reference_phase: 0.,
            weight: 0.5,
            mask: &[0., 1., 0.],
        };
        let report = a.apply(&mut d, &[l]).unwrap();
        assert_eq!(report.joint_updates, 1);
        assert_eq!(d.pose()[1][3][0], 11.);
        assert!((d.pose()[1][0][0] - 1.5 * libm::cosf(0.5)).abs() < 1e-5);
        assert_eq!(d.pose()[0], base[0]);
        assert_eq!(d.pose()[2], base[2]);
        assert_eq!(d.base_phase(), 0.);
        let result = d.pose().to_vec();
        d.compose_phase_layers(&[]).unwrap();
        a.apply(&mut d, &[l]).unwrap();
        assert_eq!(d.pose(), result);
    }
    #[test]
    fn zero_weight_and_reference_endpoint_are_bit_exact() {
        let mut d = fixture();
        let mut a = AdditiveComposer::new(&d);
        let before = d.pose().to_vec();
        let mut l = AdditiveLayer {
            clip: 1,
            phase: 0.,
            reference_phase: 0.,
            weight: 1.,
            mask: &[1.; 3],
        };
        assert_eq!(a.apply(&mut d, &[l]).unwrap().joint_updates, 0);
        l.phase = 1.;
        l.weight = 0.;
        assert_eq!(a.apply(&mut d, &[l]).unwrap().joint_updates, 0);
        assert_eq!(d.pose(), before);
    }
    #[test]
    fn malformed_and_excessive_later_layers_do_not_partially_commit() {
        let mut d = fixture();
        let mut a = AdditiveComposer::new(&d);
        let before = d.pose().to_vec();
        let l = AdditiveLayer {
            clip: 1,
            phase: 1.,
            reference_phase: 0.,
            weight: 1.,
            mask: &[0., 1., 0.],
        };
        let invalid = AdditiveLayer {
            phase: f32::NAN,
            ..l
        };
        let excessive = AdditiveLayer { clip: 2, ..l };
        assert!(a.apply(&mut d, &[l, invalid]).is_err());
        assert!(a.apply(&mut d, &[l, excessive]).is_err());
        assert!(a.apply(&mut d, &[l; 9]).is_err());
        assert_eq!(d.pose(), before);
        assert!(a.apply(&mut d, &[l]).is_ok());
    }
}
