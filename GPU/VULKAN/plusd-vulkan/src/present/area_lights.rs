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
#[cfg(test)]
mod tests {
    use super::*;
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
