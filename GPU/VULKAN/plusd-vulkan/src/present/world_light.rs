//! One optional static reflector set. Retire descriptors with the layer.
//! No per-frame mesh conversion, no changes to the viewer or pose buffer.
use super::{HDR, Present, Terrain, software_rt};
use crate::{Error, memory::Buffer, pipeline::Pipeline};
use ash::vk;

pub(super) struct Layer {
    pub(super) id: usize,
    pub(super) authored: bool,
    pub(super) emission_samples: u32,
    pub(super) rays: Option<Rays>,
}
pub(super) struct Rays {
    pub(super) pipeline: Pipeline,
    _geometry: Buffer,
}

impl Terrain {
    pub(super) fn forget_light(&mut self, id: usize) {
        if self
            .world_light
            .as_ref()
            .is_some_and(|layer| layer.id == id)
        {
            self.world_light = None;
            self.frame.previous.set(None);
        }
    }
}

impl<W> Present<W> {
    /// Opt a loaded static layer into world lighting. On BVH rejection the
    /// layer continues to receive cascades and raster reflections.
    pub fn light_world_layer(
        &mut self,
        id: usize,
        vertices: &[[f32; 10]],
        indices: &[u32],
        atlas: Option<&[[f32; 3]]>,
        trace: bool,
    ) -> Result<(), Error> {
        let t = self
            .terrain
            .as_mut()
            .ok_or(Error::Unsupported("luz sin escena"))?;
        if !t.layers.contains_key(&id) || t._ray_geometry.is_some() {
            return Err(Error::Unsupported("capa de mundo no disponible"));
        }
        if t.world_light.is_some() {
            eprintln!("PlusD · la primera capa conserva el BVH, las demás usan raster");
            return Ok(());
        }
        // Validate the packet before reserving the only world-light slot.
        let packet = if trace {
            let mut packet = software_rt::world(vertices, indices, atlas)?;
            if std::env::var("PLUSD_RT_SSR_BLEND").as_deref() == Ok("1") {
                packet[8] |= 128;
                eprintln!("RT_SSR_BLEND active: coverage-weighted SSR residual");
            }
            Some(packet)
        } else {
            None
        };
        self.sync.wait()?;
        t.frame.previous.set(None);
        let _ = t.world_light.insert(Layer {
            id,
            authored: false,
            emission_samples: 0,
            rays: None,
        });
        let Some(packet) = packet else {
            eprintln!("PlusD · luz de mundo · raster");
            return Ok(());
        };
        let result = self.install_world_packet(packet);
        if result.is_err()
            && let Some(t) = self.terrain.as_mut()
        {
            t.world_light = None;
        }
        result
    }

    pub fn light_authored_group(
        &mut self,
        id: usize,
        vertices: &[[f32; 10]],
        indices: &[u32],
        pbr: &[[f32; 3]],
        samples: u32,
    ) -> Result<(), Error> {
        let mut packet = software_rt::world_authored(vertices, indices, pbr, samples)?;
        let ray_lod = std::env::var("PLUSD_RT_LOD_RAYS").as_deref() == Ok("1");
        packet[8] = ray_lod_flags(samples, ray_lod);
        if packet[8] & 64 != 0 {
            eprintln!("RT_LOD_RAYS active: diffuse secondary 16..4, direct visibility unchanged");
        }
        let t = self
            .terrain
            .as_mut()
            .ok_or(Error::Unsupported("grupo sin escena"))?;
        if !t.layers.contains_key(&id) || t._ray_geometry.is_some() || t.world_light.is_some() {
            return Err(Error::Unsupported("grupo CINE no disponible"));
        }
        self.sync.wait()?;
        t.frame.previous.set(None);
        let _ = t.world_light.insert(Layer {
            id,
            authored: true,
            emission_samples: samples,
            rays: None,
        });
        let result = self.install_world_packet(packet);
        if result.is_err()
            && let Some(t) = self.terrain.as_mut()
        {
            t.world_light = None;
        }
        result
    }

    fn install_world_packet(&mut self, packet: Vec<u32>) -> Result<(), Error> {
        let t = self
            .terrain
            .as_mut()
            .ok_or(Error::Unsupported("luz sin escena"))?;
        // Direct backend consumers must not introduce ray work after choosing
        // a raster-only reduced scene. The project declares possible streamed
        // BVHs *before* frame allocation so it selects native when required.
        if t.frame.output_scale.is_some() && !super::spatial_scale::ray_compatible(true) {
            return Err(Error::Unsupported("scaled RT requires explicit bounded QA"));
        }
        let layer = t
            .world_light
            .as_mut()
            .ok_or(Error::Unsupported("luz sin capa"))?;
        let geometry = Buffer::upload(
            &self.device,
            t.memory,
            bytemuck::cast_slice(&packet),
            vk::BufferUsageFlags::STORAGE_BUFFER,
        )?;
        let mut views = t
            ._material_maps
            .iter()
            .map(|image| image.view)
            .collect::<Vec<_>>();
        let fallback = *views
            .first()
            .ok_or(Error::Unsupported("atlas de mundo ausente"))?;
        views.push(
            t.local_shadow
                .as_ref()
                .map_or(fallback, |target| target.image.view),
        );
        let path_variant = layer.authored && (packet[8] & 48) == 48;
        let create_pipeline = if path_variant {
            Pipeline::new_cine_path
        } else {
            Pipeline::new_software_ray
        };
        let pipeline = create_pipeline(
            &self.device,
            HDR,
            &t._palette,
            &geometry,
            &views,
            &t.previous_pose,
        )?;
        if path_variant {
            eprintln!("PlusD CINE path: dedicated fragment variant");
        }
        layer.rays = Some(Rays {
            pipeline,
            _geometry: geometry,
        });
        if layer.authored {
            eprintln!(
                "PlusD CINE emitter BVH: {} emissive triangles, {} direct samples, indirect mode {}",
                packet[6],
                packet[8] & 15,
                (packet[8] >> 4) & 3
            );
        }
        eprintln!(
            "PlusD · luz de mundo · software BVH · {} nodos · {} triángulos · {} bytes",
            packet[3],
            packet[4],
            packet.len() * 4
        );
        Ok(())
    }
}

// Opt-in flag only for the 16-sample secondary diffuse mode; neither direct
// NEE nor the two-path experimental fragment variant changes its contract.
fn ray_lod_flags(samples: u32, enabled: bool) -> u32 {
    if enabled && samples & 48 == 32 {
        samples | 64
    } else {
        samples
    }
}
#[test]
fn ray_lod_only_affects_high_diffuse_secondary_mode() {
    for n in [
        0, 1, 2, 4, 8, 17, 18, 20, 24, 33, 34, 36, 40, 49, 50, 52, 56,
    ] {
        assert_eq!(ray_lod_flags(n, false), n);
        let v = ray_lod_flags(n, true);
        assert_eq!(v & 63, n);
        assert_eq!(v & 64 != 0, n & 48 == 32);
    }
}
