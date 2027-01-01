//! Render-only upper-body aiming on the final affine palette, even after
//! authored baked actions. A subtree rotates rigidly about its own pivot.
use crate::{Director, JointPalette, Matrix};
use alloc::{vec, vec::Vec};
use glam::{Mat4, Quat};

#[derive(Clone, Copy, Debug)]
#[cfg_attr(
    feature = "recipe",
    derive(serde::Deserialize),
    serde(deny_unknown_fields)
)]
pub struct AimSegment {
    pub joint: usize,
    pub yaw_weight: f32,
    pub pitch_weight: f32,
}
#[cfg_attr(
    feature = "recipe",
    derive(serde::Deserialize),
    serde(deny_unknown_fields)
)]
pub struct UpperAimRecipe {
    pub segments: Vec<AimSegment>,
    #[cfg_attr(feature = "recipe", serde(default))]
    pub protected: Vec<usize>,
    pub max_yaw: f32,
    pub max_pitch: f32,
    pub half_life: f32,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct AimReport {
    pub yaw: f32,
    pub pitch: f32,
    pub changed: usize,
}
struct Segment {
    spec: AimSegment,
    members: Vec<usize>,
}
pub struct UpperAim {
    segments: Vec<Segment>,
    selected: Vec<bool>,
    pose: Vec<Matrix>,
    limit: [f32; 2],
    half_life: f32,
    offset: [f32; 2],
}
impl UpperAim {
    pub fn new(d: &Director, recipe: UpperAimRecipe) -> Result<Self, &'static str> {
        let n = d.pose().len();
        if !(1..=8).contains(&recipe.segments.len())
            || recipe.protected.len() > n
            || recipe.protected.iter().any(|&j| j >= n)
            || !(0.01..=0.9).contains(&recipe.max_yaw)
            || !(0.01..=0.6).contains(&recipe.max_pitch)
            || !(0.01..=0.4).contains(&recipe.half_life)
        {
            return Err("invalid upper aim recipe");
        }
        let mut selected = vec![false; n];
        let mut segments: Vec<Segment> = Vec::with_capacity(recipe.segments.len());
        let mut sum = [0.; 2];
        for spec in recipe.segments {
            if spec.joint >= n
                || d.joint_parent(spec.joint) == Some(None)
                || !(0. ..=1.).contains(&spec.yaw_weight)
                || !(0. ..=1.).contains(&spec.pitch_weight)
                || segments
                    .last()
                    .is_some_and(|s| spec.joint == s.spec.joint || !s.members.contains(&spec.joint))
            {
                return Err("invalid upper aim segment chain");
            }
            sum[0] += spec.yaw_weight;
            sum[1] += spec.pitch_weight;
            let mut members = Vec::new();
            for (j, yes) in selected.iter_mut().enumerate() {
                let mut current = Some(j);
                while let Some(i) = current {
                    if i == spec.joint {
                        members.push(j);
                        *yes = true;
                        break;
                    }
                    current = d.joint_parent(i).flatten();
                }
            }
            if recipe.protected.iter().any(|j| members.contains(j)) {
                return Err("upper aim affects protected joint");
            }
            segments.push(Segment { spec, members });
        }
        if sum.iter().any(|&v| v > 1.0001) {
            return Err("upper aim weights exceed one");
        }
        Ok(Self {
            segments,
            selected,
            pose: d.pose().to_vec(),
            limit: [recipe.max_yaw, recipe.max_pitch],
            half_life: recipe.half_life,
            offset: [0.; 2],
        })
    }
    pub fn reset(&mut self) {
        self.offset = [0.; 2];
    }
    /// Radians in model space; yaw follows the actor yaw convention, pitch
    /// follows camera pitch (positive looks down). No root or clock change.
    pub fn apply(
        &mut self,
        palette: &JointPalette,
        rows: &mut [[f32; 12]],
        dt: f32,
        target: [f32; 2],
    ) -> Result<AimReport, &'static str> {
        if rows.len() != self.pose.len()
            || !dt.is_finite()
            || dt < 0.
            || target.iter().any(|x| !x.is_finite())
        {
            return Err("invalid upper aim sample");
        }
        if dt >= 0.25 {
            self.reset();
            return Ok(AimReport::default());
        }
        let blend = 1. - libm::exp2f(-dt / self.half_life);
        for (i, value) in self.offset.iter_mut().enumerate() {
            *value += (target[i].clamp(-self.limit[i], self.limit[i]) - *value) * blend;
            if value.abs() < 0.0001 && target[i].abs() < 0.0001 {
                *value = 0.;
            }
        }
        let [yaw, pitch] = self.offset;
        if yaw == 0. && pitch == 0. {
            return Ok(AimReport::default());
        }
        palette.recover_pose(rows, &mut self.pose)?;
        for segment in &self.segments {
            let pivot = Mat4::from_cols_array_2d(&self.pose[segment.spec.joint])
                .w_axis
                .truncate();
            let q = Quat::from_rotation_y(yaw * segment.spec.yaw_weight)
                * Quat::from_rotation_x(-pitch * segment.spec.pitch_weight);
            let transform =
                Mat4::from_translation(pivot) * Mat4::from_quat(q) * Mat4::from_translation(-pivot);
            for &j in &segment.members {
                self.pose[j] =
                    (transform * Mat4::from_cols_array_2d(&self.pose[j])).to_cols_array_2d();
            }
        }
        palette.write_selected_rows(&self.pose, rows, &self.selected)?;
        Ok(AimReport {
            yaw,
            pitch,
            changed: self.selected.iter().filter(|x| **x).count(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Animator, Interpolation, Keys, Node, Track, Transform};
    use glam::Vec3;
    fn fixture() -> (Director, JointPalette) {
        let rest = Transform {
            translation: [0.; 3],
            rotation: [0., 0., 0., 1.],
            scale: 1.,
        };
        let nodes = vec![
            Node { parent: None, rest },
            Node {
                parent: Some(0),
                rest: Transform {
                    translation: [0., 1., 0.],
                    ..rest
                },
            },
            Node {
                parent: Some(1),
                rest: Transform {
                    translation: [0., 0.5, 0.],
                    ..rest
                },
            },
            Node {
                parent: Some(2),
                rest: Transform {
                    translation: [0.5, 0.2, -0.3],
                    ..rest
                },
            },
            Node {
                parent: Some(0),
                rest: Transform {
                    translation: [0.2, 0., 0.],
                    ..rest
                },
            },
        ];
        let track = Track {
            node: 0,
            times: vec![0., 1.],
            keys: Keys::Translation(vec![[0.; 3]; 2]),
            interpolation: Interpolation::Linear,
        };
        let d = Director::new(Animator::new(nodes, vec![vec![track]]).unwrap());
        let p = JointPalette::from_bind_pose(&d.bind_pose().unwrap()).unwrap();
        (d, p)
    }
    fn recipe() -> UpperAimRecipe {
        UpperAimRecipe {
            segments: vec![
                AimSegment {
                    joint: 1,
                    yaw_weight: 0.6,
                    pitch_weight: 0.6,
                },
                AimSegment {
                    joint: 2,
                    yaw_weight: 0.4,
                    pitch_weight: 0.4,
                },
            ],
            protected: vec![0, 4],
            max_yaw: 0.6,
            max_pitch: 0.4,
            half_life: 0.05,
        }
    }
    #[test]
    fn rotates_upper_branch_on_baked_rows_and_preserves_legs() {
        let (d, p) = fixture();
        let mut a = UpperAim::new(&d, recipe()).unwrap();
        let mut rows = vec![[0.; 12]; 5];
        p.write_rows(d.pose(), &mut rows).unwrap();
        // Simulate an existing baked change in the hand, which must be retained.
        rows[3][3] += 0.2;
        let before = rows.clone();
        let mut raw = d.pose().to_vec();
        p.recover_pose(&rows, &mut raw).unwrap();
        let r = a.apply(&p, &mut rows, 0.2, [0.6, 0.3]).unwrap();
        assert!(r.yaw > 0.5 && r.changed == 3);
        assert_eq!(rows[0], before[0]);
        assert_eq!(rows[4], before[4]);
        assert_ne!(rows[3], before[3]);
        let mut after = d.pose().to_vec();
        p.recover_pose(&rows, &mut after).unwrap();
        let center = |p: &Matrix| Vec3::new(p[3][0], p[3][1], p[3][2]);
        assert!(
            (center(&after[2]).distance(center(&after[3]))
                - center(&raw[2]).distance(center(&raw[3])))
            .abs()
                < 1e-5
        );
    }
    #[test]
    fn invalid_recipe_and_reset_do_not_change_lower_or_upper() {
        let (d, p) = fixture();
        let mut bad = recipe();
        bad.protected.push(3);
        assert!(UpperAim::new(&d, bad).is_err());
        let mut a = UpperAim::new(&d, recipe()).unwrap();
        let mut rows = vec![[0.; 12]; 5];
        p.write_rows(d.pose(), &mut rows).unwrap();
        let before = rows.clone();
        assert!(a.apply(&p, &mut rows, 0.1, [f32::NAN, 0.]).is_err());
        assert_eq!(rows, before);
        a.apply(&p, &mut rows, 0.1, [0.5, 0.]).unwrap();
        rows = before.clone();
        a.apply(&p, &mut rows, 0.25, [0.6, 0.]).unwrap();
        assert_eq!(rows, before);
    }
}
