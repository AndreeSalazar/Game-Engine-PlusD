//! Optional CINE path signal images. The normal frame allocates none of these.
use super::{FrameImage, HDR, MemoryInfo, Pipeline};
use crate::{Error, memory::Buffer};
use ash::vk;

pub(super) struct PathFrame {
    pass: [Pipeline; 3],
    pub(super) raw: FrameImage,
    ping: [FrameImage; 2],
}
impl PathFrame {
    pub(super) fn new(
        device: &ash::Device,
        memory: MemoryInfo,
        extent: vk::Extent2D,
        views: [vk::ImageView; 10],
        probe: &Buffer,
    ) -> Result<Self, Error> {
        let raw = FrameImage::new(device, memory, extent, HDR)?;
        let ping = [
            FrameImage::new(device, memory, extent, HDR)?,
            FrameImage::new(device, memory, extent, HDR)?,
        ];
        let make = |source| {
            let mut inputs = views.to_vec();
            inputs.extend([source, views[0]]);
            Pipeline::new_cine_filter_pass(device, HDR, &inputs, probe)
        };
        let pass = [make(raw.view)?, make(ping[0].view)?, make(ping[1].view)?];
        eprintln!(
            "CINE_PATH_FRAME ready {}x{} three RGBA16F images",
            extent.width, extent.height
        );
        Ok(Self { pass, raw, ping })
    }
    pub(super) fn compose_views(&self) -> [vk::ImageView; 2] {
        [self.ping[0].view, self.raw.view]
    }

    pub(super) fn record(
        &self,
        device: &ash::Device,
        command: vk::CommandBuffer,
        extent: vk::Extent2D,
        attachment: vk::RenderingAttachmentInfo<'_>,
        info: vk::RenderingInfo<'_>,
    ) {
        self.raw.color_transition(command, true);
        for (i, stride) in [1., 2., 4.].into_iter().enumerate() {
            if i == 2 {
                // SAFETY: pass 2 finished its read of ping[0]; the next pass
                // discards and overwrites it, so order the WAR explicitly.
                unsafe {
                    device.cmd_pipeline_barrier2(
                        command,
                        &vk::DependencyInfo::default().memory_barriers(&[
                            vk::MemoryBarrier2::default()
                                .src_stage_mask(vk::PipelineStageFlags2::FRAGMENT_SHADER)
                                .src_access_mask(vk::AccessFlags2::SHADER_SAMPLED_READ)
                                .dst_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
                                .dst_access_mask(vk::AccessFlags2::COLOR_ATTACHMENT_WRITE),
                        ]),
                    );
                }
            }
            let target = &self.ping[i % 2];
            target.color_transition(command, false);
            let colors = [attachment
                .image_view(target.view)
                .load_op(vk::AttachmentLoadOp::DONT_CARE)];
            let render = info.color_attachments(&colors);
            let mut packet = [0.; 27];
            packet[5] = stride;
            // SAFETY: source and destination never alias; all views have HDR format.
            unsafe {
                device.cmd_begin_rendering(command, &render);
            }
            self.pass[i].draw(command, extent, &[0.; 7], &packet, &[0; 5], None);
            unsafe {
                device.cmd_end_rendering(command);
            }
            target.color_transition(command, true);
        }
    }
}
