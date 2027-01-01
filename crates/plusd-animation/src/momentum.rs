//! Presentation-only inertial response to measured, normalized displacement.
//! The host retains movement authority. A critically damped filter is analytic
//! and bounded, and responds to braking even after the input key is released.

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "recipe", derive(serde::Deserialize))]
#[cfg_attr(feature = "recipe", serde(deny_unknown_fields))]
pub struct MomentumRecipe {
    pub response_hz: f32,
    pub acceleration_limit: f32,
    pub acceleration_gain: f32,
    pub travel_gain: f32,
}
pub struct MomentumResponse {
    recipe: MomentumRecipe,
    previous: Option<[f32; 3]>,
    value: [f32; 3],
    derivative: [f32; 3],
}
impl MomentumResponse {
    pub fn new(recipe: MomentumRecipe) -> Result<Self, &'static str> {
        if !(1. ..=8.).contains(&recipe.response_hz)
            || !(1. ..=30.).contains(&recipe.acceleration_limit)
            || !(0. ..=1.).contains(&recipe.acceleration_gain)
            || !(0. ..=1.).contains(&recipe.travel_gain)
        {
            return Err("invalid momentum recipe");
        }
        Ok(Self {
            recipe,
            previous: None,
            value: [0.; 3],
            derivative: [0.; 3],
        })
    }
    pub fn reset(&mut self) {
        self.previous = None;
        self.value = [0.; 3];
        self.derivative = [0.; 3];
    }
    pub fn sample(&mut self, dt: f32, velocity: [f32; 3]) -> [f32; 3] {
        if !dt.is_finite()
            || dt < 0.
            || dt >= 0.25
            || velocity.iter().any(|v| !v.is_finite() || v.abs() > 1.001)
        {
            self.reset();
            return [0.; 3];
        }
        if dt <= 1e-6 {
            return self.value;
        }
        let prev = self.previous.replace(velocity).unwrap_or(velocity);
        let omega = core::f32::consts::TAU * self.recipe.response_hz;
        let decay = libm::expf(-omega * dt);
        for i in 0..3 {
            let acceleration =
                ((velocity[i] - prev[i]) / dt / self.recipe.acceleration_limit).clamp(-1., 1.);
            let target = (self.recipe.travel_gain * velocity[i]
                + self.recipe.acceleration_gain * acceleration)
                .clamp(-1., 1.);
            let error = self.value[i] - target;
            let c = self.derivative[i] + omega * error;
            let next = target + (error + c * dt) * decay;
            self.derivative[i] = (self.derivative[i] - omega * c * dt) * decay;
            self.value[i] = next.clamp(-1., 1.);
            if self.value[i] != next {
                self.derivative[i] = 0.;
            }
        }
        self.value
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn model() -> MomentumResponse {
        MomentumResponse::new(MomentumRecipe {
            response_hz: 3.5,
            acceleration_limit: 8.,
            acceleration_gain: 0.9,
            travel_gain: 0.35,
        })
        .unwrap()
    }
    #[test]
    fn speed_then_brake_yields_opposing_body_response() {
        let mut m = model();
        let dt = 1. / 60.;
        m.sample(dt, [0.; 3]);
        let mut v = 0.;
        for _ in 0..40 {
            v += (1. - v) * 0.15;
            m.sample(dt, [v, 0., 0.]);
        }
        assert!(m.value[0] > 0.2);
        let mut braking = 0_f32;
        for _ in 0..40 {
            v *= 0.85;
            braking = braking.min(m.sample(dt, [v, 0., 0.])[0]);
        }
        assert!(braking < -0.08, "{braking}");
        for _ in 0..120 {
            m.sample(dt, [0.; 3]);
        }
        assert!(m.value[0].abs() < 1e-5);
    }
    #[test]
    fn constant_velocity_rate_invariance_and_reset() {
        let f = |hz: u32| {
            let mut m = model();
            let mut o = [0.; 3];
            for _ in 0..hz {
                o = m.sample(1. / hz as f32, [0.5, -0.5, 0.]);
            }
            o
        };
        let a = f(60);
        let b = f(120);
        assert!((a[0] - b[0]).abs() < 1e-5);
        assert!((a[0] + a[1]).abs() < 1e-6);
        let mut m = model();
        m.sample(0.1, [1., 0., 0.]);
        assert_eq!(m.sample(0.5, [0.; 3]), [0.; 3]);
        assert_eq!(m.sample(0.1, [f32::NAN, 0., 0.]), [0.; 3]);
    }
}
