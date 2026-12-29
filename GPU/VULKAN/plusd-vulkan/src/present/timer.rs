//! GPU timestamp queries owned by the presentation device.
use crate::core::Error;
use ash::vk;

pub(super) struct GpuTimer {
    device: ash::Device,
    pool: vk::QueryPool,
    mask: u64,
    milliseconds: f64,
    frames: u32,
    totals: [f64; 4],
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
                    .query_count(5),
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
            totals: [0.0; 4],
            sample: None,
        }))
    }
    pub(super) fn mark(&self, cmd: vk::CommandBuffer, i: u32) {
        unsafe {
            if i == 0 {
                self.device.cmd_reset_query_pool(cmd, self.pool, 0, 5);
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
        let mut values = [0u64; 5];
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
        let times = std::array::from_fn(|i| {
            ((values[i + 1].wrapping_sub(values[i])) & self.mask) as f64 * self.milliseconds
        });
        self.sample = Some(times);
        for (sum, elapsed) in self.totals.iter_mut().zip(times) {
            *sum += elapsed;
        }
        if self.frames == 60 {
            let [directional, local, scene, compose] = self.totals.map(|x| x / 60.0);
            let shadow = directional + local;
            eprintln!(
                "GPU · media de 60 cuadros · sombras {shadow:.2} ms · escena {scene:.2} ms · composición e historial {compose:.2} ms · mapa local {local:.2} ms"
            );
            self.frames = 0;
            self.totals = [0.0; 4];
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
