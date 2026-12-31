//! Loader visual priority, independent of physics and actual residency.
//! Horizontal conservative proxy; never replaces the renderer's true frustum.
#![forbid(unsafe_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum VisualRank {
    VisibleHigh,
    VisibleMedium,
    VisibleLow,
    PredictedHigh,
    PredictedMedium,
    PredictedLow,
    Peripheral,
    Deferred,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lod {
    None,
    Low,
    Medium,
    High,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VisualPlan {
    pub rank: VisualRank,
    pub now: Lod,
    pub prepare: Lod,
}
#[derive(Clone, Copy, Debug)]
pub struct ViewHint {
    eye: [f32; 2],
    forward: [f32; 2],
    predicted: [f32; 2],
    half: f32,
}
fn normalized(v: [f32; 2]) -> Option<[f32; 2]> {
    let n = v[0].hypot(v[1]);
    if !n.is_finite() || n < 0.01 {
        return None;
    }
    Some([v[0] / n, v[1] / n])
}
/// Extrapolate only bounded short-term yaw. A discontinuity does not predict
/// an unbounded turn, and a caller without data keeps the current forward.
pub fn predict_forward(
    current: [f32; 2],
    previous: [f32; 2],
    delta_seconds: f32,
) -> Option<[f32; 2]> {
    let (a, b) = (normalized(previous)?, normalized(current)?);
    if !(0.001..=0.1).contains(&delta_seconds) {
        return Some(b);
    }
    let cross = a[0] * b[1] - a[1] * b[0];
    let dot = a[0] * b[0] + a[1] * b[1];
    let angle = cross.atan2(dot);
    if angle.abs() > std::f32::consts::FRAC_PI_2 {
        return Some(b);
    }
    let (s, c) = (angle * 0.25 / delta_seconds)
        .clamp(-std::f32::consts::FRAC_PI_3, std::f32::consts::FRAC_PI_3)
        .sin_cos();
    Some([b[0] * c - b[1] * s, b[0] * s + b[1] * c])
}
impl ViewHint {
    pub fn new(
        eye: [f32; 2],
        forward: [f32; 2],
        predicted: [f32; 2],
        focal: f32,
        aspect: f32,
    ) -> Option<Self> {
        if !eye.iter().all(|v| v.is_finite())
            || !focal.is_finite()
            || !aspect.is_finite()
            || focal <= 0.
            || aspect <= 0.
        {
            return None;
        }
        let half = (aspect / focal).atan().clamp(0.05, 1.55);
        Some(Self {
            eye,
            forward: normalized(forward)?,
            predicted: normalized(predicted)?,
            half,
        })
    }
    pub fn plan(&self, bounds: [f32; 4]) -> Option<VisualPlan> {
        let distance = crate::distance(bounds, self.eye)?;
        let dx = bounds[0] * 0.5 + bounds[2] * 0.5 - self.eye[0];
        let dz = bounds[1] * 0.5 + bounds[3] * 0.5 - self.eye[1];
        let radius = ((bounds[2] - bounds[0]) * 0.5).hypot((bounds[3] - bounds[1]) * 0.5);
        let center = dx.hypot(dz);
        if !radius.is_finite() || !center.is_finite() {
            return None;
        }
        // Angular span of a circle enclosing the XZ bounds, not exact screen pixels.
        let span = if center <= radius || center < 0.01 {
            std::f32::consts::FRAC_PI_2
        } else {
            (radius / center).clamp(0., 1.).asin()
        };
        let seen = |f: [f32; 2]| {
            center <= radius
                || center < 0.01
                || (dx * f[0] + dz * f[1]) / center
                    >= (self.half + span).min(std::f32::consts::PI).cos()
        };
        let lod = if distance <= 24. || span / self.half >= 0.30 {
            Lod::High
        } else if distance <= 64. || span / self.half >= 0.08 {
            Lod::Medium
        } else {
            Lod::Low
        };
        let (rank, now, prepare) = if seen(self.forward) {
            (
                match lod {
                    Lod::High => VisualRank::VisibleHigh,
                    Lod::Medium => VisualRank::VisibleMedium,
                    _ => VisualRank::VisibleLow,
                },
                lod,
                lod,
            )
        } else if seen(self.predicted) {
            (
                match lod {
                    Lod::High => VisualRank::PredictedHigh,
                    Lod::Medium => VisualRank::PredictedMedium,
                    _ => VisualRank::PredictedLow,
                },
                Lod::Low,
                lod,
            )
        } else if distance <= 96. {
            (VisualRank::Peripheral, Lod::Low, Lod::Low)
        } else {
            (VisualRank::Deferred, Lod::None, Lod::None)
        };
        Some(VisualPlan { rank, now, prepare })
    }
}
/// Physical/mission/contact requirements are determined by the caller and
/// always bypass camera deferral. Existing mandatory corridor classes precede
/// all speculative visual classes.
pub fn speculative_rank(hint: Option<&ViewHint>, bounds: [f32; 4]) -> VisualRank {
    hint.and_then(|h| h.plan(bounds))
        .map_or(VisualRank::Peripheral, |p| p.rank)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn hint() -> ViewHint {
        ViewHint::new([0.; 2], [0., -1.], [1., 0.], 1., 1.).unwrap()
    }
    #[test]
    fn front_high_medium_low() {
        let h = hint();
        assert_eq!(
            h.plan([-1., -11., 1., -10.]).unwrap().rank,
            VisualRank::VisibleHigh
        );
        assert_eq!(
            h.plan([-1., -41., 1., -40.]).unwrap().rank,
            VisualRank::VisibleMedium
        );
        assert_eq!(
            h.plan([-1., -111., 1., -110.]).unwrap().rank,
            VisualRank::VisibleLow
        );
    }
    #[test]
    fn large_dominant_at_distance() {
        let h = hint();
        assert_eq!(
            h.plan([-40., -150., 40., -130.]).unwrap().rank,
            VisualRank::VisibleHigh
        );
    }
    #[test]
    fn prediction_and_rear() {
        let h = hint();
        let p = h.plan([35., -1., 37., 1.]).unwrap();
        assert_eq!(p.rank, VisualRank::PredictedMedium);
        assert_eq!(p.now, Lod::Low);
        assert_eq!(p.prepare, Lod::Medium);
        assert_eq!(h.plan([-1., 80., 1., 81.]).unwrap().now, Lod::Low);
        assert_eq!(
            h.plan([-1., 110., 1., 111.]).unwrap().rank,
            VisualRank::Deferred
        );
    }
    #[test]
    fn invalid_hint_abstains() {
        assert!(ViewHint::new([f32::NAN, 0.], [1., 0.], [1., 0.], 1., 1.).is_none());
        assert_eq!(
            speculative_rank(None, [0., 100., 1., 101.]),
            VisualRank::Peripheral
        );
    }
    #[test]
    fn bounded_prediction() {
        let p = predict_forward([1., 0.], [0.99, -0.1], 0.016).unwrap();
        assert!(p[0] >= 0.49 && p[1] > 0.);
        assert_eq!(predict_forward([1., 0.], [-1., 0.], 0.016), Some([1., 0.]));
    }
}
