#[cfg(feature = "preview")]
mod rvs_local;
mod vrs;
use ash::vk;
use ash::vk::Handle;
mod trace;
#[cfg(feature = "preview")]
mod uniform_local;
#[cfg(feature = "preview")]
mod world_scale;
#[cfg(feature = "preview")]
pub(crate) use world_scale::{geometry_format, scene_formats};

use crate::Error;
fn host() -> vk::MemoryPropertyFlags {
    vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT
}

pub(crate) const DEPTH_FORMAT: vk::Format = vk::Format::D32_SFLOAT;

#[derive(Clone, Copy)]
pub(crate) struct MemoryInfo(pub(crate) vk::PhysicalDeviceMemoryProperties);

impl MemoryInfo {
    fn compatible(&self, bits: u32, flags: vk::MemoryPropertyFlags) -> Option<u32> {
        (0..self.0.memory_type_count).find(|&i| {
            bits & (1 << i) != 0
                && self.0.memory_types[i as usize]
                    .property_flags
                    .contains(flags)
        })
    }

    fn fitting_types(&self, req: vk::MemoryRequirements) -> u32 {
        let mut bits = req.memory_type_bits;
        for i in 0..self.0.memory_type_count {
            let heap = self.0.memory_types[i as usize].heap_index as usize;
            if self.0.memory_heaps[heap].size < req.size {
                bits &= !(1 << i);
            }
        }
        bits
    }

    // Readback and staging retain the first coherent host type. For meshes
    // and BVHs, prefer the CPU-visible GPU heap when the device exposes one.
    fn input_heap(&self, bits: u32, usage: vk::BufferUsageFlags) -> Option<u32> {
        use vk::{BufferUsageFlags as Usage, MemoryPropertyFlags as Flags};
        let inputs = Usage::VERTEX_BUFFER | Usage::INDEX_BUFFER | Usage::STORAGE_BUFFER;
        if !usage.intersects(inputs) || usage.intersects(Usage::TRANSFER_DST | Usage::TRANSFER_SRC)
        {
            return None;
        }
        self.compatible(bits, host() | Flags::DEVICE_LOCAL)
    }

    fn allocate(
        self,
        device: &ash::Device,
        requirements: vk::MemoryRequirements,
        flags: vk::MemoryPropertyFlags,
    ) -> Result<vk::DeviceMemory, Error> {
        let index = self
            .compatible(requirements.memory_type_bits, flags)
            .ok_or(Error::Unsupported("un tipo de memoria Vulkan compatible"))?;
        let info = vk::MemoryAllocateInfo::default()
            .allocation_size(requirements.size)
            .memory_type_index(index);
        // SAFETY: el tipo pertenece al dispositivo y satisface los requisitos del recurso.
        let allocated = unsafe { device.allocate_memory(&info, None) }.map_err(Error::Vulkan)?;
        let ty = self.0.memory_types[index as usize];
        trace::event(
            "alloc",
            device,
            allocated,
            None,
            requirements.size,
            Some((index, ty.heap_index, ty.property_flags.as_raw())),
        );
        Ok(allocated)
    }
}

#[test]
fn local_inputs_require_visible_coherent_compatible_memory() {
    use vk::{BufferUsageFlags as Usage, MemoryPropertyFlags as Flags};
    let mut properties = vk::PhysicalDeviceMemoryProperties {
        memory_type_count: 4,
        ..Default::default()
    };
    properties.memory_types[0].property_flags = host();
    properties.memory_types[1].property_flags = Flags::DEVICE_LOCAL;
    properties.memory_types[2].property_flags = Flags::DEVICE_LOCAL | Flags::HOST_VISIBLE;
    properties.memory_types[3].property_flags = Flags::DEVICE_LOCAL | host();
    properties.memory_types[3].heap_index = 1;
    properties.memory_heaps[0].size = 4096;
    properties.memory_heaps[1].size = 2048;
    let memory = MemoryInfo(properties);
    let request = vk::MemoryRequirements::default()
        .size(2048)
        .memory_type_bits(9);
    assert_eq!(memory.fitting_types(request), 9);
    assert_eq!(memory.fitting_types(request.size(2049)), 1);
    for usage in [
        Usage::VERTEX_BUFFER,
        Usage::INDEX_BUFFER,
        Usage::STORAGE_BUFFER,
    ] {
        assert_eq!(memory.input_heap(15, usage), Some(3));
        assert_eq!(memory.input_heap(7, usage), None);
        assert_eq!(memory.input_heap(15, usage | Usage::TRANSFER_DST), None);
    }
    assert_eq!(memory.compatible(7, host()), Some(0));
    assert_eq!(memory.compatible(6, host()), None);
    assert_eq!(memory.input_heap(15, Usage::TRANSFER_SRC), None);
    assert_eq!(memory.input_heap(15, Usage::UNIFORM_BUFFER), None);
}

pub(crate) struct Buffer {
    device: ash::Device,
    pub(crate) raw: vk::Buffer,
    memory: vk::DeviceMemory,
}

impl Buffer {
    pub(crate) fn read_idle(&self, data: &mut [u8]) -> Result<(), Error> {
        // SAFETY: this readback allocation is host-coherent, and the caller
        // waits for its submission fence before mapping its full logical range.
        unsafe {
            let mapped = self
                .device
                .map_memory(
                    self.memory,
                    0,
                    data.len() as u64,
                    vk::MemoryMapFlags::empty(),
                )
                .map_err(Error::Vulkan)?;
            trace::event(
                "map",
                &self.device,
                self.memory,
                None,
                data.len() as u64,
                None,
            );
            mapped
                .cast::<u8>()
                .copy_to_nonoverlapping(data.as_mut_ptr(), data.len());
            self.device.unmap_memory(self.memory);
            trace::event("unmap", &self.device, self.memory, None, 0, None);
        }
        Ok(())
    }

    pub(crate) fn upload(
        device: &ash::Device,
        memory_info: MemoryInfo,
        data: &[u8],
        usage: vk::BufferUsageFlags,
    ) -> Result<Self, Error> {
        let mut retry = None;
        let prefer_local = std::env::var_os("PLUSD_HOST_BUFFERS").is_none();
        let result = Self::upload_once(device, memory_info, data, usage, prefer_local, &mut retry);
        if retry.is_some()
            && matches!(
                result,
                Err(Error::Vulkan(
                    vk::Result::ERROR_OUT_OF_DEVICE_MEMORY | vk::Result::ERROR_MEMORY_MAP_FAILED
                ))
            )
        {
            // The failed buffer and allocation were dropped before retrying.
            static NOTICE: std::sync::Once = std::sync::Once::new();
            NOTICE.call_once(|| {
                eprintln!(
                    "PlusD · memoria local agotada o sin mapeo, reintento en memoria del host"
                )
            });
            return Self::upload_once(device, memory_info, data, usage, false, &mut retry);
        }
        result
    }

    fn upload_once(
        device: &ash::Device,
        memory_info: MemoryInfo,
        data: &[u8],
        usage: vk::BufferUsageFlags,
        prefer_local: bool,
        retry: &mut Option<u32>,
    ) -> Result<Self, Error> {
        let info = vk::BufferCreateInfo::default()
            .size(data.len() as u64)
            .usage(usage);
        // SAFETY: el llamador entrega bytes de una malla no vacía.
        let raw = unsafe { device.create_buffer(&info, None) }.map_err(Error::Vulkan)?;
        let mut buffer = Self {
            device: device.clone(),
            raw,
            memory: vk::DeviceMemory::null(),
        };
        // SAFETY: el buffer se creó en este dispositivo.
        let mut requirements = unsafe { device.get_buffer_memory_requirements(raw) };
        requirements.memory_type_bits = memory_info.fitting_types(requirements);
        let bits = &mut requirements.memory_type_bits;
        if let Some(index) = *retry {
            *bits &= 1 << index;
        } else if prefer_local && let Some(local) = memory_info.input_heap(*bits, usage) {
            *retry = memory_info.compatible(*bits & !(1 << local), host());
            *bits = 1 << local;
        }
        buffer.memory = memory_info.allocate(device, requirements, host())?;
        // SAFETY: la asignación cumple size, alignment y memoryTypeBits. No hay trabajo en vuelo.
        unsafe {
            device
                .bind_buffer_memory(raw, buffer.memory, 0)
                .map_err(Error::Vulkan)?;
            trace::event(
                "bind",
                device,
                buffer.memory,
                Some(("buffer", raw.as_raw())),
                0,
                None,
            );
            let mapped = device
                .map_memory(
                    buffer.memory,
                    0,
                    data.len() as u64,
                    vk::MemoryMapFlags::empty(),
                )
                .map_err(Error::Vulkan)?;
            trace::event("map", device, buffer.memory, None, data.len() as u64, None);
            mapped
                .cast::<u8>()
                .copy_from_nonoverlapping(data.as_ptr(), data.len());
            device.unmap_memory(buffer.memory);
            trace::event("unmap", device, buffer.memory, None, 0, None);
        }
        Ok(buffer)
    }
}

impl Drop for Buffer {
    fn drop(&mut self) {
        // SAFETY: Present espera trabajo en vuelo antes de soltar sus recursos.
        unsafe {
            self.device.destroy_buffer(self.raw, None);
            trace::event(
                "destroy",
                &self.device,
                self.memory,
                Some(("buffer", self.raw.as_raw())),
                0,
                None,
            );
            self.device.free_memory(self.memory, None);
            trace::event("free", &self.device, self.memory, None, 0, None);
        }
    }
}

pub(crate) struct FrameImage {
    // Several complete frames can coexist during resize. Keep the large
    // device dispatch table out of by-value image arrays on the event stack.
    device: Box<ash::Device>,
    image: vk::Image,
    memory: vk::DeviceMemory,
    pub(crate) view: vk::ImageView,
}

impl FrameImage {
    pub(crate) fn new(
        device: &ash::Device,
        memory: MemoryInfo,
        extent: vk::Extent2D,
        format: vk::Format,
    ) -> Result<Self, Error> {
        let depth_format = format == DEPTH_FORMAT;
        let usage = if depth_format {
            vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT | vk::ImageUsageFlags::SAMPLED
        } else {
            vk::ImageUsageFlags::COLOR_ATTACHMENT
                | vk::ImageUsageFlags::SAMPLED
                | vk::ImageUsageFlags::TRANSFER_SRC
                | vk::ImageUsageFlags::TRANSFER_DST
        };
        let aspect = if depth_format {
            vk::ImageAspectFlags::DEPTH
        } else {
            vk::ImageAspectFlags::COLOR
        };
        Self::allocate_image(device, memory, extent, format, usage, aspect, 1)
    }

    pub(crate) fn storage_color(
        device: &ash::Device,
        memory: MemoryInfo,
        extent: vk::Extent2D,
        format: vk::Format,
    ) -> Result<Self, Error> {
        Self::allocate_image(
            device,
            memory,
            extent,
            format,
            vk::ImageUsageFlags::STORAGE | vk::ImageUsageFlags::SAMPLED,
            vk::ImageAspectFlags::COLOR,
            1,
        )
    }
    pub(crate) fn color_sample_for_compute(&self, cmd: vk::CommandBuffer, compute: bool) {
        if !compute {
            self.color_transition(cmd, true);
            return;
        }
        self.barrier(
            cmd,
            vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
            vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
            vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
            vk::PipelineStageFlags2::COMPUTE_SHADER | vk::PipelineStageFlags2::FRAGMENT_SHADER,
            vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
            vk::AccessFlags2::SHADER_SAMPLED_READ,
        );
    }
    pub(crate) fn prepare_storage_write(&self, cmd: vk::CommandBuffer) {
        self.barrier(
            cmd,
            vk::ImageLayout::UNDEFINED,
            vk::ImageLayout::GENERAL,
            vk::PipelineStageFlags2::NONE,
            vk::PipelineStageFlags2::COMPUTE_SHADER,
            vk::AccessFlags2::empty(),
            vk::AccessFlags2::SHADER_STORAGE_WRITE,
        );
    }
    pub(crate) fn storage_sample(&self, cmd: vk::CommandBuffer) {
        self.barrier(
            cmd,
            vk::ImageLayout::GENERAL,
            vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
            vk::PipelineStageFlags2::COMPUTE_SHADER,
            vk::PipelineStageFlags2::FRAGMENT_SHADER,
            vk::AccessFlags2::SHADER_STORAGE_WRITE,
            vk::AccessFlags2::SHADER_SAMPLED_READ,
        );
    }

    pub(crate) fn shadow_transfer(
        device: &ash::Device,
        memory: MemoryInfo,
        extent: vk::Extent2D,
    ) -> Result<Self, Error> {
        Self::allocate_image(
            device,
            memory,
            extent,
            DEPTH_FORMAT,
            vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT
                | vk::ImageUsageFlags::SAMPLED
                | vk::ImageUsageFlags::TRANSFER_SRC
                | vk::ImageUsageFlags::TRANSFER_DST,
            vk::ImageAspectFlags::DEPTH,
            1,
        )
    }

    fn allocate_image(
        device: &ash::Device,
        memory: MemoryInfo,
        extent: vk::Extent2D,
        format: vk::Format,
        usage: vk::ImageUsageFlags,
        aspect: vk::ImageAspectFlags,
        levels: u32,
    ) -> Result<Self, Error> {
        let info = vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(format)
            .extent(vk::Extent3D {
                width: extent.width,
                height: extent.height,
                depth: 1,
            })
            .mip_levels(levels)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(usage);
        // SAFETY: el formato se comprobó y la extensión procede de la swapchain.
        let image = unsafe { device.create_image(&info, None) }.map_err(Error::Vulkan)?;
        let mut depth = Self {
            device: Box::new(device.clone()),
            image,
            memory: vk::DeviceMemory::null(),
            view: vk::ImageView::null(),
        };
        // SAFETY: recurso recién creado en este dispositivo.
        let requirements = unsafe { device.get_image_memory_requirements(image) };
        depth.memory =
            memory.allocate(device, requirements, vk::MemoryPropertyFlags::DEVICE_LOCAL)?;
        let view_info = vk::ImageViewCreateInfo::default()
            .image(image)
            .view_type(vk::ImageViewType::TYPE_2D)
            .format(format)
            .subresource_range(depth_range().aspect_mask(aspect).level_count(levels));
        // SAFETY: la memoria cumple los requisitos y la vista cubre la única capa de profundidad.
        unsafe {
            device
                .bind_image_memory(image, depth.memory, 0)
                .map_err(Error::Vulkan)?;
            trace::event(
                "bind",
                device,
                depth.memory,
                Some(("image", image.as_raw())),
                0,
                None,
            );
            depth.view = device
                .create_image_view(&view_info, None)
                .map_err(Error::Vulkan)?;
        }
        Ok(depth)
    }

    pub(crate) fn upload_ground_map(
        device: &ash::Device,
        memory: MemoryInfo,
        pool: &crate::command::Pool,
        queue: vk::Queue,
        format: vk::Format,
        bytes: &[u8],
    ) -> Result<Self, Error> {
        let extent = vk::Extent2D {
            width: 512,
            height: 512,
        };
        Self::upload_rgba(device, memory, pool, queue, (extent, 10), format, bytes)
    }

    pub(crate) fn upload_rgba(
        device: &ash::Device,
        memory: MemoryInfo,
        pool: &crate::command::Pool,
        queue: vk::Queue,
        (extent, levels): (vk::Extent2D, u32),
        format: vk::Format,
        bytes: &[u8],
    ) -> Result<Self, Error> {
        let mut regions = Vec::new();
        let mut offset = 0;
        for mip in 0..levels {
            let width = (extent.width >> mip).max(1);
            let height = (extent.height >> mip).max(1);
            regions.push(
                vk::BufferImageCopy::default()
                    .buffer_offset(offset)
                    .image_subresource(
                        vk::ImageSubresourceLayers::default()
                            .aspect_mask(vk::ImageAspectFlags::COLOR)
                            .mip_level(mip)
                            .layer_count(1),
                    )
                    .image_extent(vk::Extent3D {
                        width,
                        height,
                        depth: 1,
                    }),
            );
            offset += u64::from(width) * u64::from(height) * 4;
        }
        if offset != bytes.len() as u64 {
            return Err(Error::Unsupported("tamaño de textura RGBA inválido"));
        }
        let image = Self::allocate_image(
            device,
            memory,
            extent,
            format,
            vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST,
            vk::ImageAspectFlags::COLOR,
            levels,
        )?;
        let staging = Buffer::upload(device, memory, bytes, vk::BufferUsageFlags::TRANSFER_SRC)?;
        let cmd = pool.begin()?;
        let range = depth_range()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .level_count(levels);
        let barrier = vk::ImageMemoryBarrier::default()
            .image(image.image)
            .subresource_range(range)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED);
        // The caller drains the shared pool before upload. Wait for this one-time transfer before releasing staging.
        unsafe {
            device.cmd_pipeline_barrier(
                cmd,
                vk::PipelineStageFlags::TOP_OF_PIPE,
                vk::PipelineStageFlags::TRANSFER,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[barrier
                    .old_layout(vk::ImageLayout::UNDEFINED)
                    .new_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
                    .dst_access_mask(vk::AccessFlags::TRANSFER_WRITE)],
            );
            device.cmd_copy_buffer_to_image(
                cmd,
                staging.raw,
                image.image,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                &regions,
            );
            device.cmd_pipeline_barrier(
                cmd,
                vk::PipelineStageFlags::TRANSFER,
                vk::PipelineStageFlags::FRAGMENT_SHADER,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[barrier
                    .old_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
                    .new_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
                    .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                    .dst_access_mask(vk::AccessFlags::SHADER_READ)],
            );
            device.end_command_buffer(cmd).map_err(Error::Vulkan)?;
            let cmds = [cmd];
            device
                .queue_submit(
                    queue,
                    &[vk::SubmitInfo::default().command_buffers(&cmds)],
                    vk::Fence::null(),
                )
                .map_err(Error::Vulkan)?;
            device.queue_wait_idle(queue).map_err(Error::Vulkan)?;
        }
        Ok(image)
    }

    pub(crate) fn prepare_history(&self, command: vk::CommandBuffer) {
        self.barrier(
            command,
            vk::ImageLayout::UNDEFINED,
            vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
            vk::PipelineStageFlags2::NONE,
            vk::PipelineStageFlags2::FRAGMENT_SHADER,
            vk::AccessFlags2::empty(),
            vk::AccessFlags2::SHADER_SAMPLED_READ,
        );
    }
    pub(crate) fn save_history(
        &self,
        command: vk::CommandBuffer,
        history: &Self,
        extent: vk::Extent2D,
    ) {
        let read = vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL;
        let src = vk::ImageLayout::TRANSFER_SRC_OPTIMAL;
        let dst = vk::ImageLayout::TRANSFER_DST_OPTIMAL;
        let fragment = vk::PipelineStageFlags2::FRAGMENT_SHADER;
        let transfer = vk::PipelineStageFlags2::TRANSFER;
        self.barrier(
            command,
            read,
            src,
            fragment | vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
            transfer,
            vk::AccessFlags2::SHADER_SAMPLED_READ | vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
            vk::AccessFlags2::TRANSFER_READ,
        );
        history.barrier(
            command,
            read,
            dst,
            fragment,
            transfer,
            vk::AccessFlags2::SHADER_SAMPLED_READ,
            vk::AccessFlags2::TRANSFER_WRITE,
        );
        let layer = vk::ImageSubresourceLayers::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .layer_count(1);
        let copy = vk::ImageCopy::default()
            .src_subresource(layer)
            .dst_subresource(layer)
            .extent(vk::Extent3D {
                width: extent.width,
                height: extent.height,
                depth: 1,
            });
        // The two same-format images are in transfer layouts for this copy.
        unsafe {
            self.device
                .cmd_copy_image(command, self.image, src, history.image, dst, &[copy]);
        }
        history.barrier(
            command,
            dst,
            read,
            transfer,
            fragment,
            vk::AccessFlags2::TRANSFER_WRITE,
            vk::AccessFlags2::SHADER_SAMPLED_READ,
        );
    }
    pub(crate) fn color_transition(&self, cmd: vk::CommandBuffer, sample: bool) {
        let (old, new, src, dst, src_access, dst_access) = if sample {
            (
                vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
                vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
                vk::PipelineStageFlags2::FRAGMENT_SHADER,
                vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
                vk::AccessFlags2::SHADER_SAMPLED_READ,
            )
        } else {
            (
                vk::ImageLayout::UNDEFINED,
                vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
                vk::PipelineStageFlags2::NONE,
                vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
                vk::AccessFlags2::empty(),
                vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
            )
        };
        self.barrier(cmd, old, new, src, dst, src_access, dst_access);
    }
    #[allow(clippy::too_many_arguments)]
    fn barrier(
        &self,
        cmd: vk::CommandBuffer,
        old: vk::ImageLayout,
        new: vk::ImageLayout,
        src: vk::PipelineStageFlags2,
        dst: vk::PipelineStageFlags2,
        src_access: vk::AccessFlags2,
        dst_access: vk::AccessFlags2,
    ) {
        let barrier = vk::ImageMemoryBarrier2::default()
            .src_stage_mask(src)
            .dst_stage_mask(dst)
            .old_layout(old)
            .new_layout(new)
            .src_access_mask(src_access)
            .dst_access_mask(dst_access)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .image(self.image)
            .subresource_range(depth_range().aspect_mask(vk::ImageAspectFlags::COLOR));
        let barriers = [barrier];
        let dependency = vk::DependencyInfo::default().image_memory_barriers(&barriers);
        // SAFETY: the image and command buffer are live, and this runs outside rendering.
        unsafe { self.device.cmd_pipeline_barrier2(cmd, &dependency) };
    }

    /// After rendering the static depth image, leave it in transfer-source layout.
    pub(crate) fn prepare_static_depth_copy(&self, command: vk::CommandBuffer) {
        let barrier = vk::ImageMemoryBarrier2::default()
            .old_layout(vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL)
            .new_layout(vk::ImageLayout::TRANSFER_SRC_OPTIMAL)
            .src_stage_mask(
                vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS
                    | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS,
            )
            .src_access_mask(vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::TRANSFER)
            .dst_access_mask(vk::AccessFlags2::TRANSFER_READ)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .image(self.image)
            .subresource_range(depth_range());
        // SAFETY: static depth was rendered in this command buffer and is transfer capable.
        unsafe {
            self.device.cmd_pipeline_barrier2(
                command,
                &vk::DependencyInfo::default().image_memory_barriers(&[barrier]),
            );
        }
    }
    /// Discard previous combined depth, copy exact static depth, and LOAD it for dynamic casters.
    pub(crate) fn copy_static_depth(
        &self,
        command: vk::CommandBuffer,
        source: &Self,
        extent: vk::Extent2D,
    ) -> vk::RenderingAttachmentInfo<'static> {
        let barrier = vk::ImageMemoryBarrier2::default()
            .old_layout(vk::ImageLayout::UNDEFINED)
            .new_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
            .src_stage_mask(vk::PipelineStageFlags2::NONE)
            .dst_stage_mask(vk::PipelineStageFlags2::TRANSFER)
            .dst_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .image(self.image)
            .subresource_range(depth_range());
        let layers = vk::ImageSubresourceLayers::default()
            .aspect_mask(vk::ImageAspectFlags::DEPTH)
            .layer_count(1);
        let copy = vk::ImageCopy::default()
            .src_subresource(layers)
            .dst_subresource(layers)
            .extent(vk::Extent3D {
                width: extent.width,
                height: extent.height,
                depth: 1,
            });
        let ready = barrier
            .old_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
            .new_layout(vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL)
            .src_stage_mask(vk::PipelineStageFlags2::TRANSFER)
            .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
            .dst_stage_mask(
                vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS
                    | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS,
            )
            .dst_access_mask(
                vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_READ
                    | vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE,
            );
        // SAFETY: both directional images have equal format and extent, the source has
        // completed static depth and is in TRANSFER_SRC, and the previous frame fence has completed.
        unsafe {
            self.device.cmd_pipeline_barrier2(
                command,
                &vk::DependencyInfo::default().image_memory_barriers(&[barrier]),
            );
            self.device.cmd_copy_image(
                command,
                source.image,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                self.image,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                &[copy],
            );
            self.device.cmd_pipeline_barrier2(
                command,
                &vk::DependencyInfo::default().image_memory_barriers(&[ready]),
            );
        }
        vk::RenderingAttachmentInfo::default()
            .image_view(self.view)
            .image_layout(vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL)
            .load_op(vk::AttachmentLoadOp::LOAD)
            .store_op(vk::AttachmentStoreOp::STORE)
    }

    pub(crate) fn sample_shadow(&self, command: vk::CommandBuffer) {
        let barrier = vk::ImageMemoryBarrier::default()
            .old_layout(vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL)
            .new_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
            .src_access_mask(vk::AccessFlags::DEPTH_STENCIL_ATTACHMENT_WRITE)
            .dst_access_mask(vk::AccessFlags::SHADER_READ)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .image(self.image)
            .subresource_range(depth_range());
        unsafe {
            self.device.cmd_pipeline_barrier(
                command,
                vk::PipelineStageFlags::EARLY_FRAGMENT_TESTS
                    | vk::PipelineStageFlags::LATE_FRAGMENT_TESTS,
                vk::PipelineStageFlags::FRAGMENT_SHADER,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[barrier],
            );
        }
    }
    pub(crate) fn attachment(
        &self,
        command: vk::CommandBuffer,
    ) -> vk::RenderingAttachmentInfo<'static> {
        let stages = vk::PipelineStageFlags::EARLY_FRAGMENT_TESTS
            | vk::PipelineStageFlags::LATE_FRAGMENT_TESTS;
        let barrier = vk::ImageMemoryBarrier::default()
            .old_layout(vk::ImageLayout::UNDEFINED)
            .new_layout(vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL)
            .src_access_mask(vk::AccessFlags::empty())
            .dst_access_mask(
                vk::AccessFlags::DEPTH_STENCIL_ATTACHMENT_READ
                    | vk::AccessFlags::DEPTH_STENCIL_ATTACHMENT_WRITE,
            )
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .image(self.image)
            .subresource_range(depth_range());
        // SAFETY: el fence del cuadro anterior ya está señalado; se descarta el contenido al limpiar.
        unsafe {
            self.device.cmd_pipeline_barrier(
                command,
                stages,
                stages,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[barrier],
            );
        }
        vk::RenderingAttachmentInfo::default()
            .image_view(self.view)
            .image_layout(vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL)
            .load_op(vk::AttachmentLoadOp::CLEAR)
            .store_op(vk::AttachmentStoreOp::STORE)
            .clear_value(vk::ClearValue {
                depth_stencil: vk::ClearDepthStencilValue {
                    depth: 1.0,
                    stencil: 0,
                },
            })
    }
}

impl Drop for FrameImage {
    fn drop(&mut self) {
        // SAFETY: la vista y la imagen se destruyen antes de liberar su memoria.
        unsafe {
            self.device.destroy_image_view(self.view, None);
            self.device.destroy_image(self.image, None);
            trace::event(
                "destroy",
                &self.device,
                self.memory,
                Some(("image", self.image.as_raw())),
                0,
                None,
            );
            self.device.free_memory(self.memory, None);
            trace::event("free", &self.device, self.memory, None, 0, None);
        }
    }
}

fn depth_range() -> vk::ImageSubresourceRange {
    vk::ImageSubresourceRange::default()
        .aspect_mask(vk::ImageAspectFlags::DEPTH)
        .level_count(1)
        .layer_count(1)
}
