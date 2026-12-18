//! Native, static art pass for the authored refuge. No duplicated collision mesh.
use super::scene::Mesh;

pub(super) const ROOF_POWDER: &str = "Soft wind-packed roof powder";
pub(super) const GLAZING: &str = "Deep amber glazing";
pub(super) const WINDOW_KIND: f32 = 28.0;
pub(super) const ROOF_SNOW_KIND: f32 = 29.0;
pub(super) const WOOD_KIND: f32 = 32.0;
pub(super) const CUP_KIND: f32 = 432.0;
pub(super) const CORNER_CASE: [f32; 3] = [3.31, 1.548, -1.25];
pub(super) const CASE_SLIDE: f32 = 0.265;

pub(super) fn append_corner(mesh: &mut Mesh, origin: [f32; 3]) {
    use super::service::box_mesh;
    let first = mesh.vertices.len();
    // A fitted return joins the original table at x=3.06 and the right wall at x=3.86.
    box_mesh(
        mesh,
        [3.458, 1.36, -1.19],
        [0.400, 0.0475, 0.390],
        WOOD_KIND,
        [0.206, 0.115, 0.061],
    );
    box_mesh(
        mesh,
        [3.78, 1.263, -1.19],
        [0.079, 0.049, 0.354],
        WOOD_KIND,
        [0.16, 0.094, 0.054],
    );
    // Three parts of the same movable tool case: painted shell, rim, lid.
    let [x, y, z] = CORNER_CASE;
    box_mesh(
        mesh,
        [x, y - 0.014, z],
        [0.121, 0.126, 0.112],
        433.0,
        [0.126, 0.17, 0.145],
    );
    box_mesh(
        mesh,
        [x, y + 0.114, z],
        [0.125, 0.013, 0.116],
        433.0,
        [0.074, 0.104, 0.086],
    );
    box_mesh(
        mesh,
        [x, y + 0.125, z],
        [0.112, 0.015, 0.104],
        433.0,
        [0.185, 0.231, 0.193],
    );
    box_mesh(
        mesh,
        [x, y + 0.001, z + 0.115],
        [0.024, 0.026, 0.008],
        433.0,
        [0.25, 0.19, 0.12],
    );
    for i in first..mesh.vertices.len() {
        let v = &mut mesh.vertices[i];
        if v[6] == WOOD_KIND {
            mesh.uvs[i] = [v[0], v[1], v[2]];
        }
        for j in 0..3 {
            v[j] += origin[j];
        }
    }
}
pub(super) const CUP_CENTER: [f32; 3] = [2.88, 1.47, -1.01];

pub(super) fn cup_triangle(points: [[f32; 3]; 3]) -> bool {
    // Blender joins the furniture into one node; the enamel also appears
    // on shelves and the map. Match the whole cup triangle in authored metres.
    points.iter().all(|p| {
        p.iter()
            .zip(CUP_CENTER)
            .zip([0.078, 0.071, 0.078])
            .all(|((&value, center), half)| (value - center).abs() <= half)
    })
}
pub(super) const CUP_SIDES: u32 = 32;
const CUP_PROFILE: [[f32; 3]; 10] = [
    [0.062, 1.408, 0.76],
    [0.071, 1.412, 0.93],
    [0.073, 1.422, 1.0],
    [0.074, 1.528, 1.0],
    [0.073, 1.535, 1.16],
    [0.069, 1.538, 1.24],
    [0.064, 1.535, 1.06],
    [0.062, 1.529, 0.87],
    [0.059, 1.427, 0.34],
    [0.051, 1.421, 0.26],
];

pub(super) fn append_cup(mesh: &mut Mesh, slot: u16, uv: [f32; 2], tint: [f32; 3]) {
    let start = mesh.vertices.len() as u32;
    let [cx, _, cz] = CUP_CENTER;
    for (row, &[r, y, ao]) in CUP_PROFILE.iter().enumerate() {
        let [lo, hi] = [
            CUP_PROFILE[row.saturating_sub(1)],
            CUP_PROFILE[(row + 1).min(CUP_PROFILE.len() - 1)],
        ];
        let dr = hi[0] - lo[0];
        let dy = hi[1] - lo[1];
        let len = dr.hypot(dy);
        for side in 0..CUP_SIDES {
            let (sin, cos) = (std::f32::consts::TAU * side as f32 / CUP_SIDES as f32).sin_cos();
            mesh.vertices.push([
                cx + r * cos,
                y,
                cz + r * sin,
                dy / len * cos,
                -dr / len,
                dy / len * sin,
                CUP_KIND,
                tint[0] * ao,
                tint[1] * ao,
                tint[2] * ao,
            ]);
            mesh.uvs.push([uv[0], uv[1], f32::from(slot)]);
            if row + 1 < CUP_PROFILE.len() {
                let i = start + row as u32 * CUP_SIDES + side;
                let j = start + row as u32 * CUP_SIDES + (side + 1) % CUP_SIDES;
                mesh.indices
                    .extend([i, i + CUP_SIDES, j, j, i + CUP_SIDES, j + CUP_SIDES]);
            }
        }
    }
    // Close the underside and the internal bottom, not the mouth.
    for (row, sign) in [(0, -1.0), (CUP_PROFILE.len() - 1, 1.0)] {
        let [_, y, ao] = CUP_PROFILE[row];
        let center = mesh.vertices.len() as u32;
        mesh.vertices.push([
            cx,
            y,
            cz,
            0.0,
            sign,
            0.0,
            CUP_KIND,
            tint[0] * ao,
            tint[1] * ao,
            tint[2] * ao,
        ]);
        mesh.uvs.push([uv[0], uv[1], f32::from(slot)]);
        for side in 0..CUP_SIDES {
            let i = start + row as u32 * CUP_SIDES + side;
            let j = start + row as u32 * CUP_SIDES + (side + 1) % CUP_SIDES;
            mesh.indices.extend(if sign > 0.0 {
                [center, j, i]
            } else {
                [center, i, j]
            });
        }
    }
}

pub(super) fn is_refuge(p: &std::path::Path) -> bool {
    p.ends_with("Refugio.glb") || p.ends_with("RefugioHabitable.glb")
}
pub(super) fn interior_kind(name: Option<&str>) -> Option<f32> {
    match name? {
        "Refuge hinged door" | "Refuge hinged hardware" => Some(33.0),
        "Refuge chest hinge lid" => Some(34.0),
        "Refuge lantern switch glass" => Some(35.0),
        _ => None,
    }
}

pub(super) fn wood_tone(material: Option<&str>) -> Option<[f32; 3]> {
    match material? {
        "Larch siding" => Some([0.206, 0.115, 0.061]),
        "Sun-worn larch" => Some([0.244, 0.154, 0.082]),
        "Damp larch" => Some([0.16, 0.094, 0.054]),
        _ => None,
    }
}

pub(super) const WINDOWS: [[f32; 3]; 2] = [[-2.48, 1.86, 2.83], [2.93, 1.86, 2.83]];

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn roof_height(x: f32, z: f32, rim: f32, t: f32) -> (f32, f32) {
    // Same pitch and shell thickness as make-winter-station.py.
    let rounded_ridge = z.hypot(0.09) - 0.09;
    let panel = 4.02 + (1.34 - rounded_ridge) * 0.509_525_5 + 0.078;
    let leeward = 0.5 + 0.5 * (z * 2.0).tanh();
    let ridge = (-z * z * 0.64).exp();
    let chimney = (-((x - 2.7) * 0.94).powi(2) - ((z - 1.08) * 1.35).powi(2)).exp();
    let eave = (-((t - 0.86) * 6.6).powi(2)).exp();
    let drift = 0.11
        + leeward * 0.16
        + ridge * 0.13
        + chimney * 0.21
        + 0.038 * (x * 1.28 + z * 1.9).sin()
        + 0.022 * (x * 3.61 - z * 2.48).cos();
    let depth = (drift + 0.08 * eave)
        * (1.0 - 0.64 * smooth((t - 0.86) / 0.14))
        * (0.33 + 0.67 * smooth((4.16 - x.abs()) / 0.32));
    let sag = (z.abs() - rim + 0.15).max(0.0) * eave * 0.13;
    (panel + depth - sag, panel - 0.053)
}

fn point(x: f32, t: f32) -> ([f32; 3], f32) {
    let lee = if t >= 0.0 { 1.0 } else { 0.0 };
    let end = 2.35
        + 0.40 * lee
        + 0.13 * (x * 1.82 + lee).sin()
        + 0.07 * (x * 4.41 - lee).cos()
        + 0.04 * (x * 7.28 + 0.8).sin();
    let z = end * t;
    let (top, bottom) = roof_height(x, z, end, t.abs());
    ([x, top, z], bottom)
}

/// One contiguous ridge and four closed sides. Rolls and roof edges are real silhouettes.
pub(super) fn append_roof(mesh: &mut Mesh, slot: Option<u16>) {
    const X: usize = 65;
    const Z: usize = 51;
    let base = mesh.vertices.len() as u32;
    let sample = |i: usize, j: usize| {
        point(
            -4.16 + i as f32 * 8.32 / (X - 1) as f32,
            -1.0 + j as f32 * 2.0 / (Z - 1) as f32,
        )
    };
    let kind = ROOF_SNOW_KIND;
    let mut append = |p: [f32; 3], n: [f32; 3], c: f32| {
        mesh.vertices.push([
            p[0],
            p[1],
            p[2],
            n[0],
            n[1],
            n[2],
            kind,
            c * 0.94,
            c,
            c * 1.03,
        ]);
        if slot.is_some() {
            mesh.uvs.push([0.0; 3]);
        }
    };
    for j in 0..Z {
        for i in 0..X {
            let (p, _) = sample(i, j);
            let [_, yl, _] = sample(i.saturating_sub(1), j).0;
            let [_, yr, _] = sample((i + 1).min(X - 1), j).0;
            let [_, yb, zb] = sample(i, j.saturating_sub(1)).0;
            let [_, yt, zt] = sample(i, (j + 1).min(Z - 1)).0;
            let tangent_z = (yt - yb) / (zt - zb).max(0.001);
            let [xl, _, zl] = sample(i.saturating_sub(1), j).0;
            let [xr, _, zr] = sample((i + 1).min(X - 1), j).0;
            let tangent_x = (yr - yl - tangent_z * (zr - zl)) / (xr - xl).max(0.001);
            let n = [-tangent_x, 1.0, -tangent_z];
            let len = n[0].hypot(n[1]).hypot(n[2]);
            let c = 0.90 + 0.10 * (p[0] * 1.9 + p[2] * 1.36).sin().powi(2);
            append(p, n.map(|v| v / len), c);
        }
    }
    let mut wall_base = base + (X * Z) as u32;
    for edge in 0..4 {
        let rows = if edge < 2 { X } else { Z };
        let lookup = |i| match edge {
            0 => sample(i, 0),
            1 => sample(X - 1 - i, Z - 1),
            2 => sample(0, Z - 1 - i),
            _ => sample(X - 1, i),
        };
        let n = match edge {
            0 => [0.0, 0.20, -0.98],
            1 => [0.0, 0.20, 0.98],
            2 => [-0.98, 0.20, 0.0],
            _ => [0.98, 0.20, 0.0],
        };
        for i in 0..rows {
            let (p, b) = lookup(i);
            append(p, n, 0.91);
            append([p[0], b, p[2]], n, 0.79);
        }
        for i in 0..rows - 1 {
            let a = wall_base + (i * 2) as u32;
            mesh.indices.extend([a, a + 2, a + 1, a + 2, a + 3, a + 1]);
        }
        wall_base += (rows * 2) as u32;
    }
    for j in 0..Z - 1 {
        for i in 0..X - 1 {
            let a = base + (j * X + i) as u32;
            let b = a + X as u32;
            mesh.indices.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roof_buffers_are_bounded_and_cover_the_ridge() {
        let mut roof = Mesh::default();
        append_roof(&mut roof, Some(31));
        assert_eq!(roof.vertices.len(), roof.uvs.len());
        assert!(
            roof.indices
                .iter()
                .all(|&i| (i as usize) < roof.vertices.len())
        );
        assert!(roof.vertices.iter().flatten().all(|v| v.is_finite()));
        assert!(
            roof.vertices
                .iter()
                .any(|v| v[1] > 4.85 && v[2].abs() < 0.08)
        );
        assert!(roof.vertices.iter().any(|v| v[2] > 2.82));
    }
}
