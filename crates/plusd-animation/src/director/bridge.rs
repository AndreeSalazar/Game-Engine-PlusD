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

#[cfg(test)]
mod tests {
    use super::super::{
        PhaseLayer,
        tests::{fixture, x},
    };
    use super::*;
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
}
