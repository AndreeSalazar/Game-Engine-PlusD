//! Isolated RVS lab allocation; device local, never mapped.
use super::{Buffer, MemoryInfo, trace};
use crate::Error;
use ash::{vk, vk::Handle};
impl Buffer {
    pub(crate) fn rvs_local(
        device: &ash::Device,
        memory: MemoryInfo,
        size: u64,
        usage: vk::BufferUsageFlags,
    ) -> Result<Self, Error> {
        if size == 0 {
            return Err(Error::Unsupported("RVS local zero size"));
        }
        // SAFETY: bounded nonzero buffer; RAII owns raw handle from creation.
        let raw = unsafe {
            device.create_buffer(
                &vk::BufferCreateInfo::default().size(size).usage(usage),
                None,
            )
        }
        .map_err(Error::Vulkan)?;
        let mut buf = Self {
            device: device.clone(),
            raw,
            memory: vk::DeviceMemory::null(),
        };
        // SAFETY: valid buffer, allocate device-local memory compatible with requirements.
        let mut req = unsafe { device.get_buffer_memory_requirements(raw) };
        req.memory_type_bits = memory.fitting_types(req);
        let mut bits = req.memory_type_bits;
        for i in 0..memory.0.memory_type_count {
            if memory.0.memory_types[i as usize]
                .property_flags
                .contains(vk::MemoryPropertyFlags::HOST_VISIBLE)
            {
                bits &= !(1 << i);
            }
        }
        if memory
            .compatible(bits, vk::MemoryPropertyFlags::DEVICE_LOCAL)
            .is_some()
        {
            req.memory_type_bits = bits;
        }
        buf.memory = memory.allocate(device, req, vk::MemoryPropertyFlags::DEVICE_LOCAL)?;
        // SAFETY: matching memory requirements, no in-flight use.
        unsafe { device.bind_buffer_memory(raw, buf.memory, 0) }.map_err(Error::Vulkan)?;
        trace::event(
            "bind",
            device,
            buf.memory,
            Some(("buffer", raw.as_raw())),
            size,
            None,
        );
        Ok(buf)
    }
}
