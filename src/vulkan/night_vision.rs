//! Neuronal Web night-vision input and transition. No world/lighting state.
use std::error::Error;

pub(super) fn initial(
    available: bool,
    diagnostic: Result<String, std::env::VarError>,
) -> Result<bool, Box<dyn Error>> {
    if !available {
        return Ok(false);
    }
    match diagnostic {
        Ok(v) if v == "1" => Ok(true),
        Ok(v) if v == "0" => Ok(false),
        Ok(_) => Err("PLUSD_NIGHT_VISION debe ser 0 o 1".into()),
        Err(std::env::VarError::NotPresent) => Ok(false),
        Err(e) => Err(e.into()),
    }
}
/// Optional synthetic M press during the existing bounded deterministic replay.
pub(super) fn toggle_frame(
    available: bool,
    value: Result<String, std::env::VarError>,
) -> Result<Option<u32>, Box<dyn Error>> {
    if !available {
        return Ok(None);
    }
    match value {
        Ok(value) => {
            let frame = value.parse::<u32>()?;
            if frame > 900 {
                return Err("PLUSD_NIGHT_VISION_TOGGLE_FRAME debe ser 0..=900".into());
            }
            Ok(Some(frame))
        }
        Err(std::env::VarError::NotPresent) => Ok(None),
        Err(e) => Err(e.into()),
    }
}
#[derive(Default)]
pub(super) struct NightVision {
    available: bool,
    enabled: bool,
    amount: f32,
    held: bool,
    diagnostic_fired: bool,
}
impl NightVision {
    pub(super) fn new(available: bool, initial: bool) -> Self {
        let enabled = available && initial;
        Self {
            available,
            enabled,
            amount: f32::from(enabled),
            held: false,
            diagnostic_fired: false,
        }
    }
    pub(super) fn available(&self) -> bool {
        self.available
    }
    pub(super) fn enabled(&self) -> bool {
        self.enabled
    }
    pub(super) fn amount(&self) -> f32 {
        self.amount
    }
    pub(super) fn input(&mut self, pressed: bool, repeat: bool) -> bool {
        if !pressed {
            self.held = false;
            return false;
        }
        if !self.available || repeat || self.held {
            return false;
        }
        self.held = true;
        self.enabled = !self.enabled;
        true
    }
    pub(super) fn diagnostic_due(&mut self, planned: Option<u32>, frame: u32) -> bool {
        if self.available && !self.diagnostic_fired && planned == Some(frame) {
            self.diagnostic_fired = true;
            true
        } else {
            false
        }
    }
    pub(super) fn focus_lost(&mut self) {
        self.held = false;
    }
    pub(super) fn advance(&mut self, dt: f32) {
        if !dt.is_finite() || dt < 0. {
            return;
        }
        let target = f32::from(self.enabled);
        let step = (dt * 4.).min(1.);
        self.amount += (target - self.amount).clamp(-step, step);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opt_in_only_and_diagnostic_exact() {
        assert!(!initial(false, Ok("1".into())).unwrap());
        assert!(!initial(true, Err(std::env::VarError::NotPresent)).unwrap());
        assert!(initial(true, Ok("1".into())).unwrap());
        assert!(!initial(true, Ok("0".into())).unwrap());
        assert!(initial(true, Ok("on".into())).is_err());
        assert_eq!(toggle_frame(true, Ok("30".into())).unwrap(), Some(30));
        assert_eq!(toggle_frame(false, Ok("30".into())).unwrap(), None);
        assert!(toggle_frame(true, Ok("901".into())).is_err());
        let mut disabled = NightVision::new(false, true);
        assert!(!disabled.input(true, false));
        assert_eq!(disabled.amount(), 0.);
    }
    #[test]
    fn toggle_once_per_press_and_ease_both_ways() {
        let mut m = NightVision::new(true, false);
        assert!(!m.diagnostic_due(Some(30), 29));
        assert!(m.diagnostic_due(Some(30), 30));
        assert!(!m.diagnostic_due(Some(30), 30));
        assert!(m.input(true, false));
        assert!(m.enabled());
        assert!(!m.input(true, true));
        assert!(!m.input(true, false));
        for _ in 0..5 {
            m.advance(0.05);
        }
        assert!((m.amount() - 1.).abs() < 1e-6);
        assert!(!m.input(false, false));
        assert!(m.input(true, false));
        assert!(!m.enabled());
        m.advance(0.125);
        assert!((m.amount() - 0.5).abs() < 1e-6);
        m.advance(0.125);
        assert_eq!(m.amount(), 0.);
        m.focus_lost();
        assert!(m.input(true, false));
        assert!(m.enabled());
    }
    #[test]
    fn reference_luma_curve_lifts_shadows_and_preserves_black_and_highlights() {
        // Scalar grayscale reference to shaders/post/night-vision.glsl; this
        // checks the lift curve, not GPU output or scene visibility.
        fn lift(y: f32) -> f32 {
            if y <= 0.00001 {
                return y;
            }
            let smooth = |lo: f32, hi: f32, x: f32| {
                let t = ((x - lo) / (hi - lo)).clamp(0., 1.);
                t * t * (3. - 2. * t)
            };
            y + 0.16 * (y / (y + 0.018)) * (1. - smooth(0., 0.48, y)) * (1. - smooth(0.60, 1.0, y))
        }
        assert_eq!(lift(0.), 0.);
        assert_eq!(lift(0.8), 0.8);
        assert!(lift(0.012) > 0.055);
        for i in 1..1000 {
            let a = i as f32 / 1000.;
            let b = (i + 1) as f32 / 1000.;
            assert!(lift(b) >= lift(a));
        }
    }
}
