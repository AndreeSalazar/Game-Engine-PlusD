//! Directional light projection in wgpu clip space, independent of GPU state.
#![no_std]

use glam::{Mat4, Vec3};

/// Orthographic map centered on a world position, with an XY origin snapped to texels.
pub fn directional(
    center: [f32; 3],
    toward_light: [f32; 3],
    half_width: f32,
    half_depth: f32,
    resolution: u32,
) -> Option<[[f32; 4]; 4]> {
    let center = Vec3::from_array(center);
    let light = Vec3::from_array(toward_light).try_normalize()?;
    if !center.is_finite()
        || !half_width.is_finite()
        || !half_depth.is_finite()
        || half_width <= 0.0
        || half_depth <= 0.0
        || resolution == 0
    {
        return None;
    }
    let up_axis = if light.y.abs() > 0.95 {
        Vec3::Z
    } else {
        Vec3::Y
    };
    let right = up_axis.cross(light).normalize();
    let up = light.cross(right);
    let texel = 2.0 * half_width / resolution as f32;
    let snap = |value| libm::roundf(value / texel) * texel;
    let x = -snap(center.dot(right)) / half_width;
    let y = -snap(center.dot(up)) / half_width;
    let depth_scale = 0.5 / half_depth;
    let z = 0.5 + center.dot(light) * depth_scale;
    let view = Mat4::from_cols(
        (right / half_width).extend(x),
        (up / half_width).extend(y),
        (-light * depth_scale).extend(z),
        Vec3::ZERO.extend(1.0),
    )
    .transpose();
    view.is_finite().then(|| view.to_cols_array_2d())
}

/// One cascade of a directional light: an orthographic projection and the view
/// distance it covers from the previous split.
#[derive(Clone, Copy)]
pub struct Cascade {
    pub projection: [[f32; 4]; 4],
    pub split: f32,
}

/// Builds three camera-following cascades. Each one is centered on the middle of
/// its depth range along `forward` and sized to cover the view cone there.
pub fn cascades(
    eye: [f32; 3],
    forward: [f32; 3],
    toward_light: [f32; 3],
    splits: [f32; 3],
    half_depth: f32,
    resolution: u32,
) -> Option<[Cascade; 3]> {
    let eye = Vec3::from_array(eye);
    let forward = Vec3::from_array(forward).try_normalize()?;
    if !splits.iter().all(|split| split.is_finite() && *split > 0.0)
        || !(splits[0] < splits[1] && splits[1] < splits[2])
    {
        return None;
    }
    let mut cascades = [Cascade {
        projection: Mat4::IDENTITY.to_cols_array_2d(),
        split: 0.0,
    }; 3];
    for (index, cascade) in cascades.iter_mut().enumerate() {
        let previous = if index == 0 { 0.0 } else { splits[index - 1] };
        let center = eye + forward * ((previous + splits[index]) * 0.5);
        cascade.projection = directional(
            center.to_array(),
            toward_light,
            splits[index],
            half_depth,
            resolution,
        )?;
        cascade.split = splits[index];
    }
    Some(cascades)
}

/// Conservative box test in the orthographic light volume.
pub fn intersects(columns: [[f32; 4]; 4], center: [f32; 3], half: [f32; 3]) -> bool {
    let projected = Mat4::from_cols_array_2d(&columns).transform_point3(Vec3::from_array(center));
    (0..3).all(|axis| {
        let reach = (0..3)
            .map(|i| columns[i][axis].abs() * half[i])
            .sum::<f32>();
        let lower = if axis == 2 { 0.0 } else { -1.0 };
        projected[axis] + reach >= lower && projected[axis] - reach <= 1.0
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn depth_grows_away_from_sun_and_xy_snaps_to_texels() {
        let project = |center| {
            Mat4::from_cols_array_2d(&directional(center, [0.0, 1.0, 0.0], 8.0, 16.0, 16).unwrap())
        };
        let projection = project([0.0; 3]);
        assert_eq!(
            projection.project_point3(Vec3::ZERO),
            Vec3::new(0.0, 0.0, 0.5)
        );
        assert_eq!(projection.project_point3(Vec3::Y * 16.0).z, 0.0);
        assert_eq!(projection.project_point3(-Vec3::Y * 16.0).z, 1.0);
        assert_eq!(project([0.4, 0.0, 0.0]), projection);
        assert_ne!(project([0.6, 0.0, 0.0]), projection);
        assert!(directional([0.0; 3], [0.0; 3], 8.0, 16.0, 16).is_none());
        assert!(intersects(
            projection.to_cols_array_2d(),
            [8.5, 0.0, 0.0],
            [1.0; 3]
        ));
        assert!(!intersects(
            projection.to_cols_array_2d(),
            [9.5, 0.0, 0.0],
            [1.0; 3]
        ));
    }

    #[test]
    fn cascades_follow_the_view_and_reject_bad_splits() {
        let eye = [0.0, 1.0, 0.0];
        let forward = [0.0, 0.0, -1.0];
        let light = [0.0, 1.0, 0.0];
        let list = cascades(eye, forward, light, [12.0, 32.0, 80.0], 80.0, 2048).unwrap();
        assert_eq!(list.map(|cascade| cascade.split), [12.0, 32.0, 80.0]);
        assert_ne!(list[0].projection, list[1].projection);
        assert!(intersects(list[0].projection, [0.0, 1.0, -6.0], [0.1; 3]));
        assert!(!intersects(list[0].projection, [0.0, 1.0, -20.0], [0.1; 3]));
        assert!(intersects(list[1].projection, [0.0, 1.0, -20.0], [0.1; 3]));
        assert!(cascades(eye, forward, light, [32.0, 12.0, 80.0], 80.0, 2048).is_none());
        assert!(cascades(eye, [0.0; 3], light, [12.0, 32.0, 80.0], 80.0, 2048).is_none());
    }
}
