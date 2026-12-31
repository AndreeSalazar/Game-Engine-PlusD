//! Preserve an artist-authored secondary grip relative to a primary hand.
//! No object, aiming, collision or gameplay events are owned by animation.
use crate::{Director, PhaseLayer};
use glam::{Mat4, Vec3};
pub struct GripContact {
    chain: [usize; 3],
    driver: usize,
    relative: Vec3,
    max_distance: f32,
}
impl GripContact {
    pub fn capture(
        d: &mut Director,
        chain: [usize; 3],
        driver: usize,
        clip: usize,
        phase: f32,
        max_distance: f32,
    ) -> Result<Self, &'static str> {
        if !(0.01..=0.4).contains(&max_distance)
            || !(0. ..=1.).contains(&phase)
            || driver >= d.pose().len()
            || chain.contains(&driver)
            || d.joint_parent(chain[1]) != Some(Some(chain[0]))
            || d.joint_parent(chain[2]) != Some(Some(chain[1]))
        {
            return Err("invalid grip definition");
        }
        let mask = alloc::vec![1.;d.pose().len()];
        d.compose_phase_layers(&[PhaseLayer {
            clip,
            phase,
            weight: 1.,
            mask: &mask,
        }])?;
        let source = Mat4::from_cols_array_2d(&d.pose()[driver]);
        let target = Mat4::from_cols_array_2d(&d.pose()[chain[2]])
            .w_axis
            .truncate();
        let relative = source.inverse().transform_point3(target);
        d.compose_phase_layers(&[])?;
        if !source.is_finite() || source.determinant().abs() < 1e-8 || !relative.is_finite() {
            return Err("invalid grip frame");
        }
        Ok(Self {
            chain,
            driver,
            relative,
            max_distance,
        })
    }
    pub fn apply(&self, d: &mut Director, weight: f32) -> Result<Option<(f32, f32)>, &'static str> {
        if !(0. ..=1.).contains(&weight)
            || self.chain.iter().any(|&j| j >= d.pose().len())
            || self.driver >= d.pose().len()
        {
            return Err("invalid grip request");
        }
        if weight == 0. {
            return Ok(None);
        }
        let m = |n| Mat4::from_cols_array_2d(&d.pose()[n]);
        let goal = m(self.driver).transform_point3(self.relative);
        let end = m(self.chain[2]).w_axis.truncate();
        let pole = m(self.chain[1]).w_axis.truncate();
        let before = goal.distance(end);
        if !before.is_finite() || before > self.max_distance {
            return Ok(None);
        }
        d.solve_two_bone_contact(self.chain, goal.to_array(), pole.to_array(), weight)?;
        let after = goal.distance(
            Mat4::from_cols_array_2d(&d.pose()[self.chain[2]])
                .w_axis
                .truncate(),
        );
        Ok(Some((before, after)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Animator, Interpolation, Keys, Node, PhasePolicy, Playback, Track, Transform};
    use alloc::vec;
    #[test]
    fn secondary_grip_tracks_primary_without_root_displacement() {
        let make = |parent, translation| Node {
            parent,
            rest: Transform {
                translation,
                rotation: [0., 0., 0., 1.],
                scale: 1.,
            },
        };
        let nodes = vec![
            make(None, [0., 0., 0.]),
            make(Some(0), [1., 0., 0.]),
            make(Some(1), [0., 1., 0.]),
            make(Some(0), [1., 1., 0.]),
        ];
        let track = |target| Track {
            node: 3,
            times: vec![0., 1.],
            keys: Keys::Translation(vec![target; 2]),
            interpolation: Interpolation::Linear,
        };
        let mut d = Director::new(
            Animator::new(
                nodes,
                vec![vec![track([1., 1., 0.])], vec![track([0.9, 0.95, 0.])]],
            )
            .unwrap(),
        );
        let g = GripContact::capture(&mut d, [0, 1, 2], 3, 0, 0., 0.3).unwrap();
        d.play_base(1, Playback::Once, 1., 0., PhasePolicy::Restart)
            .unwrap();
        let (raw, fixed) = g.apply(&mut d, 1.).unwrap().unwrap();
        assert!(fixed < raw * 0.05);
        assert_eq!(d.pose()[0][3], [0., 0., 0., 1.]);
    }
}
