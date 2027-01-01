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
    #[cfg_attr(feature = "recipe", serde(default))]
    pub roll_weight: f32,
}
/// Eight evenly spaced artist-authored upper-body offsets (yaw, pitch,
/// roll radians) per gait and idle cycle. The last key wraps to the first.
#[derive(Clone, Copy)]
#[cfg_attr(
    feature = "recipe",
    derive(serde::Deserialize),
    serde(deny_unknown_fields)
)]
pub struct UpperCadence {
    pub walk: [[f32; 3]; 8],
    pub idle: [[f32; 3]; 8],
    pub idle_period: f32,
    pub lower_yaw: f32,
    pub lower_half_life: f32,
    pub max_roll: f32,
}
impl UpperCadence {
    fn valid(self) -> bool {
        (0.5..=8.).contains(&self.idle_period)
            && (0.01..=0.65).contains(&self.lower_yaw)
            && (0.02..=0.5).contains(&self.lower_half_life)
            && (0.01..=0.45).contains(&self.max_roll)
            && self
                .walk
                .iter()
                .chain(&self.idle)
                .flatten()
                .all(|x| (-0.5..=0.5).contains(x))
    }
    fn sample(keys: &[[f32; 3]; 8], phase: f32) -> [f32; 3] {
        let t = (if phase == 1. { 0. } else { phase }) * 8.;
        let i = t as usize;
        let u = t - i as f32;
        let w = u * u * (3. - 2. * u);
        core::array::from_fn(|j| keys[i][j] + (keys[(i + 1) % 8][j] - keys[i][j]) * w)
    }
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
    #[cfg_attr(feature = "recipe", serde(default))]
    pub cadence: Option<UpperCadence>,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct AimReport {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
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
    limit: [f32; 3],
    half_life: f32,
    offset: [f32; 3],
    cadence: Option<UpperCadence>,
    idle_clock: f32,
    lower_heading: Option<f32>,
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
            || recipe.cadence.is_some_and(|c| !c.valid())
        {
            return Err("invalid upper aim recipe");
        }
        let mut selected = vec![false; n];
        let mut segments: Vec<Segment> = Vec::with_capacity(recipe.segments.len());
        let mut sum = [0.; 3];
        for spec in recipe.segments {
            if spec.joint >= n
                || d.joint_parent(spec.joint) == Some(None)
                || !(0. ..=1.).contains(&spec.yaw_weight)
                || !(0. ..=1.).contains(&spec.pitch_weight)
                || !(0. ..=1.).contains(&spec.roll_weight)
                || segments
                    .last()
                    .is_some_and(|s| spec.joint == s.spec.joint || !s.members.contains(&spec.joint))
            {
                return Err("invalid upper aim segment chain");
            }
            sum[0] += spec.yaw_weight;
            sum[1] += spec.pitch_weight;
            sum[2] += spec.roll_weight;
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
            limit: [
                recipe.max_yaw,
                recipe.max_pitch,
                recipe.cadence.map_or(0., |c| c.max_roll),
            ],
            half_life: recipe.half_life,
            offset: [0.; 3],
            cadence: recipe.cadence,
            idle_clock: 0.,
            lower_heading: None,
        })
    }
    pub fn reset(&mut self) {
        self.offset = [0.; 3];
        self.idle_clock = 0.;
        self.lower_heading = None;
    }
    /// Presentation-only lower-body heading, independent of camera aiming.
    /// Side steps turn the pelvis toward travel while the upper chain can
    /// counter-rotate toward the camera. Explicitly bounded and damped.
    pub fn visual_facing(&mut self, camera: f32, side: f32, dt: f32) -> f32 {
        let Some(c) = self.cadence else { return camera };
        if !camera.is_finite() || !side.is_finite() || !dt.is_finite() || dt < 0. || dt >= 0.25 {
            self.lower_heading = None;
            return camera;
        }
        let wrap = |a: f32| libm::atan2f(libm::sinf(a), libm::cosf(a));
        let desired = camera - side.clamp(-1., 1.) * c.lower_yaw;
        let prior = self.lower_heading.unwrap_or(camera);
        let alpha = 1. - libm::exp2f(-dt / c.lower_half_life);
        let next = prior + wrap(desired - prior) * alpha;
        let value = camera + wrap(next - camera).clamp(-c.lower_yaw, c.lower_yaw);
        self.lower_heading = Some(value);
        value
    }
    /// Artist cadence is sampled on the gait clock, blended continuously with
    /// a separate idle clock. The overlay survives baked action poses.
    pub fn apply_cadence(
        &mut self,
        palette: &JointPalette,
        rows: &mut [[f32; 12]],
        dt: f32,
        target: [f32; 2],
        phase: f32,
        travel: f32,
    ) -> Result<AimReport, &'static str> {
        if !(0. ..=1.).contains(&phase)
            || !(0. ..=1.).contains(&travel)
            || !dt.is_finite()
            || dt < 0.
        {
            return Err("invalid upper cadence sample");
        }
        let mut target = [target[0], target[1], 0.];
        if let Some(c) = self.cadence
            && dt < 0.25
        {
            self.idle_clock = (self.idle_clock + dt) % c.idle_period;
            let idle = UpperCadence::sample(&c.idle, self.idle_clock / c.idle_period);
            let gait = UpperCadence::sample(&c.walk, phase);
            for j in 0..3 {
                target[j] += idle[j] * (1. - travel) + gait[j] * travel;
            }
        }
        self.apply_angles(palette, rows, dt, target)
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
        self.apply_angles(palette, rows, dt, [target[0], target[1], 0.])
    }
    fn apply_angles(
        &mut self,
        palette: &JointPalette,
        rows: &mut [[f32; 12]],
        dt: f32,
        target: [f32; 3],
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
        let [yaw, pitch, roll] = self.offset;
        if yaw == 0. && pitch == 0. && roll == 0. {
            return Ok(AimReport::default());
        }
        palette.recover_pose(rows, &mut self.pose)?;
        for segment in &self.segments {
            let pivot = Mat4::from_cols_array_2d(&self.pose[segment.spec.joint])
                .w_axis
                .truncate();
            let q = Quat::from_rotation_y(yaw * segment.spec.yaw_weight)
                * Quat::from_rotation_x(-pitch * segment.spec.pitch_weight)
                * Quat::from_rotation_z(roll * segment.spec.roll_weight);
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
            roll,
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
                    roll_weight: 0.6,
                },
                AimSegment {
                    joint: 2,
                    yaw_weight: 0.4,
                    pitch_weight: 0.4,
                    roll_weight: 0.4,
                },
            ],
            protected: vec![0, 4],
            max_yaw: 0.6,
            max_pitch: 0.4,
            half_life: 0.05,
            cadence: None,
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
    fn cadence_changes_baked_upper_rows_and_decouples_lower_heading() {
        let (d, p) = fixture();
        let mut recipe = recipe();
        recipe.cadence = Some(UpperCadence {
            walk: [
                [0.0, 0.0, 0.12],
                [0.3, 0.10, 0.2],
                [0.0, 0.0, 0.],
                [-0.3, -0.1, -0.2],
                [0., 0., -0.12],
                [0.3, 0.1, 0.2],
                [0., 0., 0.],
                [-0.3, -0.1, -0.2],
            ],
            idle: [[0.04, 0.03, 0.01]; 8],
            idle_period: 2.,
            lower_yaw: 0.5,
            lower_half_life: 0.1,
            max_roll: 0.3,
        });
        let mut a = UpperAim::new(&d, recipe).unwrap();
        let mut rows = vec![[0.; 12]; 5];
        p.write_rows(d.pose(), &mut rows).unwrap();
        let clean = rows.clone();
        for _ in 0..30 {
            a.visual_facing(0., 1., 1. / 60.);
        }
        assert!(a.visual_facing(0., 1., 1. / 60.) < -0.45);
        let r = a
            .apply_cadence(&p, &mut rows, 0.2, [0., 0.], 0.125, 1.)
            .unwrap();
        assert!(r.yaw > 0.25 && r.roll > 0.15);
        assert_eq!(rows[0], clean[0]);
        assert_eq!(rows[4], clean[4]);
        let before = rows.clone();
        rows = clean.clone();
        a.apply_cadence(&p, &mut rows, 0.2, [0., 0.], 0.375, 1.)
            .unwrap();
        assert_ne!(rows[3], before[3]);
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
