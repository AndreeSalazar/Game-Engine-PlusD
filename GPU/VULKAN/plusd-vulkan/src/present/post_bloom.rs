//! Optional coastal raster halo prefilter. Uses existing empty cache bindings
//! only; no extra shader descriptor layout, no history reuse, no new pool.
use super::{Error, FrameImage, MemoryInfo, Pipeline, Present};
use ash::vk;
// Weighted source RGB is bounded by 1/min(luma coefficient), alpha <= 1.
const FORMAT: vk::Format = vk::Format::R16G16B16A16_SFLOAT;
const FLAG: u32 = 0x4000_0000;
pub(super) fn linear_supported(instance: &ash::Instance, physical: vk::PhysicalDevice) -> bool {
    if std::env::var("PLUSD_POST_BLOOM_LOD").as_deref() != Ok("1") {
        return false;
    }
    // SAFETY: physical device belongs to the live instance; this is a query.
    let features = unsafe { instance.get_physical_device_format_properties(physical, FORMAT) }
        .optimal_tiling_features;
    let supported = features.contains(
        vk::FormatFeatureFlags::COLOR_ATTACHMENT
            | vk::FormatFeatureFlags::SAMPLED_IMAGE
            | vk::FormatFeatureFlags::SAMPLED_IMAGE_FILTER_LINEAR,
    );
    if !supported {
        eprintln!("POST_BLOOM fallback: RGBA16F linear filter unsupported");
    }
    supported
}
struct Level {
    pipeline: Pipeline,
    image: FrameImage,
    extent: vk::Extent2D,
    view: f32,
}
impl Level {
    fn new(
        device: &ash::Device,
        memory: MemoryInfo,
        extent: vk::Extent2D,
        inputs: &[vk::ImageView],
        probe: &crate::memory::Buffer,
        view: f32,
    ) -> Result<Self, Error> {
        let image = FrameImage::new(device, memory, extent, FORMAT)?;
        let pipeline = Pipeline::new_bloom_prefilter(device, FORMAT, inputs, probe)?;
        Ok(Self {
            pipeline,
            image,
            extent,
            view,
        })
    }
    fn record<W>(
        &self,
        present: &Present<W>,
        cmd: vk::CommandBuffer,
        attachment: vk::RenderingAttachmentInfo<'_>,
        info: vk::RenderingInfo<'_>,
        packet: &[f32; 27],
    ) {
        let mut params = *packet;
        params[5] = self.view;
        self.image.color_transition(cmd, false);
        let target = [attachment
            .image_view(self.image.view)
            .load_op(vk::AttachmentLoadOp::CLEAR)
            .clear_value(vk::ClearValue {
                color: vk::ClearColorValue { float32: [0.; 4] },
            })];
        let info = info.color_attachments(&target).render_area(vk::Rect2D {
            offset: vk::Offset2D { x: 0, y: 0 },
            extent: self.extent,
        });
        // SAFETY: frame fence protects these live per-frame images; rendering
        // rectangle matches the image and its sampled-read barrier follows end.
        unsafe {
            present.device.cmd_begin_rendering(cmd, &info);
        }
        self.pipeline.draw(
            cmd,
            self.extent,
            &present.actor_walk,
            &params,
            &present.daylight,
            None,
        );
        unsafe {
            present.device.cmd_end_rendering(cmd);
        }
        self.image.color_transition(cmd, true);
    }
}
pub(super) struct Pyramid {
    // Destroy quarter pipeline before the half source it references.
    quarter: Option<Level>,
    half: Level,
    recorded: std::cell::Cell<u64>,
}
impl Drop for Pyramid {
    fn drop(&mut self) {
        eprintln!("POST_BLOOM recorded_frames={}", self.recorded.get());
    }
}
fn reduced(extent: vk::Extent2D) -> vk::Extent2D {
    vk::Extent2D {
        width: extent.width.div_ceil(2),
        height: extent.height.div_ceil(2),
    }
}
impl Pyramid {
    pub(super) fn new(
        device: &ash::Device,
        memory: MemoryInfo,
        extent: vk::Extent2D,
        views: [vk::ImageView; 10],
        probe: &crate::memory::Buffer,
    ) -> Result<Self, Error> {
        let half_extent = reduced(extent);
        let quarter_extent = reduced(half_extent);
        let diagnostic = std::env::var("PLUSD_POST_BLOOM_QA_QUARTER").as_deref() == Ok("1");
        if diagnostic
            && !(std::env::var_os("PLUSD_VK_VALIDATION").is_some()
                && std::env::var_os("PLUSD_VK_ENTRADA_FIJA").is_some()
                && std::env::var("PLUSD_VK_FRAMES")
                    .ok()
                    .and_then(|v| v.parse::<u32>().ok())
                    .is_some_and(|v| (1..=120).contains(&v))
                && std::env::var_os("PLUSD_UNCAPPED_EXAM").is_none())
        {
            return Err(Error::Unsupported(
                "quarter diagnostic requires bounded validation",
            ));
        }
        let quarter = extent.height > 2160 || diagnostic;
        let bytes = |e: vk::Extent2D| u64::from(e.width) * u64::from(e.height) * 8;
        let payload = bytes(half_extent) + if quarter { bytes(quarter_extent) } else { 0 };
        if payload > 64 * 1024 * 1024 {
            return Err(Error::Unsupported("post bloom payload cap"));
        }
        let mut inputs = views.to_vec();
        inputs.extend([views[0], views[0]]);
        let half = Level::new(device, memory, half_extent, &inputs, probe, 49.)?;
        inputs[10] = half.image.view;
        let quarter = quarter
            .then(|| Level::new(device, memory, quarter_extent, &inputs, probe, 50.))
            .transpose()?;
        eprintln!(
            "POST_BLOOM ready half={}x{} quarter={} payload_bytes={payload}",
            half_extent.width,
            half_extent.height,
            quarter.is_some()
        );
        Ok(Self {
            quarter,
            half,
            recorded: std::cell::Cell::new(0),
        })
    }
    pub(super) fn half_view(&self) -> vk::ImageView {
        self.half.image.view
    }
    pub(super) fn quarter_or_half_view(&self) -> vk::ImageView {
        self.quarter
            .as_ref()
            .map_or(self.half_view(), |q| q.image.view)
    }
}
impl<W> Present<W> {
    pub(super) fn prepare_post_bloom(
        &self,
        cmd: vk::CommandBuffer,
        attachment: vk::RenderingAttachmentInfo<'_>,
        info: vk::RenderingInfo<'_>,
        packet: &[f32; 27],
    ) -> [u32; 5] {
        let mut lighting = self.daylight;
        let Some(pyramid) = self.terrain.as_ref().and_then(|t| t.frame.bloom.as_ref()) else {
            return lighting;
        };
        if self.material_view != 0
            || self.night_vision_amount != 0.
            || self.compose_profile != 0
            || self.compose_coverage != 0
            || self.show_scene_motion != 0
            || lighting[0] == 0
            || lighting[0] & 0x0400_0000 != 0
        {
            return lighting;
        }
        pyramid.half.record(self, cmd, attachment, info, packet);
        pyramid
            .recorded
            .set(pyramid.recorded.get().saturating_add(1));
        if let Some(quarter) = &pyramid.quarter {
            quarter.record(self, cmd, attachment, info, packet);
        }
        // This flag is only on the final composition push data. Never set on
        // terrain, refractive materials or the source pass.
        lighting[0] |= FLAG;
        lighting
    }
}
#[cfg(test)]
mod tests {
    use super::reduced;
    use ash::vk;
    #[test]
    fn odd_extents_round_up() {
        assert_eq!(
            reduced(vk::Extent2D {
                width: 1921,
                height: 1081
            }),
            vk::Extent2D {
                width: 961,
                height: 541
            }
        );
    }
}
