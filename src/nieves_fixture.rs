//! Reproducible geometry and camera placement for both Nieves renderers.

pub(crate) const LABELS: [&str; 2] = ["refugio", "torre"];
pub(crate) const TREES: [&str; 2] = ["Abeto.glb", "AbetoViento.glb"];

pub(crate) fn home(name: &str) -> Option<usize> {
    match name {
        "Rele.glb" | "AbetoViento.glb" | "AbetoJoven.glb" | "Afloramiento.glb" => Some(1),
        "Refugio.glb" | "AbetoDetalle.glb" | "Abeto.glb" | "Baliza.glb" | "Ventisquero.glb" => {
            Some(0)
        }
        _ => None,
    }
}

pub(crate) fn extra_trees([x, z]: [f32; 2]) -> impl Iterator<Item = [f32; 2]> {
    (0..4).flat_map(move |row| {
        (0..8).map(move |col| {
            [
                x - 42.0 + 12.0 * col as f32 + 2.0 * (row % 2) as f32,
                z - 37.0 - 13.0 * row as f32 + 2.0 * (col % 3) as f32,
            ]
        })
    })
}

pub(crate) fn targets(ends: [[f32; 2]; 2]) -> [[f64; 2]; 2] {
    ends.map(|[x, z]| [f64::from(x), f64::from(z) + 22.0])
}

pub(crate) fn midpoint([a, b]: [[f32; 2]; 2]) -> [f32; 2] {
    [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0 + 22.0]
}
