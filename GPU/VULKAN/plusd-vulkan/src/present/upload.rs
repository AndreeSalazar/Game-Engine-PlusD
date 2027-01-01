//! Carga de la escena, sus materiales y las capas de terreno de `Present`.

mod environment;
mod fracture;
mod layers;

use super::{HDR, Present, SceneFrame, Terrain, irradiance};
use crate::{
    core::Error,
    memory::{DEPTH_FORMAT, FrameImage, MemoryInfo},
    pipeline::Pipeline,
    scene::Mesh,
};
use ash::vk;

impl<W> Present<W> {
    /// Sube terreno estático. Las posiciones y normales usan seis f32 por vértice.
    pub fn set_terrain(&mut self, vertices: &[[f32; 6]], indices: &[u32]) -> Result<(), Error> {
        let vertices: Vec<_> = vertices
            .iter()
            .map(|&[x, y, z, nx, ny, nz]| [x, y, z, nx, ny, nz, 0.0])
            .collect();
        self.set_surface_mesh(&vertices, indices)
    }

    /// Indexed XYZ, normal and surface type (land = 0, water = 1).
    pub fn set_surface_mesh(
        &mut self,
        vertices: &[[f32; 7]],
        indices: &[u32],
    ) -> Result<(), Error> {
        let colored: Vec<_> = vertices
            .iter()
            .map(|&[x, y, z, nx, ny, nz, m]| [x, y, z, nx, ny, nz, m, 1.0, 1.0, 1.0])
            .collect();
        self.set_colored_surface_mesh(&colored, indices)
    }

    /// XYZ, normal, surface type, linear base color.
    pub fn set_colored_surface_mesh(
        &mut self,
        vertices: &[[f32; 10]],
        indices: &[u32],
    ) -> Result<(), Error> {
        self.set_animated_surface_mesh(vertices, indices, &[0; 9])
    }

    /// Palette words: scene vertex base, skinned count, joints, frames, duration,
    /// pivot XYZ, head joint; five words per skinned vertex and affine frame matrices.
    pub fn set_animated_surface_mesh(
        &mut self,
        vertices: &[[f32; 10]],
        indices: &[u32],
        words: &[u32],
    ) -> Result<(), Error> {
        self.set_surface_with_probes(vertices, indices, words, &[])
    }

    /// Installs terrain, optional animation, and local irradiance probes.
    /// Each probe contains position/radius, direction/strength, and linear RGB.
    pub fn set_surface_with_probes(
        &mut self,
        vertices: &[[f32; 10]],
        indices: &[u32],
        words: &[u32],
        probes: &[[[f32; 4]; 3]],
    ) -> Result<(), Error> {
        self.set_surface_with_probe_visibility(vertices, indices, words, probes, &[])
    }

    /// Like the basic probe field, with opaque AABBs in the same local coordinates.
    /// Each blocker contains minimum and maximum XYZ in two padded vectors.
    pub fn set_surface_with_probe_visibility(
        &mut self,
        vertices: &[[f32; 10]],
        indices: &[u32],
        words: &[u32],
        probes: &[[[f32; 4]; 3]],
        blockers: &[[[f32; 4]; 2]],
    ) -> Result<(), Error> {
        self.set_surface_with_local_lights(vertices, indices, words, probes, blockers, &[])
    }

    /// Installs scene data with up to eight local point lights.
    /// Each light is `[position, radius]` and `[linear RGB, lumens]` in local coordinates.
    pub fn set_surface_with_local_lights(
        &mut self,
        vertices: &[[f32; 10]],
        indices: &[u32],
        words: &[u32],
        probes: &[[[f32; 4]; 3]],
        blockers: &[[[f32; 4]; 2]],
        local_lights: &[[[f32; 4]; 2]],
    ) -> Result<(), Error> {
        self.set_surface_with_actor_materials(
            vertices,
            indices,
            words,
            probes,
            blockers,
            local_lights,
            None,
            None,
            None,
        )
    }

    /// Nieves uses the four terrain image slots for snow color/surface and rock color/surface.
    /// Each map contains the tightly packed 512x512 through 1x1 RGBA mip levels.
    #[expect(
        clippy::too_many_arguments,
        reason = "Terrain, winter lighting and two optional atlases"
    )]
    pub fn set_winter_scene(
        &mut self,
        vertices: &[[f32; 10]],
        indices: &[u32],
        local_lights: &[[[f32; 4]; 2]],
        lamp_blockers: &[[[f32; 4]; 2]],
        maps: Option<[&[u8]; 4]>,
        prop_atlases: Option<[&[u8]; 2]>,
        look: Option<super::WinterLook<'_>>,
    ) -> Result<(), Error> {
        self.set_winter_scene_with_spot_shadow(
            vertices,
            indices,
            local_lights,
            lamp_blockers,
            maps,
            prop_atlases,
            look,
            None,
        )
    }

    /// Optional geometry shadow for one authored directional local emitter.
    #[expect(
        clippy::too_many_arguments,
        reason = "Same winter scene contract, one optional shadow"
    )]
    pub fn set_winter_scene_with_spot_shadow(
        &mut self,
        vertices: &[[f32; 10]],
        indices: &[u32],
        local_lights: &[[[f32; 4]; 2]],
        lamp_blockers: &[[[f32; 4]; 2]],
        maps: Option<[&[u8]; 4]>,
        prop_atlases: Option<[&[u8]; 2]>,
        look: Option<super::WinterLook<'_>>,
        spot_shadow: Option<super::LocalSpotShadow>,
    ) -> Result<(), Error> {
        self.install_material_surface(
            vertices,
            indices,
            &[0; 9],
            &[],
            lamp_blockers,
            local_lights,
            None,
            prop_atlases.map(|a| a[0]),
            prop_atlases.map(|a| a[1]),
            maps,
            !lamp_blockers.is_empty(),
            look,
            spot_shadow,
            false,
        )
    }

    /// Opt in to alpha-masked prop casting after installing the winter scene.
    /// Opaque-only callers keep the original depth-only pipeline.
    pub fn enable_masked_prop_shadows(&mut self) -> Result<(), Error> {
        let terrain = self
            .terrain
            .as_mut()
            .ok_or(Error::Unsupported("sombras recortadas sin escena"))?;
        let views: Vec<_> = terrain
            ._material_maps
            .iter()
            .map(|image| image.view)
            .collect();
        let pipeline = Pipeline::new(
            &self.device,
            DEPTH_FORMAT,
            Some(&terrain._palette),
            &views,
            Some(&terrain.previous_pose),
        )?;
        // SAFETY: the old caster may be in flight; retire it after the device is idle.
        unsafe { self.device.device_wait_idle() }.map_err(Error::Vulkan)?;
        terrain.shadow_pipeline = pipeline;
        terrain.frame.shadow_stamp = None;
        terrain.frame.static_stamps = Default::default();
        terrain.frame.static_observed = Default::default();
        Ok(())
    }

    /// Installs a scene with optional per-pixel character UVs and a mipmapped material atlas.
    /// The surface atlas packs tangent normal XY, perceptual roughness, and metalness in RGBA.
    #[expect(
        clippy::too_many_arguments,
        reason = "Conservar la firma pública que usa Costa al separar la carga de Present"
    )]
    pub fn set_surface_with_actor_materials(
        &mut self,
        vertices: &[[f32; 10]],
        indices: &[u32],
        words: &[u32],
        probes: &[[[f32; 4]; 3]],
        blockers: &[[[f32; 4]; 2]],
        local_lights: &[[[f32; 4]; 2]],
        material_uv: Option<&[[f32; 3]]>,
        character_color_atlas: Option<&[u8]>,
        character_surface_atlas: Option<&[u8]>,
    ) -> Result<(), Error> {
        self.set_material_scene_with_shadow(
            vertices,
            indices,
            words,
            probes,
            blockers,
            local_lights,
            material_uv,
            character_color_atlas,
            character_surface_atlas,
            None,
        )
    }

    /// Select a single shadow map for the scene. Other lights use the supplied blockers.
    #[expect(
        clippy::too_many_arguments,
        reason = "Mirror the material upload contract"
    )]
    pub fn set_material_scene_with_shadow(
        &mut self,
        vertices: &[[f32; 10]],
        indices: &[u32],
        words: &[u32],
        probes: &[[[f32; 4]; 3]],
        blockers: &[[[f32; 4]; 2]],
        local_lights: &[[[f32; 4]; 2]],
        material_uv: Option<&[[f32; 3]]>,
        character_color_atlas: Option<&[u8]>,
        character_surface_atlas: Option<&[u8]>,
        shadow: Option<super::LocalSpotShadow>,
    ) -> Result<(), Error> {
        self.install_material_surface(
            vertices,
            indices,
            words,
            probes,
            blockers,
            local_lights,
            material_uv,
            character_color_atlas,
            character_surface_atlas,
            None,
            shadow.is_some(),
            None,
            shadow,
            false,
        )
    }

    /// Opt-in static shader-ray scene. Its BVH is generated from the same
    /// triangles given to rasterization; it does not request any RT feature.
    pub fn set_static_ray_scene(
        &mut self,
        vertices: &[[f32; 10]],
        indices: &[u32],
        uv: &[[f32; 3]],
        atlases: [&[u8]; 2],
    ) -> Result<(), Error> {
        self.install_material_surface(
            vertices,
            indices,
            &[0; 9],
            &[],
            &[],
            &[],
            Some(uv),
            Some(atlases[0]),
            Some(atlases[1]),
            None,
            false,
            None,
            None,
            true,
        )
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "Upload geometry, light inputs and optional material slots together"
    )]
    fn install_material_surface(
        &mut self,
        vertices: &[[f32; 10]],
        indices: &[u32],
        words: &[u32],
        probes: &[[[f32; 4]; 3]],
        blockers: &[[[f32; 4]; 2]],
        local_lights: &[[[f32; 4]; 2]],
        material_uv: Option<&[[f32; 3]]>,
        character_color_atlas: Option<&[u8]>,
        character_surface_atlas: Option<&[u8]>,
        terrain_maps: Option<[&[u8]; 4]>,
        shadow_local_lights: bool,
        winter: Option<super::WinterLook<'_>>,
        spot_shadow: Option<super::LocalSpotShadow>,
        software_ray: bool,
    ) -> Result<(), Error> {
        let packet = if software_ray {
            Some(super::software_rt::build(
                vertices,
                indices,
                material_uv.ok_or(Error::Unsupported("UV BVH"))?,
            )?)
        } else {
            None
        };

        let mut scene_uniform = irradiance::pack(probes, blockers, local_lights)?;
        let shadow_projection = spot_shadow
            .map(|settings| super::local_shadow::projection(settings, local_lights))
            .transpose()?;
        if let Some((_, packet)) = shadow_projection {
            let start = crate::pipeline::LOCAL_SHADOW_WORD;
            scene_uniform[start..start + 8].copy_from_slice(packet.as_flattened());
        }
        scene_uniform[15] = f32::from(shadow_local_lights);
        let polished = winter.is_some();
        if let Some(look) = winter {
            super::winter::pack(&mut scene_uniform, look)?;
        }
        // Publish the immutable mode after all scene packets, including local spot.
        super::shadow::pack_span(&mut scene_uniform, super::shadow::configured_span());
        if words.len() < 9 || words.len() > 16_000_000 {
            return Err(Error::Unsupported("tamaño de paleta"));
        }
        let [base, count, joints, frames] =
            [words[0], words[1], words[2], words[3]].map(|v| v as usize);
        if count == 0 && words[2] == super::software_rt::MAGIC {
            return Err(Error::Unsupported("paquete BVH reservado"));
        }
        let (legacy_words, director_palette) = super::director_palette::split(words, joints)?;
        if count != 0 {
            if base > vertices.len()
                || count > vertices.len() - base
                || !(1..=2048).contains(&joints)
                || !(2..=4096).contains(&frames)
                || words.len() < 9 + 5 * count + 12 * joints * frames
                || (words[8] & 2047) as usize >= joints
                || !(0.001..=3600.0).contains(&f32::from_bits(words[4]))
            {
                return Err(Error::Unsupported("cabecera de animación inválida"));
            }
            let extra = legacy_words
                .get(9 + 5 * count + 12 * joints * frames..)
                .ok_or(Error::Unsupported("truncated palette"))?;
            if !valid_motion_tail(extra, joints) {
                return Err(Error::Unsupported("clip de reposo inválido"));
            }
            for row in words[9..9 + 5 * count].as_chunks::<5>().0 {
                if [row[0] & 65535, row[0] >> 16, row[1] & 65535, row[1] >> 16]
                    .iter()
                    .any(|&v| v as usize >= joints)
                {
                    return Err(Error::Unsupported("índice de hueso inválido"));
                }
            }
        }
        // SAFETY: el dispositivo físico pertenece a la instancia que conserva el contexto.
        let (format, memory) = unsafe {
            (
                self.instance
                    .get_physical_device_format_properties(self.physical, DEPTH_FORMAT),
                MemoryInfo(
                    self.instance
                        .get_physical_device_memory_properties(self.physical),
                ),
            )
        };
        if !format.optimal_tiling_features.contains(
            vk::FormatFeatureFlags::DEPTH_STENCIL_ATTACHMENT
                | vk::FormatFeatureFlags::SAMPLED_IMAGE,
        ) {
            return Err(Error::Unsupported("profundidad D32_SFLOAT"));
        }
        let ribbons = if count == 0 {
            0
        } else {
            (words[8] >> 11) as usize
        };
        let ribbon_start = if count == 0 { 0 } else { base + count };
        if ribbons > (vertices.len() - ribbon_start) / 16 {
            return Err(Error::Unsupported("tamaño de las hebras"));
        }
        if character_color_atlas.is_some() != character_surface_atlas.is_some()
            || (material_uv.is_some() && character_color_atlas.is_none())
        {
            return Err(Error::Unsupported("atlas de personaje incompleto"));
        }
        let mesh = Mesh::new_with_uv(
            &self.device,
            memory,
            vertices,
            material_uv,
            indices,
            (ribbon_start, ribbons),
        )?;
        // SAFETY: el contexto conserva la instancia y el dispositivo físico consultado.
        let hdr_features = unsafe {
            self.instance
                .get_physical_device_format_properties(self.physical, HDR)
        }
        .optimal_tiling_features;
        if !hdr_features.contains(
            vk::FormatFeatureFlags::COLOR_ATTACHMENT | vk::FormatFeatureFlags::SAMPLED_IMAGE,
        ) {
            return Err(Error::Unsupported("HDR RGBA16F"));
        }
        let extent = self.swapchain.extent();
        let mut levels = vertices.iter().filter(|v| v[6] == 1.0).map(|v| v[1]);
        let water_level = levels
            .next()
            .filter(|&level| levels.all(|y| (y - level).abs() < 0.002));
        let planar_enabled = water_level.is_some() && self.planar_reflections_enabled();
        let palette = crate::memory::Buffer::upload(
            &self.device,
            memory,
            bytemuck::cast_slice(words),
            vk::BufferUsageFlags::STORAGE_BUFFER
                | if director_palette.is_some() {
                    vk::BufferUsageFlags::TRANSFER_DST
                } else {
                    vk::BufferUsageFlags::empty()
                },
        )?;
        let ray_geometry = packet
            .as_deref()
            .map(|data| {
                crate::memory::Buffer::upload(
                    &self.device,
                    memory,
                    bytemuck::cast_slice(data),
                    vk::BufferUsageFlags::STORAGE_BUFFER,
                )
            })
            .transpose()?;
        // SAFETY: Present conserva el dispositivo y tiene acceso exclusivo a la cola de carga.
        unsafe { self.device.device_wait_idle() }.map_err(Error::Vulkan)?;
        let upload = |format, data: &[u8]| {
            FrameImage::upload_ground_map(
                &self.device,
                memory,
                &self.pool,
                self.queue,
                format,
                data,
            )
        };
        let defaults: [&[u8]; 4] = [
            include_bytes!("../../shaders/scene/materials/suelo-color.rgba"),
            include_bytes!("../../shaders/scene/materials/suelo-superficie.rgba"),
            include_bytes!("../../shaders/scene/materials/muelle-color.rgba"),
            include_bytes!("../../shaders/scene/materials/muelle-superficie.rgba"),
        ];
        let mut maps = Vec::with_capacity(6);
        for (index, data) in terrain_maps.unwrap_or(defaults).into_iter().enumerate() {
            let format = if index.is_multiple_of(2) {
                vk::Format::R8G8B8A8_SRGB
            } else {
                vk::Format::R8G8B8A8_UNORM
            };
            maps.push(upload(format, data)?);
        }
        const ATLAS_SIZE: u32 = 2048;
        const ATLAS_LEVELS: u32 = 6;
        const WHITE: [u8; 4] = [255, 255, 255, 255];
        const FLAT_SURFACE: [u8; 4] = [128, 128, 255, 0];
        let atlas_extent = vk::Extent2D {
            width: ATLAS_SIZE,
            height: ATLAS_SIZE,
        };
        let (atlas_extent, atlas_levels, color_bytes, surface_bytes) = if let (
            Some(color),
            Some(surface),
        ) =
            (character_color_atlas, character_surface_atlas)
        {
            (atlas_extent, ATLAS_LEVELS, color, surface)
        } else {
            (
                vk::Extent2D {
                    width: 1,
                    height: 1,
                },
                1,
                &WHITE[..],
                &FLAT_SURFACE[..],
            )
        };
        maps.push(FrameImage::upload_rgba(
            &self.device,
            memory,
            &self.pool,
            self.queue,
            (atlas_extent, atlas_levels),
            vk::Format::R8G8B8A8_SRGB,
            color_bytes,
        )?);
        maps.push(FrameImage::upload_rgba(
            &self.device,
            memory,
            &self.pool,
            self.queue,
            (atlas_extent, atlas_levels),
            vk::Format::R8G8B8A8_UNORM,
            surface_bytes,
        )?);
        let local_shadow = shadow_projection
            .map(|(camera, _)| super::local_shadow::Target::new(&self.device, memory, camera))
            .transpose()?;
        let mut views = maps.iter().map(|image| image.view).collect::<Vec<_>>();
        // Bind a live fallback when no spotlight is selected. The uniform
        // disables sampling, while all ordinary scene layouts stay compatible.
        views.push(
            local_shadow
                .as_ref()
                .map_or(views[0], |target| target.image.view),
        );
        let mut extended_uniform = scene_uniform.to_vec();
        extended_uniform.resize(crate::pipeline::SCENE_BUFFER_BYTES / 4, 0.0);
        let previous_pose = crate::memory::Buffer::upload_scene_uniform(
            &self.device,
            memory,
            &self.pool,
            self.queue,
            bytemuck::cast_slice(&extended_uniform),
        )?;
        let frame = SceneFrame::new(
            &self.device,
            memory,
            extent,
            self.swapchain.format(),
            planar_enabled,
            polished,
            self.glass_enabled,
            self._context.device().vrs_region(),
            super::post_bloom::linear_supported(&self.instance, self.physical),
            super::spatial_scale::ray_compatible(self.scale_rt_possible || ray_geometry.is_some())
                && super::spatial_scale::supported(
                    &self.instance,
                    self.physical,
                    self.swapchain.format(),
                ),
            &previous_pose,
            &self.pool,
            self.queue,
        )?;
        let depth = FrameImage::new(&self.device, memory, frame.render_extent, DEPTH_FORMAT)?;
        let pipeline = if let Some(ray_geometry) = &ray_geometry {
            Pipeline::new_software_ray(
                &self.device,
                HDR,
                &palette,
                ray_geometry,
                &views,
                &previous_pose,
            )?
        } else {
            Pipeline::new(
                &self.device,
                HDR,
                Some(&palette),
                &views,
                Some(&previous_pose),
            )?
        };
        let shadow_pipeline = Pipeline::new(
            &self.device,
            DEPTH_FORMAT,
            Some(&palette),
            &[],
            Some(&previous_pose),
        )?;
        let planar_pipeline = planar_enabled
            .then(|| {
                Pipeline::new_planar(
                    &self.device,
                    HDR,
                    &palette,
                    &views,
                    &previous_pose,
                    self._context.device().vrs_planar(),
                    self._context.device().vrs_region()
                        && std::env::var("PLUSD_VRS_PLANAR").as_deref() == Ok("region"),
                )
            })
            .transpose()?;
        // SAFETY: se espera al dispositivo antes de reemplazar recursos de un cuadro previo.
        unsafe { self.device.device_wait_idle() }.map_err(Error::Vulkan)?;
        self.pipeline = pipeline;
        self.external_images.clear();
        self.terrain = Some(Box::new(Terrain {
            layers: Default::default(),
            retired: Default::default(),
            optical_graph: (crate::scene::vector_mode() == 12).then(|| {
                let mut graph = crate::vector_occlusion::SourceGraph::default();
                graph.update(None, mesh.optical_source());
                graph
            }),
            world_light: None,
            glass_pane: None,
            static_ground: Default::default(),
            active_static_ground: None,
            static_props: Default::default(),
            active_static_props: None,
            shadow_pipeline,
            local_shadow,
            planar_pipeline,
            water_level,
            winter_footprints: polished.then_some([[[0.0; 4]; 2]; super::winter::FOOT_COUNT]),
            winter_foot_fill: [0.0; super::winter::FOOT_COUNT],
            winter_weather: [0.0; 4],
            winter_contact_look: false,
            winter_refuge_finish: [false; 2],
            refuge_draft: false,
            winter_deep_relief: false,
            winter_sole_polish: false,
            winter_night: None,
            fracture_poses: None,
            fracture_rolls: None,
            fracture_rigid: None,
            refuge_room: None,
            refuge_wet: None,
            refuge_route: [[0.0; 4]; 2],
            service_lights: [[0.0; 4]; crate::pipeline::SERVICE_LIGHTS + 1],
            previous_service_lights: std::cell::Cell::new(
                [[0.0; 4]; crate::pipeline::SERVICE_LIGHTS + 1],
            ),
            refuge_route_previous: std::cell::Cell::new([[0.0; 4]; 2]),
            rubble_snow_burst: None,
            step_snow_burst: None,
            eyes: None,
            eye_torch: [0.0; 4],
            fracture_burst: None,
            world_bursts: [None; 8],
            smoke_trail: None,
            snow_load: 1,
            winter_air: [0.0; 2],
            winter_clouds: [0.0; 4],
            winter_ground: [[0.0; 4]; 75],
            winter_ground_dirty: std::cell::Cell::new(false),
            winter_snow_seed: None,
            winter_shelter: if polished {
                blockers.first().copied()
            } else {
                None
            },
            _palette: palette,
            director_palette,
            _ray_geometry: ray_geometry,
            previous_pose,
            area_lights_pending: None,
            local_lights_pending: None,
            clustered_lights_pending: None,
            _material_maps: maps,
            mesh,
            depth,
            frame,
            memory,
        }));
        Ok(())
    }
}

// Optional action payload after the legacy idle clip. The base and idle wire
// layouts are unchanged. Payload uses normalized phase, not a gameplay clock.
const ACTION_CLIP_MAGIC: u32 = 0x5041_4331;
const ACTION_QUARTET: u32 = 0x5041_4332;
const ACTION_OCTET: u32 = 0x5041_4333;
const ACTION_SUPPORT: u32 = 0x5041_4334;
fn valid_motion_tail(extra: &[u32], joints: usize) -> bool {
    if extra.is_empty() {
        return true;
    }
    if extra.len() < 2
        || !(2..=4096).contains(&extra[0])
        || !(0.001..=3600.0).contains(&f32::from_bits(extra[1]))
    {
        return false;
    }
    let idle_end = 2 + 12 * joints * extra[0] as usize;
    if extra.len() == idle_end {
        return true;
    }
    let Some(action) = extra.get(idle_end..) else {
        return false;
    };
    action.len() >= 2
        && (action[0] == ACTION_CLIP_MAGIC
            || (action[0] == ACTION_QUARTET && action[1] >= 8 && action[1].is_multiple_of(4))
            || (matches!(action[0], ACTION_OCTET | ACTION_SUPPORT)
                && action[1] >= 16
                && action[1].is_multiple_of(8)))
        && (2..=4096).contains(&action[1])
        && action.len() == 2 + joints + 12 * joints * action[1] as usize
        && action[2..2 + joints].iter().all(|v| {
            let min = if action[0] == ACTION_SUPPORT { -1. } else { 0. };
            (min..=1.0).contains(&f32::from_bits(*v))
        })
        && action[2 + joints..].iter().all(|v| {
            let x = f32::from_bits(*v);
            x.is_finite() && x.abs() <= 20.0
        })
}
#[cfg(test)]
#[test]
fn validates_optional_action_tail_without_breaking_legacy_idle() {
    let mut idle = vec![2, 1.0f32.to_bits()];
    idle.extend([0; 24]);
    assert!(valid_motion_tail(&idle, 1));
    let mut action = idle.clone();
    action.extend([ACTION_CLIP_MAGIC, 2, 1.0f32.to_bits()]);
    action.extend([0; 24]);
    assert!(valid_motion_tail(&action, 1));
    let mut quartet = action.clone();
    quartet[idle.len()] = ACTION_QUARTET;
    assert!(!valid_motion_tail(&quartet, 1));
    quartet[idle.len() + 1] = 8;
    quartet.extend([0; 72]);
    assert!(valid_motion_tail(&quartet, 1));
    let mut octet = quartet.clone();
    octet[idle.len()] = ACTION_OCTET;
    assert!(!valid_motion_tail(&octet, 1));
    octet[idle.len() + 1] = 16;
    octet.extend([0; 96]);
    assert!(valid_motion_tail(&octet, 1));
    let mut support = octet.clone();
    support[idle.len() + 2] = (-1f32).to_bits();
    assert!(!valid_motion_tail(&support, 1));
    support[idle.len()] = ACTION_SUPPORT;
    assert!(valid_motion_tail(&support, 1));
    for invalid in [-1.1f32, f32::NAN, 1.1] {
        support[idle.len() + 2] = invalid.to_bits();
        assert!(!valid_motion_tail(&support, 1));
    }
    octet[idle.len() + 1] = 20;
    octet.extend([0; 48]);
    assert!(!valid_motion_tail(&octet, 1));
    quartet[idle.len() + 1] = 9;
    quartet.extend([0; 12]);
    assert!(!valid_motion_tail(&quartet, 1));
    action.pop();
    assert!(!valid_motion_tail(&action, 1));
    action.push(f32::NAN.to_bits());
    assert!(!valid_motion_tail(&action, 1));
    assert!(!valid_motion_tail(&idle[..10], 1));
}
