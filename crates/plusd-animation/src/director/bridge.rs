//! Presentation-only easing between externally timed layers.
use super::{Director, LocalPose, resolve_pose};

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
