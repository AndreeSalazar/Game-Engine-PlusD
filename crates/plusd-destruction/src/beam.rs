//! Slender cantilever, two DOFs per node (transverse displacement and slope).
//! The fixture uses metres, newtons, seconds and pascals. This is a small-strain
//! game simulation, not a general 3D solid or structural engineering tool.
#[path = "beam_dynamic.rs"]
mod dynamic;
pub use dynamic::{DynamicBeam, DynamicSolution};
const MAX_ELEMENTS: usize = 64;
const BAND: usize = 4;
const G: f64 = 9.81;

#[derive(Clone, Copy, Debug)]
pub struct BeamSpec {
    pub length_m: f64,
    pub width_m: f64,
    pub height_m: f64,
    pub young_pa: f64,
    pub strength_pa: f64,
    pub density_kg_m3: f64,
    pub elements: usize,
}

impl BeamSpec {
    pub fn inertia_m4(self) -> f64 {
        self.width_m * self.height_m.powi(3) / 12.0
    }
    pub fn weight_n_m(self) -> f64 {
        self.width_m * self.height_m * self.density_kg_m3 * G
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BeamLoad {
    /// Application point measured from the clamp. Downward force is positive.
    pub point_m: f64,
    pub point_n: f64,
    /// Downward load applied over the full active span (including weight).
    pub line_n_m: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BeamNode {
    pub x_m: f64,
    pub down_m: f64,
    pub slope: f64,
    pub stress_pa: f64,
}

#[derive(Clone, Debug)]
pub struct BeamSolution {
    pub nodes: Vec<BeamNode>,
    pub root_reaction_n: f64,
    pub root_moment_nm: f64,
    pub energy_j: f64,
}

fn shape(s: f64, h: f64) -> [f64; 4] {
    [
        1.0 - 3.0 * s * s + 2.0 * s * s * s,
        h * s * (1.0 - s).powi(2),
        3.0 * s * s - 2.0 * s * s * s,
        h * s * s * (s - 1.0),
    ]
}
fn curvature(s: f64, h: f64) -> [f64; 4] {
    [
        (12.0 * s - 6.0) / (h * h),
        (6.0 * s - 4.0) / h,
        (6.0 - 12.0 * s) / (h * h),
        (6.0 * s - 2.0) / h,
    ]
}

impl BeamSolution {
    pub fn sample_down_m(&self, x: f64) -> Option<f64> {
        let length = self.nodes.last()?.x_m;
        if !(0.0..=length).contains(&x) {
            return None;
        }
        let count = self.nodes.len() - 1;
        let h = length / count as f64;
        let i = ((x / h) as usize).min(count - 1);
        let a = self.nodes[i];
        let b = self.nodes[i + 1];
        Some(
            shape((x - a.x_m) / h, h)
                .into_iter()
                .zip([a.down_m, a.slope, b.down_m, b.slope])
                .map(|(n, d)| n * d)
                .sum(),
        )
    }
}

/// Factorized Hermitian Euler–Bernoulli beam. Constant element spacing;
/// the banded matrix storage is linear in the number of elements.
pub struct Beam {
    spec: BeamSpec,
    chol: Vec<[f64; BAND]>,
    keel: [[f64; 4]; 4],
}

fn assemble(elements: usize, keel: &[[f64; 4]; 4]) -> Option<Vec<[f64; BAND]>> {
    // Omit the first two DOFs: the clamp has zero displacement and slope.
    let n = elements * 2;
    let mut chol = vec![[0.0; BAND]; n];
    for e in 0..elements {
        for (i, row) in keel.iter().enumerate() {
            let a = 2 * e + i;
            if a < 2 {
                continue;
            }
            for (j, &val) in row.iter().enumerate().take(i + 1) {
                if 2 * e + j >= 2 {
                    chol[a - 2][i - j] += val;
                }
            }
        }
    }
    for i in 0..n {
        let start = i.saturating_sub(BAND - 1);
        for j in start..=i {
            let x = chol[i][i - j]
                - (start..j)
                    .map(|k| chol[i][i - k] * chol[j][j - k])
                    .sum::<f64>();
            chol[i][i - j] = if i == j {
                if x <= 0.0 || !x.is_finite() {
                    return None;
                }
                x.sqrt()
            } else {
                x / chol[j][0]
            };
        }
    }
    Some(chol)
}

fn solve_factor(chol: &[[f64; BAND]], f: &[f64]) -> Vec<f64> {
    let n = chol.len();
    let mut x = vec![0.0; n + 2];
    for (i, c) in chol.iter().enumerate() {
        x[i + 2] = (f[i + 2]
            - (1..=i.min(BAND - 1))
                .map(|d| c[d] * x[i + 2 - d])
                .sum::<f64>())
            / c[0];
    }
    for i in (0..n).rev() {
        x[i + 2] = (x[i + 2]
            - (1..=(n - 1 - i).min(BAND - 1))
                .map(|d| chol[i + d][d] * x[i + 2 + d])
                .sum::<f64>())
            / chol[i][0];
    }
    x
}

impl Beam {
    pub fn new(spec: BeamSpec) -> Option<Self> {
        if !(1..=MAX_ELEMENTS).contains(&spec.elements)
            || !(0.1..=100.0).contains(&spec.length_m)
            || !(0.002..=10.0).contains(&spec.width_m)
            || !(0.002..=10.0).contains(&spec.height_m)
            || spec.length_m / spec.height_m < 10.0
            || !(1.0e5..=1.0e12).contains(&spec.young_pa)
            || !(1.0e3..=1.0e10).contains(&spec.strength_pa)
            || !(10.0..=20_000.0).contains(&spec.density_kg_m3)
        {
            return None;
        }
        let h = spec.length_m / spec.elements as f64;
        let scale = spec.young_pa * spec.inertia_m4() / h.powi(3);
        let keel = [
            [12.0, 6.0 * h, -12.0, 6.0 * h],
            [6.0 * h, 4.0 * h * h, -6.0 * h, 2.0 * h * h],
            [-12.0, -6.0 * h, 12.0, -6.0 * h],
            [6.0 * h, 2.0 * h * h, -6.0 * h, 4.0 * h * h],
        ]
        .map(|a| a.map(|v| v * scale));
        let chol = assemble(spec.elements, &keel)?;
        Some(Self { spec, chol, keel })
    }
    pub fn spec(&self) -> BeamSpec {
        self.spec
    }

    fn forces(&self, load: BeamLoad) -> Option<Vec<f64>> {
        let spec = self.spec;
        if !(0.0..=spec.length_m).contains(&load.point_m)
            || !(-1.0e7..=1.0e7).contains(&load.point_n)
            || !(-1.0e7..=1.0e7).contains(&load.line_n_m)
        {
            return None;
        }
        let n = spec.elements * 2;
        let h = spec.length_m / spec.elements as f64;
        let mut f = vec![0.0; n + 2];
        let uniform = [1.0, h / 6.0, 1.0, -h / 6.0].map(|v| v * load.line_n_m * h / 2.0);
        for e in 0..spec.elements {
            for (i, v) in uniform.into_iter().enumerate() {
                f[2 * e + i] += v;
            }
        }
        let e = ((load.point_m / h) as usize).min(spec.elements - 1);
        for (i, v) in shape((load.point_m / h - e as f64).clamp(0.0, 1.0), h)
            .into_iter()
            .enumerate()
        {
            f[e * 2 + i] += load.point_n * v;
        }
        Some(f)
    }
    pub fn solve(&self, load: BeamLoad) -> Option<BeamSolution> {
        let f = self.forces(load)?;
        let x = solve_factor(&self.chol, &f);
        Some(self.result(&x, &f))
    }
    fn result(&self, x: &[f64], f: &[f64]) -> BeamSolution {
        let spec = self.spec;
        let h = spec.length_m / spec.elements as f64;
        let moment = |i, s| -> f64 {
            curvature(s, h)
                .into_iter()
                .zip(&x[i * 2..i * 2 + 4])
                .map(|(b, u)| b * u)
                .sum::<f64>()
                * spec.young_pa
                * spec.inertia_m4()
        };
        let nodes = (0..=spec.elements)
            .map(|i| {
                let raw = if i == 0 {
                    moment(0, 0.0)
                } else if i == spec.elements {
                    moment(i - 1, 1.0)
                } else {
                    0.5 * (moment(i - 1, 1.0) + moment(i, 0.0))
                };
                BeamNode {
                    x_m: i as f64 * h,
                    down_m: x[i * 2],
                    slope: x[i * 2 + 1],
                    stress_pa: raw * spec.height_m / (2.0 * spec.inertia_m4()),
                }
            })
            .collect();
        let reaction = |i: usize| {
            f[i] - self.keel[i]
                .iter()
                .zip(&x[..4])
                .map(|(k, u)| k * u)
                .sum::<f64>()
        };
        BeamSolution {
            nodes,
            root_reaction_n: reaction(0),
            root_moment_nm: reaction(1),
            energy_j: 0.5 * x.iter().zip(f).map(|(a, b)| a * b).sum::<f64>(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BeamFailure {
    pub node: usize,
    pub tick: u32,
    pub stress_pa: f64,
    pub ratio: f64,
}

/// Irreversible exposure above a local stress limit. No fatigue accumulation
/// below the limit, no stress-dependent softening before separation.
pub struct BeamDamage {
    damage: Vec<f64>,
    limits: Vec<f64>,
    failure: Option<BeamFailure>,
}

impl BeamDamage {
    /// The notch is a material weakness at a section, not a reduction of EI.
    pub fn new(spec: BeamSpec, notch: Option<(usize, f64)>) -> Option<Self> {
        let _ = Beam::new(spec)?;
        let mut limits = vec![spec.strength_pa; spec.elements + 1];
        if let Some((i, factor)) = notch {
            if !(1..spec.elements).contains(&i) || !(0.1..=1.0).contains(&factor) {
                return None;
            }
            limits[i] *= factor;
        }
        Some(Self {
            limits,
            damage: vec![0.0; spec.elements + 1],
            failure: None,
        })
    }
    pub fn ratios<'a>(&'a self, s: &'a BeamSolution) -> impl Iterator<Item = f64> + 'a {
        self.limits
            .iter()
            .zip(&s.nodes)
            .map(|(l, n)| n.stress_pa.abs() / l)
    }
    pub fn accumulated(&self) -> &[f64] {
        &self.damage
    }
    pub fn failure(&self) -> Option<BeamFailure> {
        self.failure
    }
    pub fn advance(
        &mut self,
        solution: &BeamSolution,
        tick: u32,
        seconds: f64,
    ) -> Option<BeamFailure> {
        if self.failure.is_some()
            || solution.nodes.len() != self.limits.len()
            || !(0.0001..=0.1).contains(&seconds)
        {
            return None;
        }
        let mut event: Option<BeamFailure> = None;
        // Clamp and free end are boundaries, not fracture sections.
        for i in 1..solution.nodes.len() - 1 {
            let stress = solution.nodes[i].stress_pa;
            let ratio = stress.abs() / self.limits[i];
            self.damage[i] =
                (self.damage[i] + seconds * 5.0 * (ratio - 1.0).clamp(0.0, 12.0)).min(1.0);
            if self.damage[i] >= 1.0 && event.is_none_or(|b| ratio > b.ratio) {
                event = Some(BeamFailure {
                    node: i,
                    tick,
                    stress_pa: stress,
                    ratio,
                });
            }
        }
        self.failure = event;
        event
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn recipe(elements: usize) -> BeamSpec {
        BeamSpec {
            length_m: 4.8,
            width_m: 0.28,
            height_m: 0.22,
            young_pa: 1.8e9,
            strength_pa: 7.0e6,
            density_kg_m3: 480.0,
            elements,
        }
    }
    fn eq(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol, "{a} vs {b}, tol {tol}");
    }
    #[test]
    fn end_force_matches_closed_form_at_nodes_and_between_nodes() {
        for n in [1, 2, 8, 32, 64] {
            let s = recipe(n);
            let l = s.length_m;
            let ei = s.young_pa * s.inertia_m4();
            let p = 1800.0;
            let r = Beam::new(s)
                .unwrap()
                .solve(BeamLoad {
                    point_m: l,
                    point_n: p,
                    line_n_m: 0.0,
                })
                .unwrap();
            for i in 0..=37 {
                let x = l * i as f64 / 37.0;
                eq(
                    r.sample_down_m(x).unwrap(),
                    p * x * x * (3.0 * l - x) / (6.0 * ei),
                    1e-7,
                );
            }
            eq(r.root_reaction_n, p, 2e-4);
            eq(r.root_moment_nm, p * l, 2e-4);
            eq(r.energy_j, p * r.nodes.last().unwrap().down_m / 2., 1e-9);
        }
    }
    #[test]
    fn distributed_load_converges_to_quartic_and_balances_total_force() {
        let q = 400.;
        let error = |n| {
            let s = recipe(n);
            let l = s.length_m;
            let r = Beam::new(s)
                .unwrap()
                .solve(BeamLoad {
                    point_m: l,
                    point_n: 0.,
                    line_n_m: q,
                })
                .unwrap();
            eq(
                r.nodes.last().unwrap().down_m,
                q * l.powi(4) / (8. * s.young_pa * s.inertia_m4()),
                1e-8,
            );
            eq(r.root_reaction_n, q * l, 1e-5);
            eq(r.root_moment_nm, q * l * l / 2., 1e-5);
            let x = 0.21 * l;
            let exact =
                q * x * x * (6. * l * l - 4. * l * x + x * x) / (24. * s.young_pa * s.inertia_m4());
            (r.sample_down_m(x).unwrap() - exact).abs()
        };
        assert!(error(2) > 50. * error(8));
    }
    #[test]
    fn off_node_force_balances_and_notch_exposes_irreversible_damage() {
        let s = recipe(12);
        let b = Beam::new(s).unwrap();
        let p = 3600.;
        let x = 4.65;
        let r = b
            .solve(BeamLoad {
                point_m: x,
                point_n: p,
                line_n_m: 0.,
            })
            .unwrap();
        eq(r.root_reaction_n, p, 1e-5);
        eq(r.root_moment_nm, p * x, 1e-5);
        let mut d = BeamDamage::new(s, Some((2, 0.62))).unwrap();
        for t in 0..20 {
            assert!(d.advance(&r, t, 1. / 120.).is_none());
        }
        let saved = d.accumulated()[2];
        assert!(saved > 0.);
        let zero = b
            .solve(BeamLoad {
                point_m: 0.,
                point_n: 0.,
                line_n_m: 0.,
            })
            .unwrap();
        for t in 20..40 {
            assert!(d.advance(&zero, t, 1. / 120.).is_none());
        }
        eq(d.accumulated()[2], saved, 0.);
        let first = (40..200).find_map(|t| d.advance(&r, t, 1. / 120.)).unwrap();
        assert_eq!(first.node, 2);
        assert!(d.advance(&r, 200, 1. / 120.).is_none());
        assert_eq!(d.failure(), Some(first));
    }
    #[test]
    fn rejects_bad_ranges_and_rigid_section_as_shear_free_beam() {
        assert!(Beam::new(recipe(0)).is_none());
        assert!(
            Beam::new(BeamSpec {
                height_m: 1.,
                ..recipe(12)
            })
            .is_none()
        );
        assert!(
            Beam::new(recipe(4))
                .unwrap()
                .solve(BeamLoad {
                    point_m: f64::NAN,
                    ..Default::default()
                })
                .is_none()
        );
    }
}
