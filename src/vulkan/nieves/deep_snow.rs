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
const FINE_STEP: f32 = 0.015625;
const EDGE_CELLS: usize = 34; // 2.125 m per side at 6.25 cm
const X_CELLS: usize = EDGE_CELLS * 2 + 112; // inner 1.75 m at 1.5625 cm
const NEAR_START: usize = 64; // first 2 m at 3.125 cm
const Z_CELLS: usize = NEAR_START + 448; // last 7 m at 1.5625 cm
const STRIDE: usize = X_CELLS + 1;
const MATERIAL: f32 = 27.0;
const TILE_ROWS: [usize; 4] = [0, 192, 320, Z_CELLS];
const PROBE_SEAM: usize = TILE_ROWS[2];
const TILE_COUNT: usize = TILE_ROWS.len() - 1;
const OUTER_HALO: usize = 4;
const SEAM_HALO: usize = 24; // 37.5 cm on either side, wider than a boot's displacement.
const FAR_STRIDE: usize = 4;
const FINE_ENTER: f32 = 2.5;
const FINE_EXIT: f32 = 3.4;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Policy {
    Fixed,
    Adaptive,
    MixedProbe,
}

#[derive(Default)]
pub(super) struct Detail {
    ranges: [[u32; 2]; TILE_COUNT],
    coarse: [bool; TILE_COUNT],
    triangles: u32,
    measured_frames: u32,
    triangles_total: u64,
    coarse_frames: u32,
    switches: u32,
}

impl Detail {
    pub(super) fn reset(&mut self, ranges: [[u32; 2]; TILE_COUNT]) {
        self.ranges = ranges;
        self.coarse = [false; TILE_COUNT];
    }

    pub(super) fn select(
        &mut self,
        gpu: &mut Present<Window>,
        patch: Patch,
        p: [f32; 2],
        policy: Policy,
    ) -> Result<(), AnyError> {
        self.triangles = 0;
        for (tile, pair) in TILE_ROWS.windows(2).enumerate() {
            let [x, z] = patch.0;
            let dx = outside(p[0], x, x + 6.0);
            let dz = outside(p[1], z + z_coord(pair[0]), z + z_coord(pair[1]));
            let was_coarse = self.coarse[tile];
            let coarse = match policy {
                Policy::Fixed => false,
                Policy::Adaptive => choose_coarse(was_coarse, dx * dx + dz * dz),
                Policy::MixedProbe => tile < TILE_COUNT - 1,
            };
            let [fine, far] = self.ranges[tile];
            let (first, count) = if coarse { (fine, far) } else { (0, fine) };
            if was_coarse != coarse {
                gpu.set_world_layer_index_window(LAYER + tile, first, count)?;
                self.coarse[tile] = coarse;
                self.switches += 1;
            }
            self.triangles += count / 3;
        }
        Ok(())
    }

    pub(super) fn presented(&mut self) {
        self.measured_frames += 1;
        self.triangles_total += u64::from(self.triangles);
        self.coarse_frames += u32::from(self.coarse.contains(&true));
    }

    pub(super) fn stats(&self) -> serde_json::Value {
        serde_json::json!({
            "triangles": self.triangles,
            "coarse_tiles": self.coarse,
            "switches": self.switches,
            "measured_frames": self.measured_frames,
            "coarse_frames": self.coarse_frames,
            "mean_triangles": (self.measured_frames != 0).then(|| self.triangles_total as f64 / f64::from(self.measured_frames)),
        })
    }
}

fn outside(p: f32, lo: f32, hi: f32) -> f32 {
    (lo - p).max(p - hi).max(0.0)
}

fn choose_coarse(already_coarse: bool, distance_sq: f32) -> bool {
    let cutoff = if already_coarse {
        FINE_ENTER
    } else {
        FINE_EXIT
    };
    distance_sq > cutoff * cutoff
}

fn strip_indices(first: usize, last: usize, coarse: bool) -> Vec<u32> {
    let rows = last - first;
    let lo = if first == 0 { OUTER_HALO } else { SEAM_HALO };
    let hi = rows
        - if last == Z_CELLS {
            OUTER_HALO
        } else {
            SEAM_HALO
        };
    let mut indices = Vec::new();
    let mut z = 0;
    while z < rows {
        // Both tiers keep the exact edge and a boot-wide band at shared seams. Interior
        // reduction is along Z only, so every connecting row has the full X lattice.
        let next = if coarse && z >= lo && z < hi {
            (z + FAR_STRIDE).min(hi)
        } else {
            z + 1
        };
        for x in 0..X_CELLS {
            let a = (z * STRIDE + x) as u32;
            let b = a + 1;
            let c = (next * STRIDE + x) as u32;
            let d = c + 1;
            indices.extend([a, c, b, b, c, d]);
        }
        z = next;
    }
    indices
}

fn x_coord(x: usize) -> f32 {
    let edge = x.min(EDGE_CELLS) + x.saturating_sub(X_CELLS - EDGE_CELLS);
    (x + edge * 3) as f32 * FINE_STEP
}

fn z_coord(z: usize) -> f32 {
    (z + z.min(NEAR_START)) as f32 * FINE_STEP
}

fn feather(x: f32, z: f32) -> f32 {
    let distance = x.min(6.0 - x).min(z.min(9.0 - z));
    let width = 1.13 + 0.24 * (x * 2.12 + z * 0.47).sin() * (z * 1.83).cos();
    let t = (distance / width).clamp(0.0, 1.0);
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

// Track compaction is independent of the boot depth. Broad ripples stand in
// for wind-shaped depth changes rooted in the world, not the camera.
fn cover_depth(p: [f32; 2], packed: f32) -> f32 {
    0.222 - 0.077 * packed + 0.012 * (p[0] * 1.34 + p[1] * 0.65).sin() * (p[1] * 0.81).cos()
}

pub(super) fn upload(
    gpu: &mut Present<Window>,
    scene: &Scene,
    sector: usize,
    patch: Patch,
    policy: Policy,
) -> Result<[[u32; 2]; TILE_COUNT], AnyError> {
    let origin = patch.0;
    let mut vertices = Vec::with_capacity(STRIDE * (Z_CELLS + 1));
    for z in 0..=Z_CELLS {
        for x in 0..=X_CELLS {
            let p = [origin[0] + x_coord(x), origin[1] + z_coord(z)];
            let y = scene.floor(p).ok_or("deep snow needs resident ground")?;
            let packed = scene.packed_snow(p);
            vertices.push([
                p[0],
                y,
                p[1],
                0.0,
                1.0,
                0.0,
                MATERIAL,
                packed,
                feather(x_coord(x), z_coord(z)),
                cover_depth(p, packed),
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
            let surface = |j: usize| {
                let v = vertices[j];
                v[1] - 0.007 + v[8] * (v[9] + 0.007)
            };
            let slope = [
                (surface(z * STRIDE + xr) - surface(z * STRIDE + xl)) / (x_coord(xr) - x_coord(xl)),
                (surface(zr * STRIDE + x) - surface(zl * STRIDE + x)) / (z_coord(zr) - z_coord(zl)),
            ];
            let normal = [-slope[0], 1.0, -slope[1]];
            let length = normal.iter().map(|v| v * v).sum::<f32>().sqrt();
            vertices[i][3..6].copy_from_slice(&normal.map(|a| a / length));
        }
    }
    // Each tile owns its index buffer. Both sides of a seam copy the exact
    // same row of the world grid, including the cross-seam finite-difference normal.
    let mut faces = 0;
    let mut uploaded = 0;
    let mut ranges = [[0; 2]; TILE_COUNT];
    let mut extra_indices = 0;
    for (tile, pair) in TILE_ROWS.windows(2).enumerate() {
        let [first, last] = [pair[0], pair[1]];
        let mut indices = strip_indices(first, last, false);
        let fine = indices.len();
        if policy != Policy::Fixed {
            indices.extend(strip_indices(first, last, true));
        }
        let far = indices.len() - fine;
        ranges[tile] = [fine as u32, far as u32];
        extra_indices += far;
        let tile_vertices = &vertices[first * STRIDE..(last + 1) * STRIDE];
        uploaded += tile_vertices.len();
        faces += fine / 3;
        gpu.load_world_layer(LAYER + tile, tile_vertices, &indices)?;
        if far != 0 {
            gpu.set_world_layer_index_window(LAYER + tile, 0, fine as u32)?;
        }
    }
    println!(
        "{}",
        serde_json::json!({
            "type":"nieves_deep_snow_mesh", "sector":sector,
            "spacing_m":FINE_STEP, "outer_x_spacing_m":FINE_STEP*4.0,
            "vertices":vertices.len(), "uploaded_vertices":uploaded, "triangles":faces,
            "tiles":TILE_COUNT, "shared_rows":TILE_COUNT-1,
            "lod_extra_index_bytes":extra_indices*4,
            "max_recess_m":0.108, "max_rim_m":0.029,
        })
    );
    Ok(ranges)
}

#[derive(Clone, Copy)]
pub(super) struct Patch([f32; 2]);

impl Patch {
    pub(super) fn new(scene: &Scene, sector: usize, collapse_lab: bool) -> Self {
        if collapse_lab {
            let [x, z] = super::fracture_lab::Lab::anchor(scene, sector);
            Self([x - 3.0, z - 4.0])
        } else {
            let [x, z] = scene.origins[sector];
            Self([x - 3.0, z + 1.0])
        }
    }

    pub(super) fn burial_probe(scene: &Scene) -> Self {
        let [x, z] = scene.refuge_position;
        Self([x + 3.3, z + 1.95])
    }

    // Don't sharpen the terrain material at the join with its detailed local cover.
    pub(super) fn drift_feather(self, p: [f32; 2]) -> f32 {
        let [x, z] = [p[0] - self.0[0], p[1] - self.0[1]];
        let distance = (-x).max(x - 6.0).max(-z).max(z - 9.0);
        let t = ((distance - 1.05) / 2.8).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    pub(super) fn contact(self, scene: &Scene, p: [f32; 2]) -> Option<[f32; 3]> {
        let [ox, oz] = self.0;
        let edge = feather(p[0] - ox, p[1] - oz);
        if edge <= 0.0 {
            return None;
        }
        let packed = scene.packed_snow(p);
        Some([packed, edge, cover_depth(p, packed)])
    }
}

pub(super) fn boot_puff(
    point: [f32; 3],
    seconds: f32,
    cover: Option<[f32; 3]>,
    hardness: f32,
) -> plusd_vulkan::FractureBurst {
    let [x, y, z] = point;
    plusd_vulkan::FractureBurst {
        origin: [x, y + 0.033, z],
        ground: y,
        snow_cover: cover,
        boot_hardness: hardness,
        tint: [0.83, 0.90, 0.99],
        fibres: false,
        seconds,
        strength: 0.42 - 0.28 * hardness,
    }
}

pub(super) fn burial_points(scene: &Scene) -> [[f32; 2]; 2] {
    let [x, z] = scene.refuge_position;
    [[x + 6.05, z + 2.92], [x + 7.0, z + 8.2]]
}

pub(super) fn burial_camera(scene: &Scene, close: Option<usize>) -> Result<Walk, AnyError> {
    if let Some(i) = close {
        let [x, z] = burial_points(scene)[i];
        let p = [x - 0.27, z + 1.60];
        let mut walk = Walk::new(
            scene.targets[0].map(|v| v as f32),
            p,
            scene.floor(p).ok_or("burial close floor")?,
        );
        walk.face([x, z - 0.15]);
        walk.set_photo_pose(0.87, 0.52);
        return Ok(walk);
    }
    let [x, z] = scene.refuge_position;
    let p = [x + 0.9, z + 8.1];
    let mut walk = Walk::new(
        scene.targets[0].map(|v| v as f32),
        p,
        scene.floor(p).ok_or("burial camera floor")?,
    );
    walk.face([x + 6.45, z + 5.5]);
    walk.set_photo_pose(2.65, 0.37);
    Ok(walk)
}

fn seam_z(scene: &Scene) -> f32 {
    scene.origins[0][1] + 1.0 + z_coord(PROBE_SEAM)
}

pub(super) fn seam_camera(scene: &Scene, sector: usize) -> Result<Walk, AnyError> {
    let [x, z] = scene.origins[sector];
    let p = if sector == 0 {
        [x + 0.22, seam_z(scene) + 1.8]
    } else {
        [x + 0.22, z + 7.0]
    };
    let mut walk = Walk::new(
        scene.targets[sector].map(|x| x as f32),
        p,
        scene.floor(p).ok_or("seam camera floor")?,
    );
    walk.face([x - 0.05, p[1] - 2.1]);
    walk.set_photo_pose(0.92, 0.65);
    Ok(walk)
}

pub(super) fn stamp_seam(
    tracks: &mut Tracks,
    scene: &Scene,
    now: Instant,
    surface: super::snow_surface::Surface,
) -> Result<[f32; 2], AnyError> {
    let p = [scene.origins[0][0] - 0.08, seam_z(scene)];
    let floor = scene.floor(p).ok_or("seam proof floor")?;
    tracks.stamp_probe(
        p,
        floor,
        surface.hardness(scene.packed_snow(p), p),
        now,
        super::snow_burial::retention(scene, p, floor),
    );
    Ok(p)
}

pub(super) fn camera(scene: &Scene, overhead: bool) -> [f32; 2] {
    let [x, z] = scene.origins[0];
    if overhead {
        [x + 0.12, z + 8.45]
    } else {
        [x + 0.38, z + 9.35]
    }
}

pub(super) fn aim(shot: &mut Walk, scene: &Scene, overhead: bool) {
    let [x, z] = scene.origins[0];
    if overhead {
        shot.face([x - 0.20, z + 4.0]);
        shot.set_photo_pose(1.49, 0.91);
    } else {
        shot.face([x - 0.17, z + 4.0]);
        shot.set_photo_pose(0.82, 0.28);
    }
}

pub(super) fn stamp_capture(
    tracks: &mut Tracks,
    scene: &Scene,
    now: Instant,
    surface: super::snow_surface::Surface,
) {
    let [x, z] = scene.origins[0];
    let mut from = [x - 0.22, z + 8.65];
    for i in 1..=84 {
        let to = [
            x - 0.22 + (i as f32 * 0.04).sin() * 0.13,
            z + 8.65 - i as f32 * 0.065,
        ];
        tracks.step(from, to, now, scene, surface);
        from = to;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn coarse_and_fine_share_every_triangle_in_both_seam_halos() {
        for pair in TILE_ROWS.windows(2) {
            let rows = pair[1] - pair[0];
            let fine = strip_indices(pair[0], pair[1], false);
            let far = strip_indices(pair[0], pair[1], true);
            let band = |outside| if outside { OUTER_HALO } else { SEAM_HALO } * X_CELLS * 6;
            let start = band(pair[0] == 0);
            let end = band(pair[1] == Z_CELLS);
            assert_eq!(&fine[..start], &far[..start]);
            assert_eq!(fine[fine.len() - end..], far[far.len() - end..]);
            assert!(far.len() * 10 < fine.len() * 6);
            assert_eq!(
                far.iter().copied().max(),
                Some(((rows + 1) * STRIDE - 1) as u32)
            );
        }
    }

    #[test]
    fn detail_threshold_has_hysteresis_and_uses_distance_to_the_tile() {
        assert!(!choose_coarse(false, 3.0f32.powi(2)));
        assert!(choose_coarse(true, 3.0f32.powi(2)));
        assert!(choose_coarse(false, 3.5f32.powi(2)));
        assert!(!choose_coarse(true, 2.0f32.powi(2)));
        assert_eq!(outside(3.0, -3.0, 3.0), 0.0);
        assert_eq!(outside(-4.0, -3.0, 3.0), 1.0);
    }

    #[test]
    fn cover_is_one_patch_with_a_continuous_feather() {
        let feather = |x, z| super::feather(x_coord(x), z_coord(z));
        assert_eq!(feather(0, 80), 0.0);
        assert_eq!(feather(40, Z_CELLS), 0.0);
        assert_eq!(feather(60, 90), 1.0);
        assert!(feather(1, 80) > 0.0 && feather(1, 80) < 0.02);
        assert!(feather(10, 80) > feather(8, 80));
        assert_eq!(STRIDE * (Z_CELLS + 1), 92853);
        assert_eq!(z_coord(Z_CELLS), 9.0);
        let rows: usize = TILE_ROWS.windows(2).map(|pair| pair[1] - pair[0]).sum();
        assert_eq!(rows, Z_CELLS);
        assert_eq!(z_coord(PROBE_SEAM), 6.0);
        assert!(cover_depth([0.0, 0.0], 1.0) < cover_depth([0.0, 0.0], 0.0));
        assert!(cover_depth([1.0, 1.0], 1.0) > 0.12);
        assert_eq!(x_coord(X_CELLS), 6.0);
        assert_eq!(x_coord(EDGE_CELLS + 1) - x_coord(EDGE_CELLS), FINE_STEP);
    }
}
