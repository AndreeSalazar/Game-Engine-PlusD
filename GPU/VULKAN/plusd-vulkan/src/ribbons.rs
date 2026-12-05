// Animated strips store eight pairs of positions from root to tip.
pub(crate) fn prepare(vertices: &mut [[f32; 17]], start: usize, count: usize) {
    for strand in vertices[start..start + count * 16].as_chunks_mut::<16>().0 {
        let center: [[f32; 3]; 8] = core::array::from_fn(|i| {
            core::array::from_fn(|axis| 0.5 * strand[i * 2][axis] + 0.5 * strand[i * 2 + 1][axis])
        });
        for (i, pair) in strand.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            let vector =
                |a: [f32; 3], b: [f32; 3]| core::array::from_fn::<_, 3, _>(|k| a[k] - b[k]);
            let tangent = vector(center[(i + 1).min(7)], center[i.saturating_sub(1)]);
            let length = |v: [f32; 3]| v[0].hypot(v[1]).hypot(v[2]);
            let width = 0.5 * length(core::array::from_fn(|k| pair[1][k] - pair[0][k]));
            let segment = length(tangent);
            if segment <= 1e-8 || width <= 0.0 || !segment.is_finite() || !width.is_finite() {
                continue;
            }
            // Widen the base of each strand and taper back to the source width.
            // Bound the added half-width so already thick strips stay close to the mesh.
            const ROOT_PROFILE: [f32; 8] = [0.65, 0.45, 0.22, 0.08, 0.0, 0.0, 0.0, 0.0];
            let width = width + (width * ROOT_PROFILE[i]).min(0.00065);
            for (side, vertex) in pair.iter_mut().enumerate() {
                vertex[..3].copy_from_slice(&center[i]);
                vertex[10..13].copy_from_slice(&tangent.map(|v| v / segment));
                vertex[13] = if side == 0 { -width } else { width };
            }
        }
    }
}
