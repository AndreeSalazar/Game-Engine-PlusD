//! Bounded particle draws, with a separate premultiplied glass-back layer.
use super::{Flavor, Pipeline};
use ash::vk;

impl Pipeline {
    pub(crate) fn new_smoke_pane_bake(
        device: &ash::Device,
        format: vk::Format,
        geometry: vk::ImageView,
        probe: &crate::memory::Buffer,
    ) -> Result<Self, crate::Error> {
        Self::create(
            device,
            format,
            None,
            &[geometry],
            Some(probe),
            None,
            Flavor::SmokePaneBake,
        )
    }

    pub(crate) fn draw_particles(
        &self,
        command: vk::CommandBuffer,
        packet: &[[f32; 4]; 7],
        instances: u32,
    ) {
        // Snow and fracture retain their seven original vec4s. Zero the
        // reserved smoke-pane tail for both stages on every draw.
        let mut expanded = [[0.0; 4]; 8];
        expanded[..7].copy_from_slice(packet);
        self.draw_particle_packet(command, &expanded, instances);
    }

    pub(crate) fn draw_smoke_particles(
        &self,
        command: vk::CommandBuffer,
        packet: &[[f32; 4]; 8],
        instances: u32,
    ) {
        self.draw_particle_packet(command, packet, instances);
    }

    fn draw_particle_packet(
        &self,
        command: vk::CommandBuffer,
        packet: &[[f32; 4]; 8],
        instances: u32,
    ) {
        let set = self.palette.as_ref().expect("snow depth set");
        // SAFETY: callers establish a full-frame viewport/scissor and rendering
        // attachment compatible with this pipeline. Geometry is sampled, and
        // the packet is exactly 128 bytes, valid for both named stages.
        unsafe {
            self.device
                .cmd_bind_pipeline(command, vk::PipelineBindPoint::GRAPHICS, self.pipeline);
            self.device.cmd_bind_descriptor_sets(
                command,
                vk::PipelineBindPoint::GRAPHICS,
                self.layout,
                0,
                &[set.set],
                &[],
            );
            self.device.cmd_push_constants(
                command,
                self.layout,
                vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT,
                0,
                bytemuck::bytes_of(packet),
            );
            self.device.cmd_draw(command, 6, instances, 0, 0);
        }
    }
}
