//! A scene-scoped, one-way utility link. This module owns no renderer or audio.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignalStage {
    Offline,
    Starting,
    Online,
}

#[derive(Default)]
pub struct SignalLink {
    started: Option<f64>,
}

impl SignalLink {
    pub const STARTUP_SECONDS: f64 = 1.15;

    pub fn request(&mut self, seconds: f64) -> bool {
        if self.started.is_some() || !seconds.is_finite() || seconds < 0.0 {
            return false;
        }
        self.started = Some(seconds);
        true
    }

    pub fn stage(&self, seconds: f64) -> SignalStage {
        match self.started {
            None => SignalStage::Offline,
            Some(start) if seconds >= start + Self::STARTUP_SECONDS => SignalStage::Online,
            Some(_) => SignalStage::Starting,
        }
    }
}

/// Distance along a forward-facing unit sight ray, bounded by a spherical use target.
pub fn aimed_use(
    eye: [f32; 3],
    direction: [f32; 3],
    target: [f32; 3],
    radius: f32,
    reach: f32,
) -> Option<f32> {
    let delta: [f32; 3] = core::array::from_fn(|i| target[i] - eye[i]);
    let front: f32 = delta.iter().zip(direction).map(|(a, b)| a * b).sum();
    let distance_squared: f32 = delta.iter().map(|v| v * v).sum();
    (front >= 0.12
        && distance_squared <= reach * reach
        && distance_squared - front * front < radius * radius)
        .then_some(front)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn link_has_a_single_start_and_no_cross_world_state() {
        let mut link = SignalLink::default();
        assert!(!link.request(f64::NAN));
        assert!(link.request(2.0));
        assert!(!link.request(2.2));
        assert_eq!(link.stage(2.0), SignalStage::Starting);
        assert_eq!(link.stage(3.149), SignalStage::Starting);
        assert_eq!(link.stage(3.15), SignalStage::Online);
        assert_eq!(link.stage(300.0), SignalStage::Online);
        assert_eq!(SignalLink::default().stage(300.0), SignalStage::Offline);
    }

    #[test]
    fn use_is_not_possible_behind_beyond_or_off_axis() {
        let hit = |p| aimed_use([0.0; 3], [0.0, 0.0, -1.0], p, 0.2, 3.0);
        assert_eq!(hit([0.1, 0.0, -2.0]), Some(2.0));
        assert_eq!(hit([0.0, 0.0, 2.0]), None);
        assert_eq!(hit([0.0, 0.0, -3.1]), None);
        assert_eq!(hit([0.25, 0.0, -2.0]), None);
    }
}
