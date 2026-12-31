//! Art-directed contact stabilization. Terrain is a read-only input from the
//! host; these corrections affect only the displayed skeleton, never movement.
use crate::{Director, Matrix};
use glam::{Mat4, Quat, Vec3};

#[derive(Clone, Copy, Debug)]
#[cfg_attr(
    feature = "recipe",
    derive(serde::Deserialize),
    serde(deny_unknown_fields)
)]
pub struct ContactProbe {
    pub joint: usize,
    pub rest_point: [f32; 3],
}
#[derive(Clone, Copy, Debug)]
#[cfg_attr(
    feature = "recipe",
    derive(serde::Deserialize),
    serde(deny_unknown_fields)
)]
pub struct FootSpec {
    pub chain: [usize; 3],
    pub probes: [ContactProbe; 2],
}
#[derive(Clone, Copy, Debug)]
#[cfg_attr(
    feature = "recipe",
    derive(serde::Deserialize),
    serde(deny_unknown_fields)
)]
pub struct ContactSettings {
    pub enter_height: f32,
    pub exit_height: f32,
    pub max_horizontal: f32,
    pub max_vertical: f32,
    pub clearance: f32,
    pub fade_rate: f32,
}
#[derive(Clone, Copy, Debug)]
pub struct ContactFrame {
    pub origin: [f32; 3],
    pub yaw: f32,
    pub dt: f32,
    pub enabled: bool,
    /// Optional authored support window per foot (right, left in the host recipe).
    pub support: [Option<bool>; 2],
}
impl ContactFrame {
    pub fn world(&self, p: [f32; 3]) -> [f32; 3] {
        (Vec3::from_array(self.origin) + Quat::from_rotation_y(self.yaw) * Vec3::from_array(p))
            .to_array()
    }
    pub fn model(&self, p: [f32; 3]) -> [f32; 3] {
        (Quat::from_rotation_y(-self.yaw) * (Vec3::from_array(p) - Vec3::from_array(self.origin)))
            .to_array()
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct ContactReport {
    pub solved: u32,
    pub rejected: u32,
    pub engaged: u32,
    pub weight: f32,
    pub before: f32,
    pub after: f32,
    /// Horizontal distance to the anchor only; not vertical correction.
    pub horizontal_before: f32,
    pub horizontal_after: f32,
    pub floor_checked: u32,
    pub floor_fixed: u32,
    pub floor_rejected: u32,
    pub floor_before: f32,
    pub floor_after: f32,
    pub floor_peak_before: f32,
    pub floor_peak_after: f32,
}
#[derive(Clone, Copy)]
struct Probe {
    joint: usize,
    local: Vec3,
}
#[derive(Clone, Copy)]
struct Foot {
    chain: [usize; 3],
    probes: [Probe; 2],
    anchor: Option<[f32; 2]>,
    index: usize,
    weight: f32,
    armed: bool,
}
pub struct FootContacts {
    feet: [Foot; 2],
    settings: ContactSettings,
    last_origin: Option<Vec3>,
    floor_guard: bool,
}
fn point(m: &Matrix) -> Vec3 {
    Vec3::new(m[3][0], m[3][1], m[3][2])
}
fn probe_position(d: &Director, p: Probe) -> Vec3 {
    Mat4::from_cols_array_2d(&d.pose()[p.joint]).transform_point3(p.local)
}
fn bind_probe(
    d: &Director,
    bind: &[Matrix],
    chain: [usize; 3],
    p: ContactProbe,
) -> Result<Probe, &'static str> {
    if p.joint >= bind.len() || !Vec3::from_array(p.rest_point).is_finite() {
        return Err("invalid sole probe");
    }
    let mut node = p.joint;
    let mut valid = node == chain[2];
    for _ in 0..bind.len() {
        if valid {
            break;
        }
        let Some(Some(parent)) = d.joint_parent(node) else {
            break;
        };
        node = parent;
        valid = node == chain[2];
    }
    if !valid {
        return Err("probe must belong to foot subtree");
    }
    let m = Mat4::from_cols_array_2d(&bind[p.joint]);
    if !m.is_finite() || m.determinant().abs() < 1e-8 {
        return Err("invalid bind matrix");
    }
    let local = m.inverse().transform_point3(Vec3::from_array(p.rest_point));
    if !local.is_finite() {
        return Err("invalid local sole");
    }
    Ok(Probe {
        joint: p.joint,
        local,
    })
}
impl FootContacts {
    pub fn new(
        d: &Director,
        spec: [FootSpec; 2],
        settings: ContactSettings,
    ) -> Result<Self, &'static str> {
        if !(0. ..=0.2).contains(&settings.enter_height)
            || !(settings.enter_height..=0.3).contains(&settings.exit_height)
            || !(0.01..=0.5).contains(&settings.max_horizontal)
            || !(0.01..=0.4).contains(&settings.max_vertical)
            || !(0. ..=0.05).contains(&settings.clearance)
            || !(1. ..=50.).contains(&settings.fade_rate)
        {
            return Err("invalid contact limits");
        }
        let bind = d.bind_pose()?;
        let make = |s: FootSpec| -> Result<Foot, &'static str> {
            let [a, b, c] = s.chain;
            if a >= bind.len()
                || d.joint_parent(b) != Some(Some(a))
                || d.joint_parent(c) != Some(Some(b))
            {
                return Err("invalid leg chain");
            }
            Ok(Foot {
                chain: s.chain,
                probes: [
                    bind_probe(d, &bind, s.chain, s.probes[0])?,
                    bind_probe(d, &bind, s.chain, s.probes[1])?,
                ],
                anchor: None,
                index: 0,
                weight: 0.,
                armed: true,
            })
        };
        if spec[0].chain.iter().any(|i| spec[1].chain.contains(i)) {
            return Err("overlapping feet");
        }
        Ok(Self {
            feet: [make(spec[0])?, make(spec[1])?],
            settings,
            last_origin: None,
            floor_guard: false,
        })
    }
    /// Opt in to vertical non-penetration of both authored sole probes.
    /// The existing horizontal anchor and gameplay transform are unchanged.
    pub fn enable_floor_guard(&mut self, enabled: bool) {
        self.floor_guard = enabled;
    }
    pub fn reset(&mut self) {
        self.last_origin = None;
        for f in &mut self.feet {
            f.anchor = None;
            f.weight = 0.;
            f.armed = true;
        }
    }
    pub fn apply(
        &mut self,
        d: &mut Director,
        frame: ContactFrame,
        mut ground: impl FnMut([f32; 2]) -> Option<f32>,
    ) -> ContactReport {
        let mut out = ContactReport::default();
        let origin = Vec3::from_array(frame.origin);
        if !origin.is_finite()
            || !frame.yaw.is_finite()
            || !(0. ..=0.25).contains(&frame.dt)
            || !frame.enabled
        {
            self.reset();
            return out;
        }
        if self.last_origin.is_some_and(|p| p.distance(origin) > 0.7) {
            self.reset();
        }
        self.last_origin = Some(origin);
        let limits = self.settings;
        let step = (frame.dt * limits.fade_rate).min(1.);
        for (i, f) in self.feet.iter_mut().enumerate() {
            let authored = frame.support[i];
            let local = f.probes.map(|p| probe_position(d, p));
            let raw = local.map(|p| frame.world(p.to_array()));
            let Some(h0) = ground([raw[0][0], raw[0][2]]).filter(|v| v.is_finite()) else {
                f.anchor = None;
                f.weight = 0.;
                continue;
            };
            let Some(h1) = ground([raw[1][0], raw[1][2]]).filter(|v| v.is_finite()) else {
                f.anchor = None;
                f.weight = 0.;
                continue;
            };
            let clearance = [raw[0][1] - h0, raw[1][1] - h1];
            // The artist's low pose is authoritative; terrain only adjusts a
            // low contact, not a swinging foot passing over rising terrain.
            let low = local[0].y.min(local[1].y);
            if low > limits.exit_height || authored == Some(false) {
                f.armed = true;
                f.anchor = None;
            }
            if let Some(anchor) = f.anchor {
                let q = raw[f.index];
                let drift = libm::hypotf(q[0] - anchor[0], q[2] - anchor[1]);
                if drift > limits.max_horizontal {
                    f.anchor = None;
                    f.armed = false;
                }
            }
            if f.anchor.is_none()
                && f.armed
                && authored != Some(false)
                && (low <= limits.enter_height
                    || authored == Some(true) && low <= limits.exit_height)
            {
                f.index = usize::from(clearance[1] < clearance[0]);
                let q = raw[f.index];
                if clearance[f.index].abs() <= limits.max_vertical {
                    f.anchor = Some([q[0], q[2]]);
                }
            }
            let goal_weight = if f.anchor.is_some() { 1. } else { 0. };
            f.weight += (goal_weight - f.weight).clamp(-step, step);

            // Smooth vertical alignment for low support; no horizontal target
            // when an anchor released, avoiding a jump on a quick direction change.
            if f.weight <= 0.001 {
                continue;
            }
            let q = raw[f.index];
            let anchor = f.anchor.unwrap_or([q[0], q[2]]);
            let Some(height) = ground(anchor).filter(|v| v.is_finite()) else {
                f.anchor = None;
                continue;
            };
            let goal = Vec3::new(anchor[0], height + limits.clearance, anchor[1]);
            let raw_point = Vec3::from_array(q);
            let correction = goal - raw_point;
            if correction.y.abs() > limits.max_vertical
                || Vec3::new(correction.x, 0., correction.z).length() > limits.max_horizontal
            {
                f.anchor = None;
                f.weight = 0.;
                out.rejected += 1;
                continue;
            }
            let target = point(&d.pose()[f.chain[2]])
                + Vec3::from_array(frame.model(goal.to_array()))
                - local[f.index];
            let pole = point(&d.pose()[f.chain[1]]);
            let before = correction.length();
            if d.solve_two_bone_contact(f.chain, target.to_array(), pole.to_array(), f.weight)
                .is_err()
            {
                f.anchor = None;
                f.weight = 0.;
                out.rejected += 1;
                continue;
            }
            let fixed =
                Vec3::from_array(frame.world(probe_position(d, f.probes[f.index]).to_array()));
            out.weight = out.weight.max(f.weight);
            out.solved += 1;
            out.engaged += u32::from(f.anchor.is_some());
            out.before += before;
            out.after += fixed.distance(goal);
            if f.anchor.is_some() {
                out.horizontal_before += libm::hypotf(correction.x, correction.z);
                out.horizontal_after += libm::hypotf(fixed.x - goal.x, fixed.z - goal.z);
            }
        }
        if self.floor_guard {
            for f in &self.feet {
                guard_floor(d, frame, f, limits, &mut ground, &mut out);
            }
        }
        out
    }
}

/// Probe-depth measurements use the actual queried terrain. Reject unknown
/// terrain, long lifts, high swing poses and corrections that worsen either
/// penetration or horizontal drift. No root motion, allocations or new solver.
fn guard_floor(
    d: &mut Director,
    frame: ContactFrame,
    foot: &Foot,
    limits: ContactSettings,
    ground: &mut impl FnMut([f32; 2]) -> Option<f32>,
    out: &mut ContactReport,
) {
    fn measure(
        d: &Director,
        frame: ContactFrame,
        foot: &Foot,
        ground: &mut impl FnMut([f32; 2]) -> Option<f32>,
    ) -> Option<([Vec3; 2], [f32; 2])> {
        let world = foot
            .probes
            .map(|p| Vec3::from_array(frame.world(probe_position(d, p).to_array())));
        let mut depths = [0.; 2];
        for (i, p) in world.iter().enumerate() {
            if !p.is_finite() {
                return None;
            }
            let h: f32 = ground([p.x, p.z])?;
            if !h.is_finite() {
                return None;
            }
            depths[i] = (h - p.y).max(0.);
        }
        Some((world, depths))
    }
    let Some((before, depths)) = measure(d, frame, foot, ground) else {
        return;
    };
    let peak = depths[0].max(depths[1]);
    out.floor_checked += 1;
    out.floor_before += depths[0] + depths[1];
    out.floor_peak_before = out.floor_peak_before.max(peak);
    let mut actual = depths;
    let low = foot
        .probes
        .iter()
        .map(|&p| probe_position(d, p).y)
        .fold(f32::INFINITY, f32::min);
    if peak > 0.0001 && low <= limits.exit_height {
        let lift = peak + limits.clearance;
        if lift <= limits.max_vertical {
            let target = point(&d.pose()[foot.chain[2]]) + Vec3::Y * lift;
            let pole = point(&d.pose()[foot.chain[1]]);
            let result = d.checked_two_bone_contact(
                foot.chain,
                target.to_array(),
                pole.to_array(),
                |candidate| {
                    let Some((after, new_depth)) = measure(candidate, frame, foot, ground) else {
                        return false;
                    };
                    let new_peak = new_depth[0].max(new_depth[1]);
                    let horizontal = before
                        .iter()
                        .zip(after)
                        .all(|(a, b)| libm::hypotf(a.x - b.x, a.z - b.z) <= 0.005);
                    let good = horizontal
                        && new_peak + 0.00001 < peak
                        && new_depth.iter().zip(depths).all(|(a, b)| *a <= b + 0.00001);
                    if good {
                        actual = new_depth;
                    }
                    good
                },
            );
            if result == Ok(true) {
                out.floor_fixed += 1;
            } else {
                out.floor_rejected += 1;
            }
        } else {
            out.floor_rejected += 1;
        }
    }
    out.floor_after += actual[0] + actual[1];
    out.floor_peak_after = out.floor_peak_after.max(actual[0].max(actual[1]));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Animator, Interpolation, Keys, Node, Track, Transform};
    use alloc::vec;
    fn fixture() -> Director {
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
            make(Some(0), [0.2, 0.9, 0.]),
            make(Some(1), [0., -0.43, 0.15]),
            make(Some(2), [0., -0.43, -0.15]),
            make(Some(0), [-0.2, 0.9, 0.]),
            make(Some(4), [0., -0.43, 0.15]),
            make(Some(5), [0., -0.43, -0.15]),
        ];
        let track = Track {
            node: 0,
            times: vec![0., 1.],
            keys: Keys::Translation(vec![[0.; 3]; 2]),
            interpolation: Interpolation::Linear,
        };
        Director::new(Animator::new(nodes, vec![vec![track]]).unwrap())
    }
    #[test]
    fn guarded_swing_corrects_penetration_without_anchoring_or_moving_root() {
        let mut d = fixture();
        let foot = |chain, sign: f32| FootSpec {
            chain,
            probes: [
                ContactProbe {
                    joint: chain[2],
                    rest_point: [sign * 0.2, -0.02, 0.],
                },
                ContactProbe {
                    joint: chain[2],
                    rest_point: [sign * 0.2, 0., 0.1],
                },
            ],
        };
        let settings = ContactSettings {
            enter_height: 0.02,
            exit_height: 0.06,
            max_horizontal: 0.2,
            max_vertical: 0.1,
            clearance: 0.005,
            fade_rate: 40.,
        };
        let mut c =
            FootContacts::new(&d, [foot([1, 2, 3], 1.), foot([4, 5, 6], -1.)], settings).unwrap();
        c.enable_floor_guard(true);
        let frame = ContactFrame {
            origin: [0.; 3],
            yaw: 0.,
            dt: 1. / 60.,
            enabled: true,
            support: [Some(false); 2],
        };
        let root = d.pose()[0];
        let r = c.apply(&mut d, frame, |_| Some(0.));
        assert_eq!(r.engaged, 0);
        assert_eq!(r.floor_fixed, 2);
        assert!(r.floor_after < r.floor_before * 0.01, "{r:?}");
        assert_eq!(d.pose()[0], root);
        d.compose_phase_layers(&[]).unwrap();
        let before = d.pose().to_vec();
        let r = c.apply(&mut d, frame, |_| Some(1.));
        assert_eq!(r.floor_fixed, 0);
        assert_eq!(r.floor_rejected, 2);
        assert_eq!(d.pose(), before);
    }

    #[test]
    fn world_lock_reduces_slide_without_changing_root() {
        let mut d = fixture();
        let foot = |chain, sign: f32| FootSpec {
            chain,
            probes: [ContactProbe {
                joint: chain[2],
                rest_point: [sign * 0.2, 0., 0.],
            }; 2],
        };
        let mut c = FootContacts::new(
            &d,
            [foot([1, 2, 3], 1.), foot([4, 5, 6], -1.)],
            ContactSettings {
                enter_height: 0.02,
                exit_height: 0.06,
                max_horizontal: 0.2,
                max_vertical: 0.1,
                clearance: 0.,
                fade_rate: 40.,
            },
        )
        .unwrap();
        let mut frame = ContactFrame {
            origin: [0.; 3],
            yaw: 0.,
            dt: 0.05,
            enabled: true,
            support: [Some(true); 2],
        };
        let _ = c.apply(&mut d, frame, |_| Some(0.));
        d.compose_phase_layers(&[]).unwrap();
        frame.origin[0] = 0.03;
        let r = c.apply(&mut d, frame, |_| Some(0.));
        assert_eq!(r.solved, 2);
        assert_eq!(r.rejected, 0);
        assert!(r.after < r.before * 0.15, "{r:?}");
        assert_eq!(point(&d.pose()[0]), Vec3::ZERO);
        c.reset();
        d.compose_phase_layers(&[]).unwrap();
        frame.origin = [0.; 3];
        let slope = c.apply(&mut d, frame, |xz| Some(xz[0] * 0.08));
        assert_eq!(slope.solved, 2);
        assert!(slope.after < slope.before * 0.15, "{slope:?}");
        // A teleport drops old anchors rather than stretching legs.
        d.compose_phase_layers(&[]).unwrap();
        frame.origin[0] = 10.;
        let r = c.apply(&mut d, frame, |_| Some(0.));
        assert_eq!(r.rejected, 0);
        // A swing explicitly flagged by the artist must release support.
        d.compose_phase_layers(&[]).unwrap();
        frame.support = [Some(false); 2];
        let r = c.apply(&mut d, frame, |_| Some(0.));
        assert_eq!(r.engaged, 0);
    }
}
