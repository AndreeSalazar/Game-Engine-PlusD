//! Current-frame composition shading-rate pilot. Color/normal/depth
//! remain native; one rate tile is generated from every native guide pixel.
use super::{CameraData, Error, FrameImage, MemoryInfo, Pipeline, Present};
use ash::vk;
use std::cell::Cell;
pub(super) fn requested() -> bool {
    std::env::var("PLUSD_PIXEL_VRS").as_deref() == Ok("1")
        && std::env::var("PLUSD_VRS_PLANAR")
            .unwrap_or_default()
            .is_empty()
        && std::env::var_os("PLUSD_VK_ENTRADA_FIJA").is_some()
        && std::env::var("PLUSD_VK_FRAMES")
            .ok()
            .and_then(|v| v.parse::<u32>().ok())
            .is_some_and(|v| (1..=361).contains(&v))
        && (std::env::var_os("PLUSD_VK_VALIDATION").is_some()
            || std::env::var("PLUSD_UNCAPPED_EXAM").as_deref() == Ok("profile"))
}
fn camera_stable(a: &CameraData, b: &CameraData) -> bool {
    let distance = (0..3).map(|i| (a[0][i] - b[0][i]).powi(2)).sum::<f32>();
    let direction = (0..3).map(|i| a[3][i] * b[3][i]).sum::<f32>();
    distance <= 0.01 && direction >= 0.999
}
pub(super) struct PixelRate {
    compose: Pipeline,
    classifier: Pipeline,
    image: FrameImage,
    extent: vk::Extent2D,
    count: Cell<u64>,
    active: Cell<bool>,
    last_camera: Cell<Option<CameraData>>,
}
impl PixelRate {
    pub(super) fn new(
        device: &ash::Device,
        memory: MemoryInfo,
        format: vk::Format,
        native: vk::Extent2D,
        views: &[vk::ImageView],
        probe: &crate::memory::Buffer,
    ) -> Result<Self, Error> {
        let extent = vk::Extent2D {
            width: native.width.div_ceil(16),
            height: native.height.div_ceil(16),
        };
        let image = FrameImage::new_rate_color(device, memory, extent)?;
        let classifier = Pipeline::new_pixel_rate(device, &[views[0], views[1]])?;
        let compose = Pipeline::new_composition_region(device, format, views, probe)?;
        eprintln!(
            "PIXEL_VRS ready mask={}x{} tile=16x16 rate=1x1/2x2",
            extent.width, extent.height
        );
        Ok(Self {
            compose,
            classifier,
            image,
            extent,
            count: Cell::new(0),
            active: Cell::new(false),
            last_camera: Cell::new(None),
        })
    }
}
impl Drop for PixelRate {
    fn drop(&mut self) {
        eprintln!("PIXEL_VRS recorded_frames={}", self.count.get());
    }
}
impl<W> Present<W> {
    pub(super) fn classify_pixel_rates(
        &self,
        cmd: vk::CommandBuffer,
        camera: Option<&CameraData>,
        attachment: vk::RenderingAttachmentInfo<'_>,
        info: vk::RenderingInfo<'_>,
    ) -> bool {
        let Some(t) = self.terrain.as_ref() else {
            return false;
        };
        let Some(rate) = t.frame.pixel_rate.as_ref() else {
            return false;
        };
        rate.active.set(false);
        let Some(cam) = camera else {
            return false;
        };
        let stable = rate
            .last_camera
            .replace(Some(*cam))
            .is_some_and(|old| camera_stable(&old, cam));
        // Rain/ground fog, night effects and diagnostic/RT paths are not
        // certified for coarse composition. No history/bad mask is reused.
        if !stable
            || self.material_view != 0
            || self.night_vision_amount != 0.
            || self.compose_profile != 0
            || self.compose_coverage != 0
            || self.show_scene_motion != 0
            || self.daylight[0] == 0
            || self.daylight[0] & 0x8400_0000 != 0
            || (self.daylight[0] >> 27) & 7 != 0
            || t._ray_geometry.is_some()
            || t.world_light.as_ref().is_some_and(|l| l.rays.is_some())
        {
            return false;
        }
        rate.image.rate_color_begin(cmd);
        let color = [attachment
            .image_view(rate.image.view)
            .load_op(vk::AttachmentLoadOp::CLEAR)
            .clear_value(vk::ClearValue {
                color: vk::ClearColorValue { uint32: [0; 4] },
            })];
        let info = info
            .render_area(vk::Rect2D::default().extent(rate.extent))
            .color_attachments(&color);
        // SAFETY: rate image is R8_UINT color target, native guides already in shader-read layout.
        unsafe {
            self.device.cmd_begin_rendering(cmd, &info);
        }
        rate.classifier.draw(
            cmd,
            rate.extent,
            &self.actor_walk,
            &[0.; 27],
            &self.daylight,
            None,
        );
        unsafe {
            self.device.cmd_end_rendering(cmd);
        }
        rate.image.rate_color_ready(cmd);
        rate.active.set(true);
        rate.count.set(rate.count.get().saturating_add(1));
        true
    }
    #[expect(clippy::too_many_arguments, reason = "existing explicit pass bindings")]
    pub(super) fn record_composition_base(
        &self,
        cmd: vk::CommandBuffer,
        attachment: vk::RenderingAttachmentInfo<'_>,
        info: vk::RenderingInfo<'_>,
        extent: vk::Extent2D,
        packet: &[f32; 27],
        daylight: &[u32; 5],
        use_rate: bool,
    ) {
        let native = self
            .terrain
            .as_ref()
            .map_or(&self.pipeline, |t| &t.frame.compose);
        if let Some(rate) = self
            .terrain
            .as_ref()
            .and_then(|t| t.frame.pixel_rate.as_ref())
            .filter(|_| use_rate)
        {
            let mut fsr = vk::RenderingFragmentShadingRateAttachmentInfoKHR::default()
                .image_view(rate.image.view)
                .image_layout(vk::ImageLayout::FRAGMENT_SHADING_RATE_ATTACHMENT_OPTIMAL_KHR)
                .shading_rate_attachment_texel_size(vk::Extent2D {
                    width: 16,
                    height: 16,
                });
            let region = info.push_next(&mut fsr);
            // SAFETY: only the pipeline created for the rate attachment uses this rendering instance.
            unsafe {
                self.device.cmd_begin_rendering(cmd, &region);
            }
            rate.compose
                .draw(cmd, extent, &self.actor_walk, packet, daylight, None);
            unsafe {
                self.device.cmd_end_rendering(cmd);
            }
            // End the rate attachment before native transparent/UI-related overlays.
            let b = [vk::MemoryBarrier2::default()
                .src_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
                .src_access_mask(vk::AccessFlags2::COLOR_ATTACHMENT_WRITE)
                .dst_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
                .dst_access_mask(
                    vk::AccessFlags2::COLOR_ATTACHMENT_READ
                        | vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
                )];
            let colors = [attachment.load_op(vk::AttachmentLoadOp::LOAD)];
            let native_info = info.color_attachments(&colors);
            unsafe {
                self.device
                    .cmd_pipeline_barrier2(cmd, &vk::DependencyInfo::default().memory_barriers(&b));
                self.device.cmd_begin_rendering(cmd, &native_info);
            }
        } else {
            unsafe {
                self.device.cmd_begin_rendering(cmd, &info);
            }
            native.draw(cmd, extent, &self.actor_walk, packet, daylight, None);
        }
    }
    pub(super) fn report_pixel_rates(&self) {
        if std::env::var("PLUSD_PIXEL_VRS_QA").as_deref() != Ok("1")
            || std::env::var_os("PLUSD_VK_VALIDATION").is_none()
        {
            return;
        }
        let Some(t) = self.terrain.as_ref() else {
            return;
        };
        let Some(rate) = t.frame.pixel_rate.as_ref().filter(|r| r.active.get()) else {
            return;
        };
        match rate
            .image
            .read_rate_counts(t.memory, &self.pool, self.queue, rate.extent)
        {
            Ok([full, coarse, unknown]) => {
                eprintln!("PIXEL_VRS QA final full={full} coarse={coarse} unknown={unknown}")
            }
            Err(e) => eprintln!("PIXEL_VRS QA unavailable: {e}"),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fast_camera_revokes() {
        let a = [[0., 0., 0., 0.], [0.; 4], [0.; 4], [0., 0., 1., 0.]];
        let mut b = a;
        assert!(camera_stable(&a, &b));
        b[0][0] = 1.;
        assert!(!camera_stable(&a, &b));
        b = a;
        b[3] = [1., 0., 0., 0.];
        assert!(!camera_stable(&a, &b));
    }
}
