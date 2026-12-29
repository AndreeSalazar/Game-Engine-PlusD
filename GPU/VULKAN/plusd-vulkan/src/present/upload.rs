//! Carga de la escena, sus materiales y las capas de terreno de `Present`.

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
        if words.len() < 9 || words.len() > 16_000_000 {
            return Err(Error::Unsupported("tamaño de paleta"));
        }
        let [base, count, joints, frames] =
            [words[0], words[1], words[2], words[3]].map(|v| v as usize);
        if count == 0 && words[2] == super::software_rt::MAGIC {
            return Err(Error::Unsupported("paquete BVH reservado"));
        }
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
            let extra = &words[9 + 5 * count + 12 * joints * frames..];
            if !extra.is_empty()
                && (extra.len() < 2
                    || !(2..=4096).contains(&extra[0])
                    || !(0.001..=3600.0).contains(&f32::from_bits(extra[1]))
                    || extra.len() != 2 + 12 * joints * extra[0] as usize)
            {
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
        let depth = FrameImage::new(&self.device, memory, extent, DEPTH_FORMAT)?;
        let mut levels = vertices.iter().filter(|v| v[6] == 1.0).map(|v| v[1]);
        let water_level = levels
            .next()
            .filter(|&level| levels.all(|y| (y - level).abs() < 0.002));
        let planar_enabled = water_level.is_some() && self.planar_reflections_enabled();
        let palette = crate::memory::Buffer::upload(
            &self.device,
            memory,
            bytemuck::cast_slice(words),
            vk::BufferUsageFlags::STORAGE_BUFFER,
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
        let previous_pose = crate::memory::Buffer::upload(
            &self.device,
            memory,
            bytemuck::cast_slice(&extended_uniform),
            vk::BufferUsageFlags::UNIFORM_BUFFER | vk::BufferUsageFlags::TRANSFER_DST,
        )?;
        let frame = SceneFrame::new(
            &self.device,
            memory,
            extent,
            self.swapchain.format(),
            planar_enabled,
            polished,
            &previous_pose,
        )?;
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
            .then(|| Pipeline::new_planar(&self.device, HDR, &palette, &views, &previous_pose))
            .transpose()?;
        // SAFETY: se espera al dispositivo antes de reemplazar recursos de un cuadro previo.
        unsafe { self.device.device_wait_idle() }.map_err(Error::Vulkan)?;
        self.pipeline = pipeline;
        self.external_images.clear();
        self.terrain = Some(Box::new(Terrain {
            layers: Default::default(),
            world_light: None,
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
            _ray_geometry: ray_geometry,
            previous_pose,
            area_lights_pending: None,
            local_lights_pending: None,
            _material_maps: maps,
            mesh,
            depth,
            frame,
            memory,
        }));
        Ok(())
    }

    /// World-layer translations for fracture material IDs 40..103.
    /// The last component indicates whether that piece is visible.
    /// Per body: rest-space pivot XY followed by sin/cos of roll.
    /// Per piece: rest pivot + validity, followed by a unit XYZW quaternion.
    pub fn set_fracture_rigid(
        &mut self,
        poses: &[[[f32; 4]; 2]; crate::pipeline::FRACTURE_PIECES],
    ) {
        if let Some(t) = self.terrain.as_mut() {
            t.fracture_rigid = Some(*poses);
        }
    }

    pub fn set_fracture_rolls(&mut self, rolls: &[[f32; 4]; crate::pipeline::FRACTURE_PIECES]) {
        if let Some(t) = self.terrain.as_mut() {
            t.fracture_rolls = Some(*rolls);
        }
    }

    pub fn set_step_snow_burst(&mut self, value: Option<super::FractureBurst>) {
        if let Some(t) = self.terrain.as_mut() {
            t.step_snow_burst = value.filter(|b| {
                b.origin.iter().all(|v| v.is_finite())
                    && b.ground.is_finite()
                    && b.snow_cover
                        .is_none_or(|cover| cover.iter().all(|v| (0.0..=1.0).contains(v)))
                    && b.ground <= b.origin[1]
                    && b.tint.iter().all(|v| (0.0..=1.0).contains(v))
                    && (0.0..=1.0).contains(&b.boot_hardness)
                    && (0.0..0.48).contains(&b.seconds)
                    && (0.01..=0.45).contains(&b.strength)
            });
        }
    }

    pub fn set_rubble_snow_burst(&mut self, value: Option<super::FractureBurst>) {
        if let Some(t) = self.terrain.as_mut() {
            t.rubble_snow_burst = value.filter(|b| {
                b.origin.iter().all(|v| v.is_finite())
                    && b.ground.is_finite()
                    && b.ground <= b.origin[1]
                    && b.tint.iter().all(|v| (0.0..=1.0).contains(v))
                    && b.snow_cover
                        .is_none_or(|cover| cover.iter().all(|v| (0.0..=1.0).contains(v)))
                    && (0.0..1.1).contains(&b.seconds)
                    && (0.01..=0.45).contains(&b.strength)
            });
        }
    }

    pub fn set_fracture_poses(&mut self, current: &[[f32; 4]; crate::pipeline::FRACTURE_PIECES]) {
        if let Some(t) = self.terrain.as_mut() {
            t.fracture_poses = Some(*current);
        }
    }

    /// Debug load scale; never affects other render backends or the default demo.
    pub fn set_winter_snow_load(&mut self, scale: u32) {
        if let Some(t) = self.terrain.as_mut() {
            t.snow_load = scale.clamp(1, 4);
        }
    }

    /// Enable GPU world-space precipitation with the scene's deterministic seed.
    pub fn set_winter_snow_seed(&mut self, seed: Option<u32>) {
        if let Some(t) = self.terrain.as_mut() {
            t.winter_snow_seed = seed;
        }
    }

    /// Lighting and display finishing are independent for same-camera comparison.
    pub fn set_winter_refuge_finish(&mut self, light: bool, display: bool) {
        if let Some(t) = self.terrain.as_mut() {
            t.winter_refuge_finish = [light, display];
        }
    }

    pub fn set_winter_contact_look(&mut self, enabled: bool) {
        if let Some(t) = self.terrain.as_mut() {
            t.winter_contact_look = enabled && t.winter_footprints.is_some();
        }
    }

    pub fn set_winter_deep_relief(&mut self, enabled: bool) {
        if let Some(t) = self.terrain.as_mut() {
            t.winter_deep_relief = enabled && t.winter_footprints.is_some();
        }
    }

    pub fn set_winter_sole_polish(&mut self, enabled: bool) {
        if let Some(t) = self.terrain.as_mut() {
            t.winter_sole_polish = enabled && t.winter_footprints.is_some();
        }
    }

    pub fn set_winter_ground_snow(&mut self, rect: [f32; 4], grid: &[[f32; 4]; 73]) {
        if let Some(t) = self.terrain.as_mut() {
            t.winter_ground[1] = rect;
            t.winter_ground[2..].copy_from_slice(grid);
            t.winter_ground_dirty.set(true);
        }
    }

    pub fn set_winter_ground_force(&mut self, force: f32) {
        if let Some(t) = self.terrain.as_mut()
            && force.is_finite()
        {
            t.winter_ground[0][0] = force.clamp(0.0, 1.0);
        }
    }

    /// Phase, cover, and integrated displacements of the two winter cloud decks.
    pub fn set_winter_clouds(&mut self, value: [f32; 4]) {
        if let Some(t) = self.terrain.as_mut()
            && value.iter().all(|v| v.is_finite())
        {
            t.winter_clouds = value;
        }
    }

    /// Integrated travel and current speed from the same weather clock.
    pub fn set_winter_air(&mut self, travel_m: f32, speed_mps: f32) {
        if let Some(t) = self.terrain.as_mut()
            && travel_m.is_finite()
            && speed_mps.is_finite()
        {
            t.winter_air = [travel_m.max(0.0), speed_mps.max(0.0)];
        }
    }

    /// Weather snapshot: snowfall, fresh snow in mm, wetness, animation seconds.
    pub fn set_winter_weather(&mut self, value: [f32; 4]) {
        if let Some(t) = self.terrain.as_mut()
            && t.winter_footprints.is_some()
            && value.iter().all(|v| v.is_finite())
        {
            let [storm, snow, wet, time] = value;
            t.winter_weather = [
                storm.clamp(0.0, 1.0),
                snow.clamp(0.0, 40.0),
                wet.clamp(0.0, 1.0),
                time.max(0.0),
            ];
        }
    }

    /// Snapshot of boot marks and rubble contacts, submitted with the synchronized frame.
    pub fn set_winter_footprints(
        &mut self,
        marks: &[[[f32; 4]; 2]; super::winter::FOOT_COUNT],
        filled: &[f32; super::winter::FOOT_COUNT],
    ) {
        if let Some(t) = &mut self.terrain
            && let Some(target) = &mut t.winter_footprints
        {
            *target = *marks;
            t.winter_foot_fill = *filled;
        }
    }

    pub fn load_world_layer(
        &mut self,
        id: usize,
        vertices: &[[f32; 10]],
        indices: &[u32],
    ) -> Result<(), Error> {
        self.load_world_layer_with_uv(id, vertices, indices, None)
    }

    /// Reuse the packed vertex UV channels for a material payload when available.
    pub fn load_world_layer_with_uv(
        &mut self,
        id: usize,
        vertices: &[[f32; 10]],
        indices: &[u32],
        material_uv: Option<&[[f32; 3]]>,
    ) -> Result<(), Error> {
        let terrain = self
            .terrain
            .as_mut()
            .ok_or(Error::Unsupported("capa sin terreno"))?;
        let mesh = Mesh::new_with_uv(
            &self.device,
            terrain.memory,
            vertices,
            material_uv,
            indices,
            (0, 0),
        )?;
        self.sync.wait()?;
        terrain.forget_light(id);
        terrain.layers.insert(id, mesh);
        if terrain.eyes.as_ref().is_some_and(|(layer, _)| *layer == id) {
            terrain.eyes = None;
        }
        Ok(())
    }

    /// Toggle a resident direct layer in the scene and shadow passes, without a GPU wait.
    pub fn set_world_layer_visible(&mut self, id: usize, visible: bool) -> Result<(), Error> {
        let terrain = self
            .terrain
            .as_mut()
            .ok_or(Error::Unsupported("capa sin terreno"))?;
        if terrain.eyes.as_ref().is_some_and(|(layer, _)| *layer == id) {
            return Err(Error::Unsupported("visibility on an indirect layer"));
        }
        let layer = terrain
            .layers
            .get_mut(&id)
            .ok_or(Error::Unsupported("unknown layer"))?;
        layer.visible = visible;
        Ok(())
    }

    /// Select a triangle-aligned submesh already resident in the layer.
    /// This only changes parameters for future command recording, not GPU memory.
    pub fn set_world_layer_index_window(
        &mut self,
        id: usize,
        first: u32,
        count: u32,
    ) -> Result<(), Error> {
        let terrain = self
            .terrain
            .as_mut()
            .ok_or(Error::Unsupported("layer without terrain"))?;
        if terrain.eyes.as_ref().is_some_and(|(layer, _)| *layer == id) {
            return Err(Error::Unsupported("index window on an indirect layer"));
        }
        let layer = terrain
            .layers
            .get_mut(&id)
            .ok_or(Error::Unsupported("unknown layer"))?;
        if count == 0
            || !first.is_multiple_of(3)
            || !count.is_multiple_of(3)
            || first.checked_add(count).is_none_or(|end| end > layer.count)
        {
            return Err(Error::Unsupported("invalid index window"));
        }
        layer.index_window = Some((first, count));
        Ok(())
    }

    /// Select an opaque box layer for GPU visibility. Unsupported queues
    /// retain the full draw rather than affecting physics or shadow casters.
    pub fn enable_eye_rule(&mut self, id: usize, bounds: &[[[f32; 4]; 2]]) -> Result<(), Error> {
        let t = self
            .terrain
            .as_mut()
            .ok_or(Error::Unsupported("eyes without terrain"))?;
        let visibility = t
            .layers
            .get(&id)
            .ok_or(Error::Unsupported("eyes without layer"))?;
        if bounds.len() > crate::pipeline::FRACTURE_PIECES
            || visibility.index_window.is_some()
            || visibility.count as usize != bounds.len() * 36
            || visibility.vertex_count != bounds.len() * 24
        {
            return Err(Error::Unsupported("eyes requires six quad faces per box"));
        }
        // SAFETY: physical belongs to instance, queue index is the selected graphics family.
        let flags = unsafe {
            self.instance
                .get_physical_device_queue_family_properties(self.physical)
        }[self._context.graphics_queue() as usize]
            .queue_flags;
        if !flags.contains(vk::QueueFlags::COMPUTE) {
            return Ok(());
        }
        let next = super::eyes::Eyes::new(&self.device, t.memory, &t.previous_pose, bounds)?;
        self.sync.wait()?;
        t.eyes = Some((id, next));
        Ok(())
    }

    /// Explicit diagnostic only: the normal draw path never waits or reads face counts.
    pub fn eye_stats(&self) -> Result<Option<super::EyeStats>, Error> {
        let Some((_, eyes)) = self.terrain.as_ref().and_then(|t| t.eyes.as_ref()) else {
            return Ok(None);
        };
        self.sync.wait()?;
        eyes.stats_after_fence().map(Some)
    }

    pub fn set_fracture_burst(&mut self, value: Option<super::FractureBurst>) {
        if let Some(t) = self.terrain.as_mut() {
            t.fracture_burst = value.filter(|b| {
                b.origin.iter().all(|v| v.is_finite())
                    && b.tint.iter().all(|v| (0.0..=1.0).contains(v))
                    && b.ground.is_finite()
                    && b.ground <= b.origin[1]
                    && (0.0..2.5).contains(&b.seconds)
                    && (0.01..=1.0).contains(&b.strength)
            });
        }
    }

    pub fn set_refuge_draft(&mut self, enabled: bool) {
        if let Some(t) = self.terrain.as_mut() {
            t.refuge_draft = enabled;
        }
    }

    /// A small, independent packet for slush on the refuge boards, not a decal draw.
    pub fn set_refuge_wet(&mut self, packet: [[f32; 4]; crate::pipeline::WET_FOOT_MARKS * 2 + 1]) {
        if let Some(t) = self.terrain.as_mut() {
            t.refuge_wet = Some(packet);
        }
    }

    pub fn set_service_lights(&mut self, packet: [[f32; 4]; crate::pipeline::SERVICE_LIGHTS + 1]) {
        if let Some(t) = self.terrain.as_mut() {
            t.service_lights = packet;
        }
    }

    pub fn set_winter_night(&mut self, packet: [[f32; 4]; 2]) {
        if let Some(t) = self.terrain.as_mut() {
            t.winter_night = Some(packet);
        }
    }

    pub fn set_refuge_route(&mut self, packet: [[f32; 4]; 2]) {
        if let Some(t) = self.terrain.as_mut() {
            t.refuge_route = packet;
        }
    }

    pub fn set_refuge_room(&mut self, packet: [[f32; 4]; 4]) {
        if let Some(t) = self.terrain.as_mut() {
            t.refuge_room = Some(packet);
        }
    }

    pub fn set_eye_torch(&mut self, enabled: bool) {
        if let Some(t) = self.terrain.as_mut() {
            t.eye_torch[3] = f32::from(enabled);
        }
    }

    /// Number of uploaded indices in a resident world layer, without a GPU wait.
    pub fn world_layer_indices(&self, id: usize) -> Option<usize> {
        self.terrain
            .as_ref()?
            .layers
            .get(&id)
            .map(|mesh| mesh.count as usize)
    }

    pub fn release_world_layer(&mut self, id: usize) -> Result<(), Error> {
        self.sync.wait()?;
        if let Some(t) = &mut self.terrain {
            t.forget_light(id);
            t.layers.remove(&id);
            if t.eyes.as_ref().is_some_and(|(layer, _)| *layer == id) {
                t.eyes = None;
            }
        }
        Ok(())
    }
}
