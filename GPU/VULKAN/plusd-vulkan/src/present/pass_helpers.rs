//! Pure composition camera and clock helpers.
use super::CameraData;
pub(super) fn render_seconds(
    frame: Option<u32>,
    replay: bool,
    actor_seconds: f32,
    wall: impl FnOnce() -> f32,
) -> f32 {
    if let Some(frame) = frame {
        frame as f32 / 60.0
    } else if replay {
        actor_seconds
    } else {
        wall()
    }
}

pub(super) fn pack_direction([x, y, z]: [f32; 3]) -> u32 {
    let inverse = (x.abs() + y.abs() + z.abs()).recip();
    let [mut u, mut v] = [x * inverse, y * inverse];
    if z < 0.0 {
        let sign = |value: f32| if value < 0.0 { -1.0 } else { 1.0 };
        (u, v) = ((1.0 - v.abs()) * sign(u), (1.0 - u.abs()) * sign(v));
    }
    let words = [u, v].map(|value| (value.clamp(-1.0, 1.0) * 32767.0).round() as i16 as u16);
    u32::from(words[0]) | (u32::from(words[1]) << 16)
}

pub(super) fn continuous_view(current: &CameraData, previous: &CameraData) -> bool {
    let travel_sq: f32 = (0..3)
        .map(|axis| (current[0][axis] - previous[0][axis]).powi(2))
        .sum();
    let alignment: f32 = (0..3)
        .map(|axis| current[3][axis] * previous[3][axis])
        .sum();
    let zoom_change = (current[1][3] - previous[1][3]).abs();
    travel_sq <= 4.0 && alignment >= 0.866 && zoom_change <= 0.1 * previous[1][3]
}
