//! Small, bounded skin envelopes driven by final joint flexion. This is a
//! presentation approximation to tissue compression, not a biomechanical solver.
use crate::{Director, JointPalette, Matrix};
use alloc::{vec, vec::Vec};
use glam::{Mat4, Vec3};

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "recipe", derive(serde::Deserialize))]
#[cfg_attr(feature = "recipe", serde(deny_unknown_fields))]
pub struct MuscleSegment {
    pub chain: [usize; 3],
    pub joint: usize,
    /// Maximum radial expansion, independent of longitudinal bone length.
    pub maximum: f32,
    pub half_life: f32,
    pub travel_bias: f32,
}
#[cfg_attr(feature = "recipe", derive(serde::Deserialize))]
#[cfg_attr(feature = "recipe", serde(deny_unknown_fields))]
pub struct MuscleSkinRecipe {
    pub segments: Vec<MuscleSegment>,
    pub protected: Vec<usize>,
}
#[derive(Default, Clone, Copy, Debug)]
pub struct MuscleReport {
    pub segments: u32,
    pub peak_radial: f32,
}
struct Segment {
    spec: MuscleSegment,
    value: f32,
}
pub struct MuscleSkin {
    states: Vec<Segment>,
    pose: Vec<Matrix>,
}
fn position(p: &Matrix) -> Vec3 {
    Vec3::new(p[3][0], p[3][1], p[3][2])
}
fn radial(v: Vec3, axis: Vec3, amount: f32) -> Vec3 {
    v + (v - axis * v.dot(axis)) * amount
}
impl MuscleSkin {
    pub fn new(d: &Director, r: MuscleSkinRecipe) -> Result<Self, &'static str> {
        let count = d.pose().len();
        if r.segments.is_empty()
            || r.segments.len() > 32
            || r.protected.len() > count
            || r.protected.iter().any(|&i| i >= count)
        {
            return Err("invalid muscle envelope budget");
        }
        let mut states: Vec<Segment> = Vec::with_capacity(r.segments.len());
        for s in r.segments {
            let [a, b, c] = s.chain;
            if [a, b, c, s.joint].iter().any(|&i| i >= count)
                || d.joint_parent(b) != Some(Some(a))
                || d.joint_parent(c) != Some(Some(b))
                || ![a, b].contains(&s.joint)
                || r.protected.contains(&s.joint)
                || states.iter().any(|v| v.spec.joint == s.joint)
                || !(0.001..=0.10).contains(&s.maximum)
                || !(0.015..=0.5).contains(&s.half_life)
                || !(0. ..=0.5).contains(&s.travel_bias)
            {
                return Err("invalid muscle segment");
            }
            states.push(Segment { spec: s, value: 0. });
        }
        Ok(Self {
            states,
            pose: vec![Mat4::IDENTITY.to_cols_array_2d(); count],
        })
    }
    /// Only the selected skin rows are expanded radially about their own bone.
    /// Child transforms, contact anchors, and the skeleton itself are unchanged.
    pub fn apply(
        &mut self,
        palette: &JointPalette,
        rows: &mut [[f32; 12]],
        dt: f32,
        travel: f32,
    ) -> Result<MuscleReport, &'static str> {
        if !dt.is_finite() || dt < 0. || !(0. ..=1.).contains(&travel) {
            return Err("invalid muscle input");
        }
        if dt >= 0.25 {
            for s in &mut self.states {
                s.value = 0.;
            }
            return Ok(MuscleReport::default());
        }
        palette.recover_pose(rows, &mut self.pose)?;
        let mut report = MuscleReport::default();
        for s in &mut self.states {
            let spec = s.spec;
            let [a, b, c] = spec.chain;
            let [p, q, r] = [
                position(&self.pose[a]),
                position(&self.pose[b]),
                position(&self.pose[c]),
            ];
            let upper = (q - p).normalize_or_zero();
            let lower = (r - q).normalize_or_zero();
            if upper.length_squared() < 0.5 || lower.length_squared() < 0.5 {
                continue;
            }
            let flex = ((1. - upper.dot(lower).clamp(-1., 1.)) * 0.5).clamp(0., 1.);
            let target = spec.maximum * (flex * 1.6 + spec.travel_bias * travel).clamp(0., 1.);
            let blend = 1. - libm::exp2f(-dt / spec.half_life);
            s.value = (s.value + (target - s.value) * blend).clamp(0., spec.maximum);
            if s.value < 1e-6 {
                continue;
            }
            let (pivot, axis) = if spec.joint == a {
                (p, upper)
            } else {
                (q, lower)
            };
            let row = &mut rows[spec.joint];
            for col in 0..4 {
                let v = Vec3::new(row[col], row[col + 4], row[col + 8]);
                let n = if col == 3 {
                    pivot + radial(v - pivot, axis, s.value)
                } else {
                    radial(v, axis, s.value)
                };
                row[col] = n.x;
                row[col + 4] = n.y;
                row[col + 8] = n.z;
            }
            report.segments += 1;
            report.peak_radial = report.peak_radial.max(s.value);
        }
        Ok(report)
    }
}

#[cfg(test)]
#[test]
fn radial_expansion_preserves_bone_axis_and_limits() {
    let x = Vec3::X;
    assert_eq!(radial(x, x, 0.075), x);
    assert!((radial(Vec3::Y, x, 0.075).y - 1.075).abs() < 1e-6);
    assert_eq!(radial(Vec3::ZERO, x, 0.075), Vec3::ZERO);
}

#[cfg(test)]
#[test]
fn actual_palette_protects_children_and_tracks_flexion_at_two_rates() {
    use crate::{Animator, Interpolation, Keys, Node, Track, Transform};
    let make = |parent, translation| Node {
        parent,
        rest: Transform {
            translation,
            rotation: [0., 0., 0., 1.],
            scale: 1.,
        },
    };
    let d = Director::new(
        Animator::new(
            vec![
                make(None, [0., 0., 0.]),
                make(Some(0), [1., 0., 0.]),
                make(Some(1), [0., 1., 0.]),
            ],
            vec![vec![Track {
                node: 2,
                times: vec![0., 1.],
                keys: Keys::Translation(vec![[0., 1., 0.]; 2]),
                interpolation: Interpolation::Linear,
            }]],
        )
        .unwrap(),
    );
    let palette = JointPalette::from_bind_pose(&d.bind_pose().unwrap()).unwrap();
    let recipe = || MuscleSkinRecipe {
        segments: vec![MuscleSegment {
            chain: [0, 1, 2],
            joint: 1,
            maximum: 0.075,
            half_life: 0.08,
            travel_bias: 0.2,
        }],
        protected: vec![0, 2],
    };
    let mut original = [[0.; 12]; 3];
    palette.write_rows(d.pose(), &mut original).unwrap();
    let eval = |hz: u32| {
        let mut skin = MuscleSkin::new(&d, recipe()).unwrap();
        let mut report = MuscleReport::default();
        let mut rows = original;
        for _ in 0..hz {
            rows = original;
            report = skin.apply(&palette, &mut rows, 1. / hz as f32, 1.).unwrap();
        }
        assert_eq!(rows[0], original[0]);
        assert_eq!(rows[2], original[2]);
        assert_ne!(rows[1], original[1]);
        assert!(report.peak_radial > 0.05 && report.peak_radial <= 0.075);
        report.peak_radial
    };
    assert!((eval(60) - eval(120)).abs() < 1e-5);
    let mut invalid = recipe();
    invalid.protected.push(1);
    assert!(MuscleSkin::new(&d, invalid).is_err());
}
