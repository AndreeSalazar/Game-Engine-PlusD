use ash::vk;

use crate::Error;

pub(crate) const DEPTH_FORMAT: vk::Format = vk::Format::D32_SFLOAT;

#[derive(Clone, Copy)]
pub(crate) struct MemoryInfo(pub(crate) vk::PhysicalDeviceMemoryProperties);

impl MemoryInfo {
    fn allocate(
        self,
        device: &ash::Device,
        requirements: vk::MemoryRequirements,
        flags: vk::MemoryPropertyFlags,
    ) -> Result<vk::DeviceMemory, Error> {
        let index = (0..self.0.memory_type_count)
            .find(|&i| {
                requirements.memory_type_bits & (1 << i) != 0
                    && self.0.memory_types[i as usize]
                        .property_flags
                        .contains(flags)
            })
            .ok_or(Error::Unsupported("un tipo de memoria Vulkan compatible"))?;
        let info = vk::MemoryAllocateInfo::default()
            .allocation_size(requirements.size)
            .memory_type_index(index);
        // SAFETY: el tipo pertenece al dispositivo y satisface los requisitos del recurso.
        unsafe { device.allocate_memory(&info, None) }.map_err(Error::Vulkan)
    }
}

pub(crate) struct Buffer {
    device: ash::Device,
    pub(crate) raw: vk::Buffer,
    memory: vk::DeviceMemory,
}

impl Buffer {
    pub(crate) fn upload(
        device: &ash::Device,
        memory_info: MemoryInfo,
        data: &[u8],
        usage: vk::BufferUsageFlags,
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
        let requirements = unsafe { device.get_buffer_memory_requirements(raw) };
        buffer.memory = memory_info.allocate(
            device,
            requirements,
            vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
        )?;
        // SAFETY: la asignación cumple size, alignment y memoryTypeBits. No hay trabajo en vuelo.
        unsafe {
            device
                .bind_buffer_memory(raw, buffer.memory, 0)
                .map_err(Error::Vulkan)?;
            let mapped = device
                .map_memory(
                    buffer.memory,
                    0,
                    data.len() as u64,
                    vk::MemoryMapFlags::empty(),
                )
                .map_err(Error::Vulkan)?;
            mapped
                .cast::<u8>()
                .copy_from_nonoverlapping(data.as_ptr(), data.len());
            device.unmap_memory(buffer.memory);
        }
        Ok(buffer)
    }
}

impl Drop for Buffer {
    fn drop(&mut self) {
        // SAFETY: Present espera trabajo en vuelo antes de soltar sus recursos.
        unsafe {
            self.device.destroy_buffer(self.raw, None);
            self.device.free_memory(self.memory, None);
        }
    }
}

pub(crate) struct Depth {
    device: ash::Device,
    image: vk::Image,
    memory: vk::DeviceMemory,
    view: vk::ImageView,
}

impl Depth {
    pub(crate) fn new(
        device: &ash::Device,
        memory: MemoryInfo,
        extent: vk::Extent2D,
    ) -> Result<Self, Error> {
        let info = vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(DEPTH_FORMAT)
            .extent(vk::Extent3D {
                width: extent.width,
                height: extent.height,
                depth: 1,
            })
            .mip_levels(1)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT);
        // SAFETY: el formato se comprobó y la extensión procede de la swapchain.
        let image = unsafe { device.create_image(&info, None) }.map_err(Error::Vulkan)?;
        let mut depth = Self {
            device: device.clone(),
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
            .format(DEPTH_FORMAT)
            .subresource_range(depth_range());
        // SAFETY: la memoria cumple los requisitos y la vista cubre la única capa de profundidad.
        unsafe {
            device
                .bind_image_memory(image, depth.memory, 0)
                .map_err(Error::Vulkan)?;
            depth.view = device
                .create_image_view(&view_info, None)
                .map_err(Error::Vulkan)?;
        }
        Ok(depth)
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
            .store_op(vk::AttachmentStoreOp::DONT_CARE)
            .clear_value(vk::ClearValue {
                depth_stencil: vk::ClearDepthStencilValue {
                    depth: 1.0,
                    stencil: 0,
                },
            })
    }
}

impl Drop for Depth {
    fn drop(&mut self) {
        // SAFETY: la vista y la imagen se destruyen antes de liberar su memoria.
        unsafe {
            self.device.destroy_image_view(self.view, None);
            self.device.destroy_image(self.image, None);
            self.device.free_memory(self.memory, None);
        }
    }
}

fn depth_range() -> vk::ImageSubresourceRange {
    vk::ImageSubresourceRange::default()
        .aspect_mask(vk::ImageAspectFlags::DEPTH)
        .level_count(1)
        .layer_count(1)
}
