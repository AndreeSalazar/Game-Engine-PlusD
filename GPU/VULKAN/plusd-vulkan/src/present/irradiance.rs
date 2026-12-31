#[path = "irradiance_grid.rs"]
mod grid;
use crate::{
    core::Error,
    pipeline::{
        LOCAL_LIGHT_WORD, MAX_LOCAL_LIGHTS, MAX_PROBE_BLOCKERS, MAX_PROBES, PROBE_BLOCKER_WORD,
        SCENE_UNIFORM_BYTES,
    },
};

// A valid receiver is inside the probe sphere and is shifted by 0.035m
// along its normal. The original slab test also clamps tiny ray axes.
// A conservative 0.25m guard covers both plus f32 error in this local
// coordinate envelope. Outside the envelope keep all dependencies.
fn region_mask(volume: [f32; 4], blockers: &[[[f32; 4]; 2]]) -> u16 {
    let [x, y, z, radius] = volume;
    let center = [x, y, z];
    let mut mask = 0u16;
    for (index, [lower, upper]) in blockers.iter().enumerate() {
        let bounded = center
            .iter()
            .chain(&lower[..3])
            .chain(&upper[..3])
            .all(|value| value.abs() <= 4096.0);
        let distance2: f64 = (0..3)
            .map(|axis| {
                let p = f64::from(center[axis]);
                let d = (f64::from(lower[axis]) - p)
                    .max(p - f64::from(upper[axis]))
                    .max(0.0);
                d * d
            })
            .sum();
        if !bounded || distance2 <= (f64::from(radius) + 0.25).powi(2) {
            mask |= 1u16 << index;
        }
    }
    mask
}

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
    let region_enabled = std::env::var("PLUSD_PROBE_REGION_MASK").as_deref() == Ok("1");
    let mut retained = 0u32;
    for (index, [volume, _, _]) in probes.iter().enumerate() {
        // Alpha is reserved for this contract. Zero is the legacy path.
        let encoded = if region_enabled {
            let mask = region_mask(*volume, blockers);
            retained += mask.count_ones();
            f32::from(mask) + 1.0
        } else {
            0.0
        };
        scene_uniform[16 + index * 12 + 11] = encoded;
    }
    if region_enabled && !probes.is_empty() {
        eprintln!(
            "PROBE_REGION {} probes, {} of {} blocker relations retained",
            probes.len(),
            retained,
            probes.len() * blockers.len()
        );
    }

    let bounds = blockers.as_flattened().as_flattened();
    scene_uniform[PROBE_BLOCKER_WORD..PROBE_BLOCKER_WORD + bounds.len()].copy_from_slice(bounds);
    grid::install(
        probes,
        &mut scene_uniform,
        std::env::var("PLUSD_PROBE_WORLD_GRID").as_deref() == Ok("1"),
    );
    for (index, light) in local_lights.iter().enumerate() {
        let start = LOCAL_LIGHT_WORD + index * 8;
        scene_uniform[start..start + 8].copy_from_slice(light.as_flattened());
    }
    Ok(scene_uniform)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hit(origin: [f32; 3], receiver: [f32; 3], [lower, upper]: [[f32; 4]; 2]) -> bool {
        let mut enter = f32::NEG_INFINITY;
        let mut exit = f32::INFINITY;
        for axis in 0..3 {
            let delta = receiver[axis] - origin[axis];
            let inverse = (if delta >= 0.0 { 1.0 } else { -1.0 }) / delta.abs().max(0.00001);
            let a = (lower[axis] - origin[axis]) * inverse;
            let b = (upper[axis] - origin[axis]) * inverse;
            enter = enter.max(a.min(b));
            exit = exit.min(a.max(b));
        }
        exit.min(0.998) > enter.max(0.002)
    }

    #[test]
    fn region_masks_keep_boundary_and_large_coordinates_conservative() {
        let boxes = [
            [[1.99, -0.1, -0.1, 0.], [2.1, 0.1, 0.1, 0.]],
            [[2.20, -0.1, -0.1, 0.], [2.3, 0.1, 0.1, 0.]],
            [[3., 3., 3., 0.], [4., 4., 4., 0.]],
            [[9000., 9000., 9000., 0.], [9001., 9001., 9001., 0.]],
        ];
        assert_eq!(region_mask([0., 0., 0., 2.], &boxes), 0b1011);
        assert_eq!(region_mask([9000., 0., 0., 2.], &boxes), 0b1111);
        assert_eq!(region_mask([0., 0., 0., 2.], &[]), 0);
    }

    #[test]
    fn region_masks_preserve_visibility_for_sampled_rays() {
        let mut seed = 991u32;
        let mut next = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) as f32 / 16777216.0
        };
        let mut checks = 0;
        let mut omitted = 0;
        let mut blocked = 0;
        for _ in 0..512 {
            let center = [
                next() * 7900. - 3950.,
                next() * 7900. - 3950.,
                next() * 7900. - 3950.,
            ];
            let radius = 0.25 + next() * 63.75;
            let mut boxes = [[[0.; 4]; 2]; 16];
            for [a, b] in &mut boxes {
                for axis in 0..3 {
                    a[axis] = center[axis] + (next() * 4. - 2.) * radius;
                    b[axis] = a[axis] + 0.01 + next() * radius;
                }
            }
            let mask = region_mask([center[0], center[1], center[2], radius], &boxes);
            omitted += 16 - mask.count_ones();
            for _ in 0..32 {
                let mut d = [next() * 2. - 1., next() * 2. - 1., next() * 2. - 1.];
                let n = d.iter().map(|v| v * v).sum::<f32>().sqrt().max(0.001);
                let distance = next().sqrt() * (radius + 0.035);
                // The receiver offset may reach 0.035m outside the source sphere.
                for v in &mut d {
                    *v = *v / n * distance;
                }
                let receiver = core::array::from_fn(|i| center[i] + d[i]);
                for (i, b) in boxes.iter().enumerate() {
                    if hit(center, receiver, *b) {
                        assert_ne!(
                            mask & (1 << i),
                            0,
                            "a removed blocker intersected a valid ray"
                        );
                        blocked += 1;
                    }
                    checks += 1;
                }
            }
        }
        assert_eq!(checks, 262144);
        assert!(omitted > 0 && blocked > 0);
    }
}
