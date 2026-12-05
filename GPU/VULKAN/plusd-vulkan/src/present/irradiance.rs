use crate::{
    core::Error,
    pipeline::{
        LOCAL_LIGHT_WORD, MAX_LOCAL_LIGHTS, MAX_PROBE_BLOCKERS, MAX_PROBES, PROBE_BLOCKER_WORD,
        SCENE_UNIFORM_BYTES,
    },
};

pub(super) fn pack(
    probes: &[[[f32; 4]; 3]],
    blockers: &[[[f32; 4]; 2]],
    local_lights: &[[[f32; 4]; 2]],
) -> Result<[f32; SCENE_UNIFORM_BYTES / 4], Error> {
    if blockers.len() > MAX_PROBE_BLOCKERS
        || blockers.iter().any(|[lower, upper]| {
            lower.iter().chain(upper).any(|v| !v.is_finite())
                || (0..3).any(|axis| lower[axis] >= upper[axis])
        })
    {
        return Err(Error::Unsupported("bloqueadores de irradiancia inválidos"));
    }
    if probes.len() > MAX_PROBES
        || probes.iter().any(|[volume, direction, tint]| {
            volume
                .iter()
                .chain(direction)
                .chain(tint)
                .any(|v| !v.is_finite())
                || !(0.25..=64.0).contains(&volume[3])
                || !(0.0..=1.0).contains(&direction[3])
                || !(0.99..=1.01).contains(&direction[..3].iter().map(|v| v * v).sum::<f32>())
                || tint[..3].iter().any(|v| !(0.0..=1.0).contains(v))
        })
    {
        return Err(Error::Unsupported("sondas de irradiancia inválidas"));
    }
    if local_lights.len() > MAX_LOCAL_LIGHTS
        || local_lights.iter().any(|[position_radius, color_lumens]| {
            position_radius
                .iter()
                .chain(color_lumens)
                .any(|v| !v.is_finite())
                || !(0.15..=64.0).contains(&position_radius[3])
                || color_lumens[..3].iter().any(|v| !(0.0..=1.0).contains(v))
                || !(0.0..=50_000.0).contains(&color_lumens[3])
        })
    {
        return Err(Error::Unsupported("luces puntuales inválidas"));
    }
    let mut scene_uniform = [0.0_f32; SCENE_UNIFORM_BYTES / 4];
    scene_uniform[12] = probes.len() as f32;
    scene_uniform[13] = blockers.len() as f32;
    scene_uniform[14] = local_lights.len() as f32;
    let coefficients = probes.as_flattened().as_flattened();
    scene_uniform[16..16 + coefficients.len()].copy_from_slice(coefficients);
    let bounds = blockers.as_flattened().as_flattened();
    scene_uniform[PROBE_BLOCKER_WORD..PROBE_BLOCKER_WORD + bounds.len()].copy_from_slice(bounds);
    for (index, light) in local_lights.iter().enumerate() {
        let start = LOCAL_LIGHT_WORD + index * 8;
        scene_uniform[start..start + 8].copy_from_slice(light.as_flattened());
    }
    Ok(scene_uniform)
}
