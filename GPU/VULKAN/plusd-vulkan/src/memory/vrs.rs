//! One immutable R8_UINT shading-rate attachment, uploaded once.
use super::{Buffer, FrameImage, MemoryInfo, depth_range};
use crate::{Error, command::Pool};
use ash::vk;
impl FrameImage {
    pub(crate) fn upload_rate_image(
        device: &ash::Device,
        memory: MemoryInfo,
        pool: &Pool,
        queue: vk::Queue,
        extent: vk::Extent2D,
        bytes: &[u8],
    ) -> Result<Self, Error> {
        if u64::from(extent.width) * u64::from(extent.height) != bytes.len() as u64
            || bytes.is_empty()
            || bytes.iter().any(|v| !matches!(v, 0 | 5))
        {
            return Err(Error::Unsupported("invalid rate image"));
        }
        let image = Self::allocate_image(
            device,
            memory,
            extent,
            vk::Format::R8_UINT,
            vk::ImageUsageFlags::FRAGMENT_SHADING_RATE_ATTACHMENT_KHR
                | vk::ImageUsageFlags::TRANSFER_DST,
            vk::ImageAspectFlags::COLOR,
            1,
        )?;
        let staging = Buffer::upload(device, memory, bytes, vk::BufferUsageFlags::TRANSFER_SRC)?;
        let cmd = pool.begin()?;
        let base = vk::ImageMemoryBarrier2::default()
            .image(image.image)
            .subresource_range(depth_range().aspect_mask(vk::ImageAspectFlags::COLOR))
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED);
        let to_copy = base
            .old_layout(vk::ImageLayout::UNDEFINED)
            .new_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
            .dst_stage_mask(vk::PipelineStageFlags2::COPY)
            .dst_access_mask(vk::AccessFlags2::TRANSFER_WRITE);
        let ready = base
            .old_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
            .new_layout(vk::ImageLayout::FRAGMENT_SHADING_RATE_ATTACHMENT_OPTIMAL_KHR)
            .src_stage_mask(vk::PipelineStageFlags2::COPY)
            .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::FRAGMENT_SHADING_RATE_ATTACHMENT_KHR)
            .dst_access_mask(vk::AccessFlags2::FRAGMENT_SHADING_RATE_ATTACHMENT_READ_KHR);
        let region = vk::BufferImageCopy::default()
            .image_subresource(
                vk::ImageSubresourceLayers::default()
                    .aspect_mask(vk::ImageAspectFlags::COLOR)
                    .layer_count(1),
            )
            .image_extent(vk::Extent3D {
                width: extent.width,
                height: extent.height,
                depth: 1,
            });
        // SAFETY: one-time upload, initialized image and buffer, no frame reads until the transfer completes.
        unsafe {
            device.cmd_pipeline_barrier2(
                cmd,
                &vk::DependencyInfo::default().image_memory_barriers(&[to_copy]),
            );
            device.cmd_copy_buffer_to_image(
                cmd,
                staging.raw,
                image.image,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                &[region],
            );
            device.cmd_pipeline_barrier2(
                cmd,
                &vk::DependencyInfo::default().image_memory_barriers(&[ready]),
            );
            device.end_command_buffer(cmd).map_err(Error::Vulkan)?;
            device
                .queue_submit(
                    queue,
                    &[vk::SubmitInfo::default().command_buffers(&[cmd])],
                    vk::Fence::null(),
                )
                .map_err(Error::Vulkan)?;
            device.queue_wait_idle(queue).map_err(Error::Vulkan)?;
        }
        Ok(image)
    }
}
