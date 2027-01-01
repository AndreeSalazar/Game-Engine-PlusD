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

impl FrameImage {
    pub(crate) fn new_rate_color(
        device: &ash::Device,
        memory: MemoryInfo,
        extent: vk::Extent2D,
    ) -> Result<Self, Error> {
        Self::allocate_image(
            device,
            memory,
            extent,
            vk::Format::R8_UINT,
            vk::ImageUsageFlags::COLOR_ATTACHMENT
                | vk::ImageUsageFlags::FRAGMENT_SHADING_RATE_ATTACHMENT_KHR
                | vk::ImageUsageFlags::TRANSFER_SRC,
            vk::ImageAspectFlags::COLOR,
            1,
        )
    }
    pub(crate) fn rate_color_begin(&self, cmd: vk::CommandBuffer) {
        self.barrier(
            cmd,
            vk::ImageLayout::UNDEFINED,
            vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
            vk::PipelineStageFlags2::NONE,
            vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
            vk::AccessFlags2::empty(),
            vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
        );
    }
    pub(crate) fn rate_color_ready(&self, cmd: vk::CommandBuffer) {
        self.barrier(
            cmd,
            vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
            vk::ImageLayout::FRAGMENT_SHADING_RATE_ATTACHMENT_OPTIMAL_KHR,
            vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
            vk::PipelineStageFlags2::FRAGMENT_SHADING_RATE_ATTACHMENT_KHR,
            vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
            vk::AccessFlags2::FRAGMENT_SHADING_RATE_ATTACHMENT_READ_KHR,
        );
    }
    /// Bounded diagnostic after device idle. Never used for live classification.
    pub(crate) fn read_rate_counts(
        &self,
        memory: MemoryInfo,
        pool: &Pool,
        queue: vk::Queue,
        extent: vk::Extent2D,
    ) -> Result<[usize; 3], Error> {
        let n = (extent.width as usize)
            .checked_mul(extent.height as usize)
            .ok_or(Error::Unsupported("rate size overflow"))?;
        if n == 0 || n > 1_000_000 {
            return Err(Error::Unsupported("rate size"));
        }
        let mut bytes = vec![0u8; n];
        let buffer = Buffer::upload(
            &self.device,
            memory,
            &bytes,
            vk::BufferUsageFlags::TRANSFER_DST,
        )?;
        let cmd = pool.begin()?;
        let read = vk::ImageLayout::FRAGMENT_SHADING_RATE_ATTACHMENT_OPTIMAL_KHR;
        let src = vk::ImageLayout::TRANSFER_SRC_OPTIMAL;
        self.barrier(
            cmd,
            read,
            src,
            vk::PipelineStageFlags2::FRAGMENT_SHADING_RATE_ATTACHMENT_KHR,
            vk::PipelineStageFlags2::COPY,
            vk::AccessFlags2::FRAGMENT_SHADING_RATE_ATTACHMENT_READ_KHR,
            vk::AccessFlags2::TRANSFER_READ,
        );
        let copy = [vk::BufferImageCopy::default()
            .image_subresource(
                vk::ImageSubresourceLayers::default()
                    .aspect_mask(vk::ImageAspectFlags::COLOR)
                    .layer_count(1),
            )
            .image_extent(vk::Extent3D {
                width: extent.width,
                height: extent.height,
                depth: 1,
            })];
        let host = [vk::BufferMemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::COPY)
            .dst_stage_mask(vk::PipelineStageFlags2::HOST)
            .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
            .dst_access_mask(vk::AccessFlags2::HOST_READ)
            .buffer(buffer.raw)
            .size(vk::WHOLE_SIZE)];
        // SAFETY: after idle, live image in transfer layout and tightly packed host buffer.
        unsafe {
            self.device
                .cmd_copy_image_to_buffer(cmd, self.image, src, buffer.raw, &copy);
            self.device.cmd_pipeline_barrier2(
                cmd,
                &vk::DependencyInfo::default().buffer_memory_barriers(&host),
            );
        }
        self.barrier(
            cmd,
            src,
            read,
            vk::PipelineStageFlags2::COPY,
            vk::PipelineStageFlags2::FRAGMENT_SHADING_RATE_ATTACHMENT_KHR,
            vk::AccessFlags2::TRANSFER_READ,
            vk::AccessFlags2::FRAGMENT_SHADING_RATE_ATTACHMENT_READ_KHR,
        );
        unsafe {
            self.device.end_command_buffer(cmd).map_err(Error::Vulkan)?;
            self.device
                .queue_submit(
                    queue,
                    &[vk::SubmitInfo::default().command_buffers(&[cmd])],
                    vk::Fence::null(),
                )
                .map_err(Error::Vulkan)?;
            self.device.queue_wait_idle(queue).map_err(Error::Vulkan)?;
        }
        buffer.read_idle(&mut bytes)?;
        let mut counts = [0; 3];
        for v in bytes {
            counts[match v {
                0 => 0,
                5 => 1,
                _ => 2,
            }] += 1;
        }
        Ok(counts)
    }
}
