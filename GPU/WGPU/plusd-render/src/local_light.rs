use wgpu::util::DeviceExt;

const MAX_LIGHTS: usize = 8;
const MAX_CONTACTS: usize = 32;
const MAX_BLOCKERS: usize = 24;
const BLOCKER_START: usize = 1 + 2 * MAX_LIGHTS + 2 * MAX_CONTACTS;
type Packed = [[f32; 4]; BLOCKER_START + 2 * MAX_BLOCKERS];

/// Bounded warm or cool light in world coordinates. Color is linear RGB.
#[derive(Clone, Copy)]
pub struct PointLight {
    pub position: [f32; 3],
    pub color: [f32; 3],
    pub intensity: f32,
    pub radius: f32,
}

/// Authored contact occlusion around a known footprint on the ground or deck.
/// It affects nearby upward-facing surfaces without adding a shadow map.
#[derive(Clone, Copy)]
pub struct ContactShadow {
    pub position: [f32; 3],
    pub radii: [f32; 2],
    pub height_fade: f32,
    pub strength: f32,
}

/// Static box that blocks local lights, in world coordinates and meters.
#[derive(Clone, Copy)]
pub struct LightBlocker {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

pub(crate) struct LocalLightBuffer(pub(crate) wgpu::Buffer);

impl LocalLightBuffer {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        Self(
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Local lights, footprints and blockers"),
                contents: bytemuck::cast_slice(&[[0.0_f32; 4]; BLOCKER_START + 2 * MAX_BLOCKERS]),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            }),
        )
    }

    pub(crate) fn update(
        &self,
        queue: &wgpu::Queue,
        lights: &[PointLight],
        contacts: &[ContactShadow],
        blockers: &[LightBlocker],
    ) -> Result<(), &'static str> {
        let packed = pack(lights, contacts, blockers)?;
        queue.write_buffer(&self.0, 0, bytemuck::cast_slice(&packed));
        Ok(())
    }
}

fn pack(
    lights: &[PointLight],
    contacts: &[ContactShadow],
    blockers: &[LightBlocker],
) -> Result<Packed, &'static str> {
    if lights.len() > MAX_LIGHTS || contacts.len() > MAX_CONTACTS || blockers.len() > MAX_BLOCKERS {
        return Err("scene exceeds the local lighting budget");
    }
    let mut packed = [[0.0; 4]; BLOCKER_START + 2 * MAX_BLOCKERS];
    packed[0] = [
        lights.len() as f32,
        contacts.len() as f32,
        blockers.len() as f32,
        0.0,
    ];
    for (i, light) in lights.iter().enumerate() {
        if !light.position.into_iter().all(valid_position)
            || !light
                .color
                .into_iter()
                .all(|value| (0.0..=1.0).contains(&value))
            || !(0.0..=200.0).contains(&light.intensity)
            || !(0.05..=64.0).contains(&light.radius)
        {
            return Err("invalid local point light");
        }
        let [x, y, z] = light.position;
        let [r, g, b] = light.color;
        packed[1 + i * 2] = [x, y, z, light.radius];
        packed[2 + i * 2] = [r, g, b, light.intensity];
    }
    for (i, shadow) in contacts.iter().enumerate() {
        if !shadow.position.into_iter().all(valid_position)
            || !shadow
                .radii
                .into_iter()
                .all(|value| (0.05..=16.0).contains(&value))
            || !(0.02..=4.0).contains(&shadow.height_fade)
            || !(0.0..=0.85).contains(&shadow.strength)
        {
            return Err("invalid contact footprint");
        }
        let [x, y, z] = shadow.position;
        let [rx, rz] = shadow.radii;
        packed[1 + 2 * MAX_LIGHTS + i * 2] = [x, y, z, shadow.height_fade];
        packed[2 + 2 * MAX_LIGHTS + i * 2] = [rx, rz, shadow.strength, 0.0];
    }
    for (i, blocker) in blockers.iter().enumerate() {
        if !blocker.min.into_iter().zip(blocker.max).all(|(min, max)| {
            valid_position(min) && valid_position(max) && (0.01..=64.0).contains(&(max - min))
        }) {
            return Err("invalid local light blocker bounds");
        }
        let [x, y, z] = blocker.min;
        let [a, b, c] = blocker.max;
        packed[BLOCKER_START + i * 2] = [x, y, z, 0.0];
        packed[BLOCKER_START + i * 2 + 1] = [a, b, c, 0.0];
    }
    Ok(packed)
}

fn valid_position(value: f32) -> bool {
    value.abs() <= 16_384.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packing_matches_the_uniform_and_rejects_invalid_inputs() {
        let light = PointLight {
            position: [4.0, 2.0, -5.0],
            color: [1.0, 0.5, 0.25],
            intensity: 12.0,
            radius: 6.0,
        };
        let contact = ContactShadow {
            position: [1.0, 2.0, 3.0],
            radii: [0.4, 0.6],
            height_fade: 0.2,
            strength: 0.7,
        };
        let blocker = LightBlocker {
            min: [-1.0, 0.0, -1.0],
            max: [1.0, 0.1, 1.0],
        };
        let packed = pack(&[light], &[contact], &[blocker]).unwrap();
        assert_eq!(packed[0], [1.0, 1.0, 1.0, 0.0]);
        assert_eq!(packed[2], [1.0, 0.5, 0.25, 12.0]);
        assert_eq!(packed[1 + 2 * MAX_LIGHTS], [1.0, 2.0, 3.0, 0.2]);
        assert_eq!(packed[BLOCKER_START], [-1.0, 0.0, -1.0, 0.0]);
        assert_eq!(packed[BLOCKER_START + 1], [1.0, 0.1, 1.0, 0.0]);
        assert!(
            pack(
                &[],
                &[],
                &[LightBlocker {
                    max: blocker.min,
                    ..blocker
                }]
            )
            .is_err()
        );
        assert!(pack(&[], &[], &[blocker; MAX_BLOCKERS + 1]).is_err());
        assert!(pack(&[light; MAX_LIGHTS + 1], &[], &[]).is_err());
        assert!(
            pack(
                &[],
                &[ContactShadow {
                    radii: [0.0, 0.6],
                    ..contact
                }],
                &[],
            )
            .is_err()
        );
    }
}
