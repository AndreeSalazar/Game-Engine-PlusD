//! GPU timestamp queries owned by the presentation device.
use super::graph::{COUNT, Pass};
use crate::core::Error;
use ash::vk;

const QUERIES: usize = COUNT + 1;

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
    sample: Option<[f64; 4]>,
}

impl GpuTimer {
    pub(super) fn new(
        device: &ash::Device,
        instance: &ash::Instance,
        physical: vk::PhysicalDevice,
        family: u32,
    ) -> Result<Option<Self>, Error> {
        if std::env::var_os("PLUSD_GPU_TIMINGS").is_none() {
            return Ok(None);
        }
        let bits = unsafe { instance.get_physical_device_queue_family_properties(physical) }
            [family as usize]
            .timestamp_valid_bits;
        if bits == 0 {
            return Ok(None);
        }
        let props = unsafe { instance.get_physical_device_properties(physical) };
        let pool = unsafe {
            device.create_query_pool(
                &vk::QueryPoolCreateInfo::default()
                    .query_type(vk::QueryType::TIMESTAMP)
                    .query_count(QUERIES as u32),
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
            sample: None,
        }))
    }
    pub(super) fn begin(&self, cmd: vk::CommandBuffer) {
        self.mark(cmd, 0);
    }

    pub(super) fn end(&self, cmd: vk::CommandBuffer, pass: Pass) {
        self.mark(cmd, pass as u32 + 1);
    }

    fn mark(&self, cmd: vk::CommandBuffer, i: u32) {
        // SAFETY: begin follows the frame fence. Each pass has a unique slot
        // in the pool, including empty stages in the fixed recording order.
        unsafe {
            if i == 0 {
                self.device
                    .cmd_reset_query_pool(cmd, self.pool, 0, QUERIES as u32);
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

    pub(super) fn read(&mut self) -> Result<(), Error> {
        let mut values = [0u64; QUERIES];
        unsafe {
            self.device.get_query_pool_results(
                self.pool,
                0,
                &mut values,
                vk::QueryResultFlags::TYPE_64,
            )
        }
        .map_err(Error::Vulkan)?;
        self.frames += 1;
        let times = intervals(values, self.mask, self.milliseconds);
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
            self.frames = 0;
            self.totals = [0.0; COUNT];
        }
        Ok(())
    }
}
impl<W> super::Present<W> {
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
