//! Camera-independent broadphase for immutable world irradiance probes.
//! A cell stores only candidates, never prior-frame radiance or visibility.
use crate::pipeline::{MAX_PROBES, PROBE_BLOCKER_WORD, SCENE_UNIFORM_BYTES};
const SIDE: usize = 5;
const MAGIC: f32 = 12_371.;
const GUARD: f64 = 0.25;
const LIMIT: f64 = 4096.;
type Probe = [[f32; 4]; 3];

fn word(slot: usize) -> usize {
    PROBE_BLOCKER_WORD + (slot / 2) * 8 + (slot % 2) * 4 + 3
}
fn grid(probes: &[Probe]) -> Option<([f32; 3], [u16; SIDE * SIDE])> {
    if probes.len() < 4
        || probes.len() > MAX_PROBES
        || probes.iter().any(|p| {
            let v = p[0];
            v.iter().any(|x| !x.is_finite())
                || v[3] <= 0.
                || [v[0], v[2]]
                    .iter()
                    .any(|x| f64::from(x.abs()) + f64::from(v[3]) > LIMIT)
        })
    {
        return None;
    }
    let min_axis = |i: usize| {
        probes
            .iter()
            .map(|p| f64::from(p[0][i]) - f64::from(p[0][3]) - GUARD)
            .fold(f64::INFINITY, f64::min)
    };
    let max_axis = |i: usize| {
        probes
            .iter()
            .map(|p| f64::from(p[0][i]) + f64::from(p[0][3]) + GUARD)
            .fold(f64::NEG_INFINITY, f64::max)
    };
    let ox = min_axis(0).floor() as f32;
    let oz = min_axis(2).floor() as f32;
    // Round cell side upwards; exact f32 integer grid coordinates within the guard.
    let side = ((max_axis(0) - f64::from(ox)).max(max_axis(2) - f64::from(oz)) / SIDE as f64)
        .ceil()
        .max(1.) as f32;
    if !side.is_finite() || side > 2048. {
        return None;
    }
    let masks = std::array::from_fn(|i| {
        let x = f64::from(ox) + f64::from(side) * (i % SIDE) as f64;
        let z = f64::from(oz) + f64::from(side) * (i / SIDE) as f64;
        let mut mask = 0u16;
        for (index, p) in probes.iter().enumerate() {
            let v = p[0];
            let px = f64::from(v[0]);
            let pz = f64::from(v[2]);
            let dx = px - px.clamp(x, x + f64::from(side));
            let dz = pz - pz.clamp(z, z + f64::from(side));
            if dx * dx + dz * dz <= (f64::from(v[3]) + GUARD).powi(2) {
                mask |= 1 << index
            }
        }
        mask
    });
    let retained = masks.iter().map(|m| m.count_ones() as usize).sum::<usize>();
    // A dense grid costs lookup overhead without reducing enough candidates.
    (retained * 5 <= SIDE * SIDE * probes.len() * 3).then_some(([ox, oz, side], masks))
}
pub(super) fn install(
    probes: &[Probe],
    buffer: &mut [f32; SCENE_UNIFORM_BYTES / 4],
    enabled: bool,
) {
    // Reserved w lanes of blocker records: xyz remain untouched. Canonical
    // disabled marker prevents arbitrary incoming w values activating a grid.
    let reserved_clean = (0..29).all(|i| buffer[word(i)] == 0.);
    buffer[word(0)] = 0.;
    if !enabled || !reserved_clean {
        return;
    }
    let Some((params, masks)) = grid(probes) else {
        return;
    };
    buffer[word(0)] = MAGIC;
    for (i, x) in params.into_iter().enumerate() {
        buffer[word(i + 1)] = x
    }
    for (i, m) in masks.into_iter().enumerate() {
        buffer[word(i + 4)] = f32::from(m)
    }
    let count = masks.iter().map(|x| x.count_ones()).sum::<u32>();
    eprintln!(
        "LVC_WORLD_PROBES cells=25 relations={count} full={}",
        25 * probes.len()
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Vec<Probe> {
        (0..16)
            .map(|i| {
                [
                    [((i % 4) * 25) as f32, 1., ((i / 4) * 25) as f32, 6.],
                    [0., 1., 0., 0.5],
                    [0.5, 0.5, 0.5, 0.],
                ]
            })
            .collect()
    }
    fn query(params: [f32; 3], mask: [u16; 25], point: [f32; 3]) -> u16 {
        let [ox, oz, s] = params;
        let x = (point[0] - ox) / s;
        let z = (point[2] - oz) / s;
        if !(0.0..5.).contains(&x) || !(0.0..5.).contains(&z) {
            return u16::MAX;
        }
        mask[z.floor() as usize * 5 + x.floor() as usize]
    }
    #[test]
    fn world_cell_never_omits_sampled_needed_probe() {
        let p = fixture();
        let (params, masks) = grid(&p).unwrap();
        let mut needed = 0;
        let mut candidates = 0;
        for x in -20..=100 {
            for z in -20..=100 {
                let pt = [x as f32 * 0.81, 1., z as f32 * 0.81];
                let mask = query(params, masks, pt);
                candidates += mask.count_ones();
                for (i, v) in p.iter().enumerate() {
                    let q = v[0];
                    let d = (pt[0] - q[0]).powi(2) + (pt[2] - q[2]).powi(2);
                    if d < q[3] * q[3] {
                        needed += 1;
                        assert_ne!(mask & (1 << i), 0)
                    }
                }
            }
        }
        assert!(needed > 1000 && candidates < 121 * 121 * 12);
    }
    #[test]
    fn every_cell_seam_and_probe_boundary_is_conservative() {
        let p = fixture();
        let (params, masks) = grid(&p).unwrap();
        for i in 0..=5 {
            for j in 0..=5 {
                for epsilon in [-0.001, 0., 0.001] {
                    let pt = [
                        params[0] + params[2] * i as f32 + epsilon,
                        1.,
                        params[1] + params[2] * j as f32 + epsilon,
                    ];
                    let m = query(params, masks, pt);
                    for (k, v) in p.iter().enumerate() {
                        let q = v[0];
                        if (pt[0] - q[0]).powi(2) + (pt[2] - q[2]).powi(2) < q[3] * q[3] {
                            assert_ne!(m & (1 << k), 0)
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn fallback_on_dense_unbounded_or_reserved_conflict() {
        let mut p = fixture();
        for v in &mut p {
            v[0] = [0., 1., 0., 64.]
        }
        assert!(grid(&p).is_none());
        p = fixture();
        p[0][0][0] = 180000.;
        assert!(grid(&p).is_none());
        let mut b = [0.; SCENE_UNIFORM_BYTES / 4];
        b[word(1)] = 9.;
        install(&fixture(), &mut b, true);
        assert_eq!(b[word(0)], 0.);
        b = [0.; SCENE_UNIFORM_BYTES / 4];
        install(&fixture(), &mut b, true);
        assert_eq!(b[word(0)], MAGIC);
        assert_eq!(b[PROBE_BLOCKER_WORD], 0.);
        install(&fixture(), &mut b, false);
        assert_eq!(b[word(0)], 0.);
    }
}
