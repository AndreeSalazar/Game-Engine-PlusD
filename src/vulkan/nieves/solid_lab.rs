//! Corotated tetrahedral coupon. One resident skin, one pose per mesh node.
use super::{
    fracture_lab,
    scene::{AnyError, Scene},
    walk::Obstacle,
};
use plusd_destruction::{
    MAX_PIECES, STEP_HZ,
    solid::{Coupon, Elasticity, Equilibrium, Grid, InterfaceProbe, Report, Vec3},
};
use plusd_vulkan::Present;
use plusd_window::Window;
use serde_json::{Value, json};
use std::time::Instant;

const LAYER: usize = 821;
const MATERIAL: Elasticity = Elasticity {
    young_pa: 6.0e6,
    poisson: 0.31,
};
const RAMP_TICKS: f64 = 96.;
const TURN: f64 = 137.0_f64.to_radians();
const HEAT_PA: f64 = 450_000.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Mode {
    #[default]
    Tension,
    Compression,
    Spin,
    RotatedTension,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Heat {
    #[default]
    Off,
    Tension,
    Mises,
}
#[derive(Clone, Copy)]
pub(super) struct Config {
    pub mode: Mode,
    pub strain: f64,
    pub notched: bool,
    pub grid: Grid,
    pub section: bool,
    pub heat: Heat,
}

pub(super) struct Lab {
    config: Config,
    coupon: Coupon,
    local: Vec<Vec3>,
    posed: Vec<Vec3>,
    report: Report,
    state: Equilibrium,
    heat_at_nodes: Vec<[f64; 2]>,
    face: Option<InterfaceProbe>,
    origin: Vec3,
    ramp: f64,
    active: bool,
    tick: u32,
    dirty: bool,
    timer: Option<Instant>,
    debt: f64,
    peak_step_us: f64,
    worst_residual_n: f64,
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
fn add(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] + b[i])
}
fn sub(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] - b[i])
}
fn normalize(v: Vec3) -> Vec3 {
    let l = dot(v, v).sqrt();
    v.map(|a| a / l)
}
fn rotation(angle: f64) -> [f64; 4] {
    let axis = normalize([0.29, 0.92, 0.26]);
    let (s, c) = (angle * 0.5).sin_cos();
    [s * axis[0], s * axis[1], s * axis[2], c]
}
fn rotate(q: [f64; 4], v: Vec3) -> Vec3 {
    let u = [q[0], q[1], q[2]];
    let a = cross(u, v);
    let b = cross(u, a);
    std::array::from_fn(|i| v[i] + 2. * (q[3] * a[i] + b[i]))
}

impl Lab {
    pub fn camera(scene: &Scene) -> ([f32; 2], [f32; 2]) {
        let [x, z] = fracture_lab::Lab::anchor(scene, 0);
        ([x + 0.82, z + 5.88], [x, z + 1.55])
    }
    pub fn new(scene: &Scene, config: Config) -> Result<Self, AnyError> {
        let [x, z] = fracture_lab::Lab::anchor(scene, 0);
        let mut y = f32::NEG_INFINITY;
        for dx in [-2.3, 0.0, 2.3] {
            for dz in [-1.2, 0.0, 1.2] {
                y = y.max(
                    scene
                        .floor([x + dx, z + 1.55 + dz])
                        .ok_or("solid test pad outside terrain")?,
                );
            }
        }
        let coupon = Coupon::with_grid(config.notched, MATERIAL, config.grid)
            .ok_or("invalid tetrahedral coupon")?;
        let local = coupon.mesh.rest().to_vec();
        let report = coupon
            .mesh
            .report(&local)
            .ok_or("solid rest shape has inverted material")?;
        let heat_at_nodes = vec![[0.; 2]; local.len()];
        Ok(Self {
            config,
            coupon,
            posed: local.clone(),
            local,
            report,
            state: Equilibrium {
                residual_n: 0.,
                iterations: 0,
                converged: true,
                energy_j: 0.,
            },
            heat_at_nodes,
            face: None,
            origin: [f64::from(x) - 1.5, f64::from(y) + 1.54, f64::from(z) + 1.55],
            ramp: 0.,
            active: false,
            tick: 0,
            dirty: true,
            timer: None,
            debt: 0.,
            peak_step_us: 0.,
            worst_residual_n: 0.,
        })
    }
    fn angle(&self) -> f64 {
        if matches!(self.config.mode, Mode::Spin | Mode::RotatedTension) {
            self.ramp * TURN
        } else {
            0.
        }
    }
    fn strain(&self) -> f64 {
        self.ramp
            * self.config.strain
            * match self.config.mode {
                Mode::Compression => -1.,
                Mode::Spin => 0.,
                _ => 1.,
            }
    }
    pub fn toggle(&mut self) {
        self.active = !self.active;
    }
    pub fn section(&mut self) {
        self.config.section = !self.config.section;
        self.dirty = true;
    }
    pub fn heat(&mut self) {
        self.config.heat = match self.config.heat {
            Heat::Off => Heat::Tension,
            Heat::Tension => Heat::Mises,
            Heat::Mises => Heat::Off,
        };
    }
    pub fn reset(&mut self, scene: &Scene) -> Result<(), AnyError> {
        *self = Self::new(scene, self.config)?;
        Ok(())
    }
    pub fn step(&mut self) -> Result<(), AnyError> {
        self.tick = self.tick.saturating_add(1);
        let prev = self.ramp;
        self.ramp = (self.ramp
            + if self.active {
                1.0 / RAMP_TICKS
            } else {
                -1.0 / RAMP_TICKS
            })
        .clamp(0., 1.);
        if (prev - self.ramp).abs() < 1.0e-12 && self.state.converged {
            return Ok(());
        }
        let start = Instant::now();
        if self.config.mode != Mode::Spin {
            let target = self.coupon.target(self.strain());
            self.state = self
                .coupon
                .mesh
                .equilibrate(&mut self.local, &target)
                .ok_or("solid equilibrium rejected its configuration")?;
        }
        let c = [self.coupon.length_m * 0.5, 0., 0.];
        let q = rotation(self.angle());
        for (p, &v) in self.posed.iter_mut().zip(&self.local) {
            *p = add(c, rotate(q, sub(v, c)));
        }
        // Compute constitutive data on the rotated positions too: this is not
        // faking zero stress with a rendering-only quaternion.
        self.report = self
            .coupon
            .mesh
            .report(&self.posed)
            .ok_or("posed tetrahedron inverted")?;
        self.heat_at_nodes.fill([0.; 2]);
        for (ids, field) in self.coupon.mesh.elements().zip(&self.report.elements) {
            for i in ids {
                self.heat_at_nodes[i][0] = self.heat_at_nodes[i][0].max(field.principal_pa[2]);
                self.heat_at_nodes[i][1] = self.heat_at_nodes[i][1].max(field.von_mises_pa);
            }
        }
        self.face = self
            .coupon
            .mesh
            .strongest_opening_face(&self.posed, &self.report, 0.7..=2.3);
        self.worst_residual_n = self.worst_residual_n.max(self.state.residual_n);
        self.peak_step_us = self.peak_step_us.max(start.elapsed().as_secs_f64() * 1.0e6);
        Ok(())
    }
    pub fn advance(&mut self, now: Instant) -> Result<(), AnyError> {
        let dt = 1.0 / f64::from(STEP_HZ);
        self.debt = (self.debt
            + self
                .timer
                .replace(now)
                .map_or(0., |t| now.saturating_duration_since(t).as_secs_f64()))
        .min(0.05);
        while self.debt >= dt {
            self.step()?;
            self.debt -= dt;
        }
        Ok(())
    }
    pub fn obstacles(&self, scene: &Scene, player: [f32; 2], out: &mut Vec<Obstacle>) {
        let b = self.posed.iter().map(|&p| add(p, self.origin)).fold(
            ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]),
            |(a, b), p| {
                (
                    std::array::from_fn(|i| a[i].min(p[i])),
                    std::array::from_fn(|i| b[i].max(p[i])),
                )
            },
        );
        let floor = scene.floor(player).unwrap_or_default();
        if b.1[1] as f32 > floor + 0.18 && (b.0[1] as f32) < floor + 1.80 {
            out.push(Obstacle {
                min: [b.0[0] as f32, b.0[2] as f32],
                max: [b.1[0] as f32, b.1[2] as f32],
            });
        }
    }
    pub fn upload(&mut self, gpu: &mut Present<Window>) -> Result<(), AnyError> {
        let full = self.coupon.mesh.rest();
        if self.dirty {
            let mut edges = std::collections::BTreeSet::new();
            let mut vertices = Vec::new();
            let mut indices = Vec::new();
            let half;
            let faces = if self.config.section {
                half = self.coupon.mesh.half_section_z();
                &half[..]
            } else {
                self.coupon.mesh.surface()
            };
            for &ids in faces {
                let [a, b, c] = ids.map(|i| full[i]);
                let n = normalize(cross(sub(b, a), sub(c, a)));
                let inside =
                    self.config.section && [a, b, c].into_iter().all(|p| p[2].abs() < 1.0e-9);
                let tint = if inside {
                    [0.66, 0.54, 0.37]
                } else {
                    [0.71, 0.64, 0.48]
                };
                if inside {
                    for [a, b] in [[ids[0], ids[1]], [ids[1], ids[2]], [ids[2], ids[0]]] {
                        edges.insert([a.min(b), a.max(b)]);
                    }
                }
                for i in ids {
                    emit(
                        &mut vertices,
                        add(full[i], self.origin),
                        n,
                        i,
                        tint,
                        if inside { 0.125 } else { 0. },
                    );
                }
                let end = vertices.len() as u32;
                indices.extend([end - 3, end - 2, end - 1]);
            }
            for [a, b] in edges {
                let [p, q] = [a, b].map(|i| add(full[i], self.origin));
                let n = [0., 0., 1.];
                let side = normalize(cross(n, sub(q, p))).map(|v| v * 0.004);
                let base = vertices.len() as u32;
                for (i, v, sign) in [(a, p, -1.), (b, q, -1.), (b, q, 1.), (a, p, 1.)] {
                    let offset = add(v, add([0., 0., 0.006], side.map(|k| k * sign)));
                    emit(&mut vertices, offset, n, i, [0.028, 0.047, 0.053], 0.1875);
                }
                indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
            }
            if !self.config.section {
                // End grips follow the center node of their respective boundary.
                for (right, ids) in [(false, &self.coupon.left), (true, &self.coupon.right)] {
                    let center = *ids
                        .iter()
                        .min_by(|&&a, &&b| {
                            (full[a][1].abs() + full[a][2].abs())
                                .total_cmp(&(full[b][1].abs() + full[b][2].abs()))
                        })
                        .ok_or("missing coupon grip")?;
                    let offset = if right { 0.076 } else { -0.076 };
                    let p = add(add(full[center], self.origin), [offset, 0., 0.]);
                    push_box(
                        &mut vertices,
                        &mut indices,
                        p,
                        [0.096, 0.46, 0.46],
                        center,
                        [0.27, 0.40, 0.48],
                    );
                }
            }
            gpu.load_world_layer(LAYER, &vertices, &indices)?;
            self.dirty = false;
        }
        let mut poses = [[0.; 4]; MAX_PIECES];
        let mut rigid = [[[0.; 4]; 2]; MAX_PIECES];
        let mut rolls = [[0.; 4]; MAX_PIECES];
        let q = rotation(self.angle()).map(|x| x as f32);
        for (i, (&from, &to)) in full.iter().zip(&self.posed).enumerate() {
            let [a, b, c] = sub(to, from).map(|x| x as f32);
            let [x, y, z] = add(from, self.origin).map(|x| x as f32);
            poses[i] = [a, b, c, 1.];
            rigid[i] = [[x, y, z, 1.], q];
            if self.config.heat != Heat::Off {
                let j = usize::from(self.config.heat == Heat::Mises);
                rolls[i] = [(self.heat_at_nodes[i][j] / HEAT_PA) as f32, 0., 0., 1.];
            }
        }
        gpu.set_fracture_poses(&poses);
        gpu.set_fracture_rolls(&rolls);
        gpu.set_fracture_rigid(&rigid);
        Ok(())
    }
    pub fn export(&self, path: &std::path::Path) -> Result<(), AnyError> {
        use std::io::Write;
        let nodes:Vec<_>=self.coupon.mesh.rest().iter().zip(&self.posed)
            .zip(&self.report.internal_n).map(|((&rest,&actual),&force)|json!({
                "rest_world_m":add(self.origin,rest),"world_m":add(self.origin,actual),"internal_n":force
            })).collect();
        let cells:Vec<_>=self.coupon.mesh.elements().zip(&self.report.elements).map(|(ids,e)|
            json!({"nodes":ids,"cauchy_pa":e.cauchy_pa,"principal_pa":e.principal_pa,
                "tensile_axis_world":e.tensile_axis,"von_mises_pa":e.von_mises_pa,"jacobian":e.jacobian})
        ).collect();
        let document = json!({"schema":"plusd.tet-snapshot.v1","summary":self.data(),
            "nodes":nodes,"tetrahedra":cells,"surface":self.coupon.mesh.surface(),
            "central_section":self.coupon.mesh.half_section_z()});
        let file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)?;
        let mut writer = std::io::BufWriter::new(file);
        serde_json::to_writer_pretty(&mut writer, &document)?;
        writer.write_all(b"\n")?;
        writer.flush()?;
        Ok(())
    }

    pub fn data(&self) -> Value {
        let n = rotate(rotation(self.angle()), [1., 0., 0.]);
        let left = self
            .coupon
            .left
            .iter()
            .map(|&i| dot(n, self.report.internal_n[i]))
            .sum::<f64>();
        let right = -self
            .coupon
            .right
            .iter()
            .map(|&i| dot(n, self.report.internal_n[i]))
            .sum::<f64>();
        let peak = self
            .report
            .elements
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| a.principal_pa[2].total_cmp(&b.principal_pa[2]));
        let vm = self
            .report
            .elements
            .iter()
            .map(|e| e.von_mises_pa)
            .fold(0., f64::max);
        let comp = self
            .report
            .elements
            .iter()
            .map(|e| e.principal_pa[0])
            .fold(0., f64::min);
        let jac = self
            .report
            .elements
            .iter()
            .map(|e| e.jacobian)
            .fold(f64::INFINITY, f64::min);
        let net = self
            .report
            .internal_n
            .iter()
            .fold([0.; 3], |a, &f| add(a, f));
        let (min, max) = self
            .local
            .iter()
            .map(|p| p[1])
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| {
                (a.min(p), b.max(p))
            });
        let hotspot=peak.map(|(i,r)|json!({"element":i,"center_world_m":add(self.origin,r.center_m),"max_tensile_pa":r.principal_pa[2],
            "tensile_axis_world":r.tensile_axis,"principal_pa":r.principal_pa}));
        let face=self.face.map(|r|json!({"nodes":r.nodes,"elements":r.tets,"world_mid_m":add(self.origin,r.midpoint_m),"normal_world":r.normal,
           "area_m2":r.area_m2,"opening_pa":r.opening_pa,"shear_pa":r.shear_pa}));
        let reference = (!self.config.notched).then_some(
            MATERIAL.young_pa * self.strain() * self.coupon.width_m * self.coupon.height_m,
        );
        json!({"type":"nieves_solid","mode":format!("{:?}",self.config.mode),"notched":self.config.notched,"grid":format!("{:?}",self.config.grid),
          "cutaway":self.config.section,"ticks":self.tick,"nodes":self.local.len(),"tetrahedra":self.report.elements.len(),
          "volume_m3":self.coupon.mesh.volume_m3(),"strain":self.strain(),"rotation_deg":self.angle().to_degrees(),
          "height_m":max-min,"reference_height_m":(!self.config.notched).then_some(self.coupon.height_m*(1.0-MATERIAL.poisson*self.strain())),
          "reaction_n":right,"opposite_reaction_n":left,"reference_reaction_n":reference,"net_internal_n":dot(net,net).sqrt(),
          "energy_j":self.report.energy_j,"peak_mises_pa":vm,"peak_compression_pa":comp,"hotspot":hotspot,"opening_face":face,
          "min_jacobian":jac,"residual_n":self.state.residual_n,"converged":self.state.converged,
          "iterations":self.state.iterations,"worst_residual_n":self.worst_residual_n,"peak_cpu_step_us":self.peak_step_us})
    }
}
fn emit(out: &mut Vec<[f32; 10]>, p: Vec3, n: Vec3, i: usize, c: [f32; 3], tag: f32) {
    let [x, y, z] = p.map(|x| x as f32);
    let [a, b, d] = n.map(|x| x as f32);
    out.push([x, y, z, a, b, d, 296.0 + i as f32 + tag, c[0], c[1], c[2]]);
}
fn push_box(
    out: &mut Vec<[f32; 10]>,
    indices: &mut Vec<u32>,
    p: Vec3,
    h: Vec3,
    node: usize,
    color: [f32; 3],
) {
    for i in 0..3 {
        let [u, v] = [(i + 1) % 3, (i + 2) % 3];
        for plus in [false, true] {
            let mut normal = [0.; 3];
            normal[i] = if plus { 1. } else { -1. };
            let offset = out.len() as u32;
            for [a, b] in [[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]] {
                let mut q = p;
                q[i] += normal[i] * h[i];
                q[u] += a * h[u];
                q[v] += b * h[v];
                emit(out, q, normal, node, color, 0.);
            }
            indices.extend(
                (if plus {
                    [0, 1, 2, 0, 2, 3]
                } else {
                    [0, 2, 1, 0, 3, 2]
                })
                .map(|j| j + offset),
            );
        }
    }
}
