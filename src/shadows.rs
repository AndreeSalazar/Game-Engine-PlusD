use plusd_render::ShadowCascade;

/// Three camera-following cascades derived from the scene sun and split distances.
///
/// The orthographic depth range grows with the farthest split so tall relief and
/// casters above the receiver stay inside the light volume.
pub(crate) fn cascades(
    eye: [f32; 3],
    forward: [f32; 3],
    sun: [f32; 3],
    splits: [f32; 3],
    resolution: u32,
) -> Result<[ShadowCascade; 3], &'static str> {
    let half_depth = splits[2] * 0.75 + 20.0;
    plusd_shadow::cascades(eye, forward, sun, splits, half_depth, resolution)
        .map(|list| {
            list.map(|cascade| ShadowCascade {
                projection: cascade.projection,
                split: cascade.split,
            })
        })
        .ok_or("invalid sun, forward or shadow split distances")
}
