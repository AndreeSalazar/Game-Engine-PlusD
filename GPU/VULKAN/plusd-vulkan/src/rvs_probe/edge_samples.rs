//! CPU certificate for the analytic GPU edge coverage experiment only.
use super::{Error, Pixel, dispatch, extent};
const EDGE_SPV: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/edge-samples.comp.spv"));
type Rect = [i32; 4];
fn intersects(q: Rect, b: Rect) -> bool {
    q[2] >= b[0] && q[0] < b[2] && q[3] >= b[1] && q[1] < b[3]
}
fn inside(q: Rect, b: Rect) -> bool {
    q[0] >= b[0] && q[2] < b[2] && q[1] >= b[1] && q[3] < b[3]
}
fn rect_boundary(q: Rect, b: Rect) -> bool {
    intersects(q, b) && !inside(q, b)
}
fn circle_boundary(q: Rect, c: [i32; 2], r: i32) -> bool {
    let nearest = [c[0].clamp(q[0], q[2]) - c[0], c[1].clamp(q[1], q[3]) - c[1]];
    let far = [
        (q[0] - c[0]).abs().max((q[2] - c[0]).abs()),
        (q[1] - c[1]).abs().max((q[3] - c[1]).abs()),
    ];
    let d = |v: [i32; 2]| v.iter().map(|&x| i64::from(x) * i64::from(x)).sum::<i64>();
    let rr = i64::from(r) * i64::from(r);
    d(nearest) <= rr && d(far) > rr
}
fn needs_samples(q: Rect, w: i32, h: i32) -> bool {
    rect_boundary(q, [w / 10, h / 8, w * 4 / 10, h * 7 / 8])
        || rect_boundary(q, [w * 9 / 20, h / 12, w * 7 / 10, h * 3 / 4])
        || circle_boundary(q, [w * 4 / 5, h * 2 / 5], h / 5)
        || (q[2] >= w / 30
            && q[0] < w * 2 / 3
            && 2 * q[1] - q[2] - h / 5 < 12
            && 2 * q[3] - q[0] - h / 5 > -12)
        || intersects(q, [w * 3 / 4, h * 3 / 4, w * 19 / 20, h * 9 / 10])
}
fn tile_mask(w: u32, h: u32, phase: u32) -> Vec<u32> {
    let mut tiles = Vec::with_capacity((w.div_ceil(16) * h.div_ceil(16)) as usize);
    for y in (0..h).step_by(16) {
        for x in (0..w).step_by(16) {
            // Extrema include the center and every 4x4 subpixel position.
            let q = [
                (x * 16 + 2) as i32 - phase as i32,
                (y * 16 + 2) as i32,
                ((x + 16).min(w) * 16 - 2) as i32 - phase as i32,
                ((y + 16).min(h) * 16 - 2) as i32,
            ];
            tiles.push(u32::from(needs_samples(
                q,
                (w * 16) as i32,
                (h * 16) as i32,
            )));
        }
    }
    tiles
}
/// QA readback only after idle; no per-frame production transfer.
pub struct EdgeSampleResult {
    pub pixels: Vec<Pixel>,
    pub gpu_ms: f64,
    pub cpu_ms: f64,
    pub selected_tiles: usize,
    pub mask_bytes: usize,
}
pub fn run_edge_samples(w: u32, h: u32, phase: u32, full: bool) -> Result<EdgeSampleResult, Error> {
    extent(w, h)?;
    if phase > 15 {
        return Err(Error::Unsupported("edge samples phase"));
    }
    let start = std::time::Instant::now();
    let mask = tile_mask(w, h, phase);
    let cpu_ms = start.elapsed().as_secs_f64() * 1000.;
    let selected_tiles = mask.iter().filter(|&&n| n != 0).count();
    let (pixels, gpu_ms) = dispatch(
        w,
        h,
        &[[0.; 4]],
        &[[0.; 4]],
        bytemuck::cast_slice(&mask),
        (phase << 1) | u32::from(full),
        EDGE_SPV,
    )?;
    Ok(EdgeSampleResult {
        pixels,
        gpu_ms,
        cpu_ms,
        selected_tiles,
        mask_bytes: mask.len() * 4,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    fn id(q: [i32; 2], w: i32, h: i32) -> u32 {
        let pt = [q[0], q[1], q[0], q[1]];
        let mut id = 0;
        if inside(pt, [w / 10, h / 8, w * 4 / 10, h * 7 / 8]) {
            id = 1;
        }
        if inside(pt, [w * 9 / 20, h / 12, w * 7 / 10, h * 3 / 4]) {
            id = 2;
        }
        let d = [q[0] - w * 4 / 5, q[1] - h * 2 / 5];
        if d[0] * d[0] + d[1] * d[1] <= (h / 5) * (h / 5) {
            id = 3;
        }
        if q[0] >= w / 30 && q[0] < w * 2 / 3 && (2 * q[1] - q[0] - h / 5).abs() < 12 {
            id = 4;
        }
        if inside(pt, [w * 3 / 4, h * 3 / 4, w * 19 / 20, h * 9 / 10]) {
            id = if (q[0] / 32) % 4 < 2 { 5 } else { 6 };
        }
        id
    }
    #[test]
    fn conservative_across_every_sample_and_odd_tile() {
        let (w, h) = (127u32, 73u32);
        let mut safe = 0;
        for phase in 0..16 {
            let m = tile_mask(w, h, phase);
            for y in 0..h {
                for x in 0..w {
                    if m[(y / 16 * w.div_ceil(16) + x / 16) as usize] != 0 {
                        continue;
                    }
                    safe += 1;
                    let a = (x * 16) as i32 - phase as i32;
                    let b = (y * 16) as i32;
                    let center = id([a + 8, b + 8], (w * 16) as i32, (h * 16) as i32);
                    for j in (2..16).step_by(4) {
                        for i in (2..16).step_by(4) {
                            assert_eq!(
                                center,
                                id([a + i, b + j], (w * 16) as i32, (h * 16) as i32)
                            );
                        }
                    }
                }
            }
        }
        assert!(safe > 0);
        assert!(run_edge_samples(0, 1, 0, false).is_err());
        assert!(run_edge_samples(5, 8, 16, false).is_err());
    }
}
