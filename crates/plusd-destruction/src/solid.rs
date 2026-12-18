//! Bounded 3D corotated tetrahedral elasticity. Equilibrium under prescribed
//! displacements. Coordinates are metres; forces are N, stresses Pa.
use std::collections::BTreeMap;

pub type Vec3 = [f64; 3];
type Mat = [Vec3; 3]; // rows
const I: Mat = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
pub const MAX_NODES: usize = 64;
const MAX_TETS: usize = 320;
const MAX_ITERS: usize = 22;

fn add(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] + b[i])
}
fn sub(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] - b[i])
}
fn scale(a: Vec3, s: f64) -> Vec3 {
    a.map(|v| v * s)
}
fn dot(a: Vec3, b: Vec3) -> f64 {
    a.into_iter().zip(b).map(|(a, b)| a * b).sum()
}
fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn norm(a: Vec3) -> f64 {
    dot(a, a).sqrt()
}
fn transpose(a: Mat) -> Mat {
    std::array::from_fn(|i| std::array::from_fn(|j| a[j][i]))
}
fn mul(a: Mat, b: Mat) -> Mat {
    let b = transpose(b);
    a.map(|row| b.map(|col| dot(row, col)))
}
fn determinant(a: Mat) -> f64 {
    dot(a[0], cross(a[1], a[2]))
}
fn inv_t(a: Mat) -> Option<Mat> {
    let d = determinant(a);
    if !d.is_finite() || d.abs() < 1.0e-14 {
        return None;
    }
    Some([cross(a[1], a[2]), cross(a[2], a[0]), cross(a[0], a[1])].map(|v| scale(v, 1. / d)))
}
fn basis(p: [Vec3; 4]) -> Mat {
    transpose([sub(p[1], p[0]), sub(p[2], p[0]), sub(p[3], p[0])])
}

fn polar(f: Mat) -> Option<Mat> {
    let d = determinant(f);
    if !(0.07..=12.).contains(&d) {
        return None;
    } // never treat reflections/collapse as rotations
    let mut r = f;
    for _ in 0..14 {
        let v = inv_t(r)?;
        let next = std::array::from_fn(|i| scale(add(r[i], v[i]), 0.5));
        let delta = next
            .into_iter()
            .zip(r)
            .map(|(a, b)| norm(sub(a, b)))
            .fold(0., f64::max);
        r = next;
        if delta < 1.0e-12 {
            return Some(r);
        }
    }
    None
}

// Jacobi diagonalization of a real symmetric 3x3. Return sorted eigenvalues
// and the direction of greatest tensile principal stress (a direction, not a ray).
fn principal(mut a: Mat) -> (Vec3, Vec3) {
    let mut v = I;
    for _ in 0..14 {
        let [p, q] = [[0, 1], [0, 2], [1, 2]]
            .into_iter()
            .max_by(|a0, b| a[a0[0]][a0[1]].abs().total_cmp(&a[b[0]][b[1]].abs()))
            .unwrap();
        if a[p][q].abs() < 1.0e-10 {
            break;
        }
        let phi = 0.5 * (2. * a[p][q]).atan2(a[q][q] - a[p][p]);
        let (s, c) = phi.sin_cos();
        let mut j = I;
        j[p][p] = c;
        j[q][q] = c;
        j[p][q] = s;
        j[q][p] = -s;
        a = mul(transpose(j), mul(a, j));
        v = mul(v, j);
    }
    let mut order = [0, 1, 2];
    order.sort_by(|&i, &j| a[i][i].total_cmp(&a[j][j]));
    let axis = v.map(|r| r[order[2]]);
    let sign = axis
        .into_iter()
        .max_by(|a, b| a.abs().total_cmp(&b.abs()))
        .unwrap()
        .signum();
    (order.map(|i| a[i][i]), scale(axis, sign))
}

#[derive(Clone, Copy, Debug)]
pub struct Elasticity {
    pub young_pa: f64,
    pub poisson: f64,
}
impl Elasticity {
    fn lame(self) -> Option<(f64, f64)> {
        if !(100.0..=1.0e12).contains(&self.young_pa) || !(0.0..=0.48).contains(&self.poisson) {
            return None;
        }
        let (e, v) = (self.young_pa, self.poisson);
        Some((e * v / ((1. + v) * (1. - 2. * v)), e / (2. * (1. + v))))
    }
}
#[derive(Clone, Copy, Debug)]
pub struct ElementReport {
    pub center_m: Vec3,
    pub jacobian: f64,
    pub principal_pa: Vec3,
    pub tensile_axis: Vec3,
    pub von_mises_pa: f64,
    pub cauchy_pa: [[f64; 3]; 3],
}
#[derive(Clone, Copy, Debug)]
pub struct InterfaceProbe {
    pub nodes: [usize; 3],
    pub tets: [usize; 2],
    pub midpoint_m: Vec3,
    pub normal: Vec3,
    pub area_m2: f64,
    pub opening_pa: f64,
    pub shear_pa: f64,
}
#[derive(Clone, Debug)]
pub struct Report {
    pub internal_n: Vec<Vec3>,
    pub elements: Vec<ElementReport>,
    pub energy_j: f64,
}
#[derive(Clone, Copy, Debug)]
pub struct Equilibrium {
    pub residual_n: f64,
    pub iterations: usize,
    pub converged: bool,
    pub energy_j: f64,
}
#[derive(Clone, Copy)]
struct Tet {
    id: [usize; 4],
    inverse: Mat,
    grad: [Vec3; 4],
    vol: f64,
}
struct State {
    p: Mat,
    f: Mat,
    jac: f64,
    energy: f64,
}
impl Tet {
    fn state(self, x: &[Vec3], lambda: f64, mu: f64) -> Option<State> {
        let f = mul(basis(self.id.map(|i| x[i])), self.inverse);
        let r = polar(f)?;
        let mut h = mul(transpose(r), f);
        for (i, row) in h.iter_mut().enumerate() {
            row[i] -= 1.;
        }
        let tr = h[0][0] + h[1][1] + h[2][2];
        let local = std::array::from_fn(|i| {
            std::array::from_fn(|j| 2. * mu * h[i][j] + if i == j { lambda * tr } else { 0. })
        });
        let energy = self.vol
            * (mu * h.into_iter().map(|a| dot(a, a)).sum::<f64>() + 0.5 * lambda * tr * tr);
        Some(State {
            p: mul(r, local),
            f,
            jac: determinant(f),
            energy,
        })
    }
}

pub struct Solid {
    rest: Vec<Vec3>,
    tets: Vec<Tet>,
    skin: Vec<[usize; 3]>,
    internal: Vec<([usize; 3], [usize; 2])>,
    lambda: f64,
    mu: f64,
    pinned: Vec<[bool; 3]>,
    free: Vec<(usize, usize)>,
    factor: Vec<f64>,
}

impl Solid {
    pub fn new(
        rest: Vec<Vec3>,
        indices: &[[usize; 4]],
        pinned: Vec<[bool; 3]>,
        material: Elasticity,
    ) -> Option<Self> {
        let (lambda, mu) = material.lame()?;
        if !(4..=MAX_NODES).contains(&rest.len())
            || pinned.len() != rest.len()
            || !(1..=MAX_TETS).contains(&indices.len())
            || rest
                .iter()
                .flatten()
                .any(|v| !(-1000.0..=1000.).contains(v))
        {
            return None;
        }
        let mut tets = Vec::new();
        let mut faces = BTreeMap::<[usize; 3], (usize, [usize; 3], [usize; 2])>::new();
        let mut keys = std::collections::BTreeSet::new();
        for &id in indices {
            if id.into_iter().any(|i| i >= rest.len()) {
                return None;
            }
            let mut key = id;
            key.sort_unstable();
            if !keys.insert(key) {
                return None;
            }
            let m = basis(id.map(|i| rest[i]));
            let d = determinant(m);
            if !(1.0e-9..=1.0e6).contains(&d) {
                return None;
            }
            let inverse = transpose(inv_t(m)?);
            let [a, b, c] = inverse;
            let grad = [scale(add(add(a, b), c), -1.), a, b, c];
            for [i, j, k] in [[1, 2, 3], [0, 3, 2], [0, 1, 3], [0, 2, 1]] {
                let face = [id[i], id[j], id[k]];
                let mut key = face;
                key.sort_unstable();
                let entry = faces
                    .entry(key)
                    .or_insert((0, face, [tets.len(), usize::MAX]));
                entry.0 += 1;
                if entry.0 > 2 {
                    return None;
                }
                if entry.0 == 2 {
                    entry.2[1] = tets.len();
                    let ix = entry.1.iter().position(|&a| a == face[0])?;
                    if entry.1[(ix + 1) % 3] == face[1] {
                        return None;
                    }
                }
            }
            tets.push(Tet {
                id,
                inverse,
                grad,
                vol: d / 6.,
            });
        }
        let mut skin = Vec::new();
        let mut internal = Vec::new();
        for (n, f, ids) in faces.into_values() {
            if n == 1 {
                skin.push(f);
            } else {
                internal.push((f, ids));
            }
        }
        let mut free = Vec::new();
        let mut slots = vec![[None; 3]; rest.len()];
        for (i, p) in pinned.iter().enumerate() {
            for (a, &fixed) in p.iter().enumerate() {
                if !fixed {
                    slots[i][a] = Some(free.len());
                    free.push((i, a));
                }
            }
        }
        let n = free.len();
        let mut factor = vec![0.; n * n];
        for t in &tets {
            for (i, g) in t.grad.iter().enumerate() {
                for (j, h) in t.grad.iter().enumerate() {
                    for (a, k) in slots[t.id[i]].into_iter().enumerate() {
                        for (b, l) in slots[t.id[j]].into_iter().enumerate() {
                            if let (Some(k), Some(l)) = (k, l)
                                && k >= l
                            {
                                factor[k * n + l] += t.vol
                                    * (lambda * g[a] * h[b]
                                        + mu * g[b] * h[a]
                                        + if a == b { mu * dot(*g, *h) } else { 0. });
                            }
                        }
                    }
                }
            }
        }
        for i in 0..n {
            for j in 0..=i {
                let v = factor[i * n + j]
                    - (0..j)
                        .map(|k| factor[i * n + k] * factor[j * n + k])
                        .sum::<f64>();
                factor[i * n + j] = if i == j {
                    if !v.is_finite() || v <= 1.0e-11 {
                        return None;
                    }
                    v.sqrt()
                } else {
                    v / factor[j * n + j]
                };
            }
        }
        Some(Self {
            rest,
            tets,
            skin,
            internal,
            lambda,
            mu,
            pinned,
            free,
            factor,
        })
    }

    pub fn rest(&self) -> &[Vec3] {
        &self.rest
    }
    pub fn surface(&self) -> &[[usize; 3]] {
        &self.skin
    }
    /// Inspect a conforming central Z section without changing physics.
    pub fn half_section_z(&self) -> Vec<[usize; 3]> {
        let mut faces = BTreeMap::<[usize; 3], (u8, [usize; 3])>::new();
        for t in &self.tets {
            if t.id.iter().any(|&i| self.rest[i][2] > 1.0e-10) {
                continue;
            }
            for ring in [[1, 2, 3], [0, 3, 2], [0, 1, 3], [0, 2, 1]] {
                let face = ring.map(|i| t.id[i]);
                let mut key = face;
                key.sort_unstable();
                faces
                    .entry(key)
                    .and_modify(|x| x.0 += 1)
                    .or_insert((1, face));
            }
        }
        faces
            .into_values()
            .filter_map(|(n, f)| (n == 1).then_some(f))
            .collect()
    }

    pub fn elements(&self) -> impl ExactSizeIterator<Item = [usize; 4]> + '_ {
        self.tets.iter().map(|t| t.id)
    }
    pub fn volume_m3(&self) -> f64 {
        self.tets.iter().map(|t| t.vol).sum()
    }

    // Elastic force = minus energy gradient. The Cauchy tensor P F^T / J
    // determines the principal fields on the actual deformed volume.
    fn evaluate(
        &self,
        x: &[Vec3],
        g: &mut [Vec3],
        mut records: Option<&mut Vec<ElementReport>>,
    ) -> Option<f64> {
        g.fill([0.; 3]);
        let mut energy = 0.;
        for t in &self.tets {
            let s = t.state(x, self.lambda, self.mu)?;
            energy += s.energy;
            for (i, h) in t.id.into_iter().zip(t.grad) {
                let f = s.p.map(|r| dot(r, h) * t.vol);
                g[i] = add(g[i], f);
            }
            if let Some(r) = records.as_mut() {
                let sigma = mul(s.p, transpose(s.f));
                let symmetric = std::array::from_fn(|i| {
                    std::array::from_fn(|j| 0.5 * (sigma[i][j] + sigma[j][i]) / s.jac)
                });
                let (principal_pa, tensile_axis) = principal(symmetric);
                let [a, b, c] = principal_pa;
                r.push(ElementReport {
                    center_m: scale(t.id.into_iter().fold([0.; 3], |a, i| add(a, x[i])), 0.25),
                    jacobian: s.jac,
                    principal_pa,
                    tensile_axis,
                    cauchy_pa: symmetric,
                    von_mises_pa: (((a - b).powi(2) + (b - c).powi(2) + (c - a).powi(2)) * 0.5)
                        .sqrt(),
                });
            }
        }
        Some(energy)
    }

    fn valid_x(&self, x: &[Vec3]) -> bool {
        x.len() == self.rest.len() && x.iter().flatten().all(|v| (-1.0e5..=1.0e5).contains(v))
    }
    pub fn report(&self, x: &[Vec3]) -> Option<Report> {
        if !self.valid_x(x) {
            return None;
        }
        let mut elements = Vec::with_capacity(self.tets.len());
        let mut g = vec![[0.; 3]; x.len()];
        let energy_j = self.evaluate(x, &mut g, Some(&mut elements))?;
        let internal_n = g.into_iter().map(|v| scale(v, -1.)).collect();
        Some(Report {
            internal_n,
            elements,
            energy_j,
        })
    }

    /// Rank an interior face by normal opening traction. Average the stresses
    /// from both adjacent tets; no topology change or crack criterion is implied.
    pub fn strongest_opening_face(
        &self,
        x: &[Vec3],
        report: &Report,
        span: std::ops::RangeInclusive<f64>,
    ) -> Option<InterfaceProbe> {
        if !self.valid_x(x) || report.elements.len() != self.tets.len() {
            return None;
        }
        self.internal
            .iter()
            .filter_map(|&(nodes, tets)| {
                let a = (self.rest[nodes[0]][0] + self.rest[nodes[1]][0] + self.rest[nodes[2]][0])
                    / 3.0;
                if !span.contains(&a) {
                    return None;
                }
                let [p, q, r] = nodes.map(|i| x[i]);
                let n = cross(sub(q, p), sub(r, p));
                let double = norm(n);
                if double <= 1.0e-12 {
                    return None;
                }
                let normal = scale(n, 1.0 / double);
                let [s0, s1] = tets.map(|i| report.elements[i].cauchy_pa);
                let traction =
                    std::array::from_fn(|i| 0.5 * (dot(s0[i], normal) + dot(s1[i], normal)));
                let opening_pa = dot(normal, traction);
                (opening_pa > 1.0e-4).then_some(InterfaceProbe {
                    nodes,
                    tets,
                    midpoint_m: scale(add(add(p, q), r), 1.0 / 3.0),
                    normal,
                    area_m2: 0.5 * double,
                    opening_pa,
                    shear_pa: norm(sub(traction, scale(normal, opening_pa))),
                })
            })
            .max_by(|a, b| a.opening_pa.total_cmp(&b.opening_pa))
    }

    /// Enforce the pinned coordinates from target, then minimize strain
    /// energy over the remaining DOFs. Argument x is changed only on success.
    /// The rest-state Cholesky is a preconditioner, not a nonlinear tangent.
    pub fn equilibrate(&self, x: &mut [Vec3], target: &[Vec3]) -> Option<Equilibrium> {
        if !self.valid_x(x) || !self.valid_x(target) {
            return None;
        }
        let mut p = x.to_vec();
        for (i, mask) in self.pinned.iter().enumerate() {
            for (a, fixed) in mask.iter().enumerate() {
                if *fixed {
                    p[i][a] = target[i][a];
                }
            }
        }
        let n = self.free.len();
        let mut grad = vec![[0.; 3]; p.len()];
        let mut trial = grad.clone();
        let mut trial_grad = grad.clone();
        let mut delta = vec![0.; n];
        let mut energy = self.evaluate(&p, &mut grad, None)?;
        let mut steps = 0;
        let resid = |g: &[Vec3]| {
            self.free
                .iter()
                .map(|&(i, a)| g[i][a].abs())
                .fold(0., f64::max)
        };
        // Relative to actual boundary reaction, with a small absolute floor.
        let limit = |g: &[Vec3]| {
            self.pinned
                .iter()
                .enumerate()
                .flat_map(|(i, m)| {
                    m.iter()
                        .enumerate()
                        .filter(|&(_, fixed)| *fixed)
                        .map(move |(a, _)| g[i][a].abs())
                })
                .fold(1., f64::max)
                * 2.0e-7
        };
        while steps < MAX_ITERS && resid(&grad) > limit(&grad) {
            for (k, &(i, a)) in self.free.iter().enumerate() {
                delta[k] = (-grad[i][a]
                    - (0..k)
                        .map(|j| self.factor[k * n + j] * delta[j])
                        .sum::<f64>())
                    / self.factor[k * n + k];
            }
            for k in (0..n).rev() {
                delta[k] = (delta[k]
                    - (k + 1..n)
                        .map(|j| self.factor[j * n + k] * delta[j])
                        .sum::<f64>())
                    / self.factor[k * n + k];
            }
            let slope = self
                .free
                .iter()
                .zip(&delta)
                .map(|(&(i, a), d)| grad[i][a] * d)
                .sum::<f64>();
            if !slope.is_finite() || slope >= 0. {
                break;
            }
            let mut accepted = None;
            for halve in 0..12 {
                let rate = 0.5_f64.powi(halve);
                trial.copy_from_slice(&p);
                for (&(i, a), &d) in self.free.iter().zip(&delta) {
                    trial[i][a] += rate * d;
                }
                if let Some(e) = self.evaluate(&trial, &mut trial_grad, None)
                    && e <= energy + 0.0001 * rate * slope + 1.0e-10
                {
                    accepted = Some(e);
                    break;
                }
            }
            let Some(e) = accepted else {
                break;
            };
            energy = e;
            std::mem::swap(&mut p, &mut trial);
            std::mem::swap(&mut grad, &mut trial_grad);
            steps += 1;
        }
        let residual_n = resid(&grad);
        x.copy_from_slice(&p);
        Some(Equilibrium {
            residual_n,
            iterations: steps,
            converged: residual_n <= limit(&grad),
            energy_j: energy,
        })
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub enum Grid {
    Coarse,
    #[default]
    Fine,
    Mirrored,
}

/// Rectangular tension/compression coupon with an optional notch along the
/// full width over x=1..2 m. Conforming tetrahedra, no hanging nodes.
pub struct Coupon {
    pub mesh: Solid,
    pub left: Vec<usize>,
    pub right: Vec<usize>,
    pub length_m: f64,
    pub width_m: f64,
    pub height_m: f64,
}
impl Coupon {
    pub fn new(notched: bool, material: Elasticity) -> Option<Self> {
        Self::with_grid(notched, material, Grid::Fine)
    }
    pub fn with_grid(notched: bool, material: Elasticity, grid: Grid) -> Option<Self> {
        let [length, width, height] = [3.0, 0.84, 0.84];
        let stations: &[f64] = match grid {
            Grid::Coarse => &[0., 1., 1.5, 2., 3.],
            Grid::Fine | Grid::Mirrored => &[0., 0.5, 1., 1.5, 2., 2.5, 3.],
        };
        let [nx, ny, nz] = [stations.len() - 1, 2, 2];
        let index = |i, j, k| i * (ny + 1) * (nz + 1) + j * (nz + 1) + k;
        let mut full = Vec::new();
        let mut masks = Vec::new();
        for (i, &x) in stations.iter().enumerate() {
            for j in 0..=ny {
                for k in 0..=nz {
                    full.push([
                        x,
                        height * (j as f64 / ny as f64 - 0.5),
                        width * (k as f64 / nz as f64 - 0.5),
                    ]);
                    masks.push([
                        i == 0 || i == nx,
                        i == 0 && j == 1 && k >= 1,
                        i == 0 && j == 1 && k == 1,
                    ]);
                }
            }
        }
        let tri = [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ];
        let mut tets = Vec::new();
        for i in 0..nx {
            for j in 0..ny {
                for k in 0..nz {
                    if notched && stations[i] >= 1.0 && stations[i + 1] <= 2.0 && j == ny - 1 {
                        continue;
                    }
                    for order in tri {
                        let map = |[x, y, z]: [usize; 3]| {
                            index(
                                x,
                                y,
                                if matches!(grid, Grid::Mirrored) {
                                    nz - z
                                } else {
                                    z
                                },
                            )
                        };
                        let mut at = [i, j, k];
                        let mut t = [map(at); 4];
                        for (u, ax) in order.into_iter().enumerate() {
                            at[ax] += 1;
                            t[u + 1] = map(at);
                        }
                        if determinant(basis(t.map(|i| full[i]))) < 0. {
                            t.swap(1, 2);
                        }
                        tets.push(t);
                    }
                }
            }
        }
        let mut active = vec![false; full.len()];
        for &i in tets.iter().flatten() {
            active[i] = true;
        }
        let mut ids = vec![usize::MAX; full.len()];
        let (mut rest, mut pinned, mut left, mut right) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for (i, p) in full.into_iter().enumerate() {
            if active[i] {
                ids[i] = rest.len();
                if p[0] == 0. {
                    left.push(rest.len());
                }
                if p[0] == length {
                    right.push(rest.len());
                }
                rest.push(p);
                pinned.push(masks[i]);
            }
        }
        let mesh = Solid::new(
            rest,
            &tets
                .into_iter()
                .map(|t| t.map(|i| ids[i]))
                .collect::<Vec<_>>(),
            pinned,
            material,
        )?;
        Some(Self {
            mesh,
            left,
            right,
            length_m: length,
            width_m: width,
            height_m: height,
        })
    }
    pub fn target(&self, strain: f64) -> Vec<Vec3> {
        let mut target = self.mesh.rest().to_vec();
        for &i in &self.right {
            target[i][0] += self.length_m * strain;
        }
        target
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const E: Elasticity = Elasticity {
        young_pa: 6.0e6,
        poisson: 0.31,
    };
    fn close(a: f64, b: f64, eps: f64) {
        assert!((a - b).abs() < eps, "{a} vs {b}, tol {eps}");
    }
    #[test]
    fn rotates_without_stress_or_internal_force_at_arbitrary_angle() {
        let c = Coupon::new(false, E).unwrap();
        let a = 2.33_f64;
        let (s, z) = a.sin_cos();
        let x = c
            .mesh
            .rest()
            .iter()
            .map(|&[x, y, z0]| [z * x - s * y + 8., s * x + z * y - 3., z0 + 1.])
            .collect::<Vec<_>>();
        let r = c.mesh.report(&x).unwrap();
        assert!(r.energy_j < 1.0e-18);
        assert!(r.elements.iter().all(|r| r.von_mises_pa.abs() < 1.0e-6));
        assert!(r.internal_n.into_iter().all(|f| norm(f) < 1.0e-6));
    }
    #[test]
    fn tension_compression_poisson_and_force_balance_match_an_affine_coupon() {
        let c = Coupon::new(false, E).unwrap();
        close(
            c.mesh.volume_m3(),
            c.height_m * c.width_m * c.length_m,
            1.0e-10,
        );
        for strain in [-0.06, 0.02, 0.06] {
            let mut x = c.mesh.rest().to_vec();
            let target = c.target(strain);
            let s = c.mesh.equilibrate(&mut x, &target).unwrap();
            assert!(s.converged, "{s:?}");
            for (&a, b) in c.mesh.rest().iter().zip(&x) {
                close(b[0], a[0] * (1. + strain), 1.0e-7);
                close(b[1], a[1] * (1. - E.poisson * strain), 1.0e-7);
                close(b[2], a[2] * (1. - E.poisson * strain), 1.0e-7);
            }
            let r = c.mesh.report(&x).unwrap();
            let reaction = -c.right.iter().map(|&i| r.internal_n[i][0]).sum::<f64>();
            close(reaction, E.young_pa * strain * c.height_m * c.width_m, 0.04);
            close(r.internal_n.iter().map(|v| v[0]).sum(), 0., 1.0e-6);
            assert!(r.elements.iter().all(|e| e.jacobian > 0.8));
        }
    }
    #[test]
    fn notch_concentrates_principal_tension_and_state_is_deterministic() {
        let solve = |n| {
            let c = Coupon::new(n, E).unwrap();
            let mut x = c.mesh.rest().to_vec();
            for t in 1..=8 {
                c.mesh
                    .equilibrate(&mut x, &c.target(0.04 * t as f64 / 8.))
                    .unwrap();
            }
            let r = c.mesh.report(&x).unwrap();
            let peak = r
                .elements
                .into_iter()
                .max_by(|a, b| a.principal_pa[2].total_cmp(&b.principal_pa[2]))
                .unwrap();
            (x, peak)
        };
        let clean = solve(false);
        let notch = solve(true);
        assert!(notch.1.principal_pa[2] > clean.1.principal_pa[2] * 1.25);
        assert!((0.75..=2.25).contains(&notch.1.center_m[0]));
        assert_eq!(notch.0, solve(true).0);
    }
    #[test]
    fn notch_hotspot_survives_refinement_and_flipped_face_diagonals() {
        let mut loads = Vec::new();
        for grid in [Grid::Coarse, Grid::Fine, Grid::Mirrored] {
            let c = Coupon::with_grid(true, E, grid).unwrap();
            let mut x = c.mesh.rest().to_vec();
            for t in 1..=12 {
                let q = c
                    .mesh
                    .equilibrate(&mut x, &c.target(0.06 * t as f64 / 12.))
                    .unwrap();
                assert!(q.residual_n < 0.08, "{grid:?}: {q:?}");
            }
            let report = c.mesh.report(&x).unwrap();
            let hot = report
                .elements
                .iter()
                .max_by(|a, b| a.principal_pa[2].total_cmp(&b.principal_pa[2]))
                .unwrap();
            assert!((0.75..=2.25).contains(&hot.center_m[0]));
            assert!(hot.principal_pa[2] > 1.25 * E.young_pa * 0.06);
            loads.push(
                -c.right
                    .iter()
                    .map(|&i| report.internal_n[i][0])
                    .sum::<f64>(),
            );
        }
        close(loads[1], loads[2], 0.03);
        assert!((loads[0] / loads[1] - 1.0).abs() < 0.18);
    }
    #[test]
    fn rejects_inverted_cells_and_preserves_state_on_invalid_target() {
        let c = Coupon::new(false, E).unwrap();
        let mut x = c.mesh.rest().to_vec();
        let old = x.clone();
        assert!(c.mesh.equilibrate(&mut x, &c.target(-1.)).is_none());
        assert_eq!(x, old);
        let reflected = x.iter().map(|&[a, b, c]| [-a, b, c]).collect::<Vec<_>>();
        assert!(c.mesh.report(&reflected).is_none());
    }
    #[test]
    fn cube_patch_has_analytical_stress_and_free_center_equilibrium() {
        // Independent one-metre cube coned to a free center: the topology
        // and fixture differ from the long, face-slider coupon.
        let rest = vec![
            [0., 0., 0.],
            [1., 0., 0.],
            [1., 1., 0.],
            [0., 1., 0.],
            [0., 0., 1.],
            [1., 0., 1.],
            [1., 1., 1.],
            [0., 1., 1.],
            [0.5, 0.5, 0.5],
        ];
        let outer = [
            [0, 1, 2, 3],
            [4, 5, 6, 7],
            [0, 3, 7, 4],
            [1, 2, 6, 5],
            [0, 1, 5, 4],
            [3, 2, 6, 7],
        ];
        let mut elements = Vec::new();
        for [a, b, c, d] in outer {
            for [p, q, r] in [[a, b, c], [a, c, d]] {
                let mut ids = [8, p, q, r];
                if determinant(basis(ids.map(|i| rest[i]))) < 0. {
                    ids.swap(1, 2);
                }
                elements.push(ids);
            }
        }
        let mut mask = vec![[true; 3]; 9];
        mask[8] = [false; 3];
        let material = Elasticity {
            young_pa: 1.0e6,
            poisson: 0.25,
        };
        let sample = Solid::new(rest.clone(), &elements, mask, material).unwrap();
        for eps in [-0.01, 0.01] {
            let target = rest
                .iter()
                .map(|&[x, y, z]| [x * (1. + eps), y * (1. - 0.25 * eps), z * (1. - 0.25 * eps)])
                .collect::<Vec<_>>();
            let mut x = rest.clone();
            assert!(sample.equilibrate(&mut x, &target).unwrap().converged);
            let r = sample.report(&x).unwrap();
            close(r.energy_j, 50., 1.0e-8);
            close(norm(r.internal_n[8]), 0., 0.001);
            close(
                -[1, 2, 5, 6]
                    .into_iter()
                    .map(|i| r.internal_n[i][0])
                    .sum::<f64>(),
                eps * 1.0e6,
                0.001,
            );
            let (s, c) = (37_f64.to_radians()).sin_cos();
            let transform = |[x, y, z]: Vec3| [c * x - s * y, s * x + c * y, z];
            let spun = x.iter().copied().map(transform).collect::<Vec<_>>();
            let spun_report = sample.report(&spun).unwrap();
            close(spun_report.energy_j, r.energy_j, 1.0e-8);
            for (f, g) in r.internal_n.into_iter().zip(spun_report.internal_n) {
                close(norm(sub(transform(f), g)), 0., 1.0e-7);
            }
        }
    }

    #[test]
    fn face_opening_tracks_tension_not_compression_or_rigid_motion() {
        let c = Coupon::new(false, E).unwrap();
        for eps in [-0.04, 0.0, 0.04] {
            let mut x = c.mesh.rest().to_vec();
            assert!(
                c.mesh
                    .equilibrate(&mut x, &c.target(eps))
                    .unwrap()
                    .converged
            );
            let state = c.mesh.report(&x).unwrap();
            let face = c.mesh.strongest_opening_face(&x, &state, 0.7..=2.3);
            if eps > 0.0 {
                let f = face.unwrap();
                assert!(f.normal[0].abs() > 0.99 && f.shear_pa < 0.1 && f.opening_pa > 220_000.);
                let (s, r) = 1.12_f64.sin_cos();
                let moved = x
                    .iter()
                    .map(|&[a, b, c]| [r * a - s * b, s * a + r * b, c])
                    .collect::<Vec<_>>();
                let state = c.mesh.report(&moved).unwrap();
                let g = c
                    .mesh
                    .strongest_opening_face(&moved, &state, 0.7..=2.3)
                    .unwrap();
                close(g.opening_pa, f.opening_pa, 0.002);
            } else {
                assert!(face.is_none());
            }
        }
    }

    #[test]
    fn force_is_negative_energy_gradient_and_peak_axis_rotates() {
        let c = Coupon::new(false, E).unwrap();
        let x = c.target(0.03);
        let r = c.mesh.report(&x).unwrap();
        let mut plus = x.clone();
        let mut minus = x.clone();
        plus[7][1] += 1.0e-6;
        minus[7][1] -= 1.0e-6;
        let d = (c.mesh.report(&plus).unwrap().energy_j - c.mesh.report(&minus).unwrap().energy_j)
            / 2.0e-6;
        close(d, -r.internal_n[7][1], 0.001);
        let a = 0.87_f64;
        let (s, z) = a.sin_cos();
        let rotated = x
            .iter()
            .map(|&[x, y, w]| [z * x - s * y, s * x + z * y, w])
            .collect::<Vec<_>>();
        let q = c.mesh.report(&rotated).unwrap();
        close(r.energy_j, q.energy_j, 1.0e-8);
        for (old, new) in r.elements.iter().zip(&q.elements) {
            close(old.principal_pa[2], new.principal_pa[2], 1.0e-6);
            if old.principal_pa[2] > 1000. {
                assert!(dot(new.tensile_axis, [z, s, 0.]).abs() > 0.99999);
            }
        }
    }
}
