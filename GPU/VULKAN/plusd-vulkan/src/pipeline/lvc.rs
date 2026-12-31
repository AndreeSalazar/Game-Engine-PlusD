//! Per-draw LVC state multiplexed into the existing diagnostic word only in
//! normal raster/planar passes. Depth casters keep the full outgoing mesh.
use super::{Flavor, Pipeline};
use crate::{
    memory::DEPTH_FORMAT,
    scene::{LvcRole, Mesh},
};
use ash::vk;
use std::cell::Cell;
pub(super) struct DrawState<'a> {
    p: &'a Pipeline,
    normal: f32,
    last: Cell<f32>,
    mask: bool,
}
impl<'a> DrawState<'a> {
    pub(super) fn new(p: &'a Pipeline, normal: f32) -> Self {
        let mask = normal == 0.
            && p.format != DEPTH_FORMAT
            && matches!(p.flavor, Flavor::Standard | Flavor::Planar);
        Self {
            p,
            normal,
            last: Cell::new(normal),
            mask,
        }
    }
    pub(super) fn accepts(&self, m: &Mesh) -> bool {
        self.mask || !matches!(m.lvc_role, Some(LvcRole::Incoming(_)))
    }
    pub(super) fn bind(&self, command: vk::CommandBuffer, m: &Mesh) {
        let value = if self.mask {
            match m.lvc_role {
                Some(LvcRole::Outgoing(q)) => 1000. + f32::from(q),
                Some(LvcRole::Incoming(q)) => 2000. + f32::from(q),
                None => self.normal,
            }
        } else {
            self.normal
        };
        self.set(command, value);
    }
    pub(super) fn restore(&self, command: vk::CommandBuffer) {
        self.set(command, self.normal);
    }
    fn set(&self, command: vk::CommandBuffer, value: f32) {
        if self.last.replace(value) == value {
            return;
        }
        // SAFETY: same bound graphics layout and word 68 as the initial
        // camera/diagnostic push; both overlapping stage ranges are named.
        unsafe {
            self.p.device.cmd_push_constants(
                command,
                self.p.layout,
                vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT,
                68,
                bytemuck::bytes_of(&value),
            );
        }
    }
}
