use super::Coast;

const TRUNK_SIDES: usize = 12;
const TRUNK_RINGS: usize = 20;
const FRONDS: usize = 12;
const LEAF_PAIRS: usize = 17;

#[derive(Default)]
pub(super) struct CrownMesh {
    pub(super) vertices: Vec<[f32; 10]>,
    pub(super) indices: Vec<u32>,
}

pub(super) fn valid(palms: &[[f32; 4]]) -> bool {
    palms.len() <= 24
        && palms.iter().all(|[x, z, height, spread]| {
            x.is_finite()
                && z.is_finite()
                && (2.0..=14.0).contains(height)
                && (1.1..=4.5).contains(spread)
        })
}

pub(super) fn mesh(coast: &Coast) -> CrownMesh {
    let mut mesh = CrownMesh::default();
    for (index, &[x, z, height, spread]) in coast.palms.iter().enumerate() {
        let azimuth = index as f32 * 2.399_963;
        let lean = [azimuth.cos() * 0.56, azimuth.sin() * 0.56];
        let base = [x, coast.ground([x, z]) - 0.06, z];
        mesh.trunk(base, height, lean);
        let crown = trunk_center(base, height, lean, 1.0);
        for i in 0..FRONDS {
            let phase = azimuth + i as f32 * std::f32::consts::TAU / FRONDS as f32;
            let shape = (3.2 * phase).sin();
            let frond = Frond {
                crown,
                along: [phase.cos(), phase.sin()],
                across: [-phase.sin(), phase.cos()],
                length: spread * (0.83 + 0.15 * shape),
                lift: spread * (0.30 + 0.11 * shape + 0.08 * (i % 3) as f32),
                drop: spread * (0.26 + 0.10 * (2.0 * phase).cos()),
            };
            mesh.frond(&frond);
        }
    }
    mesh
}

fn trunk_center(base: [f32; 3], height: f32, lean: [f32; 2], h: f32) -> [f32; 3] {
    [
        base[0] + lean[0] * h * h,
        base[1] + height * h,
        base[2] + lean[1] * h * h,
    ]
}

struct Frond {
    crown: [f32; 3],
    along: [f32; 2],
    across: [f32; 2],
    length: f32,
    lift: f32,
    drop: f32,
}

impl Frond {
    fn position(&self, t: f32, side: f32, extra_drop: f32) -> [f32; 3] {
        let radius = self.length * t;
        [
            self.crown[0] + self.along[0] * radius + self.across[0] * side,
            self.crown[1] + self.lift * (std::f32::consts::PI * t).sin()
                - self.drop * t * t
                - extra_drop,
            self.crown[2] + self.along[1] * radius + self.across[1] * side,
        ]
    }
}

impl CrownMesh {
    fn vertex(&mut self, point: [f32; 3], normal: [f32; 3], material: f32, tint: [f32; 3]) {
        let [x, y, z] = point;
        let [nx, ny, nz] = normal;
        let [r, g, b] = tint;
        self.vertices.push([x, y, z, nx, ny, nz, material, r, g, b]);
    }

    fn trunk(&mut self, base: [f32; 3], height: f32, lean: [f32; 2]) {
        let start = self.vertices.len() as u32;
        for ring in 0..=TRUNK_RINGS {
            let h = ring as f32 / TRUNK_RINGS as f32;
            let center = trunk_center(base, height, lean, h);
            let radius = 0.12 + 0.075 * (1.0 - h) * (1.0 - h) + 0.018 * h.powi(10);
            for side in 0..TRUNK_SIDES {
                let angle = side as f32 * std::f32::consts::TAU / TRUNK_SIDES as f32;
                let (s, c) = angle.sin_cos();
                let rim = radius * (1.0 + 0.057 * (angle * 5.0 + h * 8.0).sin());
                let y_normal = -2.0 * h * (c * lean[0] + s * lean[1]) / height;
                self.vertex(
                    [center[0] + c * rim, center[1], center[2] + s * rim],
                    [c, y_normal, s],
                    14.0,
                    [0.30, 0.22, 0.14],
                );
                if ring < TRUNK_RINGS {
                    let a = start + (ring * TRUNK_SIDES + side) as u32;
                    let b = start + (ring * TRUNK_SIDES + (side + 1) % TRUNK_SIDES) as u32;
                    let next = TRUNK_SIDES as u32;
                    self.indices.extend([a, b, a + next, b, b + next, a + next]);
                }
            }
        }
        let cap = self.vertices.len() as u32;
        self.vertex(
            trunk_center(base, height, lean, 1.0),
            [0.0, 1.0, 0.0],
            14.0,
            [0.29, 0.23, 0.13],
        );
        let ring = start + (TRUNK_RINGS * TRUNK_SIDES) as u32;
        for side in 0..TRUNK_SIDES as u32 {
            self.indices
                .extend([cap, ring + (side + 1) % TRUNK_SIDES as u32, ring + side]);
        }
    }

    fn frond(&mut self, frond: &Frond) {
        let start = self.vertices.len() as u32;
        for step in 0..=LEAF_PAIRS {
            let t = step as f32 / LEAF_PAIRS as f32;
            let width = 0.006 + 0.026 * (1.0 - t);
            self.leaf_vertex(frond, t, -width, 0.0, [0.12, 0.20, 0.058]);
            self.leaf_vertex(frond, t, width, 0.0, [0.12, 0.20, 0.058]);
            if step < LEAF_PAIRS {
                let a = start + 2 * step as u32;
                self.indices.extend([a, a + 1, a + 2, a + 1, a + 3, a + 2]);
            }
        }
        for leaf in 0..LEAF_PAIRS {
            for side in [-1.0, 1.0] {
                let t = 0.095 + (leaf as f32 + 0.32 * side) * 0.047;
                let width = frond.length
                    * (std::f32::consts::PI * t).sin().powf(0.69)
                    * (0.28 + 0.037 * (13.0 * t + side).sin());
                let tip_t = (t + 0.17 * (1.0 - t) + 0.033).min(1.0);
                let start = self.vertices.len() as u32;
                let color = [0.050 + 0.038 * t, 0.15 + 0.075 * t, 0.025 + 0.027 * t];
                self.leaf_vertex(frond, t, 0.0, 0.0, color);
                self.leaf_vertex(frond, t + 0.022, 0.0, 0.0, color);
                self.leaf_vertex(frond, t + 0.034, side * width * 0.61, width * 0.09, color);
                self.leaf_vertex(
                    frond,
                    (t + tip_t) * 0.50,
                    side * width * 0.56,
                    width * 0.025,
                    color,
                );
                self.leaf_vertex(frond, tip_t, side * width, width * (0.25 + 0.15 * t), color);
                self.indices.extend([
                    start,
                    start + 1,
                    start + 2,
                    start + 1,
                    start + 3,
                    start + 2,
                    start + 2,
                    start + 3,
                    start + 4,
                ]);
            }
        }
    }

    fn leaf_vertex(&mut self, frond: &Frond, t: f32, side: f32, drop: f32, color: [f32; 3]) {
        let flex = (0.05 + 0.66 * t * t + 0.36 * side.abs() / frond.length).clamp(0.05, 0.93);
        let tilt = -0.31 * side.signum();
        self.vertex(
            frond.position(t, side, drop),
            [
                frond.across[0] * tilt * flex,
                flex,
                frond.across[1] * tilt * flex,
            ],
            13.0,
            color,
        );
    }
}
