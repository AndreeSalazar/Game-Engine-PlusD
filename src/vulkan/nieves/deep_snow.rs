//! Local snow cover drawn as a dense, feathered height mesh over the solid terrain.
use super::{
    scene::{AnyError, Scene},
    tracks::Tracks,
    walk::Walk,
};
use plusd_vulkan::Present;
use plusd_window::Window;
use std::time::Instant;

const LAYER: usize = 820;
const FINE_STEP: f32 = 0.03125;
const EDGE_CELLS: usize = 24; // 1.50 m at 6.25 cm
const X_CELLS: usize = 2 * EDGE_CELLS + 96; // middle 3 m at 3.125 cm
const Z_CELLS: usize = 288;
const STRIDE: usize = X_CELLS + 1;
const MATERIAL: f32 = 27.0;

fn x_coord(x: usize) -> f32 {
    let edge = x.min(EDGE_CELLS) + x.saturating_sub(X_CELLS - EDGE_CELLS);
    (x + edge) as f32 * FINE_STEP
}

fn feather(x: usize, z: usize) -> f32 {
    let x = x_coord(x);
    let z = z as f32 * FINE_STEP;
    let distance = x.min(6.0 - x).min(z.min(9.0 - z));
    let width = 1.13 + 0.24 * (x * 2.12 + z * 0.47).sin() * (z * 1.83).cos();
    let t = (distance / width).clamp(0.0, 1.0);
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

pub(super) fn upload(
    gpu: &mut Present<Window>,
    scene: &Scene,
    sector: usize,
) -> Result<(), AnyError> {
    let [ox, oz] = scene.origins[sector];
    let origin = [ox - 3.0, oz + 1.0];
    let mut vertices = Vec::with_capacity(STRIDE * (Z_CELLS + 1));
    for z in 0..=Z_CELLS {
        for x in 0..=X_CELLS {
            let p = [origin[0] + x_coord(x), origin[1] + z as f32 * FINE_STEP];
            let y = scene.floor(p).ok_or("deep snow needs resident ground")?;
            vertices.push([
                p[0],
                y,
                p[1],
                0.0,
                1.0,
                0.0,
                MATERIAL,
                scene.packed_snow(p),
                feather(x, z),
                0.0,
            ]);
        }
    }
    for z in 0..=Z_CELLS {
        for x in 0..=X_CELLS {
            let i = z * STRIDE + x;
            let xl = x.saturating_sub(1);
            let xr = (x + 1).min(X_CELLS);
            let zl = z.saturating_sub(1);
            let zr = (z + 1).min(Z_CELLS);
            let slope = [
                (vertices[z * STRIDE + xr][1] - vertices[z * STRIDE + xl][1])
                    / (x_coord(xr) - x_coord(xl)),
                (vertices[zr * STRIDE + x][1] - vertices[zl * STRIDE + x][1])
                    / ((zr - zl) as f32 * FINE_STEP),
            ];
            let normal = [-slope[0], 1.0, -slope[1]];
            let length = normal.iter().map(|v| v * v).sum::<f32>().sqrt();
            vertices[i][3..6].copy_from_slice(&normal.map(|a| a / length));
        }
    }
    let mut indices = Vec::with_capacity(X_CELLS * Z_CELLS * 6);
    for z in 0..Z_CELLS {
        for x in 0..X_CELLS {
            let a = (z * STRIDE + x) as u32;
            let b = a + 1;
            let c = a + STRIDE as u32;
            let d = c + 1;
            indices.extend([a, c, b, b, c, d]);
        }
    }
    gpu.load_world_layer(LAYER, &vertices, &indices)?;
    println!(
        "{}",
        serde_json::json!({
            "type":"nieves_deep_snow_mesh", "sector":sector,
            "spacing_m":FINE_STEP, "outer_x_spacing_m":FINE_STEP*2.0,
            "vertices":vertices.len(), "triangles":indices.len()/3,
            "max_recess_m":0.108, "max_rim_m":0.029,
        })
    );
    Ok(())
}

pub(super) fn camera(scene: &Scene) -> [f32; 2] {
    let [x, z] = scene.origins[0];
    [x + 0.38, z + 9.35]
}

pub(super) fn aim(shot: &mut Walk, scene: &Scene) {
    let [x, z] = scene.origins[0];
    shot.face([x - 0.17, z + 4.0]);
    shot.set_photo_pose(0.82, 0.28);
}

pub(super) fn stamp_capture(tracks: &mut Tracks, scene: &Scene, now: Instant) {
    let [x, z] = scene.origins[0];
    let mut from = [x - 0.22, z + 8.65];
    for i in 1..=84 {
        let to = [
            x - 0.22 + (i as f32 * 0.04).sin() * 0.13,
            z + 8.65 - i as f32 * 0.065,
        ];
        tracks.step(from, to, now, scene);
        from = to;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cover_is_one_patch_with_a_continuous_feather() {
        assert_eq!(feather(0, 80), 0.0);
        assert_eq!(feather(40, Z_CELLS), 0.0);
        assert_eq!(feather(60, 90), 1.0);
        assert!(feather(1, 80) > 0.0 && feather(1, 80) < 0.02);
        assert!(feather(10, 80) > feather(8, 80));
        assert_eq!(STRIDE * (Z_CELLS + 1), 41905);
        assert_eq!(x_coord(X_CELLS), 6.0);
        assert_eq!(x_coord(EDGE_CELLS + 1) - x_coord(EDGE_CELLS), FINE_STEP);
    }
}
