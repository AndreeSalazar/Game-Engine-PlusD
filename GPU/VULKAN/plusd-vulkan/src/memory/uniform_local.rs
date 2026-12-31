//! Isolated, opt-in placement of the scene uniform packet in device-local memory.
//! Initial upload uses a single vkCmdUpdateBuffer; existing partial updates
//! and their frame fences retain exactly the prior contract.
use super::{Buffer, MemoryInfo, trace};
use crate::{Error, command::Pool};
use ash::{vk, vk::Handle};

const USAGE: vk::BufferUsageFlags = vk::BufferUsageFlags::from_raw(
    vk::BufferUsageFlags::UNIFORM_BUFFER.as_raw()
        | vk::BufferUsageFlags::TRANSFER_DST.as_raw()
        | vk::BufferUsageFlags::STORAGE_BUFFER.as_raw(),
);

fn valid_size(size: usize) -> bool {
    size > 0 && size <= 65536 && size.is_multiple_of(4)
}

impl Buffer {
    pub(crate) fn upload_scene_uniform(
        device: &ash::Device,
        memory: MemoryInfo,
        pool: &Pool,
        queue: vk::Queue,
        data: &[u8],
    ) -> Result<Self, Error> {
        if std::env::var("PLUSD_PROBE_DEVICE_LOCAL").as_deref() != Ok("1")
            || std::env::var_os("PLUSD_HOST_BUFFERS").is_some()
        {
            return Self::upload(device, memory, data, USAGE);
        }
        if !valid_size(data.len()) {
            return Err(Error::Unsupported(
                "uniforme local: rango de actualización inválido",
            ));
        }
        let Some(buffer) = Self::allocate_scene_local(device, memory, data.len())? else {
            eprintln!("PROBE_DEVICE_LOCAL fallback host (no compatible local or budget)");
            return Self::upload(device, memory, data, USAGE);
        };
        // Caller drained the shared pool before installation. The command
        // embeds the small initial payload, so no staging allocation/map is needed.
        let command = pool.begin()?;
        let barrier = [vk::BufferMemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::ALL_TRANSFER)
            .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
            .dst_stage_mask(
                vk::PipelineStageFlags2::VERTEX_SHADER | vk::PipelineStageFlags2::FRAGMENT_SHADER,
            )
            .dst_access_mask(vk::AccessFlags2::UNIFORM_READ | vk::AccessFlags2::SHADER_STORAGE_READ)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .buffer(buffer.raw)
            .offset(0)
            .size(data.len() as u64)];
        // SAFETY: packet satisfies vkCmdUpdateBuffer size/alignment; buffer
        // has TRANSFER_DST/UNIFORM usage, same queue, no in-flight readers.
        unsafe {
            device.cmd_update_buffer(command, buffer.raw, 0, data);
            device.cmd_pipeline_barrier2(
                command,
                &vk::DependencyInfo::default().buffer_memory_barriers(&barrier),
            );
            device.end_command_buffer(command).map_err(Error::Vulkan)?;
            device
                .queue_submit(
                    queue,
                    &[vk::SubmitInfo::default().command_buffers(&[command])],
                    vk::Fence::null(),
                )
                .map_err(Error::Vulkan)?;
            device.queue_wait_idle(queue).map_err(Error::Vulkan)?;
        }
        trace::event(
            "uniform_local_init",
            device,
            buffer.memory,
            Some(("buffer", buffer.raw.as_raw())),
            data.len() as u64,
            None,
        );
        eprintln!(
            "PROBE_DEVICE_LOCAL initialized {} bytes in DEVICE_LOCAL, no host map",
            data.len()
        );
        Ok(buffer)
    }

    fn allocate_scene_local(
        device: &ash::Device,
        memory: MemoryInfo,
        size: usize,
    ) -> Result<Option<Self>, Error> {
        let info = vk::BufferCreateInfo::default()
            .size(size as u64)
            .usage(USAGE);
        // SAFETY: valid device and nonzero, bounded buffer size.
        let raw = match unsafe { device.create_buffer(&info, None) } {
            Ok(raw) => raw,
            Err(vk::Result::ERROR_OUT_OF_DEVICE_MEMORY) => return Ok(None),
            Err(err) => return Err(Error::Vulkan(err)),
        };
        let mut buffer = Self {
            device: device.clone(),
            raw,
            memory: vk::DeviceMemory::null(),
        };
        // SAFETY: buffer is live; restrict requirements to fitting, local types.
        let mut req = unsafe { device.get_buffer_memory_requirements(raw) };
        req.memory_type_bits = memory.fitting_types(req);
        if memory
            .compatible(req.memory_type_bits, vk::MemoryPropertyFlags::DEVICE_LOCAL)
            .is_none()
        {
            return Ok(None);
        }
        buffer.memory = match memory.allocate(device, req, vk::MemoryPropertyFlags::DEVICE_LOCAL) {
            Ok(allocation) => allocation,
            Err(Error::Vulkan(vk::Result::ERROR_OUT_OF_DEVICE_MEMORY)) => return Ok(None),
            Err(err) => return Err(err),
        };
        // SAFETY: compatible memory and alignment; no existing GPU users.
        unsafe { device.bind_buffer_memory(raw, buffer.memory, 0) }.map_err(Error::Vulkan)?;
        trace::event(
            "bind",
            device,
            buffer.memory,
            Some(("buffer", raw.as_raw())),
            0,
            None,
        );
        Ok(Some(buffer))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn update_size_obeys_vulkan_contract() {
        for valid in [4, 16640, 65536] {
            assert!(valid_size(valid));
        }
        for invalid in [0, 1, 16641, 65540] {
            assert!(!valid_size(invalid));
        }
    }
    #[test]
    fn uniform_local_selects_device_local_even_when_not_host_visible() {
        let mut props = vk::PhysicalDeviceMemoryProperties {
            memory_type_count: 2,
            ..Default::default()
        };
        props.memory_types[0].property_flags =
            vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
        props.memory_types[1].property_flags = vk::MemoryPropertyFlags::DEVICE_LOCAL;
        let m = MemoryInfo(props);
        assert_eq!(
            m.compatible(3, vk::MemoryPropertyFlags::DEVICE_LOCAL),
            Some(1)
        );
        assert_eq!(m.compatible(1, vk::MemoryPropertyFlags::DEVICE_LOCAL), None);
    }
}
