//! Optional bounded current/previous skin palette; isolated from legacy pose banks.
//! Evolves the M35 pilot. Only changed packets generate transfers.
use super::Present;
use crate::core::Error;
use ash::vk;
const START: u32 = 0x50445332;
const END: u32 = 0x32534450;
pub fn reserve(words: &mut Vec<u32>) -> Result<(), Error> {
    let joints = words.get(2).copied().unwrap_or(0) as usize;
    if words.len() < 9
        || words[1] == 0
        || !(1..=512).contains(&joints)
        || words.last() == Some(&END)
    {
        return Err(Error::Unsupported("invalid director palette reservation"));
    }
    words.extend([START, 0]);
    words.resize(words.len() + joints * 24, 0);
    words.push(END);
    Ok(())
}
pub(super) struct DynamicPalette {
    offset: u64,
    desired: Vec<u32>,
    last: Vec<u32>,
    packet: Vec<u32>,
    submitted: Vec<u32>,
    queued: bool,
    recorded: bool,
}
pub(super) fn split(
    words: &[u32],
    joints: usize,
) -> Result<(&[u32], Option<DynamicPalette>), Error> {
    if words.last() != Some(&END) {
        return Ok((words, None));
    }
    if !(1..=512).contains(&joints) {
        return Err(Error::Unsupported("invalid director palette size"));
    }
    let start = words
        .len()
        .checked_sub(3 + joints * 24)
        .ok_or(Error::Unsupported("truncated director palette"))?;
    if words[start] != START || words[start + 1..words.len() - 1].iter().any(|&v| v != 0) {
        return Err(Error::Unsupported("invalid director palette sentinel"));
    }
    Ok((
        &words[..start],
        Some(DynamicPalette {
            offset: ((start + 1) * 4) as u64,
            desired: vec![0; 12 * joints],
            last: vec![0; 12 * joints],
            packet: vec![0; 1 + 24 * joints],
            submitted: vec![0; 1 + 24 * joints],
            queued: false,
            recorded: false,
        }),
    ))
}
impl DynamicPalette {
    pub(super) fn active(&self) -> bool {
        self.queued
    }
    fn queue(&mut self, rows: &[[f32; 12]]) -> Result<(), Error> {
        if rows.len() * 12 != self.desired.len()
            || rows
                .as_flattened()
                .iter()
                .any(|v| !v.is_finite() || v.abs() > 20.)
        {
            return Err(Error::Unsupported("invalid director affine rows"));
        }
        for (dst, &v) in self.desired.iter_mut().zip(rows.as_flattened()) {
            *dst = v.to_bits();
        }
        self.queued = true;
        Ok(())
    }
    fn prepare(&mut self) -> (bool, bool) {
        if !self.queued {
            return (false, false);
        }
        let geometry_changed = !self.recorded || self.desired != self.last;
        let n = self.desired.len();
        self.packet[0] = 1;
        self.packet[1..1 + n].copy_from_slice(&self.desired);
        self.packet[1 + n..].copy_from_slice(if self.recorded {
            &self.last
        } else {
            &self.desired
        });
        (geometry_changed, self.packet != self.submitted)
    }
    fn finish(&mut self) {
        self.last.copy_from_slice(&self.desired);
        self.submitted.copy_from_slice(&self.packet);
        self.recorded = true;
    }
    pub(super) fn record(
        &mut self,
        device: &ash::Device,
        command: vk::CommandBuffer,
        buffer: vk::Buffer,
    ) -> bool {
        let (changed, dirty) = self.prepare();
        if !dirty {
            return changed;
        }
        let bytes = bytemuck::cast_slice(&self.packet);
        let size = bytes.len() as u64;
        let barrier = vk::BufferMemoryBarrier2::default()
            .buffer(buffer)
            .offset(self.offset)
            .size(size)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED);
        let before = [barrier
            .src_stage_mask(vk::PipelineStageFlags2::VERTEX_SHADER)
            .src_access_mask(vk::AccessFlags2::SHADER_STORAGE_READ)
            .dst_stage_mask(vk::PipelineStageFlags2::ALL_TRANSFER)
            .dst_access_mask(vk::AccessFlags2::TRANSFER_WRITE)];
        let after = [barrier
            .src_stage_mask(vk::PipelineStageFlags2::ALL_TRANSFER)
            .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::VERTEX_SHADER)
            .dst_access_mask(vk::AccessFlags2::SHADER_STORAGE_READ)];
        // SAFETY: allocated TRANSFER_DST range, aligned and at most 49156 bytes;
        // frame fence completes prior reads. Before/after barriers order all passes.
        unsafe {
            device.cmd_pipeline_barrier2(
                command,
                &vk::DependencyInfo::default().buffer_memory_barriers(&before),
            );
            device.cmd_update_buffer(command, buffer, self.offset, bytes);
            device.cmd_pipeline_barrier2(
                command,
                &vk::DependencyInfo::default().buffer_memory_barriers(&after),
            );
        }
        self.finish();
        changed
    }
}
impl<W> Present<W> {
    pub fn set_director_palette(&mut self, rows: &[[f32; 12]]) -> Result<(), Error> {
        self.terrain
            .as_mut()
            .and_then(|t| t.director_palette.as_mut())
            .ok_or(Error::Unsupported("director palette not reserved"))?
            .queue(rows)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn current_previous_and_stale_packet_guard() {
        let mut words = vec![0, 2, 1, 2, 0, 0, 0, 0, 0];
        words.extend([0; 48]);
        let old = words.clone();
        reserve(&mut words).unwrap();
        let (legacy, slot) = split(&words, 1).unwrap();
        assert_eq!(legacy, old);
        let mut slot = slot.unwrap();
        assert!(!slot.active());
        slot.queue(&[[1.; 12]]).unwrap();
        assert_eq!(slot.prepare(), (true, true));
        assert_eq!(&slot.packet[1..13], &slot.packet[13..]);
        slot.finish();
        slot.queue(&[[2.; 12]]).unwrap();
        assert_eq!(slot.prepare(), (true, true));
        assert_eq!(slot.packet[1], 2f32.to_bits());
        assert_eq!(slot.packet[13], 1f32.to_bits());
        slot.finish();
        assert_eq!(slot.prepare(), (false, true));
        slot.finish();
        assert_eq!(slot.prepare(), (false, false));
        assert!(slot.queue(&[[f32::NAN; 12]]).is_err());
    }
}
