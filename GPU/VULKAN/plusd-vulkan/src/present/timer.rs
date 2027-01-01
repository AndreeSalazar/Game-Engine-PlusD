//! GPU timestamp queries owned by the presentation device.
use super::graph::{COUNT, Pass};
use crate::core::Error;
use ash::vk;
mod frame_audit;
use frame_audit::FrameAudit;

const QUERIES: usize = COUNT + 1;
const POST_MARKS: usize = 6;
const POST_SLICES: usize = POST_MARKS + 1;

#[derive(Clone, Copy)]
#[repr(u32)]
pub(super) enum PostMark {
    Radiance,
    Bloom,
    GlassSmoke,
    Classifier,
    Base,
    Overlay,
}

// Validate the subdivision against its enclosing interval in device ticks.
// A missing or out-of-order mark cannot be reported as a real GPU cost.
fn post_intervals(
    start: u64,
    marks: [u64; POST_MARKS],
    end: u64,
    mask: u64,
    scale: f64,
) -> Option<[f64; POST_SLICES]> {
    let points = [
        start, marks[0], marks[1], marks[2], marks[3], marks[4], marks[5], end,
    ];
    let ticks: [u64; POST_SLICES] =
        std::array::from_fn(|i| points[i + 1].wrapping_sub(points[i]) & mask);
    let total = end.wrapping_sub(start) & mask;
    (ticks.iter().map(|x| u128::from(*x)).sum::<u128>() == u128::from(total))
        .then(|| ticks.map(|x| x as f64 * scale))
}

fn intervals(values: [u64; QUERIES], mask: u64, scale: f64) -> [f64; COUNT] {
    std::array::from_fn(|i| ((values[i + 1].wrapping_sub(values[i])) & mask) as f64 * scale)
}

// Preserve the stable API and logs used by the GLB viewer and existing profiles.
fn aggregate(
    [
        prepare,
        sun,
        local,
        planar,
        scene,
        path_filter,
        compose,
        history,
    ]: [f64; COUNT],
) -> [f64; 4] {
    [
        prepare + sun,
        local,
        planar + scene + path_filter,
        compose + history,
    ]
}

pub(super) struct GpuTimer {
    device: ash::Device,
    pool: vk::QueryPool,
    mask: u64,
    milliseconds: f64,
    frames: u32,
    totals: [f64; COUNT],
    post_detail: bool,
    post_valid: u32,
    post_totals: [f64; POST_SLICES],
    sample: Option<[f64; 4]>,
    audit: Option<FrameAudit>,
}

impl GpuTimer {
    pub(super) fn new(
        device: &ash::Device,
        instance: &ash::Instance,
        physical: vk::PhysicalDevice,
        family: u32,
    ) -> Result<Option<Self>, Error> {
        let audit = std::env::var("PLUSD_GPU_FRAME_AUDIT").as_deref() == Ok("1");
        if audit && std::env::var_os("PLUSD_GPU_TIMINGS").is_none() {
            return Err(Error::Unsupported(
                "GPU frame audit requires PLUSD_GPU_TIMINGS",
            ));
        }
        if std::env::var_os("PLUSD_GPU_TIMINGS").is_none() {
            return Ok(None);
        }
        let bits = unsafe { instance.get_physical_device_queue_family_properties(physical) }
            [family as usize]
            .timestamp_valid_bits;
        if bits == 0 {
            if audit {
                return Err(Error::Unsupported(
                    "GPU frame audit requires timestamp support",
                ));
            }
            return Ok(None);
        }
        let props = unsafe { instance.get_physical_device_properties(physical) };
        let post_detail = std::env::var("PLUSD_GPU_POST_SLICES").as_deref() == Ok("1");
        let count = QUERIES + if post_detail { POST_MARKS } else { 0 };
        let pool = unsafe {
            device.create_query_pool(
                &vk::QueryPoolCreateInfo::default()
                    .query_type(vk::QueryType::TIMESTAMP)
                    .query_count(count as u32),
                None,
            )
        }
        .map_err(Error::Vulkan)?;
        Ok(Some(Self {
            device: device.clone(),
            pool,
            mask: u64::MAX >> (64 - bits),
            milliseconds: f64::from(props.limits.timestamp_period) * 1e-6,
            frames: 0,
            totals: [0.0; COUNT],
            post_detail,
            post_valid: 0,
            post_totals: [0.0; POST_SLICES],
            sample: None,
            audit: audit.then(FrameAudit::new),
        }))
    }
    pub(super) fn begin(&self, cmd: vk::CommandBuffer) {
        self.mark(cmd, 0);
    }

    pub(super) fn end(&self, cmd: vk::CommandBuffer, pass: Pass) {
        self.mark(cmd, pass as u32 + 1);
    }

    fn post_mark(&self, cmd: vk::CommandBuffer, mark: PostMark) {
        if self.post_detail {
            self.mark(cmd, QUERIES as u32 + mark as u32);
        }
    }

    fn query_count(&self) -> usize {
        QUERIES + if self.post_detail { POST_MARKS } else { 0 }
    }

    fn mark(&self, cmd: vk::CommandBuffer, i: u32) {
        // SAFETY: begin follows the frame fence. Each pass has a unique slot
        // in the pool, including empty stages in the fixed recording order.
        unsafe {
            if i == 0 {
                self.device
                    .cmd_reset_query_pool(cmd, self.pool, 0, self.query_count() as u32);
            }
            self.device.cmd_write_timestamp(
                cmd,
                vk::PipelineStageFlags::BOTTOM_OF_PIPE,
                self.pool,
                i,
            );
        }
    }
    pub(super) fn take_sample(&mut self) -> Option<[f64; 3]> {
        self.take_detailed_sample()
            .map(|[directional, local, scene, compose]| [directional + local, scene, compose])
    }

    pub(super) fn take_detailed_sample(&mut self) -> Option<[f64; 4]> {
        self.sample.take()
    }

    pub(super) fn audit_discontinuity(&mut self, pending: bool) {
        if let Some(audit) = &mut self.audit {
            audit.discontinuity(pending);
        }
    }

    pub(super) fn read(&mut self) -> Result<(), Error> {
        let mut values = [0u64; QUERIES + POST_MARKS];
        unsafe {
            self.device.get_query_pool_results(
                self.pool,
                0,
                &mut values[..self.query_count()],
                vk::QueryResultFlags::TYPE_64,
            )
        }
        .map_err(Error::Vulkan)?;
        self.frames += 1;
        let base = std::array::from_fn(|i| values[i]);
        let times = intervals(base, self.mask, self.milliseconds);
        let slices = if self.post_detail {
            post_intervals(
                values[Pass::PathFilter as usize + 1],
                std::array::from_fn(|i| values[QUERIES + i]),
                values[Pass::Compose as usize + 1],
                self.mask,
                self.milliseconds,
            )
        } else {
            None
        };
        if let Some(slices) = slices {
            self.post_valid += 1;
            for (sum, elapsed) in self.post_totals.iter_mut().zip(slices) {
                *sum += elapsed;
            }
        }
        if let Some(audit) = &mut self.audit {
            audit.push(base, self.mask, times, slices);
        }
        self.sample = Some(aggregate(times));
        for (sum, elapsed) in self.totals.iter_mut().zip(times) {
            *sum += elapsed;
        }
        if self.frames == 60 {
            let means = self.totals.map(|x| x / 60.0);
            let [directional, local, scene, compose] = aggregate(means);
            let shadow = directional + local;
            eprintln!(
                "GPU · media de 60 cuadros · sombras {shadow:.2} ms · escena {scene:.2} ms · composición e historial {compose:.2} ms · mapa local {local:.2} ms"
            );
            let [
                prepare,
                sun,
                spot,
                planar,
                geometry,
                path_filter,
                post,
                history,
            ] = means;
            let main = geometry + path_filter;
            eprintln!(
                "PlusD passes_ms prepare={prepare:.4} sun={sun:.4} spot={spot:.4} planar={planar:.4} scene={main:.4} compose={post:.4} history={history:.4} scene_geometry={geometry:.4} path_filter={path_filter:.4}"
            );
            if self.post_detail {
                if self.post_valid > 0 {
                    let [
                        radiance,
                        bloom,
                        glass_smoke,
                        classifier,
                        base,
                        overlays,
                        upscale,
                    ] = self.post_totals.map(|x| x / f64::from(self.post_valid));
                    let valid = self.post_valid;
                    eprintln!(
                        "PlusD post_slices_ms valid={valid}/60 radiance={radiance:.4} bloom={bloom:.4} glass_smoke={glass_smoke:.4} classifier={classifier:.4} base={base:.4} overlays={overlays:.4} upscale={upscale:.4}"
                    );
                } else {
                    eprintln!("PlusD post_slices_ms valid=0/60");
                }
                self.post_valid = 0;
                self.post_totals = [0.0; POST_SLICES];
            }
            self.frames = 0;
            self.totals = [0.0; COUNT];
        }
        Ok(())
    }
}
impl<W> super::Present<W> {
    pub(super) fn post_timestamp(
        &self,
        command: vk::CommandBuffer,
        camera: Option<&super::CameraData>,
        mark: PostMark,
    ) {
        if camera.is_some()
            && self.terrain.is_some()
            && let Some(timer) = &self.timer
        {
            timer.post_mark(command, mark);
        }
    }

    /// Wall time spent in frame-fence waits since the previous read.
    /// Enabled only by PLUSD_FRAME_PACING. Recreating the swapchain resets it.
    pub fn take_frame_fence_wait(&mut self) -> std::time::Duration {
        self.sync.take_wait()
    }
}

impl Drop for GpuTimer {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_query_pool(self.pool, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn post_slices_conserve_parent_across_wrap_and_reject_wrong_order() {
        assert_eq!(
            post_intervals(250, [252, 254, 2, 4, 5, 5], 6, 255, 0.25),
            Some([0.5, 0.5, 1., 0.5, 0.25, 0., 0.25])
        );
        assert_eq!(
            post_intervals(10, [15, 13, 19, 21, 23, 24], 25, 255, 1.),
            None
        );
        assert_eq!(
            post_intervals(10, [10, 10, 10, 10, 10, 10], 10, 255, 1.),
            Some([0.; 7])
        );
    }

    #[test]
    fn wraps_valid_bits_and_counts_each_interval_once() {
        let split = intervals([250, 254, 2, 2, 10, 26, 30, 34, 38], 255, 0.25);
        assert_eq!(split, [1., 1., 0., 2., 4., 1., 1., 1.]);
        assert_eq!(aggregate(split), [2., 0., 7., 2.]);
        assert_eq!(
            split.iter().sum::<f64>(),
            aggregate(split).iter().sum::<f64>()
        );
    }
}
