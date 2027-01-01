//! Bounded CPU buffer reusing the existing GPU timestamp queries.
use super::{COUNT, POST_SLICES, QUERIES};
use std::sync::atomic::{AtomicU64, Ordering};
const LIMIT: usize = 4096;
static NEXT_STREAM: AtomicU64 = AtomicU64::new(1);
#[derive(Clone, Copy)]
struct Frame {
    passes: [f64; COUNT],
    post: Option<[f64; POST_SLICES]>,
}
pub(super) struct FrameAudit {
    id: u64,
    frames: Vec<Frame>,
    observed: u64,
    invalid: bool,
    discontinuity: bool,
}
impl FrameAudit {
    pub(super) fn new() -> Self {
        Self {
            id: NEXT_STREAM.fetch_add(1, Ordering::Relaxed),
            frames: Vec::with_capacity(LIMIT),
            observed: 0,
            invalid: false,
            discontinuity: false,
        }
    }
    pub(super) fn discontinuity(&mut self, pending: bool) {
        self.discontinuity |= self.observed > 0 || pending;
    }
    pub(super) fn push(
        &mut self,
        base: [u64; QUERIES],
        mask: u64,
        passes: [f64; COUNT],
        post: Option<[f64; POST_SLICES]>,
    ) {
        self.observed = self.observed.saturating_add(1);
        if !ordered(base, mask)
            || !passes.iter().all(|v| v.is_finite() && *v >= 0.0)
            || passes.iter().sum::<f64>() <= 0.0
        {
            self.invalid = true;
            return;
        }
        if self.frames.len() < LIMIT {
            self.frames.push(Frame { passes, post });
        }
    }
}
fn ordered(base: [u64; QUERIES], mask: u64) -> bool {
    let total = (base[COUNT].wrapping_sub(base[0])) & mask;
    let sum: u128 = base
        .windows(2)
        .map(|v| u128::from(v[1].wrapping_sub(v[0]) & mask))
        .sum();
    sum == u128::from(total) && total != 0
}
impl Drop for FrameAudit {
    fn drop(&mut self) {
        let id = self.id;
        let n = self.frames.len();
        eprintln!(
            "PlusD gpu_frame_v1_begin stream={id} count={n} observed={} invalid={} discontinuity={}",
            self.observed,
            u8::from(self.invalid),
            u8::from(self.discontinuity)
        );
        for (i, frame) in self.frames.iter().enumerate() {
            let seq = i + 1;
            let [
                prepare,
                sun,
                spot,
                planar,
                scene_geometry,
                path_filter,
                compose,
                history,
            ] = frame.passes;
            let total = frame.passes.iter().sum::<f64>();
            eprintln!(
                "PlusD gpu_frame_v1 stream={id} seq={seq} total={total:.6} prepare={prepare:.6} sun={sun:.6} spot={spot:.6} planar={planar:.6} scene_geometry={scene_geometry:.6} path_filter={path_filter:.6} compose={compose:.6} history={history:.6}"
            );
            if let Some(
                [
                    radiance,
                    bloom,
                    glass_smoke,
                    classifier,
                    base,
                    overlays,
                    upscale,
                ],
            ) = frame.post
            {
                eprintln!(
                    "PlusD gpu_frame_post_v1 stream={id} seq={seq} radiance={radiance:.6} bloom={bloom:.6} glass_smoke={glass_smoke:.6} classifier={classifier:.6} base={base:.6} overlays={overlays:.6} upscale={upscale:.6}"
                );
            }
        }
        eprintln!("PlusD gpu_frame_v1_end stream={id} count={n}");
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wrap_and_bad_order() {
        assert!(ordered([250, 252, 254, 2, 4, 6, 8, 10, 12], 255));
        assert!(!ordered([10, 12, 11, 13, 14, 15, 16, 17, 18], 255));
        assert!(!ordered([0; QUERIES], 255));
    }
    #[test]
    fn bounded_and_invalid() {
        let mut a = FrameAudit::new();
        let base = std::array::from_fn(|i| i as u64);
        for _ in 0..LIMIT + 1 {
            a.push(base, 255, [1.; COUNT], None);
        }
        assert_eq!(a.frames.len(), LIMIT);
        assert_eq!(a.observed, LIMIT as u64 + 1);
        a.push([0; QUERIES], 255, [0.; COUNT], None);
        assert!(a.invalid);
        a.discontinuity(false);
        assert!(a.discontinuity);
        a.frames.clear();
    }
}
