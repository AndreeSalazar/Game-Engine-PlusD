//! Model-space contact IK; independent of physics and gameplay.
use super::{Director, resolve_pose};
use glam::{Mat4, Quat, Vec3};
impl Director {
    /// Apply a single authored/model-space two-bone contact target to the
    /// current mixed pose. Rotations only: no root translation or physics.
    /// Rigid uniform-scale chains are supported; a degenerate or sheared chain
    /// is rejected before modifying any joint. The next sample clears the IK.
    pub fn solve_two_bone(
        &mut self,
        chain: [usize; 3],
        target: [f32; 3],
        pole: [f32; 3],
        weight: f32,
    ) -> Result<(), &'static str> {
        self.solve_two_bone_internal(chain, target, pole, weight, false)
    }
    /// Contacts keep the authored end-effector orientation while translating it
    /// via the upper and lower bones. The torso and root stay untouched.
    pub fn solve_two_bone_contact(
        &mut self,
        chain: [usize; 3],
        target: [f32; 3],
        pole: [f32; 3],
        weight: f32,
    ) -> Result<(), &'static str> {
        self.solve_two_bone_internal(chain, target, pole, weight, true)
    }
    /// Evaluate a bounded contact proposal, restoring the exact local pose
    /// if the caller's measured acceptance condition is not satisfied.
    pub(crate) fn checked_two_bone_contact(
        &mut self,
        chain: [usize; 3],
        target: [f32; 3],
        pole: [f32; 3],
        accept: impl FnOnce(&Self) -> bool,
    ) -> Result<bool, &'static str> {
        if chain.iter().any(|&j| j >= self.mixed.transforms.len()) {
            return Err("invalid checked IK chain");
        }
        let original = chain.map(|j| self.mixed.transforms[j].rotation);
        self.solve_two_bone_contact(chain, target, pole, 1.)?;
        if accept(self) {
            return Ok(true);
        }
        for (j, rotation) in chain.into_iter().zip(original) {
            self.mixed.transforms[j].rotation = rotation;
        }
        resolve_pose(
            &self.model.nodes,
            &self.model.order,
            &self.mixed.transforms,
            &self.mixed.scales,
            &mut self.model.pose,
        );
        Ok(false)
    }
    fn solve_two_bone_internal(
        &mut self,
        chain: [usize; 3],
        target: [f32; 3],
        pole: [f32; 3],
        weight: f32,
        preserve_end: bool,
    ) -> Result<(), &'static str> {
        let [a, b, c] = chain;
        if self.joint_parent(b) != Some(Some(a))
            || self.joint_parent(c) != Some(Some(b))
            || a == c
            || !(0. ..=1.).contains(&weight)
        {
            return Err("invalid IK chain");
        }
        let goal = Vec3::from_array(target);
        let pole = Vec3::from_array(pole);
        if !goal.is_finite() || !pole.is_finite() {
            return Err("invalid IK target");
        }
        if weight == 0. {
            return Ok(());
        }
        let m = |i: usize| Mat4::from_cols_array_2d(&self.model.pose[i]);
        let rigid_rotation = |m: Mat4| -> Result<Quat, &'static str> {
            let x = m.x_axis.truncate();
            let y = m.y_axis.truncate();
            let z = m.z_axis.truncate();
            let lens = Vec3::new(x.length(), y.length(), z.length());
            let size = lens.max_element();
            if !m.is_finite()
                || size < 1e-6
                || lens.min_element() < size * 0.999
                || x.dot(y).abs() > size * size * 0.001
                || x.dot(z).abs() > size * size * 0.001
                || y.dot(z).abs() > size * size * 0.001
                || m.determinant() <= 0.
            {
                return Err("nonrigid IK chain");
            }
            Ok(m.to_scale_rotation_translation().1.normalize())
        };
        let ma = m(a);
        let mb = m(b);
        let mc = m(c);
        let ar = rigid_rotation(ma)?;
        let br = rigid_rotation(mb)?;
        let cr = rigid_rotation(mc)?;
        let parent = self.model.nodes[a]
            .parent
            .map_or(Ok(Quat::IDENTITY), |p| rigid_rotation(m(p)))?;
        let p = ma.w_axis.truncate();
        let q = mb.w_axis.truncate();
        let r = mc.w_axis.truncate();
        let d1 = q - p;
        let d2 = r - q;
        let l1 = d1.length();
        let l2 = d2.length();
        if l1 < 1e-5 || l2 < 1e-5 {
            return Err("zero length IK bone");
        }
        let goal = r.lerp(goal, weight);
        let aim = goal - p;
        let axis = aim
            .try_normalize()
            .or_else(|| (r - p).try_normalize())
            .unwrap_or(d1 / l1);
        let epsilon = (l1.min(l2) * 0.0001).max(1e-6);
        let length = aim
            .length()
            .clamp((l1 - l2).abs() + epsilon, l1 + l2 - epsilon);
        let project = |v: Vec3| v - axis * v.dot(axis);
        let perpendicular = project(pole - p)
            .try_normalize()
            .or_else(|| project(q - p).try_normalize())
            .or_else(|| axis.cross(Vec3::X).try_normalize())
            .or_else(|| axis.cross(Vec3::Y).try_normalize())
            .ok_or("invalid IK pole")?;
        let x = (length * length + l1 * l1 - l2 * l2) / (2. * length);
        let y = libm::sqrtf((l1 * l1 - x * x).max(0.));
        let knee = p + axis * x + perpendicular * y;
        let end = p + axis * length;
        let rot1 = Quat::from_rotation_arc(d1 / l1, (knee - p).normalize());
        let rot2 = Quat::from_rotation_arc((rot1 * d2).normalize(), (end - knee).normalize());
        let new_ar = rot1 * ar;
        let qa = (parent.conjugate()
            * rot1
            * parent
            * Quat::from_array(self.mixed.transforms[a].rotation))
        .normalize();
        let qb = (new_ar.conjugate()
            * rot2
            * new_ar
            * Quat::from_array(self.mixed.transforms[b].rotation))
        .normalize();
        if !qa.is_finite() || !qb.is_finite() {
            return Err("invalid IK solution");
        }
        let end_rotation = ((rot2 * rot1 * br).conjugate() * cr).normalize();
        if preserve_end && !end_rotation.is_finite() {
            return Err("invalid preserved end rotation");
        }
        if preserve_end {
            self.mixed.transforms[c].rotation = end_rotation.to_array();
        }
        self.mixed.transforms[a].rotation = qa.to_array();
        self.mixed.transforms[b].rotation = qb.to_array();
        resolve_pose(
            &self.model.nodes,
            &self.model.order,
            &self.mixed.transforms,
            &self.mixed.scales,
            &mut self.model.pose,
        );
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Animator, Interpolation, Keys, Node, Track, Transform};
    use alloc::vec;
    #[test]
    fn two_bone_contact_preserves_lengths_and_root() {
        let root = Transform {
            translation: [0.; 3],
            rotation: [0., 0., 0., 1.],
            scale: 1.,
        };
        let child = Transform {
            translation: [1., 0., 0.],
            ..root
        };
        let track = Track {
            node: 0,
            times: vec![0., 1.],
            keys: Keys::Translation(vec![[0.; 3]; 2]),
            interpolation: Interpolation::Linear,
        };
        let mut d = Director::new(
            Animator::new(
                vec![
                    Node {
                        parent: None,
                        rest: root,
                    },
                    Node {
                        parent: Some(0),
                        rest: child,
                    },
                    Node {
                        parent: Some(1),
                        rest: child,
                    },
                ],
                vec![vec![track]],
            )
            .unwrap(),
        );
        d.solve_two_bone([0, 1, 2], [1., 1., 0.], [0., 1., 0.], 1.)
            .unwrap();
        let p = Vec3::from_array(d.pose()[0][3][..3].try_into().unwrap());
        let q = Vec3::from_array(d.pose()[1][3][..3].try_into().unwrap());
        let r = Vec3::from_array(d.pose()[2][3][..3].try_into().unwrap());
        assert!(p.length() < 1e-5);
        assert!((q.distance(p) - 1.).abs() < 1e-5);
        assert!((r.distance(q) - 1.).abs() < 1e-5);
        assert!(r.distance(Vec3::new(1., 1., 0.)) < 1e-4);
        let saved = d.pose().to_vec();
        assert!(
            d.solve_two_bone([0, 2, 1], [1., 1., 0.], [0., 1., 0.], 1.)
                .is_err()
        );
        assert_eq!(d.pose(), saved);
        let rejected = d
            .checked_two_bone_contact([0, 1, 2], [1., -1., 0.], [0., -1., 0.], |candidate| {
                assert_ne!(candidate.pose(), saved);
                false
            })
            .unwrap();
        assert!(!rejected);
        assert_eq!(d.pose(), saved);
        d.advance(0.1).unwrap();
        assert!((d.pose()[2][3][0] - 2.).abs() < 1e-5);
    }
}
