//! Compact, anisotropic deposits near the two authored landmarks. Rust builds
//! the shape once on sector entry; Vulkan scales it with weather and distance.
use super::{
    scene::{AnyError, Mesh, Scene},
    snow_drifts::Field,
    walk::Walk,
};
use plusd_vulkan::Present;
use plusd_window::Window;

const LAYER: usize = 823;
const MATERIAL_CLASSIC: f32 = 30.0;
const MATERIAL_POWDER: f32 = 31.0;
const WIND: [f32; 2] = [0.88, 0.48];
const AXIAL: usize = 36;
const ACROSS: usize = 22;
const SINK: f32 = 0.065;
const HIDE_M: f32 = 29.0; // Shader finishes tapering at 27 m.

#[derive(Clone, Copy)]
struct Bank {
    center: [f32; 2],
    half: [f32; 2],
    peak: f32,
    phase: f32,
}

fn banks(scene: &Scene, sector: usize) -> [Bank; 2] {
    let [x, z] = if sector == 0 {
        scene.refuge_position
    } else {
        scene.relay_position
    };
    let phase = (scene.seed.wrapping_add(sector as u32 * 5881) % 1021) as f32 * 0.211;
    if sector == 0 {
        [
            Bank {
                center: [x + 5.75, z + 5.35],
                half: [3.65, 1.72],
                peak: 0.76,
                phase,
            },
            Bank {
                center: [x + 11.1, z + 7.1],
                half: [2.65, 1.05],
                peak: 0.43,
                phase: phase + 21.0,
            },
        ]
    } else {
        [
            Bank {
                center: [x + 6.1, z + 3.4],
                half: [3.15, 1.48],
                peak: 0.62,
                phase,
            },
            Bank {
                center: [x + 10.1, z + 5.7],
                half: [2.25, 0.92],
                peak: 0.42,
                phase: phase + 31.0,
            },
        ]
    }
}

impl Bank {
    fn at(self, u: f32, v: f32) -> [f32; 2] {
        let [a, b] = [u * self.half[0], v * self.half[1]];
        [
            self.center[0] + a * WIND[0] - b * WIND[1],
            self.center[1] + a * WIND[1] + b * WIND[0],
        ]
    }

    // Asymmetric rounded cross-section, with a short windward face, a long
    // tail, and a shallow second crest. The outside edge is always submerged.
    fn shape(self, u: f32, v: f32) -> f32 {
        let x = (u + 0.23) / if u < -0.23 { 0.69 } else { 1.08 };
        let bend = 0.18 * (3.1 * u + self.phase).sin() + 0.10 * u;
        let width = 0.73 - 0.25 * u;
        let y = (v - bend) / width;
        let body = (1.0 - x * x - y * y).max(0.0);
        let lobes = 0.91 + 0.09 * (6.4 * u + 4.2 * v + self.phase).cos();
        let edge = (1.0 - u.abs()).min(1.0 - v.abs()).clamp(0.0, 0.15) / 0.15;
        self.peak * body * body * lobes * edge * edge * (3.0 - 2.0 * edge)
    }

    fn powder_shape(self, u: f32, v: f32) -> f32 {
        // Clumped ridges across the flank with a low, ragged skirt. A wide
        // footprint keeps the accumulation from reading like a solid pebble.
        let meander = 0.09 * (7.1 * u + self.phase).sin();
        let body = self.shape(u, v + meander * (1.0 - v * v));
        let rib = 0.89
            + 0.14 * (9.7 * u - 6.1 * v + self.phase).sin()
            + 0.07 * (18.1 * u + 9.7 * v + self.phase * 0.81).sin();
        let trail = (1.0 - ((u - 0.16) / 0.81).powi(2) - ((v - 0.03) / 0.88).powi(2)).max(0.0);
        let feather = ((1.0 - u.abs()).min(1.0 - v.abs()) * 8.0).clamp(0.0, 1.0);
        let tongue = |a: f32, b: f32, width: f32| {
            (1.0 - ((u - a) / 0.37).powi(2) - ((v - b + 0.16 * (u - a)) / width).powi(2))
                .max(0.0)
                .powi(2)
        };
        // Two shallow lobes vary the contact contour instead of tracing an oval.
        let scallops = 0.14 * tongue(0.24, 0.48, 0.28) + 0.10 * tongue(0.49, -0.45, 0.26);
        (0.86 * body * rib + self.peak * (0.24 * trail.powi(3) + scallops))
            * feather
            * feather
            * (3.0 - 2.0 * feather)
    }

    fn bounds(self) -> [[f32; 2]; 2] {
        let radius = [
            self.half[0] * WIND[0] + self.half[1] * WIND[1],
            self.half[0] * WIND[1] + self.half[1] * WIND[0],
        ];
        [
            std::array::from_fn(|i| self.center[i] - radius[i]),
            std::array::from_fn(|i| self.center[i] + radius[i]),
        ]
    }
}

fn build(
    scene: &Scene,
    sector: usize,
    preserve_cover: bool,
    classic: bool,
) -> Result<(Mesh, [[f32; 2]; 2]), AnyError> {
    let banks = banks(scene, sector);
    let [lo, hi] = banks[1..].iter().fold(banks[0].bounds(), |[lo, hi], bank| {
        let [a, b] = bank.bounds();
        [
            std::array::from_fn(|i| lo[i].min(a[i])),
            std::array::from_fn(|i| hi[i].max(b[i])),
        ]
    });
    let field = Field::new(lo, hi, |p| scene.floor(p))?;
    let cover = if preserve_cover {
        scene.drift_patches
    } else {
        None
    };
    let stride = AXIAL + 1;
    let vertices_per_bank = stride * (ACROSS + 1);
    let mut mesh = Mesh {
        vertices: Vec::with_capacity(banks.len() * vertices_per_bank),
        indices: Vec::with_capacity(banks.len() * AXIAL * ACROSS * 6),
        uvs: if classic {
            Vec::new()
        } else {
            Vec::with_capacity(banks.len() * vertices_per_bank)
        },
    };
    for bank in banks {
        let mut rise = vec![0.0; vertices_per_bank];
        let mut samples = Vec::with_capacity(vertices_per_bank);
        let base = mesh.vertices.len() as u32;
        let stride_z = 2.0 * bank.half[1] / ACROSS as f32;
        let stride_x = 2.0 * bank.half[0] / AXIAL as f32;
        for z in 0..=ACROSS {
            for x in 0..=AXIAL {
                let u = 2.0 * x as f32 / AXIAL as f32 - 1.0;
                let v = 2.0 * z as f32 / ACROSS as f32 - 1.0;
                let [px, pz] = bank.at(u, v);
                let floor = scene
                    .floor([px, pz])
                    .ok_or("snow bank missed its sector floor")?;
                let path = scene.packed_snow([px, pz]);
                let coat = field.material(scene, cover, [px, floor, pz], path);
                let guard = cover.map_or(1.0, |p| {
                    p.iter()
                        .map(|patch| patch.drift_feather([px, pz]))
                        .fold(1.0, f32::min)
                });
                let cut = (1.0 - 0.94 * path) * guard;
                let profile = if classic {
                    bank.shape(u, v)
                } else {
                    bank.powder_shape(u, v)
                };
                let lift = profile * (0.64 + 0.36 * coat[0]) * cut;
                rise[z * stride + x] = lift;
                samples.push(([px, floor, pz], path, coat));
            }
        }
        for z in 0..=ACROSS {
            for x in 0..=AXIAL {
                let i = z * stride + x;
                let l = x.saturating_sub(1);
                let r = (x + 1).min(AXIAL);
                let b = z.saturating_sub(1);
                let t = (z + 1).min(ACROSS);
                let [left, right, bottom, top] = [
                    z * stride + l,
                    z * stride + r,
                    b * stride + x,
                    t * stride + x,
                ];
                let du = 1.0 / ((r - l) as f32 * stride_x);
                let dv = 1.0 / ((t - b) as f32 * stride_z);
                let world_slope = |a: f32, c: f32| {
                    let [a, c] = [a * du, c * dv];
                    [a * WIND[0] - c * WIND[1], a * WIND[1] + c * WIND[0]]
                };
                let [dx, dz] = world_slope(
                    samples[right].0[1] - samples[left].0[1],
                    samples[top].0[1] - samples[bottom].0[1],
                );
                let [hx, hz] = world_slope(rise[right] - rise[left], rise[top] - rise[bottom]);
                let ([px, y, pz], path, coat) = samples[i];
                let material = if classic {
                    MATERIAL_CLASSIC
                } else {
                    MATERIAL_POWDER
                };
                // Vertex shader reconstructs the normal from the two gradients.
                mesh.vertices
                    .push([px, y - SINK, pz, dx, dz, hx, material, hz, rise[i], coat[0]]);
                if !classic {
                    let [catch, scour] = if scene.snow_drifts { coat } else { [0.0; 2] };
                    mesh.uvs.push([path, catch, scour]);
                }
                if x < AXIAL && z < ACROSS {
                    let a = base + i as u32;
                    let d = a + stride as u32;
                    mesh.indices
                        .extend_from_slice(&[a, d, a + 1, a + 1, d, d + 1]);
                }
            }
        }
    }
    Ok((mesh, [lo, hi]))
}

pub(super) struct Detail {
    bounds: [[f32; 2]; 2],
    visible: bool,
    triangles: usize,
}

impl Detail {
    pub(super) fn upload(
        gpu: &mut Present<Window>,
        scene: &Scene,
        sector: usize,
        preserve_cover: bool,
        classic: bool,
    ) -> Result<Self, AnyError> {
        let start = std::time::Instant::now();
        let (mesh, bounds) = build(scene, sector, preserve_cover, classic)?;
        let build_ms = super::scene::ms(start);
        let triangles = mesh.indices.len() / 3;
        let peak = mesh
            .vertices
            .iter()
            .map(|v| (v[8] - SINK).max(0.0))
            .fold(0.0, f32::max);
        gpu.load_world_layer_with_uv(
            LAYER,
            &mesh.vertices,
            &mesh.indices,
            (!classic).then_some(&mesh.uvs),
        )?;
        println!(
            "{}",
            serde_json::json!({"type":"nieves_snow_banks_mesh","sector":sector,
            "triangles":triangles,"vertices":mesh.vertices.len(),"max_relief_m":peak,"build_ms":build_ms,
            "finish":if classic {"classic"} else {"powder"},
            "geometry_bytes":mesh.vertices.len()*17*4+mesh.indices.len()*4,"texture_bytes":0})
        );
        Ok(Self {
            bounds,
            visible: true,
            triangles,
        })
    }

    pub(super) fn select(
        &mut self,
        gpu: &mut Present<Window>,
        eye: [f32; 2],
    ) -> Result<(), AnyError> {
        let [lo, hi] = self.bounds;
        let [dx, dz] = std::array::from_fn(|i| (lo[i] - eye[i]).max(eye[i] - hi[i]).max(0.0));
        let visible = dx * dx + dz * dz < HIDE_M * HIDE_M;
        if self.visible != visible {
            gpu.set_world_layer_visible(LAYER, visible)?;
            self.visible = visible;
        }
        Ok(())
    }

    pub(super) fn stats(&self) -> serde_json::Value {
        serde_json::json!({"type":"nieves_snow_banks_draw","drawn_triangles":if self.visible {self.triangles}else{0}})
    }
}

pub(super) fn camera(scene: &Scene, far: bool) -> Result<Walk, AnyError> {
    let [x, z] = banks(scene, 0)[0].center;
    let (p, height, pitch) = if far {
        ([x + 5.6, z + 40.0], 6.8, 0.10)
    } else {
        ([x + 0.2, z + 3.0], 0.98, 0.26)
    };
    let mut walk = Walk::new(
        scene.targets[0].map(|v| v as f32),
        p,
        scene.floor(p).ok_or("snow bank camera outside terrain")?,
    );
    walk.face([x - 0.8, z - 0.65]);
    walk.set_photo_pose(height, pitch);
    Ok(walk)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn profiles_have_buried_edges_and_long_downwind_tail() {
        let bank = Bank {
            center: [0.0; 2],
            half: [4., 1.6],
            peak: 0.65,
            phase: 0.0,
        };
        for i in 0..=20 {
            let q = i as f32 * 0.1 - 1.0;
            for sign in [-1., 1.] {
                assert_eq!(bank.shape(q, sign), 0.0);
                assert_eq!(bank.shape(sign, q), 0.0);
                assert_eq!(bank.powder_shape(q, sign), 0.0);
                assert_eq!(bank.powder_shape(sign, q), 0.0);
            }
        }
        assert!(bank.shape(-0.23, 0.0) > 0.50);
        assert!(bank.shape(0.35, 0.0) > bank.shape(-0.81, 0.0) * 2.0);
    }
    #[test]
    fn sectors_build_repeatable_bounded_meshes_that_match_their_floor() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("projects/Test 3D World/Labs/Nieves");
        let scene = Scene::load(&path, true, false, false, true, true, true).unwrap();
        for sector in 0..2 {
            let (mesh, bounds) = build(&scene, sector, false, false).unwrap();
            let (replay, _) = build(&scene, sector, false, false).unwrap();
            let (classic, _) = build(&scene, sector, false, true).unwrap();
            assert_eq!(classic.indices, mesh.indices);
            assert_ne!(
                classic.vertices.iter().map(|v| v[8]).collect::<Vec<_>>(),
                mesh.vertices.iter().map(|v| v[8]).collect::<Vec<_>>()
            );
            assert_eq!(mesh.uvs, replay.uvs);
            assert_eq!(mesh.vertices.len(), mesh.uvs.len());
            assert!(mesh.uvs.iter().flatten().all(|v| (0.0..=1.0).contains(v)));
            assert_eq!(mesh.vertices, replay.vertices);
            assert_eq!(mesh.indices, replay.indices);
            assert_eq!(mesh.indices.len() / 3, 3168);
            assert!(mesh.vertices.iter().all(|v| {
                (0..2).all(|i| (bounds[0][i] - 0.001..=bounds[1][i] + 0.001).contains(&v[i * 2]))
            }));
            let peak = mesh.vertices.iter().map(|v| v[8]).fold(0.0, f32::max);
            assert!((0.29..0.76).contains(&peak));
            for row in mesh.vertices.chunks_exact((AXIAL + 1) * (ACROSS + 1)) {
                for (i, v) in row.iter().enumerate() {
                    if i <= AXIAL
                        || i >= row.len() - AXIAL - 1
                        || i % (AXIAL + 1) == 0
                        || i % (AXIAL + 1) == AXIAL
                    {
                        assert!(v[8] == 0.0 && v[1] < scene.floor([v[0], v[2]]).unwrap() - 0.06);
                    }
                }
            }
        }
    }
}
