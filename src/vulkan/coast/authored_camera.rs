//! Validated authored camera and animation clock for an isolated scene preview.
use plusd_vulkan::TerrainView;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AuthoredCamera {
    basis: [[f32; 3]; 4],
    focal: f32,
    near: f32,
    far: f32,
    #[serde(default)]
    start_seconds: f32,
    #[serde(default = "one")]
    playback_rate: f32,
}
fn one() -> f32 {
    1.0
}
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| a[i] * b[i]).sum()
}
impl AuthoredCamera {
    pub(super) fn valid(&self) -> bool {
        let [eye, right, up, forward] = self.basis;
        let cross = [
            right[1] * up[2] - right[2] * up[1],
            right[2] * up[0] - right[0] * up[2],
            right[0] * up[1] - right[1] * up[0],
        ];
        eye.iter().all(|v| v.is_finite() && v.abs() <= 100_000.0)
            && [right, up, forward]
                .iter()
                .all(|b| (dot(*b, *b) - 1.0).abs() < 0.002)
            && dot(right, up).abs() < 0.002
            && dot(right, forward).abs() < 0.002
            && dot(up, forward).abs() < 0.002
            && dot(cross, forward) < -0.998
            && (0.1..=10.0).contains(&self.focal)
            && (0.005..=10.0).contains(&self.near)
            && (self.near..=10_000.0).contains(&self.far)
            && self.far > self.near
            && (0.0..=3600.0).contains(&self.start_seconds)
            && (0.0..=4.0).contains(&self.playback_rate)
    }
    pub(super) fn view(&self) -> TerrainView {
        TerrainView {
            basis: self.basis,
            focal: self.focal,
            near: self.near,
            far: self.far,
        }
    }
    pub(super) fn time(&self, elapsed: f32) -> f32 {
        self.start_seconds + elapsed * self.playback_rate
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn camera() -> AuthoredCamera {
        AuthoredCamera {
            basis: [
                [0.0, 1.0, 2.0],
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [0.0, 0.0, -1.0],
            ],
            focal: 2.0,
            near: 0.03,
            far: 400.0,
            start_seconds: 1.0,
            playback_rate: 0.5,
        }
    }
    #[test]
    fn valid_camera_and_clock() {
        let c = camera();
        assert!(c.valid());
        assert_eq!(c.view().basis, c.basis);
        assert_eq!(c.time(2.0), 2.0);
    }
    #[test]
    fn rejects_nonorthogonal_and_nonfinite() {
        let mut c = camera();
        c.basis[3] = [1.0, 0.0, 0.0];
        assert!(!c.valid());
        c = camera();
        c.focal = f32::NAN;
        assert!(!c.valid());
        c = camera();
        c.basis[3] = [0.0, 0.0, 1.0];
        assert!(!c.valid());
        c = camera();
        c.far = c.near;
        assert!(!c.valid());
    }
}
