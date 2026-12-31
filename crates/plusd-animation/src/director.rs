//! Backend-independent director. The host owns semantic state and clip identifiers.
//! Local TRS blends precede hierarchy evaluation; no allocations on advance.
use super::{Animator, Matrix, Playback, Transform, resolve_pose};
use alloc::{vec, vec::Vec};
use glam::{Mat4, Quat, Vec3};
mod ik;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhasePolicy {
    Restart,
    PreserveNormalized,
}

#[derive(Clone, Copy)]
struct Cursor {
    index: usize,
    time: f32,
    rate: f32,
    mode: Playback,
}
impl Cursor {
    fn advance(&mut self, dt: f32, duration: f32) {
        let next = f64::from(self.time) + f64::from(dt) * f64::from(self.rate);
        self.time = match self.mode {
            Playback::Loop => (next % f64::from(duration)) as f32,
            Playback::Once => next.min(f64::from(duration)) as f32,
        };
    }
    fn finished(self, duration: f32) -> bool {
        matches!(self.mode, Playback::Once) && self.time >= duration
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LoopReport {
    pub translation: f32,
    pub rotation_radians: f32,
    pub scale: f32,
}

/// Difference of local incoming/outgoing velocities at a proposed loop seam.
/// Units: model translation/s, radians/s, scale/s. Closure alone is not gait quality.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LoopVelocity {
    pub translation: f32,
    pub rotation: f32,
    pub scale: f32,
}
struct LoopCorrection {
    window: f32,
    delta: Vec<(Vec3, Vec3, Vec3)>,
}
fn angular_velocity(x: [f32; 4], y: [f32; 4], step: f32) -> Vec3 {
    let mut q = Quat::from_array(y).normalize() * Quat::from_array(x).normalize().conjugate();
    if q.w < 0. {
        q = -q;
    }
    q.to_scaled_axis() / step
}
impl LoopCorrection {
    fn apply(&self, pose: &mut LocalPose, time: f32, duration: f32) {
        let w = self.window;
        let x = if time < w {
            time
        } else if time > duration - w {
            duration - time
        } else {
            return;
        };
        let u = (x / w).clamp(0., 1.);
        let f = x * (1. - u) * (1. - u);
        if f == 0. {
            return;
        }
        for (i, (t, r, z)) in self.delta.iter().enumerate() {
            let p = &mut pose.transforms[i];
            p.translation = (Vec3::from_array(p.translation) + *t * f).to_array();
            p.rotation = (Quat::from_scaled_axis(*r * f) * Quat::from_array(p.rotation))
                .normalize()
                .to_array();
            pose.scales[i] = (Vec3::from_array(pose.scales[i]) + *z * f)
                .max(Vec3::splat(0.001))
                .to_array();
        }
    }
}
struct LocalPose {
    transforms: Vec<Transform>,
    scales: Vec<[f32; 3]>,
}
impl LocalPose {
    fn new(a: &Animator) -> Self {
        Self {
            transforms: a.nodes.iter().map(|n| n.rest).collect(),
            scales: a.nodes.iter().map(|n| [n.rest.scale; 3]).collect(),
        }
    }
    fn copy_from(&mut self, other: &Self) {
        self.transforms.copy_from_slice(&other.transforms);
        self.scales.copy_from_slice(&other.scales);
    }
    fn sample(&mut self, a: &Animator, cursor: Cursor) {
        for (i, node) in a.nodes.iter().enumerate() {
            self.transforms[i] = node.rest;
            self.scales[i] = [node.rest.scale; 3];
        }
        for track in &a.clips[cursor.index].tracks {
            track.apply(
                cursor.time,
                &mut self.transforms[track.node],
                &mut self.scales[track.node],
            );
        }
    }
    fn blend_from(&mut self, source: &Self, weight: impl Fn(usize) -> f32) {
        for i in 0..self.transforms.len() {
            let w = weight(i);
            // Mask endpoints are identities, not numerical approximations.
            // Re-normalizing a zero-weight quaternion changes its bits and
            // may introduce drift in a planted subtree.
            if w == 0. {
                self.transforms[i] = source.transforms[i];
                self.scales[i] = source.scales[i];
                continue;
            }
            if w == 1. {
                continue;
            }
            let dst = &mut self.transforms[i];
            let src = source.transforms[i];
            dst.translation = Vec3::from_array(src.translation)
                .lerp(Vec3::from_array(dst.translation), w)
                .to_array();
            dst.rotation = Quat::from_array(src.rotation)
                .normalize()
                .slerp(Quat::from_array(dst.rotation).normalize(), w)
                .normalize()
                .to_array();
            self.scales[i] = Vec3::from_array(source.scales[i])
                .lerp(Vec3::from_array(self.scales[i]), w)
                .to_array();
        }
    }
}

/// Bounded transition for externally timed presentation layers (e.g. traversal
/// stages). Captures the actually composed local pose and fades into the next
/// moving target, including interruption. Does not change any clip clock.
pub struct PoseBridge {
    last: LocalPose,
    from: LocalPose,
    key: Option<Option<u32>>,
    age: f32,
    duration: f32,
    active: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct BridgeReport {
    pub started: bool,
    pub progress: f32,
}
impl PoseBridge {
    pub fn new(d: &Director, duration: f32) -> Result<Self, &'static str> {
        if !(0.01..=1.).contains(&duration) {
            return Err("invalid bridge duration");
        }
        Ok(Self {
            last: LocalPose::new(&d.model),
            from: LocalPose::new(&d.model),
            key: None,
            age: 0.,
            duration,
            active: false,
        })
    }
    /// Call after `compose_phase_layers`, before foot/grip IK. Only local joints
    /// are interpolated, with root nodes kept at the new target. The host's
    /// transform, world collision, input, and animation clocks are untouched.
    pub fn apply(
        &mut self,
        d: &mut Director,
        key: Option<u32>,
        dt: f32,
    ) -> Result<BridgeReport, &'static str> {
        if !dt.is_finite() || dt < 0. || d.mixed.transforms.len() != self.last.transforms.len() {
            return Err("invalid bridge frame");
        }
        let started = self.key.is_some_and(|previous| previous != key);
        if started {
            self.from.copy_from(&self.last);
            self.age = 0.;
            self.active = true;
        } else if self.active {
            self.age = (self.age + dt).min(self.duration);
        }
        self.key = Some(key);
        let progress = if self.active {
            (self.age / self.duration).clamp(0., 1.)
        } else {
            1.
        };
        if self.active && progress < 1. {
            let w = progress * progress * (3. - 2. * progress);
            d.mixed.blend_from(&self.from, |i| {
                if d.model.nodes[i].parent.is_none() {
                    1.
                } else {
                    w
                }
            });
            resolve_pose(
                &d.model.nodes,
                &d.model.order,
                &d.mixed.transforms,
                &d.mixed.scales,
                &mut d.model.pose,
            );
        } else {
            self.active = false;
        }
        self.last.copy_from(&d.mixed);
        Ok(BridgeReport { started, progress })
    }
}

#[derive(Clone, Copy)]
struct Fade {
    elapsed: f32,
    duration: f32,
    from: f32,
    to: f32,
}
impl Fade {
    fn value(self) -> f32 {
        let t = if self.duration == 0.0 {
            1.0
        } else {
            (self.elapsed / self.duration).clamp(0.0, 1.0)
        };
        self.from + (self.to - self.from) * (t * t * (3.0 - 2.0 * t))
    }
    fn advance(&mut self, dt: f32) {
        self.elapsed = (self.elapsed + dt).min(self.duration);
    }
    fn done(self) -> bool {
        self.elapsed >= self.duration
    }
}
#[derive(Clone, Copy)]
struct Layer {
    cursor: Cursor,
    fade: Fade,
}

/// Externally timed, ordered local pose layer. The caller selects clip, phase,
/// and mask; the Director only samples and composes transforms. Higher entries
/// in a layer slice override lower entries on overlapping joints.
pub struct PhaseLayer<'a> {
    pub clip: usize,
    pub phase: f32,
    pub weight: f32,
    pub mask: &'a [f32],
}

/// The base clip and one masked action layer are independent clocks.
/// A one-shot holds its final pose until the host explicitly clears it.
/// No character names, movement thresholds, gameplay events or renderer API.
pub struct Director {
    model: Animator,
    base: Cursor,
    base_pose: LocalPose,
    transition_from: LocalPose,
    transition: Option<Fade>,
    layer_pose: LocalPose,
    mixed: LocalPose,
    layer: Option<Layer>,
    mask: Vec<f32>,
    paused: bool,
    corrections: Vec<Option<LoopCorrection>>,
}
impl Director {
    pub fn new(model: Animator) -> Self {
        let base = Cursor {
            index: model.active,
            time: model.time,
            rate: 1.0,
            mode: model.playback,
        };
        let mut d = Self {
            corrections: (0..model.clips.len()).map(|_| None).collect(),
            base_pose: LocalPose::new(&model),
            transition_from: LocalPose::new(&model),
            layer_pose: LocalPose::new(&model),
            mixed: LocalPose::new(&model),
            mask: vec![0.0; model.nodes.len()],
            model,
            base,
            transition: None,
            layer: None,
            paused: false,
        };
        d.evaluate();
        d
    }
    /// Read-only animation source for offline tools such as retarget baking.
    pub fn source_animator(&self) -> &Animator {
        &self.model
    }
    pub fn clip_count(&self) -> usize {
        self.model.clips.len()
    }
    pub fn active_base(&self) -> usize {
        self.base.index
    }
    pub fn base_phase(&self) -> f32 {
        self.base.time / self.model.clips[self.base.index].duration
    }
    /// Count completed base cycles without advancing. Used by the graph to
    /// choose authored variants at cycle boundaries, never once per frame.
    pub(crate) fn completed_cycles(&self, dt: f32) -> u32 {
        if self.paused || !dt.is_finite() || dt <= 0. || self.base.mode != Playback::Loop {
            return 0;
        }
        let duration = f64::from(self.model.clips[self.base.index].duration);
        let total = f64::from(self.base.time) + f64::from(dt) * f64::from(self.base.rate);
        (total / duration) as u32
    }
    pub(crate) fn base_rate(&self) -> f32 {
        self.base.rate
    }
    pub fn pause(&mut self, paused: bool) {
        self.paused = paused;
    }

    /// Repeating an identical request changes speed without restarting its clock.
    /// Interrupted fades start at the currently evaluated base, not the old clip.
    pub fn play_base(
        &mut self,
        index: usize,
        mode: Playback,
        rate: f32,
        fade: f32,
        policy: PhasePolicy,
    ) -> Result<(), &'static str> {
        let phase = match policy {
            PhasePolicy::Restart => 0.0,
            PhasePolicy::PreserveNormalized => self.base_phase(),
        };
        self.play_base_at_phase(index, mode, rate, fade, phase)
    }

    /// Explicit normalized phase for authored marker synchronization. The existing
    /// cursor, fade and local-pose evaluator remain the only playback implementation.
    pub fn play_base_at_phase(
        &mut self,
        index: usize,
        mode: Playback,
        rate: f32,
        fade: f32,
        phase: f32,
    ) -> Result<(), &'static str> {
        self.validate(index, rate, fade)?;
        if !phase.is_finite() || !(0.0..=1.0).contains(&phase) {
            return Err("invalid normalized phase");
        }
        if self.base.index == index && self.base.mode == mode {
            self.base.rate = rate;
            return Ok(());
        }
        self.transition_from.copy_from(&self.base_pose);
        self.base = Cursor {
            index,
            time: self.model.clips[index].duration * phase,
            rate,
            mode,
        };
        self.transition = (fade > 0.0).then_some(Fade {
            elapsed: 0.0,
            duration: fade,
            from: 0.0,
            to: 1.0,
        });
        self.evaluate();
        Ok(())
    }

    /// The mask is ordered by the model's node indices. Zero preserves base.
    /// Explicitly clear a previous layer before replacing it; no hidden priorities.
    pub fn play_layer(
        &mut self,
        index: usize,
        mode: Playback,
        rate: f32,
        fade: f32,
        mask: &[f32],
    ) -> Result<(), &'static str> {
        self.validate(index, rate, fade)?;
        if mask.len() != self.mask.len()
            || mask
                .iter()
                .any(|w| !w.is_finite() || !(0.0..=1.0).contains(w))
        {
            return Err("invalid layer mask");
        }
        if self.layer.is_some() {
            return Err("clear the current layer before replacing it");
        }
        self.mask.copy_from_slice(mask);
        self.layer = Some(Layer {
            cursor: Cursor {
                index,
                time: 0.0,
                rate,
                mode,
            },
            fade: Fade {
                elapsed: 0.0,
                duration: fade,
                from: 0.0,
                to: 1.0,
            },
        });
        self.evaluate();
        Ok(())
    }
    pub fn clear_layer(&mut self, fade: f32) -> Result<(), &'static str> {
        if !valid_fade(fade) {
            return Err("invalid fade duration");
        }
        if let Some(layer) = &mut self.layer {
            if fade == 0.0 {
                self.layer = None;
            } else {
                layer.fade = Fade {
                    elapsed: 0.0,
                    duration: fade,
                    from: layer.fade.value(),
                    to: 0.0,
                };
            }
            self.evaluate();
        }
        Ok(())
    }
    pub fn layer_finished(&self) -> bool {
        self.layer
            .is_some_and(|l| l.cursor.finished(self.model.clips[l.cursor.index].duration))
    }
    pub fn has_layer(&self) -> bool {
        self.layer.is_some()
    }

    pub fn advance(&mut self, seconds: f32) -> Result<(), &'static str> {
        if !seconds.is_finite() || seconds < 0.0 {
            return Err("invalid animation delta");
        }
        if self.paused || seconds == 0.0 {
            return Ok(());
        }
        self.base
            .advance(seconds, self.model.clips[self.base.index].duration);
        if let Some(fade) = &mut self.transition {
            fade.advance(seconds);
            if fade.done() {
                self.transition = None;
            }
        }
        if let Some(layer) = &mut self.layer {
            layer
                .cursor
                .advance(seconds, self.model.clips[layer.cursor.index].duration);
            layer.fade.advance(seconds);
            if layer.fade.done() && layer.fade.to == 0.0 {
                self.layer = None;
            }
        }
        self.evaluate();
        Ok(())
    }
    /// Compose a bounded stack on top of the current clocked base and action.
    /// The stack is ephemeral: each call starts from the original clocked pose.
    /// No cursor is reset, no per-frame allocation, invalid input is atomic.
    pub fn compose_phase_layers(&mut self, layers: &[PhaseLayer<'_>]) -> Result<(), &'static str> {
        let joints = self.model.nodes.len();
        if layers.len() > 16
            || layers.iter().any(|l| {
                l.clip >= self.clip_count()
                    || !(0. ..=1.).contains(&l.phase)
                    || !(0. ..=1.).contains(&l.weight)
                    || l.mask.len() != joints
                    || l.mask.iter().any(|w| !(0. ..=1.).contains(w))
            })
        {
            return Err("invalid phase layer stack");
        }
        self.evaluate();
        for l in layers {
            if l.weight == 0. {
                continue;
            }
            let time = l.phase * self.model.clips[l.clip].duration;
            self.layer_pose.sample(
                &self.model,
                Cursor {
                    index: l.clip,
                    time,
                    rate: 1.,
                    mode: Playback::Once,
                },
            );
            if let Some(correction) = &self.corrections[l.clip] {
                correction.apply(
                    &mut self.layer_pose,
                    time,
                    self.model.clips[l.clip].duration,
                );
            }
            self.layer_pose
                .blend_from(&self.mixed, |i| l.mask[i] * l.weight);
            self.mixed.copy_from(&self.layer_pose);
        }
        resolve_pose(
            &self.model.nodes,
            &self.model.order,
            &self.mixed.transforms,
            &self.mixed.scales,
            &mut self.model.pose,
        );
        Ok(())
    }

    /// Offline endpoint inspection; does not change the current clocks or poses.
    /// Endpoint agreement is necessary, but does not prove contact or velocity continuity.
    pub fn loop_report(&self, index: usize) -> Result<LoopReport, &'static str> {
        let clip = self.model.clips.get(index).ok_or("invalid clip")?;
        let mut a = LocalPose::new(&self.model);
        let mut b = LocalPose::new(&self.model);
        let cursor = Cursor {
            index,
            time: 0.,
            rate: 1.,
            mode: Playback::Once,
        };
        a.sample(&self.model, cursor);
        b.sample(
            &self.model,
            Cursor {
                time: clip.duration,
                ..cursor
            },
        );
        let mut result = LoopReport::default();
        for i in 0..a.transforms.len() {
            let x = a.transforms[i];
            let y = b.transforms[i];
            let td = (Vec3::from_array(x.translation) - Vec3::from_array(y.translation)).length();
            let q = Quat::from_array(x.rotation).normalize();
            let r = Quat::from_array(y.rotation).normalize();
            let rd = q.angle_between(r).abs();
            let sd = (Vec3::from_array(a.scales[i]) - Vec3::from_array(b.scales[i]))
                .abs()
                .max_element();
            result.translation = result.translation.max(td);
            result.rotation_radians = result.rotation_radians.max(rd);
            result.scale = result.scale.max(sd);
        }
        Ok(result)
    }

    /// Baked banks preserve authored stepped poses by default. A host recipe
    /// can explicitly select interpolation for clips that should move smoothly.
    pub fn set_clip_interpolation(
        &mut self,
        clip: usize,
        mode: crate::Interpolation,
    ) -> Result<(), &'static str> {
        let c = self.model.clips.get_mut(clip).ok_or("invalid clip")?;
        if c.tracks
            .iter()
            .all(|t| core::mem::discriminant(&t.interpolation) == core::mem::discriminant(&mode))
        {
            return Ok(());
        }
        for track in &mut c.tracks {
            track.interpolation = mode;
        }
        self.corrections[clip] = None;
        self.evaluate();
        Ok(())
    }
    /// Match loop tangents inside the first and last sampling intervals only.
    /// Key pose endpoints remain unchanged; an open action is not a loop.
    pub fn smooth_closed_loop(&mut self, clip: usize, window: f32) -> Result<(), &'static str> {
        let duration = self.clip_duration(clip).ok_or("invalid clip")?;
        if !window.is_finite() || window <= 0. || window > duration / 2. {
            return Err("invalid loop smoothing window");
        }
        if self.model.clips[clip]
            .tracks
            .iter()
            .any(|t| matches!(t.interpolation, crate::Interpolation::Step))
        {
            return Err("stepped loop preserves authored cadence");
        }
        let seam = self.loop_report(clip)?;
        if seam.translation > 0.001 || seam.rotation_radians > 0.002 || seam.scale > 0.001 {
            return Err("open loop cannot be smoothed");
        }
        let mut a = LocalPose::new(&self.model);
        let mut b = LocalPose::new(&self.model);
        let mut c = LocalPose::new(&self.model);
        let mut d = LocalPose::new(&self.model);
        let cursor = Cursor {
            index: clip,
            time: 0.,
            rate: 1.,
            mode: Playback::Once,
        };
        for (p, time) in [
            (&mut a, 0.),
            (&mut b, window),
            (&mut c, duration - window),
            (&mut d, duration),
        ] {
            p.sample(&self.model, Cursor { time, ..cursor });
        }
        let mut delta = Vec::with_capacity(a.transforms.len());
        for i in 0..a.transforms.len() {
            let v = |p: &LocalPose| Vec3::from_array(p.transforms[i].translation);
            let q = |p: &LocalPose| p.transforms[i].rotation;
            let z = |p: &LocalPose| Vec3::from_array(p.scales[i]);
            delta.push((
                ((v(&d) - v(&c)) - (v(&b) - v(&a))) / (2. * window),
                (angular_velocity(q(&c), q(&d), window) - angular_velocity(q(&a), q(&b), window))
                    * 0.5,
                ((z(&d) - z(&c)) - (z(&b) - z(&a))) / (2. * window),
            ));
        }
        if delta
            .iter()
            .any(|(t, r, z)| !t.is_finite() || !r.is_finite() || !z.is_finite())
        {
            return Err("invalid loop tangent");
        }
        self.corrections[clip] = Some(LoopCorrection { window, delta });
        self.evaluate();
        Ok(())
    }
    pub fn loop_velocity_smoothed(
        &self,
        clip: usize,
        step: f32,
    ) -> Result<LoopVelocity, &'static str> {
        self.measure_loop_velocity(clip, step, true)
    }
    /// Measure first and last sample slopes using the same local TRS evaluator.
    /// No runtime state changes. Do not auto-correct or warp artist motion.
    pub fn loop_velocity(&self, clip: usize, step: f32) -> Result<LoopVelocity, &'static str> {
        self.measure_loop_velocity(clip, step, false)
    }
    fn measure_loop_velocity(
        &self,
        clip: usize,
        step: f32,
        smoothed: bool,
    ) -> Result<LoopVelocity, &'static str> {
        let duration = self.clip_duration(clip).ok_or("invalid clip")?;
        if !step.is_finite() || step <= 0. || step > duration / 2. {
            return Err("invalid velocity interval");
        }
        let mut a = LocalPose::new(&self.model);
        let mut b = LocalPose::new(&self.model);
        let mut c = LocalPose::new(&self.model);
        let mut d = LocalPose::new(&self.model);
        let cursor = Cursor {
            index: clip,
            time: 0.,
            rate: 1.,
            mode: Playback::Once,
        };
        for (pose, time) in [
            (&mut a, 0.),
            (&mut b, step),
            (&mut c, duration - step),
            (&mut d, duration),
        ] {
            pose.sample(&self.model, Cursor { time, ..cursor });
            if smoothed && let Some(correction) = &self.corrections[clip] {
                correction.apply(pose, time, duration);
            }
        }
        let angular = |x: [f32; 4], y: [f32; 4]| {
            let mut q =
                Quat::from_array(y).normalize() * Quat::from_array(x).normalize().conjugate();
            if q.w < 0. {
                q = -q;
            }
            q.to_scaled_axis() / step
        };
        let mut result = LoopVelocity::default();
        for i in 0..a.transforms.len() {
            let v = |p: &LocalPose| Vec3::from_array(p.transforms[i].translation);
            result.translation = result
                .translation
                .max(((v(&b) - v(&a)) - (v(&d) - v(&c))).length() / step);
            let r = |p: &LocalPose| p.transforms[i].rotation;
            result.rotation = result
                .rotation
                .max((angular(r(&a), r(&b)) - angular(r(&c), r(&d))).length());
            let z = |p: &LocalPose| Vec3::from_array(p.scales[i]);
            result.scale = result
                .scale
                .max(((z(&b) - z(&a)) - (z(&d) - z(&c))).abs().max_element() / step);
        }
        Ok(result)
    }
    /// Editor-only sampling helpers; playback, masks and hierarchy still use
    /// this same evaluator. Seek intentionally ends an in-progress base fade.
    pub fn seek_base_phase(&mut self, phase: f32) -> Result<(), &'static str> {
        if !phase.is_finite() || !(0.0..=1.0).contains(&phase) {
            return Err("invalid seek phase");
        }
        self.base.time = self.model.clips[self.base.index].duration * phase;
        self.transition = None;
        self.evaluate();
        Ok(())
    }
    /// Bind-space reference from the same hierarchy used by animation.
    pub fn bind_pose(&self) -> Result<Vec<Matrix>, &'static str> {
        crate::rest_pose(&self.model.nodes)
    }
    pub fn clip_duration(&self, index: usize) -> Option<f32> {
        self.model.clips.get(index).map(|c| c.duration)
    }
    pub fn joint_parent(&self, index: usize) -> Option<Option<usize>> {
        self.model.nodes.get(index).map(|n| n.parent)
    }

    pub fn pose(&self) -> &[Matrix] {
        &self.model.pose
    }

    /// Model-space socket transform. The host supplies the actor world transform.
    pub fn attachment(&self, node: usize, local_offset: Matrix) -> Option<Matrix> {
        if !local_offset.iter().flatten().all(|x| x.is_finite()) {
            return None;
        }
        let pose = *self.model.pose.get(node)?;
        let result = (Mat4::from_cols_array_2d(&pose) * Mat4::from_cols_array_2d(&local_offset))
            .to_cols_array_2d();
        result
            .iter()
            .flatten()
            .all(|x| x.is_finite())
            .then_some(result)
    }

    fn validate(&self, index: usize, rate: f32, fade: f32) -> Result<(), &'static str> {
        if index >= self.clip_count()
            || !rate.is_finite()
            || !(0.05..=4.0).contains(&rate)
            || !valid_fade(fade)
        {
            return Err("invalid director request");
        }
        Ok(())
    }
    fn evaluate(&mut self) {
        self.base_pose.sample(&self.model, self.base);
        if self.base.mode == Playback::Loop
            && let Some(correction) = &self.corrections[self.base.index]
        {
            correction.apply(
                &mut self.base_pose,
                self.base.time,
                self.model.clips[self.base.index].duration,
            );
        }
        if let Some(fade) = self.transition {
            self.base_pose
                .blend_from(&self.transition_from, |_| fade.value());
        }
        self.mixed.copy_from(&self.base_pose);
        if let Some(layer) = self.layer {
            self.layer_pose.sample(&self.model, layer.cursor);
            let weight = layer.fade.value();
            // blended output = base*(1-w)+layer*w, expressed with source-oriented helper.
            self.layer_pose
                .blend_from(&self.base_pose, |i| self.mask[i] * weight);
            self.mixed.copy_from(&self.layer_pose);
        }
        resolve_pose(
            &self.model.nodes,
            &self.model.order,
            &self.mixed.transforms,
            &self.mixed.scales,
            &mut self.model.pose,
        );
    }
}
fn valid_fade(seconds: f32) -> bool {
    seconds.is_finite() && (0.0..=10.0).contains(&seconds)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Interpolation, Keys, Node, Track};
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
        ];
        let track = |node, x| Track {
            node,
            times: vec![0., 1.],
            keys: Keys::Translation(vec![[x, 0., 0.]; 2]),
            interpolation: Interpolation::Linear,
        };
        Director::new(
            Animator::new(
                nodes,
                vec![
                    vec![track(0, 0.)],
                    vec![track(0, 10.)],
                    vec![track(0, 20.), track(1, 4.)],
                    vec![track(0, -10.), track(1, 6.)],
                ],
            )
            .unwrap(),
        )
    }
    fn x(d: &Director, n: usize) -> f32 {
        d.pose()[n][3][0]
    }
    #[test]
    fn external_pose_bridge_preserves_root_and_has_an_intermediate_pose() {
        let mut d = fixture();
        let mut b = PoseBridge::new(&d, 0.2).unwrap();
        let mask = [1.; 2];
        let sample = |d: &mut Director, clip| {
            d.compose_phase_layers(&[PhaseLayer {
                clip,
                phase: 0.5,
                weight: 1.,
                mask: &mask,
            }])
            .unwrap()
        };
        sample(&mut d, 0);
        b.apply(&mut d, None, 0.).unwrap();
        sample(&mut d, 2);
        let a = b.apply(&mut d, Some(3), 0.016).unwrap();
        assert!(a.started && a.progress == 0.);
        assert_eq!(x(&d, 0), 20.); // target root, never old traversal transform
        assert_eq!(x(&d, 1) - x(&d, 0), 0.); // source child
        sample(&mut d, 2);
        let middle = b.apply(&mut d, Some(3), 0.1).unwrap();
        assert!(!middle.started && (middle.progress - 0.5).abs() < 1e-6);
        assert!((x(&d, 1) - x(&d, 0) - 2.).abs() < 1e-6);
        sample(&mut d, 3);
        let interrupted = b.apply(&mut d, Some(4), 0.016).unwrap();
        assert!(interrupted.started);
        assert_eq!(x(&d, 0), -10.);
        assert!((x(&d, 1) - x(&d, 0) - 2.).abs() < 1e-6); // no snap on interruption
        sample(&mut d, 3);
        let c = b.apply(&mut d, Some(4), 0.2).unwrap();
        assert_eq!(c.progress, 1.);
        assert_eq!(x(&d, 1) - x(&d, 0), 6.);
        let phase = d.base_phase();
        sample(&mut d, 0);
        b.apply(&mut d, None, 0.016).unwrap();
        assert_eq!(d.base_phase(), phase);
        assert!(b.apply(&mut d, None, f32::NAN).is_err());
        assert!(PoseBridge::new(&d, 0.).is_err());
    }

    #[test]
    fn zero_and_one_masks_are_exact_transform_endpoints() {
        let d = fixture();
        let mut source = LocalPose::new(&d.model);
        let mut target = LocalPose::new(&d.model);
        source.transforms[0].rotation = [0.13, 0.24, 0.35, 0.8974213];
        source.transforms[0].translation = [2., 3., 4.];
        source.scales[0] = [1.1, 0.9, 1.2];
        target.transforms[1].rotation = [0.48, 0.05, -0.2, 0.89];
        target.transforms[1].translation = [-4., 5., 6.];
        target.scales[1] = [0.3, 0.4, 0.5];
        let endpoint = target.transforms[1];
        let endpoint_scale = target.scales[1];
        target.blend_from(&source, |i| if i == 0 { 0. } else { 1. });
        assert_eq!(target.transforms[0].rotation, source.transforms[0].rotation);
        assert_eq!(
            target.transforms[0].translation,
            source.transforms[0].translation
        );
        assert_eq!(target.scales[0], source.scales[0]);
        assert_eq!(target.transforms[1].rotation, endpoint.rotation);
        assert_eq!(target.transforms[1].translation, endpoint.translation);
        assert_eq!(target.scales[1], endpoint_scale);
    }

    #[test]
    fn fade_is_continuous_and_interruptible() {
        let mut d = fixture();
        d.play_base(1, Playback::Loop, 1., 1., PhasePolicy::Restart)
            .unwrap();
        assert_eq!(x(&d, 0), 0.);
        d.advance(0.5).unwrap();
        assert_eq!(x(&d, 0), 5.);
        d.play_base(2, Playback::Loop, 1., 1., PhasePolicy::Restart)
            .unwrap();
        assert_eq!(x(&d, 0), 5.);
        d.advance(1.).unwrap();
        assert_eq!(x(&d, 0), 20.);
    }
    #[test]
    fn loop_velocity_is_nonmutating_and_bounded() {
        let mut d = fixture();
        d.advance(0.2).unwrap();
        let before = d.pose().to_vec();
        let p = d.base_phase();
        assert_eq!(d.loop_velocity(0, 0.1).unwrap(), LoopVelocity::default());
        assert!(d.loop_velocity(0, 0.).is_err());
        assert!(d.loop_velocity(99, 0.1).is_err());
        assert_eq!(d.pose(), before);
        assert_eq!(d.base_phase(), p);
    }
    #[test]
    fn repeated_requests_and_normalized_phase() {
        let mut d = fixture();
        d.advance(0.25_f32).unwrap();
        d.play_base(0, Playback::Loop, 2., 0., PhasePolicy::Restart)
            .unwrap();
        assert_eq!(d.base_phase(), 0.25);
        d.advance(0.125_f32).unwrap();
        assert_eq!(d.base_phase(), 0.5);
        d.play_base(
            1,
            Playback::Loop,
            1.,
            0.2_f32,
            PhasePolicy::PreserveNormalized,
        )
        .unwrap();
        assert_eq!(d.base_phase(), 0.5);
    }
    #[test]
    fn timeline_seek_is_bounded_and_loop_report_nonmutating() {
        let mut d = fixture();
        d.play_base(1, Playback::Loop, 1., 0.2, PhasePolicy::Restart)
            .unwrap();
        d.seek_base_phase(0.75).unwrap();
        assert_eq!(d.base_phase(), 0.75);
        assert_eq!(x(&d, 0), 10.);
        assert!(d.seek_base_phase(f32::NAN).is_err());
        assert!(d.seek_base_phase(1.1).is_err());
        let report = d.loop_report(1).unwrap();
        assert_eq!(report.translation, 0.);
        assert_eq!(d.base_phase(), 0.75);
        assert_eq!(d.joint_parent(0), Some(None));
        assert_eq!(d.joint_parent(1), Some(Some(0)));
        assert_eq!(d.joint_parent(2), None);
        d.advance(0.25).unwrap();
        assert_eq!(d.base_phase(), 0.);
    }

    #[test]
    fn mask_preserves_base_and_tracks_attachment() {
        let mut d = fixture();
        d.play_base(1, Playback::Loop, 1., 0., PhasePolicy::Restart)
            .unwrap();
        d.play_layer(3, Playback::Once, 1., 1., &[0., 1.]).unwrap();
        d.advance(0.5).unwrap();
        assert_eq!(x(&d, 0), 10.);
        assert_eq!(x(&d, 1), 13.);
        d.advance(0.5).unwrap();
        assert!(d.layer_finished());
        assert_eq!(x(&d, 1), 16.);
        let socket = d
            .attachment(1, Mat4::from_translation(Vec3::X).to_cols_array_2d())
            .unwrap();
        assert_eq!(socket[3][0], 17.);
        d.clear_layer(1.).unwrap();
        d.advance(0.5).unwrap();
        assert_eq!(x(&d, 1), 13.);
        d.advance(0.5).unwrap();
        assert!(!d.has_layer());
        assert_eq!(x(&d, 1), 10.);
    }
    #[test]
    fn external_layers_order_mask_and_atomic_reject() {
        let mut d = fixture();
        d.play_base(1, Playback::Loop, 1., 0., PhasePolicy::Restart)
            .unwrap();
        d.advance(0.25).unwrap();
        let phase = d.base_phase();
        let mask = [0., 1.];
        let a = PhaseLayer {
            clip: 2,
            phase: 0.5,
            weight: 1.,
            mask: &mask,
        };
        let b = PhaseLayer {
            clip: 3,
            phase: 0.7,
            weight: 0.5,
            mask: &mask,
        };
        d.compose_phase_layers(&[a, b]).unwrap();
        assert_eq!(x(&d, 0), 10.);
        assert_eq!(x(&d, 1), 15.);
        assert_eq!(d.base_phase(), phase);
        let prior = d.pose().to_vec();
        assert!(
            d.compose_phase_layers(&[PhaseLayer {
                clip: 99,
                phase: 0.,
                weight: 1.,
                mask: &mask
            }])
            .is_err()
        );
        assert_eq!(d.pose(), prior);
        d.compose_phase_layers(&[]).unwrap();
        assert_eq!(x(&d, 1), 10.);
    }

    #[test]
    fn invalid_input_and_pause_preserve_pose() {
        let mut d = fixture();
        d.play_base(1, Playback::Loop, 1., 1., PhasePolicy::Restart)
            .unwrap();
        assert!(d.play_layer(9, Playback::Once, 1., 0., &[1., 1.]).is_err());
        assert!(
            d.play_layer(2, Playback::Once, 1., 0., &[1., f32::NAN])
                .is_err()
        );
        assert!(d.advance(f32::NAN).is_err());
        d.pause(true);
        d.advance(10.).unwrap();
        assert_eq!(x(&d, 0), 0.);
        d.pause(false);
        d.advance(1.).unwrap();
        assert_eq!(x(&d, 0), 10.);
        assert!(
            d.attachment(99, Mat4::IDENTITY.to_cols_array_2d())
                .is_none()
        );
    }
    #[test]
    fn long_run_no_pose_corruption_and_no_restart() {
        let mut d = fixture();
        for i in 0..20_000 {
            d.play_base(
                (i / 120) % 3,
                Playback::Loop,
                1.,
                0.2,
                PhasePolicy::PreserveNormalized,
            )
            .unwrap();
            d.advance(1. / 120.).unwrap();
            assert!(d.pose().iter().flatten().flatten().all(|x| x.is_finite()));
        }
    }
}
