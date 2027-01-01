//! Numerical CPU oracle for the local world-atlas lobe; not a runtime BRDF.
//! Midpoint hemisphere quadrature checks sampled directions and material
//! parameters. It cannot certify untested grazing singularities or the
//! separately authored ambient, sun, puddle and practical-light terms.
use std::f64::consts::PI;

fn fresnel(cos: f64, f0: f64) -> f64 {
    let f0 = f0.clamp(0., 1.);
    f0 + (1. - f0) * (1. - cos.clamp(0., 1.)).powi(5)
}
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}
fn sample_cosine_grid(rows: usize, cols: usize) -> Vec<[f64; 3]> {
    let mut grid = Vec::with_capacity(rows * cols);
    for i in 0..rows {
        let z = (i as f64 + 0.5) / rows as f64;
        let r = (1. - z * z).sqrt();
        for j in 0..cols {
            let phi = 2. * PI * (j as f64 + 0.5) / cols as f64;
            grid.push([r * phi.cos(), r * phi.sin(), z]);
        }
    }
    grid
}
fn integrate(
    grid: &[[f64; 3]],
    nv: f64,
    rough: f64,
    base: f64,
    metal: f64,
    spec_weight: f64,
) -> [f64; 3] {
    let v = [(1. - nv * nv).sqrt(), 0., nv];
    let alpha2 = rough.clamp(0.045, 1.).powi(4);
    let f0 = 0.04 * (1. - metal) + base * metal;
    let diffuse = base * (1. - metal) / PI;
    let view_t = 1. - fresnel(nv, f0);
    let mut sum = [0.; 3];
    for &l in grid {
        let nl = l[2];
        let half = core::array::from_fn(|k| v[k] + l[k]);
        let length = dot(half, half).sqrt();
        if length <= 0.001 {
            continue;
        }
        let h = half.map(|x| x / length);
        let nh = h[2].clamp(0., 1.);
        let vh = dot(v, h).clamp(0., 1.);
        let denom = (nh * nh * (alpha2 - 1.) + 1.).max(alpha2);
        let distribution = alpha2 / (PI * denom * denom);
        let nvc = nv.max(0.001);
        let nlc = nl.max(0.001);
        let visibility = 0.5
            / (nlc * (nvc * nvc * (1. - alpha2) + alpha2).sqrt()
                + nvc * (nlc * nlc * (1. - alpha2) + alpha2).sqrt());
        let f = fresnel(vh, f0);
        let spec = (distribution * visibility * f).clamp(0., 1.5) * spec_weight;
        let light_t = 1. - fresnel(nl, f0);
        for (dst, lobe) in sum.iter_mut().zip([
            diffuse + spec,
            diffuse * (1. - f) + spec,
            diffuse * view_t * light_t + spec,
        ]) {
            *dst += lobe * nl;
        }
    }
    sum.map(|x| x * 2. * PI / grid.len() as f64)
}
#[test]
fn local_white_dielectric_excess_and_two_transmission_candidate() {
    let grid = sample_cosine_grid(128, 256);
    let mut excess = 0.;
    let mut half_excess = 0.;
    let mut maximum = 0.;
    for nv in [1., 0.6, 0.15, 0.025] {
        for rough in [0.12, 0.25, 0.45, 0.65, 0.85] {
            for weight in [0.55, 1.] {
                let [old, half, candidate] = integrate(&grid, nv, rough, 1., 0., weight);
                assert!(old.is_finite() && half.is_finite() && candidate.is_finite());
                assert!(candidate <= old + 1e-8);
                assert!(
                    candidate <= 1.005,
                    "candidate {candidate} at {nv}/{rough}/{weight}"
                );
                if old - 1. > excess {
                    excess = old - 1.;
                }
                if half - 1. > half_excess {
                    half_excess = half - 1.;
                }
                if candidate > maximum {
                    maximum = candidate;
                }
            }
        }
    }
    assert!(excess > 0.05);
    assert!(half_excess > 0.01);
    println!(
        "white sampled excess legacy={excess:.6} half={half_excess:.6} transmission_max={maximum:.6}"
    );
}
#[test]
fn metals_preserve_specular_and_mixes_stay_bounded_in_sampled_grid() {
    let grid = sample_cosine_grid(128, 256);
    for nv in [1., 0.6, 0.15] {
        for rough in [0.25, 0.45, 0.85] {
            for base in [0.1, 0.5, 1.] {
                for metal in [0.4, 1.] {
                    let [old, _, candidate] = integrate(&grid, nv, rough, base, metal, 1.);
                    assert!(candidate <= 1.005 && candidate <= old + 1e-8);
                    if metal == 1. {
                        assert_eq!(old, candidate);
                    }
                }
            }
        }
    }
}
#[test]
fn moderate_roughness_quadrature_converges() {
    let coarse = integrate(&sample_cosine_grid(128, 256), 0.6, 0.45, 1., 0., 1.);
    let fine = integrate(&sample_cosine_grid(256, 512), 0.6, 0.45, 1., 0., 1.);
    for (a, b) in coarse.into_iter().zip(fine) {
        assert!((a - b).abs() < 0.001);
    }
}
