//! Implicit Newmark average acceleration, with a consistent Hermitian mass
//! matrix and optional mass-proportional damping (coefficient in 1/s).
use super::{Beam, BeamLoad, BeamSolution, BeamSpec, assemble, solve_factor};

pub struct DynamicBeam {
    beam: Beam,
    mass: [[f64; 4]; 4],
    factor: Vec<[f64; 4]>,
    mass_factor: Vec<[f64; 4]>,
    dt: f64,
    damping: f64,
    u: Vec<f64>,
    v: Vec<f64>,
    a: Vec<f64>,
}

#[derive(Clone, Debug)]
pub struct DynamicSolution {
    pub flex: BeamSolution,
    pub kinetic_j: f64,
}

fn apply(local: &[[f64; 4]; 4], x: &[f64]) -> Vec<f64> {
    let mut y = vec![0.; x.len()];
    for e in (0..x.len() - 2).step_by(2) {
        for (i, row) in local.iter().enumerate() {
            y[e + i] += row
                .iter()
                .zip(&x[e..e + 4])
                .map(|(k, u)| k * u)
                .sum::<f64>();
        }
    }
    y
}
fn inner(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

impl DynamicBeam {
    /// Natural frequency of the fundamental mode for the continuous,
    /// uniform, undamped and slender beam. A reference, not a simulation input.
    pub fn fundamental_hz(spec: BeamSpec) -> f64 {
        1.875_104_068_711_961_f64.powi(2) / (2.0 * std::f64::consts::PI * spec.length_m.powi(2))
            * (spec.young_pa * spec.inertia_m4()
                / (spec.density_kg_m3 * spec.width_m * spec.height_m))
                .sqrt()
    }

    /// Start in equilibrium under the supplied preload (e.g. self-weight).
    pub fn new(spec: BeamSpec, dt: f64, damping: f64, initial: BeamLoad) -> Option<Self> {
        if !(0.0005..=0.1).contains(&dt) || !(0.0..=20.0).contains(&damping) {
            return None;
        }
        let beam = Beam::new(spec)?;
        let h = spec.length_m / spec.elements as f64;
        let scale = spec.width_m * spec.height_m * spec.density_kg_m3 * h / 420.0;
        let mass = [
            [156., 22. * h, 54., -13. * h],
            [22. * h, 4. * h * h, 13. * h, -3. * h * h],
            [54., 13. * h, 156., -22. * h],
            [-13. * h, -3. * h * h, -22. * h, 4. * h * h],
        ]
        .map(|a| a.map(|v| v * scale));
        let effective = std::array::from_fn(|i| {
            std::array::from_fn(|j| {
                (1.0 + 0.5 * dt * damping) * mass[i][j] + 0.25 * dt * dt * beam.keel[i][j]
            })
        });
        let factor = assemble(spec.elements, &effective)?;
        let mass_factor = assemble(spec.elements, &mass)?;
        let u = solve_factor(&beam.chol, &beam.forces(initial)?);
        let v = vec![0.0; u.len()];
        let a = v.clone();
        Some(Self {
            beam,
            mass,
            factor,
            mass_factor,
            dt,
            damping,
            u,
            v,
            a,
        })
    }

    /// Rebalance acceleration at a force discontinuity (instant release)
    /// without changing position or velocity at the instant of the switch.
    pub fn abrupt_load(&mut self, load: BeamLoad) -> Option<()> {
        let f = self.beam.forces(load)?;
        let ku = apply(&self.beam.keel, &self.u);
        let mv = apply(&self.mass, &self.v);
        let rhs: Vec<_> = f
            .into_iter()
            .zip(ku)
            .zip(mv)
            .map(|((f, k), m)| f - k - self.damping * m)
            .collect();
        self.a = solve_factor(&self.mass_factor, &rhs);
        Some(())
    }
    pub fn node_vertical_speed(&self, id: usize) -> Option<f64> {
        self.v.get(id.checked_mul(2)?).copied()
    }

    pub fn step(&mut self, load: BeamLoad) -> Option<DynamicSolution> {
        let f = self.beam.forces(load)?;
        let h = self.dt;
        let up: Vec<_> = self
            .u
            .iter()
            .zip(&self.v)
            .zip(&self.a)
            .map(|((u, v), a)| u + h * v + 0.25 * h * h * a)
            .collect();
        let vp: Vec<_> = self
            .v
            .iter()
            .zip(&self.a)
            .map(|(v, a)| v + 0.5 * h * a)
            .collect();
        let kp = apply(&self.beam.keel, &up);
        let cp = apply(&self.mass, &vp);
        let rhs: Vec<_> = f
            .iter()
            .zip(kp)
            .zip(cp)
            .map(|((f, k), mv)| f - k - self.damping * mv)
            .collect();
        self.a = solve_factor(&self.factor, &rhs);
        for ((u, v), ((p, w), a)) in self
            .u
            .iter_mut()
            .zip(&mut self.v)
            .zip(up.into_iter().zip(vp).zip(&self.a))
        {
            *u = p + 0.25 * h * h * a;
            *v = w + 0.5 * h * a;
        }
        if self.u.iter().any(|a| !a.is_finite()) {
            return None;
        }
        let mut flex = self.beam.result(&self.u, &f);
        let m = apply(&self.mass, &self.a);
        let mv = apply(&self.mass, &self.v);
        flex.root_reaction_n -= m[0] + self.damping * mv[0];
        flex.root_moment_nm -= m[1] + self.damping * mv[1];
        flex.energy_j = 0.5 * inner(&self.u, &apply(&self.beam.keel, &self.u));
        Some(DynamicSolution {
            flex,
            kinetic_j: 0.5 * inner(&self.v, &mv),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn free_release_matches_fundamental_frequency_and_conserves_energy() {
        let s = BeamSpec {
            length_m: 4.8,
            width_m: 0.28,
            height_m: 0.22,
            young_pa: 1.8e9,
            strength_pa: 6.8e6,
            density_kg_m3: 480.0,
            elements: 16,
        };
        let h = 1.0 / 240.0;
        let mut dyns = DynamicBeam::new(
            s,
            h,
            0.,
            BeamLoad {
                point_m: s.length_m,
                point_n: 900.0,
                line_n_m: 0.,
            },
        )
        .unwrap();
        let initial = Beam::new(s)
            .unwrap()
            .solve(BeamLoad {
                point_m: s.length_m,
                point_n: 900.,
                line_n_m: 0.,
            })
            .unwrap()
            .energy_j;
        dyns.abrupt_load(BeamLoad::default()).unwrap();
        let mut crossing = Vec::new();
        let mut previous: f64 = 0.;
        for t in 0..800 {
            let d = dyns.step(BeamLoad::default()).unwrap();
            let now = d.flex.nodes.last().unwrap().down_m;
            if previous > 0. && now <= 0. {
                crossing.push((t as f64 - 1. + previous / (previous - now)) * h);
            }
            previous = now;
            assert!(
                (d.kinetic_j + d.flex.energy_j - initial).abs() < initial * 2.0e-7,
                "tick {t}, energy {} vs {initial}",
                d.kinetic_j + d.flex.energy_j
            );
        }
        assert!(crossing.len() > 4);
        let measured = (crossing.len() - 1) as f64 / (crossing.last().unwrap() - crossing[0]);
        assert!((measured / DynamicBeam::fundamental_hz(s) - 1.).abs() < 0.016);
    }
}
