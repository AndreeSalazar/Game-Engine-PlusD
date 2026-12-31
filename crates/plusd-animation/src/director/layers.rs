//! Hierarchical local-space masks and deterministic priority composition.
use super::{Director, PhaseLayer};
use alloc::{vec, vec::Vec};

/// Reusable local-space mask. Parent motion still moves all its descendants
/// in model space, even if their own local transforms are excluded.
pub struct JointMask {
    weights: Vec<f32>,
}
impl JointMask {
    /// Select weighted subtrees; overlapping inclusions take the maximum.
    /// Excluded subtrees always win. Construct once for the matching rig.
    pub fn subtrees(
        director: &Director,
        roots: &[(usize, f32)],
        excluded: &[usize],
    ) -> Result<Self, &'static str> {
        let model = &director.model;
        let count = model.nodes.len();
        if roots.is_empty()
            || roots.len() > count
            || excluded.len() > count
            || roots
                .iter()
                .any(|&(j, w)| j >= count || !(0. ..=1.).contains(&w))
            || excluded.iter().any(|&j| j >= count)
        {
            return Err("invalid joint mask subtrees");
        }
        let mut weights = vec![0_f32; count];
        let mut blocked = vec![false; count];
        for &(j, weight) in roots {
            weights[j] = weights[j].max(weight);
        }
        for &j in excluded {
            blocked[j] = true;
        }
        for &j in &model.order {
            if let Some(parent) = model.nodes[j].parent {
                weights[j] = weights[j].max(weights[parent]);
                blocked[j] |= blocked[parent];
            }
            if blocked[j] {
                weights[j] = 0.;
            }
        }
        Ok(Self { weights })
    }

    /// Exclude specified joints and their ancestors so their model-space
    /// transforms remain driven by the underlying pose. Other sibling
    /// branches may still animate.
    pub fn protect_paths(
        &mut self,
        director: &Director,
        joints: &[usize],
    ) -> Result<(), &'static str> {
        let nodes = &director.model.nodes;
        if self.weights.len() != nodes.len() || joints.iter().any(|&j| j >= nodes.len()) {
            return Err("invalid joint protection");
        }
        for &joint in joints {
            let mut current = Some(joint);
            while let Some(j) = current {
                self.weights[j] = 0.;
                current = nodes[j].parent;
            }
        }
        Ok(())
    }

    pub fn weights(&self) -> &[f32] {
        &self.weights
    }
}

/// Explicit priority: higher values blend last; equal priorities are invalid.
/// This makes the result independent of the order supplied by the host.
#[derive(Clone, Copy)]
pub struct PriorityLayer<'a> {
    pub priority: i32,
    pub layer: PhaseLayer<'a>,
}

impl Director {
    /// Same evaluator as the ordered stack, with at most sixteen layers and
    /// fixed stack scratch. Invalid requests leave the previous pose untouched.
    pub fn compose_priority_layers(
        &mut self,
        layers: &[PriorityLayer<'_>],
    ) -> Result<(), &'static str> {
        if layers.len() > 16 {
            return Err("priority layer limit");
        }
        let Some(&first) = layers.first() else {
            return self.compose_phase_layers(&[]);
        };
        let mut sorted = [first; 16];
        sorted[..layers.len()].copy_from_slice(layers);
        let active = &mut sorted[..layers.len()];
        active.sort_unstable_by_key(|l| l.priority);
        if active
            .windows(2)
            .any(|pair| pair[0].priority == pair[1].priority)
        {
            return Err("duplicate layer priority");
        }
        let mut ordered = [first.layer; 16];
        for (out, layer) in ordered.iter_mut().zip(active) {
            *out = layer.layer;
        }
        self.compose_phase_layers(&ordered[..layers.len()])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Animator, Interpolation, Keys, Node, Track, Transform};

    fn rig() -> Director {
        let rest = Transform {
            translation: [0.; 3],
            rotation: [0., 0., 0., 1.],
            scale: 1.,
        };
        // Deliberately not parent-first: head, root, torso, leg, arm, hand.
        let nodes = [Some(2), None, Some(1), Some(1), Some(2), Some(4)]
            .into_iter()
            .map(|parent| Node { parent, rest })
            .collect();
        let clips = (0..3)
            .map(|clip| {
                (0..6)
                    .map(|node| Track {
                        node,
                        times: vec![0., 1.],
                        keys: Keys::Translation(vec![[clip as f32; 3]; 2]),
                        interpolation: Interpolation::Linear,
                    })
                    .collect()
            })
            .collect();
        Director::new(Animator::new(nodes, clips).unwrap())
    }

    #[test]
    fn weighted_subtrees_and_exclusions_are_hierarchical() {
        let d = rig();
        let mask = JointMask::subtrees(&d, &[(2, 0.5), (4, 0.75)], &[0]).unwrap();
        assert_eq!(mask.weights(), &[0., 0., 0.5, 0., 0.75, 0.75]);
        let inverse = JointMask::subtrees(&d, &[(4, 1.), (2, 1.)], &[4]).unwrap();
        assert_eq!(inverse.weights(), &[1., 0., 1., 0., 0., 0.]);
    }

    #[test]
    fn protected_ancestors_preserve_world_matrix_and_allow_siblings() {
        let mut d = rig();
        let mut mask = JointMask::subtrees(&d, &[(1, 1.)], &[]).unwrap();
        mask.protect_paths(&d, &[5]).unwrap();
        assert_eq!(mask.weights(), &[1., 0., 0., 1., 0., 0.]);
        let original = d.pose().to_vec();
        d.compose_priority_layers(&[PriorityLayer {
            priority: 10,
            layer: PhaseLayer {
                clip: 2,
                phase: 0.5,
                weight: 1.,
                mask: mask.weights(),
            },
        }])
        .unwrap();
        for j in [1, 2, 4, 5] {
            assert_eq!(d.pose()[j], original[j]);
        }
        assert_ne!(d.pose()[0], original[0]);
        assert_ne!(d.pose()[3], original[3]);
    }

    #[test]
    fn priorities_are_order_independent_and_reuse_exact_legacy_composition() {
        let mut d = rig();
        let torso = JointMask::subtrees(&d, &[(2, 1.)], &[]).unwrap();
        let hand = JointMask::subtrees(&d, &[(5, 1.)], &[]).unwrap();
        let low = PhaseLayer {
            clip: 1,
            phase: 0.1,
            weight: 1.,
            mask: torso.weights(),
        };
        let high = PhaseLayer {
            clip: 2,
            phase: 0.9,
            weight: 0.5,
            mask: hand.weights(),
        };
        d.compose_phase_layers(&[low, high]).unwrap();
        let expected = d.pose().to_vec();
        let phase = d.base_phase();
        let a = PriorityLayer {
            priority: -10,
            layer: low,
        };
        let b = PriorityLayer {
            priority: 20,
            layer: high,
        };
        for input in [[a, b], [b, a]] {
            d.compose_priority_layers(&input).unwrap();
            assert_eq!(d.pose(), expected);
            assert_eq!(d.base_phase(), phase);
        }
        assert_eq!(d.pose()[5][3][0], 3.5);
        assert_eq!(d.pose()[3][3][0], 0.);
    }

    #[test]
    fn invalid_inputs_are_atomic_and_stack_is_bounded() {
        let mut d = rig();
        for (roots, excluded) in [
            (vec![], vec![]),
            (vec![(6, 1.)], vec![]),
            (vec![(1, f32::NAN)], vec![]),
            (vec![(1, 1.)], vec![6]),
        ] {
            assert!(JointMask::subtrees(&d, &roots, &excluded).is_err());
        }
        let mut mask = JointMask::subtrees(&d, &[(1, 1.)], &[]).unwrap();
        assert!(mask.protect_paths(&d, &[1, 99]).is_err());
        assert_eq!(mask.weights(), &[1.; 6]);
        let a = PriorityLayer {
            priority: 0,
            layer: PhaseLayer {
                clip: 1,
                phase: 0.,
                weight: 1.,
                mask: mask.weights(),
            },
        };
        d.compose_priority_layers(&[a]).unwrap();
        let old = d.pose().to_vec();
        assert!(d.compose_priority_layers(&[a, a]).is_err());
        assert!(d.compose_priority_layers(&[a; 17]).is_err());
        let mut b = a;
        b.priority = 1;
        b.layer.phase = f32::NAN;
        assert!(d.compose_priority_layers(&[a, b]).is_err());
        assert_eq!(d.pose(), old);
        d.compose_priority_layers(&[]).unwrap();
        assert_ne!(d.pose(), old);
    }
}
