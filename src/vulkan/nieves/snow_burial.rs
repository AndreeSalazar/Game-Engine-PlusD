//! Weather dose is global; retention for a boot print is sampled once in world-space.
use super::scene::Scene;

// Matches winter-wind.glsl: flakes move towards +X,+Z.
const WIND: [f32; 2] = [0.88, 0.48];

fn incoming_intersects(
    [x, z]: [f32; 2],
    y: f32,
    [[ax, ay, az, _], [bx, by, bz, _]]: [[f32; 4]; 2],
) -> bool {
    if y + 0.42 < ay || y + 0.42 > by {
        return false;
    }
    let axis = |p: f32, d: f32, min: f32, max: f32| ((p - max - 0.32) / d, (p - min + 0.32) / d);
    let (a, b) = axis(x, WIND[0], ax, bx);
    let (c, d) = axis(z, WIND[1], az, bz);
    a.max(c).max(0.0) < b.min(d).min(10.0)
}

pub(super) fn retention(scene: &Scene, p: [f32; 2], y: f32) -> f32 {
    let mut heights = [y; 4];
    for (height, [dx, dz]) in
        heights
            .iter_mut()
            .zip([[0.7, 0.0], [-0.7, 0.0], [0.0, 0.7], [0.0, -0.7]])
    {
        *height = scene.floor([p[0] + dx, p[1] + dz]).unwrap_or(y);
    }
    let slope = (heights[0] - heights[1]).hypot(heights[2] - heights[3]) / 1.4;
    let hollow = (heights.iter().sum::<f32>() * 0.25 - y).clamp(-0.18, 0.18);
    let terrain =
        (1.05 - 0.69 * slope + 1.40 * hollow - 0.19 * scene.packed_snow(p)).clamp(0.24, 1.27);
    let shelter = scene
        .light_blockers
        .iter()
        .any(|b| incoming_intersects(p, y, *b));
    // In an exposed recess the wind gathers snow from a larger area than the sole.
    // A blocked wind still permits a small fraction of vertical snowfall to settle.
    terrain * if shelter { 0.83 } else { 4.7 }
}

pub(super) fn fill_metres(exposure: f32, then_mm: f32, now_mm: f32) -> f32 {
    ((now_mm - then_mm).max(0.0) * exposure * 0.001).min(0.18)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_points_downwind_and_at_shelter_height_lose_wind_supply() {
        let box_ = [[-4.0, 0.2, -2.5, 0.0], [4.0, 3.2, 2.5, 0.0]];
        assert!(incoming_intersects([5.4, 2.1], 0.1, box_));
        assert!(!incoming_intersects([-5.4, -2.1], 0.1, box_));
        assert!(!incoming_intersects([5.4, 9.0], 0.1, box_));
        assert!(!incoming_intersects([5.4, 2.1], 4.0, box_));
    }

    #[test]
    fn a_new_mark_does_not_inherit_snow_that_fell_before_it() {
        assert_eq!(fill_metres(4.0, 13.0, 13.0), 0.0);
        assert_eq!(fill_metres(4.0, 13.0, 10.0), 0.0);
        assert!((fill_metres(4.0, 8.0, 18.0) - 0.04).abs() < 1e-6);
    }
}
