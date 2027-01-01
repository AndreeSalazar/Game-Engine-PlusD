//! Bounded spatial output laboratory. Low-resolution scene resources stay
//! together; native swapchain/readback remain unchanged.
use super::{Error, FrameImage, MemoryInfo, Pipeline, Present};
use ash::vk;
use std::cell::Cell;

pub(super) fn supported(
    instance: &ash::Instance,
    physical: vk::PhysicalDevice,
    format: vk::Format,
) -> bool {
    // SAFETY: this is a capability query on the live physical device.
    let f = unsafe { instance.get_physical_device_format_properties(physical, format) }
        .optimal_tiling_features;
    f.contains(vk::FormatFeatureFlags::COLOR_ATTACHMENT | vk::FormatFeatureFlags::SAMPLED_IMAGE)
}
// Actual software RT is admitted only under a separate bounded QA flag;
// request() retains the explicit fixed-input/validation/profile guards.
pub(super) fn ray_compatible(has_ray_geometry: bool) -> bool {
    !has_ray_geometry || std::env::var("PLUSD_RVS_RT_SCALE_QA").as_deref() == Ok("1")
}
fn dimensions(output: vk::Extent2D, n: u32, d: u32) -> Option<vk::Extent2D> {
    if d == 0
        || n == 0
        || n >= d
        || !output.width.is_multiple_of(d)
        || !output.height.is_multiple_of(d)
        || output.width > 4096
        || output.height > 2160
    {
        return None;
    }
    let width = output.width / d * n;
    let height = output.height / d * n;
    (width >= 640 && height >= 360).then_some(vk::Extent2D { width, height })
}
pub(super) fn request(output: vk::Extent2D, compatible: bool) -> Option<vk::Extent2D> {
    let mode = std::env::var("PLUSD_RVS_OUTPUT_SCALE").ok()?;
    let ratio = match mode.as_str() {
        "5/6" => (5, 6),
        "3/4" => (3, 4),
        "2/3" => (2, 3),
        "1/2" => (1, 2),
        _ => return None,
    };
    let bounded = std::env::var_os("PLUSD_VK_ENTRADA_FIJA").is_some()
        && std::env::var("PLUSD_VK_FRAMES")
            .ok()
            .and_then(|v| v.parse::<u32>().ok())
            .is_some_and(|v| (1..=361).contains(&v))
        && (std::env::var_os("PLUSD_VK_VALIDATION").is_some()
            || std::env::var("PLUSD_UNCAPPED_EXAM").as_deref() == Ok("profile"));
    if !bounded || !compatible {
        eprintln!("RVS_SCALE fallback: requires bounded compatible raster QA");
        return None;
    }
    dimensions(output, ratio.0, ratio.1)
}
pub(super) struct OutputScale {
    // Drop pipeline before source views. The geometry view belongs to SceneFrame.
    pipeline: Pipeline,
    pub(super) color: FrameImage,
    pub(super) inner: vk::Extent2D,
    outer: vk::Extent2D,
    count: Cell<u64>,
}
impl OutputScale {
    pub(super) fn new(
        device: &ash::Device,
        memory: MemoryInfo,
        format: vk::Format,
        inner: vk::Extent2D,
        outer: vk::Extent2D,
        geometry: vk::ImageView,
    ) -> Result<Self, Error> {
        let color = FrameImage::new(device, memory, inner, format)?;
        let pipeline = Pipeline::new_spatial_upscale(device, format, &[color.view, geometry])?;
        eprintln!(
            "RVS_SCALE ready internal={}x{} output={}x{}",
            inner.width, inner.height, outer.width, outer.height
        );
        Ok(Self {
            pipeline,
            color,
            inner,
            outer,
            count: Cell::new(0),
        })
    }
}
impl Drop for OutputScale {
    fn drop(&mut self) {
        eprintln!("RVS_SCALE recorded_frames={}", self.count.get());
    }
}
impl<W> Present<W> {
    /// Declare potential streamed ray geometry before creating frame resources.
    pub fn configure_output_rt_possible(&mut self, possible: bool) {
        self.scale_rt_possible = possible;
    }

    pub(super) fn finish_spatial_scale(
        &self,
        command: vk::CommandBuffer,
        output: vk::RenderingInfo<'_>,
    ) {
        let Some(scale) = self
            .terrain
            .as_ref()
            .and_then(|t| t.frame.output_scale.as_ref())
        else {
            return;
        };
        scale.color.color_transition(command, true);
        // SAFETY: output is the acquired swapchain attachment; low-resolution
        // color and geometry are live sampled inputs, before history copies.
        unsafe {
            self.device.cmd_begin_rendering(command, &output);
        }
        scale.pipeline.draw(
            command,
            scale.outer,
            &self.actor_walk,
            &[0.; 27],
            &self.daylight,
            None,
        );
        unsafe {
            self.device.cmd_end_rendering(command);
        }
        scale.count.set(scale.count.get().saturating_add(1));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scales_preserve_aspect_and_fail_closed() {
        let a = vk::Extent2D {
            width: 1920,
            height: 1080,
        };
        assert_eq!(
            dimensions(a, 5, 6),
            Some(vk::Extent2D {
                width: 1600,
                height: 900
            })
        );
        assert_eq!(
            dimensions(
                vk::Extent2D {
                    width: 3840,
                    height: 2160
                },
                1,
                2
            ),
            Some(a)
        );
        assert_eq!(
            dimensions(
                vk::Extent2D {
                    width: 1921,
                    height: 1080
                },
                5,
                6
            ),
            None
        );
        assert_eq!(
            dimensions(a, 2, 3),
            Some(vk::Extent2D {
                width: 1280,
                height: 720
            })
        );
        assert_eq!(
            dimensions(a, 3, 4),
            Some(vk::Extent2D {
                width: 1440,
                height: 810
            })
        );
        assert_eq!(dimensions(a, 1, 0), None);
        assert_eq!(dimensions(a, 1, 1), None);
    }
}
