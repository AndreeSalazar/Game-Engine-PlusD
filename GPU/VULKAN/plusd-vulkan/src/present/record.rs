//! Swapchain image transitions, command recording and optional readback.
use super::{CameraData, Error, Present};
use ash::vk;

impl<W> Present<W> {
    pub(super) fn record(
        &mut self,
        command: vk::CommandBuffer,
        image: u32,
        color: [f32; 4],
        _camera: Option<CameraData>,
        _clear_only: bool,
    ) -> Result<(), Error> {
        let view = self.swapchain.view(image);
        let range = vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .base_mip_level(0)
            .level_count(1)
            .base_array_layer(0)
            .layer_count(1);
        // SAFETY: el command buffer está grabando; la imagen y su vista salieron
        // de la swapchain actual y el layout de partida es `UNDEFINED` porque la
        // imagen se adquirió en este cuadro.
        unsafe {
            let to_color = [vk::ImageMemoryBarrier2::default()
                .old_layout(vk::ImageLayout::UNDEFINED)
                .new_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .image(self.swapchain.image(image))
                .subresource_range(range)
                // Match the acquisition wait stage so the transition also follows the wait.
                .src_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
                .dst_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
                .dst_access_mask(vk::AccessFlags2::COLOR_ATTACHMENT_WRITE)];
            self.device.cmd_pipeline_barrier2(
                command,
                &vk::DependencyInfo::default().image_memory_barriers(&to_color),
            );
        }

        let clear = vk::ClearValue {
            color: vk::ClearColorValue { float32: color },
        };
        let attachment = vk::RenderingAttachmentInfo::default()
            .image_view(view)
            .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
            .load_op(vk::AttachmentLoadOp::CLEAR)
            .store_op(vk::AttachmentStoreOp::STORE)
            .clear_value(clear);
        let attachments = [attachment];
        let info = vk::RenderingInfo::default()
            .render_area(vk::Rect2D {
                offset: vk::Offset2D { x: 0, y: 0 },
                extent: self.swapchain.extent(),
            })
            .layer_count(1)
            .color_attachments(&attachments);
        #[cfg(feature = "preview")]
        if !_clear_only {
            self.record_preview_passes(command, _camera.as_ref(), attachment, info);
        }
        #[cfg(feature = "preview")]
        if _clear_only {
            // SAFETY: the acquired image is in attachment layout and the command is recording.
            unsafe {
                self.device.cmd_begin_rendering(command, &info);
                self.device.cmd_end_rendering(command);
            }
        }
        #[cfg(not(feature = "preview"))]
        // SAFETY: la vista adquirida está en layout de attachment y el comando está grabando.
        unsafe {
            self.device.cmd_begin_rendering(command, &info);
            self.device.cmd_end_rendering(command);
        }

        let (layout, stage, access) = (
            vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
            vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
            vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
        );
        #[cfg(feature = "preview")]
        let (layout, stage, access) = if let Some(buffer) = &self.capture {
            let image = self.swapchain.image(image);
            let copy_layout = vk::ImageLayout::TRANSFER_SRC_OPTIMAL;
            let ready = [vk::ImageMemoryBarrier2::default()
                .old_layout(layout)
                .new_layout(copy_layout)
                .src_stage_mask(stage)
                .src_access_mask(access)
                .dst_stage_mask(vk::PipelineStageFlags2::COPY)
                .dst_access_mask(vk::AccessFlags2::TRANSFER_READ)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .image(image)
                .subresource_range(range)];
            let size = self.swapchain.extent();
            let region = [vk::BufferImageCopy::default()
                .image_subresource(
                    vk::ImageSubresourceLayers::default()
                        .aspect_mask(vk::ImageAspectFlags::COLOR)
                        .layer_count(1),
                )
                .image_extent(vk::Extent3D {
                    width: size.width,
                    height: size.height,
                    depth: 1,
                })];
            let host = [vk::BufferMemoryBarrier2::default()
                .src_stage_mask(vk::PipelineStageFlags2::COPY)
                .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
                .dst_stage_mask(vk::PipelineStageFlags2::HOST)
                .dst_access_mask(vk::AccessFlags2::HOST_READ)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .buffer(buffer.raw)
                .size(vk::WHOLE_SIZE)];
            // SAFETY: this image was acquired with TRANSFER_SRC usage; the tightly
            // packed host-visible buffer has width*height*4 bytes and lives through the fence.
            unsafe {
                self.device.cmd_pipeline_barrier2(
                    command,
                    &vk::DependencyInfo::default().image_memory_barriers(&ready),
                );
                self.device.cmd_copy_image_to_buffer(
                    command,
                    image,
                    copy_layout,
                    buffer.raw,
                    &region,
                );
                self.device.cmd_pipeline_barrier2(
                    command,
                    &vk::DependencyInfo::default().buffer_memory_barriers(&host),
                );
            }
            (
                copy_layout,
                vk::PipelineStageFlags2::COPY,
                vk::AccessFlags2::TRANSFER_READ,
            )
        } else {
            (layout, stage, access)
        };
        // SAFETY: the acquired image is transitioning from its last use to presentation.
        unsafe {
            let to_present = [vk::ImageMemoryBarrier2::default()
                .old_layout(layout)
                .new_layout(vk::ImageLayout::PRESENT_SRC_KHR)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .image(self.swapchain.image(image))
                .subresource_range(range)
                .src_stage_mask(stage)
                .src_access_mask(access)];
            self.device.cmd_pipeline_barrier2(
                command,
                &vk::DependencyInfo::default().image_memory_barriers(&to_present),
            );
        }
        Ok(())
    }
}
