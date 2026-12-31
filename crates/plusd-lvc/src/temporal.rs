//! Conservative visual-only temporal LOD. A draw is still submitted each frame;
//! only sampling of an independently certified visual clip can be decimated.
use crate::priority::Camera;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cadence {
    Native,
    Half,
    Quarter,
}
impl Cadence {
    pub fn stride(self) -> u32 {
        match self {
            Self::Native => 1,
            Self::Half => 2,
            Self::Quarter => 4,
        }
    }
    pub fn sample(self, native: u32) -> u32 {
        native / self.stride() * self.stride()
    }
}
/// Never hold history during a camera discontinuity or a fast view change.
/// A missing/invalid previous view conservatively requests native updates.
pub fn fast_view(old: Option<Camera>, now: Camera, dt: f64, forecast_m: f64) -> bool {
    let Some(old) = old else { return true };
    if !(0.001..=0.1).contains(&dt)
        || !forecast_m.is_finite()
        || forecast_m > 16.
        || now.width != old.width
        || now.height != old.height
        || !now.focal.is_finite()
        || !old.focal.is_finite()
        || (now.focal - old.focal).abs() > 0.002 * old.focal.abs()
        || now
            .basis
            .iter()
            .chain(&old.basis)
            .flatten()
            .any(|x| !x.is_finite())
    {
        return true;
    }
    let speed = (0..3)
        .map(|i| (now.basis[0][i] - old.basis[0][i]).powi(2))
        .sum::<f64>()
        .sqrt()
        / dt;
    // Compare all orientation axes, including vertical pitch and roll.
    let rotation = (1..4)
        .map(|i| {
            (0..3)
                .map(|j| now.basis[i][j] * old.basis[i][j])
                .sum::<f64>()
                .clamp(-1., 1.)
                .acos()
        })
        .fold(0., f64::max)
        / dt;
    !speed.is_finite() || speed > 8. || !rotation.is_finite() || rotation > 35_f64.to_radians()
}
/// The asset verifier proves a bound on the displacement of corresponding
/// triangle corners for each adjacent authored sample, including loop wrap.
/// Use two conservative perspective terms: depth and off-axis sensitivity.
pub fn cadence(camera: Camera, bounds: [[f32; 3]; 2], step_m: f64, fast: bool) -> Cadence {
    if fast || !step_m.is_finite() || step_m < 0. {
        return Cadence::Native;
    }
    let Some(p) = camera.project(bounds) else {
        return Cadence::Native;
    };
    if !p.visible {
        return Cadence::Native;
    } // no independent occlusion proof
    let z = p.view.near_depth_m;
    if z <= 20. || p.footprint >= 8_000. {
        return Cadence::Native;
    }
    // Depth under the entire displacement interval; use a viewport-wide
    // bound on perspective derivative, plus near-plane safety.
    let px = f64::from(camera.height) * camera.focal * 0.5;
    let max_slope =
        (1. + (f64::from(camera.width) / f64::from(camera.height)).powi(2)).sqrt() / camera.focal;
    let derivative = (1. + max_slope * max_slope).sqrt();
    for candidate in [Cadence::Quarter, Cadence::Half] {
        if candidate == Cadence::Quarter && p.footprint >= 2_000. {
            continue;
        }
        let movement = step_m * f64::from(candidate.stride() - 1);
        let depth = z - movement;
        if depth > 0.01 && movement * px / depth * derivative <= 0.75 {
            return candidate;
        }
    }
    Cadence::Native
}
/// Translation from Linterna Vectorial's two-second position forecast. It
/// may only increase the frequency, never lower an actual visible cadence.
pub fn predicted_cadence(
    camera: Camera,
    bounds: [[f32; 3]; 2],
    step_m: f64,
    fast: bool,
    forecast: [f64; 2],
) -> Cadence {
    let actual = cadence(camera, bounds, step_m, fast);
    if actual == Cadence::Native || forecast.iter().any(|x| !x.is_finite()) {
        return Cadence::Native;
    }
    let mut future = camera;
    future.basis[0][0] += forecast[0];
    future.basis[0][2] += forecast[1];
    let next = cadence(future, bounds, step_m, fast);
    if next.stride() < actual.stride() {
        next
    } else {
        actual
    }
}
/// Both camera paths use one authored pose. Reflection is not an independent
/// simulation and must never lower the direct-view sampling cadence.
pub fn reflected_cadence(
    camera: Camera,
    bounds: [[f32; 3]; 2],
    step_m: f64,
    fast: bool,
    forecast: [f64; 2],
    level: Option<f64>,
) -> Cadence {
    let direct = predicted_cadence(camera, bounds, step_m, fast, forecast);
    let Some(mirror) = level
        .filter(|l| f64::from(bounds[1][1]) > *l)
        .and_then(|l| camera.reflected(l))
    else {
        return direct;
    };
    let mut future = mirror;
    future.basis[0][0] += forecast[0];
    future.basis[0][2] += forecast[1];
    if !mirror.project(bounds).is_some_and(|p| p.visible)
        && !future.project(bounds).is_some_and(|p| p.visible)
    {
        return direct;
    }
    let reflected = predicted_cadence(mirror, bounds, step_m, fast, forecast);
    if reflected.stride() < direct.stride() {
        reflected
    } else {
        direct
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cam() -> Camera {
        Camera {
            basis: [[0.; 3], [1., 0., 0.], [0., 1., 0.], [0., 0., -1.]],
            focal: 1.,
            width: 1280,
            height: 720,
        }
    }
    #[test]
    fn far_small_slow_clip_is_quarter_near_is_native() {
        assert_eq!(
            cadence(cam(), [[-1., 0., -81.], [1., 2., -79.]], 0.01, false),
            Cadence::Quarter
        );
        assert_eq!(
            cadence(cam(), [[-1., 0., -11.], [1., 2., -9.]], 0.01, false),
            Cadence::Native
        );
    }
    #[test]
    fn large_far_silhouette_retains_native() {
        assert_eq!(
            cadence(
                cam(),
                [
                    [-58_000., -60_000., -125_000.],
                    [58_000., 120_000., -100_000.]
                ],
                0.01,
                false
            ),
            Cadence::Native
        );
    }
    #[test]
    fn mirrored_pose_cadence_never_lowers_direct_requirement() {
        let (sn, cs) = 30_f64.to_radians().sin_cos();
        let camera = Camera {
            basis: [
                [-12., 1.5, -5.],
                [1., 0., 0.],
                [0., cs, -sn],
                [0., -sn, -cs],
            ],
            focal: 3.,
            width: 1280,
            height: 720,
        };
        let bounds = [[-14.925, 0., -29.925], [-9.075, 16.515, -24.075]];
        assert_eq!(
            reflected_cadence(camera, bounds, 0.01, false, [0.; 2], Some(0.018)),
            Cadence::Native
        );
        for a in [cam(), camera] {
            for level in [None, Some(0.018), Some(-2.)] {
                let b = [[-1., 0., -81.], [1., 2., -79.]];
                let direct = predicted_cadence(a, b, 0.01, false, [0.; 2]);
                let reflected = reflected_cadence(a, b, 0.01, false, [0.; 2], level);
                assert!(reflected.stride() <= direct.stride());
                if level.is_none() {
                    assert_eq!(direct, reflected);
                }
            }
        }
    }
    #[test]
    fn invalid_motion_and_fast_turn_are_native() {
        let b = [[-1., 0., -81.], [1., 2., -79.]];
        assert_eq!(cadence(cam(), b, 2., false), Cadence::Native);
        assert_eq!(cadence(cam(), b, 0.01, true), Cadence::Native);
        assert_eq!(cadence(cam(), b, f64::NAN, false), Cadence::Native);
    }
    #[test]
    fn view_discontinuities_detect_pitch_zoom_and_translation() {
        let c = cam();
        assert!(!fast_view(Some(c), c, 1. / 60., 0.));
        assert!(fast_view(None, c, 1. / 60., 0.));
        let mut d = c;
        d.basis[2] = [0., 0., 1.];
        d.basis[3] = [0., 1., 0.];
        assert!(fast_view(Some(c), d, 1. / 60., 0.));
        let mut d = c;
        d.basis[0][0] = 1.;
        assert!(fast_view(Some(c), d, 1. / 60., 0.));
        let mut d = c;
        d.focal = 1.1;
        assert!(fast_view(Some(c), d, 1. / 60., 0.));
        assert!(fast_view(Some(c), c, 1. / 60., 17.));
    }
    #[test]
    fn native_phase_is_never_accumulated() {
        for i in 0..400 {
            assert!(i - Cadence::Quarter.sample(i) <= 3);
            assert_eq!(Cadence::Native.sample(i), i)
        }
    }
    #[test]
    fn linterna_prepares_an_approaching_region_before_it_becomes_near() {
        let c = cam();
        let b = [[-1., 0., -28.], [1., 2., -27.]];
        assert_ne!(cadence(c, b, 0.003, false), Cadence::Native);
        assert_eq!(
            predicted_cadence(c, b, 0.003, false, [0., -10.]),
            Cadence::Native
        );
        assert_eq!(
            predicted_cadence(c, b, 0.003, false, [0., 0.]),
            cadence(c, b, 0.003, false)
        );
    }
}
