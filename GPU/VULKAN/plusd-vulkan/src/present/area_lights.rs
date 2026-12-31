use super::Present;
use crate::{Error, pipeline::MAX_LOCAL_LIGHTS};

type Shape = [[f32; 4]; 2];
fn pack(shapes: &[Shape]) -> Result<[Shape; MAX_LOCAL_LIGHTS], Error> {
    if shapes.len() > MAX_LOCAL_LIGHTS
        || shapes.iter().any(|&[n, r]| {
            if n == [0.; 4] && r == [0.; 4] {
                return false;
            }
            let dot = |a: [f32; 4], b: [f32; 4]| (0..3).map(|i| a[i] * b[i]).sum::<f32>();
            n.iter().chain(&r).any(|v| !v.is_finite())
                || !(0.005..=64.0).contains(&n[3].abs())
                || !(0.005..=64.0).contains(&r[3])
                || !(0.99..=1.01).contains(&dot(n, n))
                || !(0.99..=1.01).contains(&dot(r, r))
                || dot(n, r).abs() > 0.005
        })
    {
        return Err(Error::Unsupported("area light shape"));
    }
    let mut packed = [[[0.; 4]; 2]; MAX_LOCAL_LIGHTS];
    packed[..shapes.len()].copy_from_slice(shapes);
    Ok(packed)
}
pub(super) struct LocalPacket {
    pub count: f32,
    pub slots: [Shape; MAX_LOCAL_LIGHTS],
}
fn local_packet(
    lights: &[Shape],
    shapes: &[Shape],
) -> Result<(LocalPacket, [Shape; MAX_LOCAL_LIGHTS]), Error> {
    if lights.len() != shapes.len() {
        return Err(Error::Unsupported("adaptive light/shape mismatch"));
    }
    super::irradiance::pack(&[], &[], lights)?;
    let shapes = pack(shapes)?;
    let mut slots = [[[0.; 4]; 2]; MAX_LOCAL_LIGHTS];
    slots[..lights.len()].copy_from_slice(lights);
    Ok((
        LocalPacket {
            count: lights.len() as f32,
            slots,
        },
        shapes,
    ))
}
impl<W> Present<W> {
    /// Replace only the local-light slots and aligned emitter shapes in the next
    /// synchronized frame. An indexed local shadow is deliberately unsupported.
    pub fn set_adaptive_local_lights(
        &mut self,
        lights: &[Shape],
        shapes: &[Shape],
    ) -> Result<(), Error> {
        let (packet, shapes) = local_packet(lights, shapes)?;
        let t = self
            .terrain
            .as_mut()
            .ok_or(Error::Unsupported("adaptive light without terrain"))?;
        if t.local_shadow.is_some() {
            return Err(Error::Unsupported("adaptive light with local shadow"));
        }
        t.local_lights_pending = Some(packet);
        t.area_lights_pending = Some(shapes);
        // Do not blend history computed with a different light set.
        t.frame.previous.set(None);
        Ok(())
    }

    /// One area shape per local-light index: unit normal + half width, unit
    /// tangent + half height. A zero packet preserves the original point emitter.
    pub fn set_area_light_shapes(&mut self, shapes: &[Shape]) -> Result<(), Error> {
        let packed = pack(shapes)?;
        let t = self
            .terrain
            .as_mut()
            .ok_or(Error::Unsupported("area light without terrain"))?;
        t.area_lights_pending = Some(packed);
        // Shape/orientation changes alter the split light and HDR too.
        // Conservatively invalidate just as the adaptive-light setter does.
        t.frame.previous.set(None);
        Ok(())
    }
}
// Compact bit mask ABI for the fixed 8x4x8 world window. One source bit once.
const CLUSTER_MAGIC: u32 = 0x504c4301;
fn clustered_packet(
    origin: [i32; 3],
    lights: &[Shape],
    shapes: &[Shape],
    masks: &[[u32; 8]],
) -> Result<Vec<u32>, Error> {
    if lights.is_empty()
        || lights.len() > 256
        || shapes.len() != lights.len()
        || masks.len() != 256
        || origin.iter().any(|v| v.unsigned_abs() > 125_010)
    {
        return Err(Error::Unsupported("clustered lights packet"));
    }
    let mut words = vec![0; crate::pipeline::CLUSTER_BYTES / 4];
    words[0] = CLUSTER_MAGIC;
    words[1] = lights.len() as u32;
    for i in 0..3 {
        words[2 + i] = origin[i] as u32;
    }
    for (i, (&light, &shape)) in lights.iter().zip(shapes).enumerate() {
        // Existing finite point/area validation, without enlarging the UBO.
        local_packet(&[light], &[shape])?;
        if light[0][..3].iter().any(|v| v.abs() > 1_000_000.) {
            return Err(Error::Unsupported("clustered light position"));
        }
        let data = [light[0], light[1], shape[0], shape[1]];
        for (n, value) in data.iter().flatten().enumerate() {
            words[8 + i * 16 + n] = value.to_bits();
        }
    }
    for (i, mask) in masks.iter().enumerate() {
        for (word, &bits) in mask.iter().enumerate() {
            let remaining = lights.len().saturating_sub(word * 32).min(32);
            let valid = if remaining == 32 {
                u32::MAX
            } else {
                (1u32 << remaining) - 1
            };
            if bits & !valid != 0 {
                return Err(Error::Unsupported("clustered lights source mask"));
            }
            words[8 + 256 * 16 + i * 8 + word] = bits;
        }
    }
    Ok(words)
}
impl<W> Present<W> {
    /// Install an opt-in fixed cluster window. Outside the window the shader
    /// uses the existing eight-slot director. No indexed local shadow allowed.
    pub fn set_clustered_local_lights(
        &mut self,
        origin: [i32; 3],
        lights: &[Shape],
        shapes: &[Shape],
        masks: &[[u32; 8]],
    ) -> Result<(), Error> {
        let words = clustered_packet(origin, lights, shapes, masks)?;
        let terrain = self
            .terrain
            .as_mut()
            .ok_or(Error::Unsupported("clustered lights without terrain"))?;
        if terrain.local_shadow.is_some() {
            return Err(Error::Unsupported("clustered lights with local shadow"));
        }
        terrain.clustered_lights_pending = Some(words);
        terrain.frame.previous.set(None);
        Ok(())
    }
}
pub(super) fn record_cluster(
    terrain: &mut super::Terrain,
    device: &ash::Device,
    command: ash::vk::CommandBuffer,
) {
    use ash::vk;
    let Some(words) = terrain.clustered_lights_pending.take() else {
        return;
    };
    let bytes = bytemuck::cast_slice(&words);
    let offset = crate::pipeline::CLUSTER_OFFSET as u64;
    let buffer = terrain.previous_pose.raw;
    let barrier = [vk::BufferMemoryBarrier2::default()
        .src_stage_mask(vk::PipelineStageFlags2::ALL_TRANSFER)
        .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
        .dst_stage_mask(vk::PipelineStageFlags2::FRAGMENT_SHADER)
        .dst_access_mask(vk::AccessFlags2::SHADER_STORAGE_READ)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .buffer(buffer)
        .offset(offset)
        .size(bytes.len() as u64)];
    // SAFETY: owning frame wait passed before this call. Fixed 24,608 bytes,
    // offset aligned to 256, descriptor range and transfer destination valid.
    unsafe {
        terrain
            .frame
            .uniform_audit
            .write(device, command, buffer, offset, bytes);
        device.cmd_pipeline_barrier2(
            command,
            &vk::DependencyInfo::default().buffer_memory_barriers(&barrier),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clustered_packet_preserves_32_bit_boundary_and_rejects_bad_ids() {
        let lights = vec![[[1., 2., 3., 8.], [1., 1., 1., 100.]]; 33];
        let shapes = vec![[[0.; 4]; 2]; 33];
        let mut masks = vec![[0; 8]; 256];
        masks[0][0] = u32::MAX;
        masks[0][1] = 1;
        let p = clustered_packet([-4, -2, -4], &lights, &shapes, &masks).unwrap();
        assert_eq!(p[0], CLUSTER_MAGIC);
        assert_eq!(p[1], 33);
        assert_eq!(p[2] as i32, -4);
        assert_eq!(&p[4104..4106], &[u32::MAX, 1]);
        assert_eq!(p.len() * 4, crate::pipeline::CLUSTER_BYTES);
        masks[0][1] = 2;
        assert!(clustered_packet([0; 3], &lights, &shapes, &masks).is_err());
    }
    #[test]
    fn local_packet_updates_aligned_slots_and_zeros_removed_slots() {
        let light = [[1., 2., 3., 8.], [1., 0.5, 0., 100.]];
        let shape = [[0., -1., 0., 2.], [1., 0., 0., 1.]];
        let (p, s) = local_packet(&[light], &[shape]).unwrap();
        assert_eq!(p.count, 1.);
        assert_eq!(p.slots[0], light);
        assert_eq!(s[0], shape);
        assert_eq!(p.slots[1], [[0.; 4]; 2]);
        assert_eq!(s[1], [[0.; 4]; 2]);
        let (p, s) = local_packet(&[], &[]).unwrap();
        assert_eq!(p.count, 0.);
        assert_eq!(p.slots, [[[0.; 4]; 2]; MAX_LOCAL_LIGHTS]);
        assert_eq!(s, [[[0.; 4]; 2]; MAX_LOCAL_LIGHTS]);
        assert!(local_packet(&[light], &[]).is_err());
        let bad = [[0., 0., 0., 65.], [1., 1., 1., 100.]];
        assert!(local_packet(&[bad], &[shape]).is_err());
    }
    #[test]
    fn validates_rectangle_and_preserves_legacy_point_slots() {
        let area = [[0., -1., 0., 2.], [1., 0., 0., 1.]];
        let result = pack(&[[[0.; 4]; 2], area]).unwrap();
        assert_eq!(result[1], area);
        assert_eq!(result[0], [[0.; 4]; 2]);
        assert_eq!(result[7], [[0.; 4]; 2]);
        let ellipse = [[0., -1., 0., -2.], [1., 0., 0., 1.]];
        assert_eq!(pack(&[ellipse]).unwrap()[0], ellipse);
        assert_eq!(
            std::mem::size_of_val(&result),
            crate::pipeline::AREA_LIGHT_BYTES
        );
        for invalid in [
            [[0., -1., 0., 0.], [1., 0., 0., 1.]],
            [[0., -1., 0., 2.], [0., -1., 0., 1.]],
            [[0., -1., 0., 2.], [f32::NAN, 0., 0., 1.]],
            [[0., -2., 0., 2.], [1., 0., 0., 1.]],
        ] {
            assert!(pack(&[invalid]).is_err());
        }
        assert!(pack(&[area; MAX_LOCAL_LIGHTS + 1]).is_err());
    }
}
