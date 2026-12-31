//! Large-world G-buffer format and bounded diagnostic depth region.
use super::{Buffer, FrameImage, MemoryInfo};
use crate::{Error, command::Pool};
use ash::vk;
pub(crate) fn geometry_format() -> vk::Format {
    if std::env::var("PLUSD_LONG_RANGE_GEOMETRY").as_deref() == Ok("1") {
        vk::Format::R32G32B32A32_SFLOAT
    } else {
        vk::Format::R16G16B16A16_SFLOAT
    }
}
pub(crate) fn scene_formats(format: vk::Format, scene: bool) -> [vk::Format; 5] {
    let mut f = [format; 5];
    if scene && geometry_format() == vk::Format::R32G32B32A32_SFLOAT {
        f[1] = geometry_format();
    }
    f
}
fn half(b: u16) -> f32 {
    let sign = if b & 0x8000 != 0 { -1. } else { 1. };
    let e = (b >> 10) & 31;
    let m = b & 1023;
    if e == 31 {
        return if m == 0 {
            sign * f32::INFINITY
        } else {
            f32::NAN
        };
    }
    if e == 0 {
        sign * f32::from(m) * 2f32.powi(-24)
    } else {
        sign * (1. + f32::from(m) / 1024.) * 2f32.powi(i32::from(e) - 15)
    }
}
impl FrameImage {
    /// Diagnostic only: caller waited for the frame, and the history image is
    /// in shader-read layout. A tightly packed 32x32 region, restored before return.
    pub(crate) fn read_geometry_depth(
        &self,
        memory: MemoryInfo,
        pool: &Pool,
        queue: vk::Queue,
        xy: [u32; 2],
    ) -> Result<(f32, usize), Error> {
        let full = geometry_format() == vk::Format::R32G32B32A32_SFLOAT;
        let stride = if full { 16 } else { 8 };
        let mut bytes = vec![0u8; 32 * 32 * stride];
        let buffer = Buffer::upload(
            &self.device,
            memory,
            &bytes,
            vk::BufferUsageFlags::TRANSFER_DST,
        )?;
        let cmd = pool.begin()?;
        let read = vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL;
        let src = vk::ImageLayout::TRANSFER_SRC_OPTIMAL;
        self.barrier(
            cmd,
            read,
            src,
            vk::PipelineStageFlags2::ALL_COMMANDS,
            vk::PipelineStageFlags2::COPY,
            vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE,
            vk::AccessFlags2::TRANSFER_READ,
        );
        let region = [vk::BufferImageCopy::default()
            .image_subresource(
                vk::ImageSubresourceLayers::default()
                    .aspect_mask(vk::ImageAspectFlags::COLOR)
                    .layer_count(1),
            )
            .image_offset(vk::Offset3D {
                x: xy[0] as i32,
                y: xy[1] as i32,
                z: 0,
            })
            .image_extent(vk::Extent3D {
                width: 32,
                height: 32,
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
        // SAFETY: image and buffer live, coordinate was checked, layouts and
        // dependency match the exact copy. The diagnostic owns the idle pool.
        unsafe {
            self.device
                .cmd_copy_image_to_buffer(cmd, self.image, src, buffer.raw, &region);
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
            vk::PipelineStageFlags2::FRAGMENT_SHADER,
            vk::AccessFlags2::TRANSFER_READ,
            vk::AccessFlags2::SHADER_SAMPLED_READ,
        );
        // SAFETY: same graphics queue as the completed frame. Keep buffer live
        // until the queue is idle; this is never called in gameplay.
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
        let mut max = 0f32;
        let mut count = 0;
        for b in bytes.chunks_exact(stride) {
            let d = if full {
                f32::from_le_bytes(b[12..16].try_into().unwrap())
            } else {
                half(u16::from_le_bytes(b[6..8].try_into().unwrap()))
            };
            if d > 0. {
                count += 1;
                max = max.max(d);
            }
        }
        Ok((max, count))
    }
}
#[test]
fn half_range() {
    assert_eq!(half(0x7bff), 65504.);
    assert!(half(0x7c00).is_infinite());
    assert_eq!(half(0x3c00), 1.);
}
