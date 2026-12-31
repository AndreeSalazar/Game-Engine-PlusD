//! Backend-neutral, named skeletal retargeting in model space.
//!
//! Source and target model spaces must use the same physical basis. Deltas are
//! transported through the bind orientation of their matched ancestor. Missing
//! helper joints are supported when the nearest mapped ancestry still matches.
//! Target bone offsets and bind scales remain authoritative; only mapped root
//! displacement is transferred, with an estimated (or explicitly set) scale.
use super::{
    Animator, Interpolation, Keys, Matrix, Node, Track, Transform, parent_first, resolve_pose,
    rest_pose,
};
use alloc::{vec, vec::Vec};
use glam::{Mat3, Mat4, Quat, Vec3};

/// Explicit alias for joints whose semantic names differ. Exact names are used
/// for the remaining joints; both sides must be unique within their skeleton.
#[derive(Clone, Copy, Debug)]
pub struct JointAlias<'a> {
    pub source: &'a str,
    pub target: &'a str,
}

#[derive(Clone, Copy)]
struct Part {
    t: Vec3,
    r: Quat,
    s: f32,
}
impl Part {
    const ID: Self = Self {
        t: Vec3::ZERO,
        r: Quat::IDENTITY,
        s: 1.0,
    };
    fn from_local(t: Transform) -> Self {
        Self {
            t: Vec3::from_array(t.translation),
            r: Quat::from_array(t.rotation).normalize(),
            s: t.scale,
        }
    }
    // Only positive, rigid uniform-scaled affine poses are accepted. A skewed or
    // mirrored model matrix cannot be uniquely interpreted as a bone rotation.
    fn from_matrix(m: Matrix) -> Result<Self, &'static str> {
        let m = Mat4::from_cols_array_2d(&m);
        if !m.is_finite()
            || m.x_axis.w.abs() > 1e-4
            || m.y_axis.w.abs() > 1e-4
            || m.z_axis.w.abs() > 1e-4
            || (m.w_axis.w - 1.0).abs() > 1e-4
        {
            return Err("retarget needs a finite affine matrix");
        }
        let (x, y, z) = (
            m.x_axis.truncate(),
            m.y_axis.truncate(),
            m.z_axis.truncate(),
        );
        let (lx, ly, lz) = (x.length(), y.length(), z.length());
        if ![lx, ly, lz]
            .iter()
            .all(|x| x.is_finite() && (1e-6..=1e6).contains(x))
        {
            return Err("invalid retarget matrix scale");
        }
        let s = (lx + ly + lz) / 3.0;
        if [lx, ly, lz].iter().any(|x| (*x - s).abs() > s * 0.001) {
            return Err("retarget requires uniform model scale");
        }
        let (x, y, z) = (x / lx, y / ly, z / lz);
        if x.dot(y).abs() > 0.001
            || x.dot(z).abs() > 0.001
            || y.dot(z).abs() > 0.001
            || x.cross(y).dot(z) < 0.998
        {
            return Err("retarget rejects shear and reflection");
        }
        let r = Quat::from_mat3(&Mat3::from_cols(x, y, z)).normalize();
        if !r.is_finite() {
            return Err("invalid retarget rotation");
        }
        Ok(Self {
            t: m.w_axis.truncate(),
            r,
            s,
        })
    }
    fn compose(self, local: Self) -> Self {
        Self {
            t: self.t + self.r * (local.t * self.s),
            r: (self.r * local.r).normalize(),
            s: self.s * local.s,
        }
    }
    fn matrix(self) -> Matrix {
        Mat4::from_scale_rotation_translation(Vec3::splat(self.s), self.r, self.t)
            .to_cols_array_2d()
    }
    fn local_transform(self) -> Transform {
        Transform {
            translation: self.t.to_array(),
            rotation: self.r.to_array(),
            scale: self.s,
        }
    }
    fn finite(self) -> bool {
        self.t.is_finite() && self.r.is_finite() && self.s.is_finite() && self.s > 0.0
    }
}

#[derive(Clone, Copy)]
struct Binding {
    source: usize,
    source_anchor: Option<usize>,
    target_anchor: Option<usize>,
    source_relative_rest_inverse: Quat,
    target_relative_rest: Quat,
    basis: Quat,
}

/// Validated one-to-one joint mapping. Additional unmatched branches remain in
/// their authored local pose and follow mapped parents. Retargeting does not
/// solve IK or change the target skeleton, skin, movement or physics.
pub struct RetargetPlan {
    source: Vec<Node>,
    target: Vec<Node>,
    source_rest: Vec<Part>,
    target_rest: Vec<Part>,
    source_order: Vec<usize>,
    target_order: Vec<usize>,
    bindings: Vec<Option<Binding>>,
    mapped: usize,
    root_scale: f32,
}

/// Preallocated staging buffers; use `RetargetPlan::scratch`. No allocations on
/// `retarget_pose`. Output is committed only if the whole frame is valid.
pub struct RetargetScratch {
    source: Vec<Part>,
    target: Vec<Part>,
    local: Vec<Transform>,
    matrices: Vec<Matrix>,
}

fn clone_nodes(nodes: &[Node]) -> Vec<Node> {
    nodes
        .iter()
        .map(|n| Node {
            parent: n.parent,
            rest: n.rest,
        })
        .collect()
}
fn check_names(nodes: &[Node], names: &[&str]) -> Result<(), &'static str> {
    if names.len() != nodes.len()
        || names.len() > 512
        || names
            .iter()
            .enumerate()
            .any(|(i, n)| n.is_empty() || n.len() > 128 || names[..i].contains(n))
    {
        return Err("retarget needs unique bounded joint names");
    }
    Ok(())
}
fn mapped_parent(nodes: &[Node], mapped: &[Option<usize>], joint: usize) -> Option<usize> {
    let mut p = nodes[joint].parent;
    while let Some(i) = p {
        if mapped[i].is_some() {
            return Some(i);
        }
        p = nodes[i].parent;
    }
    None
}

impl RetargetPlan {
    /// Automatic matching is exact and case-sensitive. Aliases explicitly take
    /// precedence and are validated before exact matches. Incompatible matched
    /// ancestry, ambiguous names, cycles and zero mappings are rejected.
    pub fn new(
        source: &[Node],
        source_names: &[&str],
        target: &[Node],
        target_names: &[&str],
        aliases: &[JointAlias<'_>],
    ) -> Result<Self, &'static str> {
        let source_order = parent_first(source)?;
        let target_order = parent_first(target)?;
        check_names(source, source_names)?;
        check_names(target, target_names)?;
        if aliases.len() > source.len().min(target.len()) {
            return Err("too many retarget aliases");
        }
        let source_rest: Vec<Part> = rest_pose(source)?
            .into_iter()
            .map(Part::from_matrix)
            .collect::<Result<_, _>>()?;
        let target_rest: Vec<Part> = rest_pose(target)?
            .into_iter()
            .map(Part::from_matrix)
            .collect::<Result<_, _>>()?;
        let mut source_to_target = vec![None; source.len()];
        let mut target_to_source = vec![None; target.len()];
        for alias in aliases {
            let s = source_names
                .iter()
                .position(|n| *n == alias.source)
                .ok_or("unknown retarget source alias")?;
            let t = target_names
                .iter()
                .position(|n| *n == alias.target)
                .ok_or("unknown retarget target alias")?;
            if source_to_target[s].is_some() || target_to_source[t].is_some() {
                return Err("retarget aliases must be one-to-one");
            }
            source_to_target[s] = Some(t);
            target_to_source[t] = Some(s);
        }
        for (s, name) in source_names.iter().enumerate() {
            if source_to_target[s].is_some() {
                continue;
            }
            if let Some(t) = target_names.iter().position(|n| n == name)
                && target_to_source[t].is_none()
            {
                source_to_target[s] = Some(t);
                target_to_source[t] = Some(s);
            }
        }
        let mapped = target_to_source.iter().filter(|m| m.is_some()).count();
        if mapped == 0 {
            return Err("retarget has no mapped joints");
        }
        let mut ratios = Vec::new();
        let mut bindings = vec![None; target.len()];
        for (t, s) in target_to_source.iter().copied().enumerate() {
            let Some(s) = s else {
                continue;
            };
            let sa = mapped_parent(source, &source_to_target, s);
            let ta = mapped_parent(target, &target_to_source, t);
            if sa.and_then(|i| source_to_target[i]) != ta {
                return Err("retarget mapped ancestry differs");
            }
            let sr = sa.map_or(Part::ID, |i| source_rest[i]);
            let tr = ta.map_or(Part::ID, |i| target_rest[i]);
            if sa.is_some() {
                let (sl, tl) = (
                    (source_rest[s].t - sr.t).length(),
                    (target_rest[t].t - tr.t).length(),
                );
                if sl > 1e-5 && tl > 1e-5 {
                    let ratio = tl / sl;
                    if ratio.is_finite() && (0.001..=1000.0).contains(&ratio) {
                        ratios.push(ratio);
                    }
                }
            }
            bindings[t] = Some(Binding {
                source: s,
                source_anchor: sa,
                target_anchor: ta,
                source_relative_rest_inverse: (sr.r.conjugate() * source_rest[s].r).conjugate(),
                target_relative_rest: tr.r.conjugate() * target_rest[t].r,
                basis: tr.r.conjugate() * sr.r,
            });
        }
        ratios.sort_by(f32::total_cmp);
        let root_scale = ratios.get(ratios.len() / 2).copied().unwrap_or(1.0);
        Ok(Self {
            source: clone_nodes(source),
            target: clone_nodes(target),
            source_rest,
            target_rest,
            source_order,
            target_order,
            bindings,
            mapped,
            root_scale,
        })
    }
    pub fn mapped_joints(&self) -> usize {
        self.mapped
    }
    /// Median mapped bind segment ratio; defaults to 1 for root-only mappings.
    pub fn root_motion_scale(&self) -> f32 {
        self.root_scale
    }
    /// Explicit root displacement scale in common model-space units. It never
    /// scales the target skeleton or a game's actor transform.
    pub fn set_root_motion_scale(&mut self, scale: f32) -> Result<(), &'static str> {
        if !(0.001..=1000.0).contains(&scale) {
            return Err("invalid retarget root motion scale");
        }
        self.root_scale = scale;
        Ok(())
    }
    pub fn target_nodes(&self) -> Vec<Node> {
        clone_nodes(&self.target)
    }
    pub fn scratch(&self) -> RetargetScratch {
        RetargetScratch {
            source: vec![Part::ID; self.source.len()],
            target: vec![Part::ID; self.target.len()],
            local: self.target.iter().map(|n| n.rest).collect(),
            matrices: vec![Part::ID.matrix(); self.target.len()],
        }
    }

    /// Convert source model matrices (e.g. `Director::pose()`) to target model
    /// matrices suitable for `JointPalette`. Bone lengths and bind scale are
    /// preserved; no scale animation or non-root translation is copied.
    pub fn retarget_pose(
        &self,
        source_pose: &[Matrix],
        target_pose: &mut [Matrix],
        scratch: &mut RetargetScratch,
    ) -> Result<(), &'static str> {
        if target_pose.len() != self.target.len() {
            return Err("retarget target pose length differs");
        }
        self.solve(source_pose, scratch)?;
        target_pose.copy_from_slice(&scratch.matrices);
        Ok(())
    }
    fn solve(
        &self,
        source_pose: &[Matrix],
        scratch: &mut RetargetScratch,
    ) -> Result<(), &'static str> {
        if source_pose.len() != self.source.len()
            || scratch.source.len() != self.source.len()
            || scratch.target.len() != self.target.len()
            || scratch.matrices.len() != self.target.len()
            || scratch.local.len() != self.target.len()
        {
            return Err("retarget source or scratch dimensions differ");
        }
        for (part, m) in scratch.source.iter_mut().zip(source_pose) {
            *part = Part::from_matrix(*m)?;
        }
        for &t in &self.target_order {
            let node = &self.target[t];
            let parent = node.parent.map_or(Part::ID, |i| scratch.target[i]);
            let mut local = Part::from_local(node.rest);
            if let Some(binding) = self.bindings[t] {
                let src = scratch.source[binding.source];
                let sa = binding
                    .source_anchor
                    .map_or(Part::ID, |i| scratch.source[i]);
                let ta = binding
                    .target_anchor
                    .map_or(Part::ID, |i| scratch.target[i]);
                let d = (sa.r.conjugate() * src.r) * binding.source_relative_rest_inverse;
                let transfer = binding.basis * d * binding.basis.conjugate();
                let desired = (ta.r * transfer * binding.target_relative_rest).normalize();
                local.r = (parent.r.conjugate() * desired).normalize();
                if binding.target_anchor.is_none() {
                    let displacement =
                        (src.t - self.source_rest[binding.source].t) * self.root_scale;
                    let desired_t = self.target_rest[t].t + displacement;
                    local.t = parent.r.conjugate() * (desired_t - parent.t) / parent.s;
                }
            }
            let world = parent.compose(local);
            if !world.finite() || !local.finite() {
                return Err("retarget produced invalid transform");
            }
            let matrix = world.matrix();
            if matrix.iter().flatten().any(|x| !x.is_finite()) {
                return Err("retarget produced invalid matrix");
            }
            scratch.local[t] = local.local_transform();
            scratch.target[t] = world;
            scratch.matrices[t] = matrix;
        }
        Ok(())
    }

    /// Offline conversion into target-local tracks reusable by `Animator::new`
    /// and `Director`. The source animator is never mutated. A sampled clip is
    /// bounded to 16,384 frames, 120 Hz and one million joint-frames per rig.
    pub fn bake_clip(
        &self,
        source: &Animator,
        clip: usize,
        fps: u32,
        interpolation: Interpolation,
    ) -> Result<Vec<Track>, &'static str> {
        if source.nodes.len() != self.source.len()
            || source.nodes.iter().zip(&self.source).any(|(a, b)| {
                a.parent != b.parent
                    || a.rest.translation != b.rest.translation
                    || a.rest.scale != b.rest.scale
                    || Quat::from_array(a.rest.rotation)
                        .normalize()
                        .dot(Quat::from_array(b.rest.rotation).normalize())
                        .abs()
                        < 0.99999
            })
        {
            return Err("retarget source animator differs from the bound rig");
        }
        let clip = source.clips.get(clip).ok_or("retarget clip out of range")?;
        if !(1..=120).contains(&fps) {
            return Err("invalid retarget bake cadence");
        }
        let intervals = (f64::from(clip.duration) * f64::from(fps)).max(1.0);
        if !intervals.is_finite() || intervals > 16383.0 {
            return Err("retarget bake exceeds frame limit");
        }
        let frames = libm::ceil(intervals) as usize + 1;
        if frames
            .checked_mul(self.source.len().max(self.target.len()))
            .is_none_or(|n| n > 1_000_000)
        {
            return Err("retarget bake exceeds joint-frame limit");
        }
        let times: Vec<f32> = (0..frames)
            .map(|i| clip.duration * (i as f32 / (frames - 1) as f32))
            .collect();
        if times.windows(2).any(|w| w[0] >= w[1]) {
            return Err("retarget bake time precision is insufficient");
        }
        let mut local: Vec<_> = self.source.iter().map(|n| n.rest).collect();
        let mut scales = vec![[1.0; 3]; self.source.len()];
        let mut matrices = vec![Part::ID.matrix(); self.source.len()];
        let mut scratch = self.scratch();
        let mut translations: Vec<Vec<[f32; 3]>> = self
            .bindings
            .iter()
            .map(|b| Vec::with_capacity(if b.is_some() { frames } else { 0 }))
            .collect();
        let mut rotations: Vec<Vec<[f32; 4]>> = self
            .bindings
            .iter()
            .map(|b| Vec::with_capacity(if b.is_some() { frames } else { 0 }))
            .collect();
        for &time in &times {
            for (i, node) in self.source.iter().enumerate() {
                local[i] = node.rest;
                scales[i] = [node.rest.scale; 3];
            }
            for track in &clip.tracks {
                track.apply(time, &mut local[track.node], &mut scales[track.node]);
            }
            resolve_pose(
                &self.source,
                &self.source_order,
                &local,
                &scales,
                &mut matrices,
            );
            self.solve(&matrices, &mut scratch)?;
            for (i, b) in self.bindings.iter().enumerate() {
                if b.is_some() {
                    translations[i].push(scratch.local[i].translation);
                    rotations[i].push(scratch.local[i].rotation);
                }
            }
        }
        let mut result = Vec::with_capacity(self.mapped * 2);
        for (i, (translation, rotation)) in translations.into_iter().zip(rotations).enumerate() {
            if translation.is_empty() {
                continue;
            }
            result.push(Track {
                node: i,
                times: times.clone(),
                keys: Keys::Translation(translation),
                interpolation,
            });
            result.push(Track {
                node: i,
                times: times.clone(),
                keys: Keys::Rotation(rotation),
                interpolation,
            });
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Playback;
    fn node(parent: Option<usize>, t: Vec3, r: Quat) -> Node {
        Node {
            parent,
            rest: Transform {
                translation: t.to_array(),
                rotation: r.to_array(),
                scale: 1.0,
            },
        }
    }
    fn rigs() -> (Vec<Node>, Vec<Node>) {
        let src = vec![
            node(None, Vec3::ZERO, Quat::IDENTITY),
            node(Some(0), Vec3::X, Quat::IDENTITY),
            node(Some(1), Vec3::X, Quat::IDENTITY),
        ];
        // Root has a different bind basis, an extra helper, and twice the limb length.
        let dst = vec![
            node(None, Vec3::new(3.0, 0.0, 0.0), Quat::from_rotation_z(0.7)),
            node(Some(0), Vec3::X * 0.5, Quat::IDENTITY),
            node(Some(1), Vec3::X * 1.5, Quat::from_rotation_y(-0.5)),
            node(Some(2), Vec3::X * 2.0, Quat::IDENTITY),
        ];
        (src, dst)
    }
    fn near(a: Vec3, b: Vec3) {
        assert!((a - b).length() < 1e-4, "{a:?} != {b:?}");
    }
    fn same_rotation(a: Quat, b: Quat) {
        assert!(a.dot(b).abs() > 0.99999, "{a:?} != {b:?}");
    }
    fn part(m: Matrix) -> Part {
        Part::from_matrix(m).unwrap()
    }
    fn plan(source: &[Node], target: &[Node]) -> RetargetPlan {
        RetargetPlan::new(
            source,
            &["source-root", "hip", "foot"],
            target,
            &["target-root", "twist", "hip", "foot"],
            &[JointAlias {
                source: "source-root",
                target: "target-root",
            }],
        )
        .unwrap()
    }
    #[test]
    fn maps_bind_pose_different_rest_axes_lengths_and_helper_chain() {
        let (source, target) = rigs();
        let p = plan(&source, &target);
        assert_eq!(p.mapped_joints(), 3);
        assert!((p.root_motion_scale() - 2.0).abs() < 1e-4);
        let source_bind = rest_pose(&source).unwrap();
        let target_bind = rest_pose(&target).unwrap();
        let mut output = vec![Part::ID.matrix(); target.len()];
        p.retarget_pose(&source_bind, &mut output, &mut p.scratch())
            .unwrap();
        for (&got, &expected) in output.iter().zip(&target_bind) {
            let a = part(got);
            let b = part(expected);
            near(a.t, b.t);
            same_rotation(a.r, b.r);
            assert!((a.s - b.s).abs() < 1e-4);
        }
    }
    #[test]
    fn transfers_rest_corrected_rotation_and_scaled_root_but_preserves_offsets() {
        let (source, target) = rigs();
        let p = plan(&source, &target);
        let mut animated = clone_nodes(&source);
        let root = Quat::from_rotation_y(0.4);
        let hip = Quat::from_rotation_x(0.6);
        animated[0].rest.translation = Vec3::X.to_array();
        animated[0].rest.rotation = root.to_array();
        animated[1].rest.rotation = hip.to_array();
        let source_pose = rest_pose(&animated).unwrap();
        let target_bind = rest_pose(&target).unwrap();
        let mut output = vec![Part::ID.matrix(); target.len()];
        p.retarget_pose(&source_pose, &mut output, &mut p.scratch())
            .unwrap();
        let target_root_bind = part(target_bind[0]);
        let target_hip_bind = part(target_bind[2]);
        let out_root = part(output[0]);
        let out_hip = part(output[2]);
        near(out_root.t, target_root_bind.t + Vec3::X * 2.0);
        same_rotation(out_root.r, root * target_root_bind.r);
        same_rotation(out_hip.r, root * hip * target_hip_bind.r);
        near(part(output[1]).t, out_root.t + out_root.r * (Vec3::X * 0.5));
        assert!(((out_hip.t - part(output[1]).t).length() - 1.5).abs() < 1e-4);
        assert!(((part(output[3]).t - out_hip.t).length() - 2.0).abs() < 1e-4);
    }
    #[test]
    fn rejects_ambiguous_mapping_incompatible_ancestry_reflection_and_bad_input_atomically() {
        let (source, mut target) = rigs();
        assert!(
            RetargetPlan::new(
                &source,
                &["root", "hip", "hip"],
                &target,
                &["root", "twist", "hip", "foot"],
                &[]
            )
            .is_err()
        );
        assert!(
            RetargetPlan::new(
                &source,
                &["root", "hip", "foot"],
                &target,
                &["root", "twist", "hip", "foot"],
                &[
                    JointAlias {
                        source: "root",
                        target: "root"
                    },
                    JointAlias {
                        source: "root",
                        target: "twist"
                    }
                ]
            )
            .is_err()
        );
        target[3].parent = Some(0);
        assert!(
            RetargetPlan::new(
                &source,
                &["root", "hip", "foot"],
                &target,
                &["root", "twist", "hip", "foot"],
                &[]
            )
            .is_err()
        );
        let (source, target) = rigs();
        let p = plan(&source, &target);
        let mut pose = rest_pose(&source).unwrap();
        let mut output = rest_pose(&target).unwrap();
        let sentinel = output.clone();
        pose[2][0][0] = -1.0;
        assert!(
            p.retarget_pose(&pose, &mut output, &mut p.scratch())
                .is_err()
        );
        assert_eq!(output, sentinel);
        pose[2][0][0] = 2.0;
        assert!(
            p.retarget_pose(&pose, &mut output, &mut p.scratch())
                .is_err()
        );
        assert_eq!(output, sentinel);
        pose[2][0][0] = f32::NAN;
        assert!(
            p.retarget_pose(&pose, &mut output, &mut p.scratch())
                .is_err()
        );
        assert_eq!(output, sentinel);
    }
    #[test]
    fn bake_produces_reusable_target_tracks_and_does_not_mutate_source() {
        let (source, target) = rigs();
        let p = plan(&source, &target);
        let tracks = vec![
            Track {
                node: 0,
                times: vec![0.0, 1.0],
                keys: Keys::Translation(vec![[0.0; 3], [1.0, 0.0, 0.0]]),
                interpolation: Interpolation::Linear,
            },
            Track {
                node: 1,
                times: vec![0.0, 1.0],
                keys: Keys::Rotation(vec![
                    Quat::IDENTITY.to_array(),
                    Quat::from_rotation_x(0.6).to_array(),
                ]),
                interpolation: Interpolation::Linear,
            },
        ];
        let mut a = Animator::new(source, vec![tracks]).unwrap();
        let before = a.pose().to_vec();
        assert!(p.bake_clip(&a, 0, 0, Interpolation::Linear).is_err());
        assert_eq!(a.pose(), before);
        let baked = p.bake_clip(&a, 0, 24, Interpolation::Linear).unwrap();
        assert_eq!(baked.len(), 6);
        assert_eq!(baked[0].times.len(), 25);
        assert_eq!(a.pose(), before);
        let mut b = Animator::new(p.target_nodes(), vec![baked]).unwrap();
        a.play(0, Playback::Once).unwrap();
        b.play(0, Playback::Once).unwrap();
        assert!(a.advance(1.0));
        assert!(b.advance(1.0));
        let mut expected = vec![Part::ID.matrix(); target.len()];
        p.retarget_pose(a.pose(), &mut expected, &mut p.scratch())
            .unwrap();
        for (&actual, &expected) in b.pose().iter().zip(&expected) {
            near(part(actual).t, part(expected).t);
            same_rotation(part(actual).r, part(expected).r);
        }
    }
}
