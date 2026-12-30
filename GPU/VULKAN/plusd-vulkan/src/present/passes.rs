use super::{
    CameraData, Present,
    graph::{Pass, Plan},
};
use ash::vk;

#[derive(Clone, Copy)]
pub(super) struct FrameHistory {
    camera: CameraData,
    daylight: [u32; 5],
    material_view: u32,
    seconds: f32,
    actor: [f32; 7],
}

impl<W> Present<W> {
    pub(super) fn record_preview_passes(
        &mut self,
        command: vk::CommandBuffer,
        camera: Option<&CameraData>,
        attachment: vk::RenderingAttachmentInfo<'_>,
        info: vk::RenderingInfo<'_>,
    ) {
        let prepared = self
            .shadow_prepared
            .take()
            .filter(|p| camera.is_some_and(|cam| p.matches(cam, self.daylight)));
        let mut compose_params = [0.0; 27];
        if let (Some(t), Some(cam)) = (self.terrain.as_mut(), camera) {
            // The camera basis is an orthonormal transform, not a projection
            // offset. Do not perturb it for TAA until projection jitter and
            // its inverse/reprojection are represented explicitly.
            let cam = *cam;
            if let Some(timer) = &self.timer {
                timer.begin(command);
            }
            // History inputs belong to the preceding frame.
            let seconds = if self.replay {
                self.actor_walk[6]
            } else {
                self.pipeline.elapsed_seconds()
            };
            let signature = FrameHistory {
                camera: cam,
                daylight: self.daylight,
                material_view: self.material_view,
                seconds,
                actor: self.actor_walk,
            };
            if t.frame.previous.get().is_none() {
                t.frame.history.prepare_history(command);
                t.frame.previous_geometry.prepare_history(command);
                if let Some(cache) = &t.frame.radiance_points {
                    cache.image.prepare_history(command);
                }
            }
            let previous = t.frame.previous.replace(Some(signature));
            let (sun, right, up) = prepared
                .as_ref()
                .map_or_else(|| super::shadow_prepare::basis(self.daylight), |p| p.basis);
            let view_axis = |v: [f32; 3]| {
                let dot = |r: usize| cam[r][0] * v[0] + cam[r][1] * v[1] + cam[r][2] * v[2];
                [dot(1), -dot(2), dot(3)]
            };
            compose_params[0] = cam[1][3];
            compose_params[22] =
                f32::from(self.skip_static_history) + 2.0 * f32::from(self.show_scene_motion);
            compose_params[23] = seconds;
            compose_params[24] = seconds;
            let mut prior_actor = self.actor_walk;
            let mut prior_eye = cam[0];
            if let Some(previous) = previous {
                let old = previous.camera;
                compose_params[1] = f32::from(
                    previous.daylight == self.daylight
                        && previous.material_view == self.material_view
                        && continuous_view(&cam, &old),
                );
                let interval = seconds - previous.seconds;
                let continuous_clock = (0.0..=0.1).contains(&interval);
                if continuous_clock {
                    compose_params[24] = previous.seconds;
                    if compose_params[1] > 0.5
                        && (previous.actor[4] < 0.0) == (self.actor_walk[4] < 0.0)
                    {
                        prior_actor = previous.actor;
                        prior_eye = old[0];
                    }
                } else {
                    compose_params[1] = 0.0;
                }
                let offset: [f32; 3] = core::array::from_fn(|i| cam[0][i] - old[0][i]);
                for axis in 0..3 {
                    let sign = if axis == 1 { -1.0 } else { 1.0 };
                    let normal: [f32; 3] = core::array::from_fn(|i| old[axis + 1][i] * sign);
                    let base = 9 + 4 * axis;
                    compose_params[base..base + 3].copy_from_slice(&view_axis(normal));
                    compose_params[base + 3] = normal.iter().zip(offset).map(|(n, x)| n * x).sum();
                }
                compose_params[21] = old[1][3];
            }
            compose_params[2..5].copy_from_slice(&view_axis(sun));
            compose_params[5] = self.material_view as f32;
            compose_params[6..9].copy_from_slice(&view_axis(right));
            let valid_pose = f32::from(
                compose_params[1] > 0.5
                    && previous
                        .is_some_and(|frame| (frame.actor[4] < 0.0) == (self.actor_walk[4] < 0.0)),
            );
            let pose = [
                prior_actor[0],
                prior_actor[1],
                prior_actor[2],
                prior_actor[3],
                prior_actor[4],
                prior_actor[5],
                prior_actor[6],
                valid_pose,
                prior_eye[0],
                prior_eye[1],
                prior_eye[2],
                0.0,
            ];
            let buffer = t.previous_pose.raw;
            let dependency = [vk::BufferMemoryBarrier2::default()
                .src_stage_mask(vk::PipelineStageFlags2::ALL_TRANSFER)
                .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
                .dst_stage_mask(
                    vk::PipelineStageFlags2::VERTEX_SHADER
                        | vk::PipelineStageFlags2::FRAGMENT_SHADER,
                )
                .dst_access_mask(vk::AccessFlags2::UNIFORM_READ)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .buffer(buffer)
                .size(48)];
            // SAFETY: the frame fence has completed the last use; the buffer is live and
            // has TRANSFER_DST usage. Both commands are outside rendering.
            unsafe {
                self.device
                    .cmd_update_buffer(command, buffer, 0, bytemuck::bytes_of(&pose));
                self.device.cmd_pipeline_barrier2(
                    command,
                    &vk::DependencyInfo::default().buffer_memory_barriers(&dependency),
                );
                // Also expose the world basis and render clock to rainy sectors.
                // The camera occupies the same four reserved vec4s on every map.
                if t.winter_footprints.is_none()
                    && (self.daylight[0] >> 27 != 0 || t.world_light.is_some())
                {
                    let offset = (crate::pipeline::WINTER_CLOUD_WORD * 4) as u64;
                    let mut sky = [[0.0; 4], cam[0], cam[1], cam[2], cam[3]];
                    sky[1][3] = seconds;
                    for axis in &mut sky[2..] {
                        axis[3] = 0.0;
                    }
                    self.device.cmd_update_buffer(
                        command,
                        buffer,
                        offset,
                        bytemuck::bytes_of(&sky),
                    );
                    let barrier = [dependency[0].offset(offset).size(80)];
                    self.device.cmd_pipeline_barrier2(
                        command,
                        &vk::DependencyInfo::default().buffer_memory_barriers(&barrier),
                    );
                }
                if let Some(marks) = &t.winter_footprints {
                    let offset = (crate::pipeline::FOOT_WORD * 4) as u64;
                    let mark_end = 8 + super::winter::FOOT_COUNT * 8;
                    let mut packet = [0.0_f32; 8 + super::winter::FOOT_COUNT * 9 + 4];
                    let mut bounds = [f32::MAX, f32::MAX, -f32::MAX, -f32::MAX];
                    for [center, style] in marks.iter().filter(|m| m[1][2] > 0.0) {
                        // Debris marks include a raised rim outside their core ellipse.
                        // A conservative radius encloses it at any yaw.
                        let reach = if style[3] > 0.0 {
                            (center[3].clamp(0.12, 1.40).max(style[3].clamp(0.09, 0.65))) * 1.26
                        } else {
                            0.27
                        };
                        for (i, v) in [center[0], center[2]].into_iter().enumerate() {
                            bounds[i] = bounds[i].min(v - reach);
                            bounds[i + 2] = bounds[i + 2].max(v + reach);
                        }
                        debug_assert!(style[2] <= 1.0);
                    }
                    packet[..4].copy_from_slice(&t.winter_weather);
                    packet[4..8].copy_from_slice(&bounds);
                    packet[8..mark_end].copy_from_slice(marks.as_flattened().as_flattened());
                    packet[mark_end] = f32::from(t.winter_contact_look);
                    packet[mark_end + 1] = f32::from(t.winter_deep_relief);
                    packet[mark_end + 2] = f32::from(t.winter_sole_polish);
                    packet[mark_end + 3] = t.winter_air[0];
                    packet[mark_end + 4..].copy_from_slice(&t.winter_foot_fill);
                    let bytes = bytemuck::cast_slice(&packet);
                    self.device
                        .cmd_update_buffer(command, buffer, offset, bytes);
                    let sky_offset = (crate::pipeline::WINTER_CLOUD_WORD * 4) as u64;
                    let mut sky_packet = [t.winter_clouds, cam[0], cam[1], cam[2], cam[3]];
                    // The shader uses only the XYZ of these two basis vectors.
                    sky_packet[2][3] = f32::from(t.winter_refuge_finish[0]);
                    sky_packet[3][3] = f32::from(t.winter_refuge_finish[1]);
                    sky_packet[4][3] = f32::from(t.refuge_draft);
                    self.device.cmd_update_buffer(
                        command,
                        buffer,
                        sky_offset,
                        bytemuck::bytes_of(&sky_packet),
                    );
                    let ground_offset = (crate::pipeline::WINTER_GROUND_WORD * 4) as u64;
                    let count = if t.winter_ground_dirty.replace(false) {
                        75
                    } else {
                        1
                    };
                    let ground_data = bytemuck::cast_slice(&t.winter_ground[..count]);
                    self.device
                        .cmd_update_buffer(command, buffer, ground_offset, ground_data);
                    let barrier = [
                        dependency[0]
                            .offset(ground_offset)
                            .size(ground_data.len() as u64),
                        dependency[0].offset(offset).size(bytes.len() as u64),
                        dependency[0].offset(sky_offset).size(80),
                    ];
                    self.device.cmd_pipeline_barrier2(
                        command,
                        &vk::DependencyInfo::default().buffer_memory_barriers(&barrier),
                    );
                }
            }
            if let Some(packet) = t.local_lights_pending.take() {
                let count_offset = 14 * 4_u64;
                let slot_offset = (crate::pipeline::LOCAL_LIGHT_WORD * 4) as u64;
                let bytes = bytemuck::cast_slice(&packet.slots);
                let barriers = [
                    dependency[0].offset(count_offset).size(4),
                    dependency[0].offset(slot_offset).size(bytes.len() as u64),
                ];
                // SAFETY: frame fence completed prior reads; both ranges are
                // aligned and inside the same live scene uniform buffer.
                unsafe {
                    self.device.cmd_update_buffer(
                        command,
                        buffer,
                        count_offset,
                        bytemuck::bytes_of(&packet.count),
                    );
                    self.device
                        .cmd_update_buffer(command, buffer, slot_offset, bytes);
                    self.device.cmd_pipeline_barrier2(
                        command,
                        &vk::DependencyInfo::default().buffer_memory_barriers(&barriers),
                    );
                }
            }
            if let Some(shapes) = t.area_lights_pending.take() {
                let offset = crate::pipeline::SCENE_UNIFORM_BYTES as u64;
                let bytes = bytemuck::cast_slice(&shapes);
                debug_assert_eq!(bytes.len(), crate::pipeline::AREA_LIGHT_BYTES);
                let barrier = [dependency[0]
                    .offset(offset)
                    .size(bytes.len() as u64)
                    .dst_stage_mask(vk::PipelineStageFlags2::FRAGMENT_SHADER)];
                // SAFETY: separate, frame-fenced uniform descriptor range after the scene block.
                unsafe {
                    self.device
                        .cmd_update_buffer(command, buffer, offset, bytes);
                    self.device.cmd_pipeline_barrier2(
                        command,
                        &vk::DependencyInfo::default().buffer_memory_barriers(&barrier),
                    );
                }
            }
            if let Some(poses) = &t.fracture_poses {
                let offset = (crate::pipeline::FRACTURE_WORD * 4) as u64;
                let bytes = bytemuck::cast_slice(poses);
                let stage = vk::PipelineStageFlags2::VERTEX_SHADER
                    | if t.eyes.is_some() {
                        vk::PipelineStageFlags2::COMPUTE_SHADER
                    } else {
                        vk::PipelineStageFlags2::NONE
                    };
                let barrier = [dependency[0]
                    .offset(offset)
                    .size(bytes.len() as u64)
                    .dst_stage_mask(stage)];
                // SAFETY: this range is reserved for piece translations in the same
                // frame-synchronized uniform buffer. It is visible to the shadow and scene passes.
                unsafe {
                    self.device
                        .cmd_update_buffer(command, buffer, offset, bytes);
                    self.device.cmd_pipeline_barrier2(
                        command,
                        &vk::DependencyInfo::default().buffer_memory_barriers(&barrier),
                    );
                }
            }
            if t.fracture_poses.is_some() {
                let offset = (crate::pipeline::TORCH_WORD * 4) as u64;
                let lamp = [cam[3][0], cam[3][1], cam[3][2], t.eye_torch[3]];
                let barrier = [dependency[0].offset(offset).size(16)];
                // SAFETY: this trailing uniform vector belongs to the per-frame light.
                unsafe {
                    self.device.cmd_update_buffer(
                        command,
                        buffer,
                        offset,
                        bytemuck::bytes_of(&lamp),
                    );
                    self.device.cmd_pipeline_barrier2(
                        command,
                        &vk::DependencyInfo::default().buffer_memory_barriers(&barrier),
                    );
                }
            }
            if let Some(rolls) = &t.fracture_rolls {
                let offset = (crate::pipeline::ROLL_WORD * 4) as u64;
                let bytes = bytemuck::cast_slice(rolls);
                let barrier = [dependency[0]
                    .offset(offset)
                    .size(bytes.len() as u64)
                    .dst_stage_mask(vk::PipelineStageFlags2::VERTEX_SHADER)];
                // SAFETY: disjoint reserved UBO range, synchronized by the same frame fence.
                unsafe {
                    self.device
                        .cmd_update_buffer(command, buffer, offset, bytes);
                    self.device.cmd_pipeline_barrier2(
                        command,
                        &vk::DependencyInfo::default().buffer_memory_barriers(&barrier),
                    );
                }
            }
            if let Some(poses) = &t.fracture_rigid {
                let offset = (crate::pipeline::RIGID_POSE_WORD * 4) as u64;
                let bytes = bytemuck::cast_slice(poses);
                let barrier = [dependency[0]
                    .offset(offset)
                    .size(bytes.len() as u64)
                    .dst_stage_mask(vk::PipelineStageFlags2::VERTEX_SHADER)];
                // SAFETY: the isolated pose range belongs to the frame-fenced scene buffer.
                // The same vertex transform is read by the depth, shadow and color passes.
                unsafe {
                    self.device
                        .cmd_update_buffer(command, buffer, offset, bytes);
                    self.device.cmd_pipeline_barrier2(
                        command,
                        &vk::DependencyInfo::default().buffer_memory_barriers(&barrier),
                    );
                }
            }
            if let Some(room) = &t.refuge_room {
                let offset = (crate::pipeline::REFUGE_WORD * 4) as u64;
                let bytes = bytemuck::cast_slice(room);
                let barrier = [dependency[0].offset(offset).size(bytes.len() as u64)];
                // SAFETY: the room packet owns the last disjoint range of this frame-fenced uniform.
                unsafe {
                    self.device
                        .cmd_update_buffer(command, buffer, offset, bytes);
                    self.device.cmd_pipeline_barrier2(
                        command,
                        &vk::DependencyInfo::default().buffer_memory_barriers(&barrier),
                    );
                }
            }
            if let Some(wet) = &t.refuge_wet {
                let offset = (crate::pipeline::WET_FOOT_WORD * 4) as u64;
                let bytes = bytemuck::cast_slice(wet);
                let barrier = [dependency[0].offset(offset).size(bytes.len() as u64)];
                // SAFETY: this tail of the frame-fenced buffer is disjoint from the outdoor marks.
                unsafe {
                    self.device
                        .cmd_update_buffer(command, buffer, offset, bytes);
                    self.device.cmd_pipeline_barrier2(
                        command,
                        &vk::DependencyInfo::default().buffer_memory_barriers(&barrier),
                    );
                }
            }
            if let Some(night) = &t.winter_night {
                let offset = (crate::pipeline::WINTER_NIGHT_WORD * 4) as u64;
                let bytes = bytemuck::cast_slice(night);
                let barrier = [dependency[0].offset(offset).size(bytes.len() as u64)];
                // SAFETY: this UBO tail is reserved for the optional winter cycle.
                unsafe {
                    self.device
                        .cmd_update_buffer(command, buffer, offset, bytes);
                    self.device.cmd_pipeline_barrier2(
                        command,
                        &vk::DependencyInfo::default().buffer_memory_barriers(&barrier),
                    );
                }
            }
            if t.previous_service_lights.replace(t.service_lights) != t.service_lights {
                let offset = (crate::pipeline::SERVICE_LIGHT_WORD * 4) as u64;
                let bytes = bytemuck::cast_slice(&t.service_lights);
                let barrier = [dependency[0]
                    .offset(offset)
                    .size(bytes.len() as u64)
                    .dst_stage_mask(vk::PipelineStageFlags2::FRAGMENT_SHADER)];
                // SAFETY: disjoint space in the scene uniform, synchronized by the frame fence.
                unsafe {
                    self.device
                        .cmd_update_buffer(command, buffer, offset, bytes);
                    self.device.cmd_pipeline_barrier2(
                        command,
                        &vk::DependencyInfo::default().buffer_memory_barriers(&barrier),
                    );
                }
            }
            if t.refuge_route_previous.replace(t.refuge_route) != t.refuge_route {
                let offset = (crate::pipeline::REFUGE_ROUTE_WORD * 4) as u64;
                let bytes = bytemuck::cast_slice(&t.refuge_route);
                let barrier = [dependency[0]
                    .offset(offset)
                    .size(bytes.len() as u64)
                    .dst_stage_mask(vk::PipelineStageFlags2::FRAGMENT_SHADER)];
                // SAFETY: the chart packet has a reserved range in this frame-fenced UBO.
                unsafe {
                    self.device
                        .cmd_update_buffer(command, buffer, offset, bytes);
                    self.device.cmd_pipeline_barrier2(
                        command,
                        &vk::DependencyInfo::default().buffer_memory_barriers(&barrier),
                    );
                }
            }
            if let Some((_, eyes)) = &t.eyes {
                eyes.select(command, &cam);
            }
            let indirect_limit = self._context.device().indirect_limit();
            let indirect_count = self._context.device().indirect_count();
            if indirect_limit != 0
                && std::env::var_os("PLUSD_SCENE_UNCULLED").is_none()
                && std::env::var_os("PLUSD_VECTOR_TRACE").is_none()
            {
                // Mode 12 borrows an event-maintained top-four packet. The
                // legacy mode 11 is retained for controlled comparison.
                let scanned = (crate::scene::vector_mode() == 11).then(|| t.optical_scan());
                let external = t
                    .optical_graph
                    .as_ref()
                    .map(|g| g.selected())
                    .or(scanned.as_deref());
                let prepare = |mesh: &crate::scene::Mesh, excluded: bool| {
                    if let Some(gpu) = &mesh.vector_gpu {
                        if !excluded && mesh.visible && mesh.index_window.is_none() {
                            if let Some(blockers) = external {
                                gpu.update_optical(command, mesh.shadow_id, blockers);
                            }
                            gpu.prepare_draw(
                                command,
                                cam,
                                mesh.shadow_id,
                                mesh.count,
                                indirect_limit,
                                indirect_count,
                            );
                        } else {
                            gpu.reset_draw();
                        }
                    }
                };
                prepare(&t.mesh, false);
                for (id, mesh) in &t.layers {
                    prepare(mesh, t.eyes.as_ref().is_some_and(|(eye, _)| eye == id));
                }
            }
            let cascades = prepared.as_ref().map_or_else(
                || super::shadow_prepare::cascades(t, cam, sun, right, up),
                |p| p.cascades,
            );
            let mut receiver = cascades.map(|(_, packet)| packet);
            let rays = t.world_light.as_ref().and_then(|layer| layer.rays.as_ref());
            receiver[0][3] = f32::from(t.world_light.as_ref().is_some_and(|l| !l.authored));
            receiver[1][3] =
                f32::from(rays.is_some() && t.world_light.as_ref().is_some_and(|l| !l.authored));
            receiver[2][3] = f32::from(
                rays.is_some()
                    && t.world_light
                        .as_ref()
                        .is_some_and(|l| l.authored && l.emission_samples > 0),
            );
            let offset = (crate::pipeline::SHADOW_OFFSET_WORD * 4) as u64;
            let bytes = bytemuck::cast_slice(&receiver);
            let barrier = [dependency[0].offset(offset).size(bytes.len() as u64)];
            // SAFETY: this tail belongs to the frame-fenced uniform buffer.
            unsafe {
                self.device
                    .cmd_update_buffer(command, buffer, offset, bytes);
                self.device.cmd_pipeline_barrier2(
                    command,
                    &vk::DependencyInfo::default().buffer_memory_barriers(&barrier),
                );
            }
            if let Some(timer) = &self.timer {
                timer.end(command, Pass::Prepare);
            }
            // All casters use the same geometry/deformation path. The optional
            // perspective target is owned by terrain, independent of resize.
            let static_candidates: [Option<super::shadow_cache::StaticStamp>; 3] =
                std::array::from_fn(|i| {
                    super::shadow_cache::StaticStamp::for_cascade(t, cascades[i].0, self.daylight)
                });
            let directional = t
                .frame
                .shadow
                .iter()
                .enumerate()
                .map(|(i, shadow)| (shadow, super::shadow::extent(i), cascades[i].0));
            let spot = t
                .local_shadow
                .as_ref()
                .map(|target| (&target.image, super::local_shadow::EXTENT, target.camera));
            let stamp = super::shadow_cache::Stamp::for_scene(
                t,
                cascades.map(|(cam, _)| cam),
                self.actor_walk,
                self.daylight,
            );
            let reused = stamp.is_some() && t.frame.shadow_stamp == stamp;
            // Positive infinity is a winter atmosphere tag, not a water plane.
            let level = t.water_level.unwrap_or(if t.winter_footprints.is_some() {
                f32::INFINITY
            } else {
                f32::NEG_INFINITY
            });
            let planar = t.frame.planar.is_some()
                && t.planar_pipeline.is_some()
                && cam[0][1] > level + 0.02
                && self.daylight[0] & 0x0400_0000 == 0;
            let plan = Plan::new(reused, spot.is_some(), planar, self.material_view);
            // Frame owns the images; recreation resets its stamp. Any replaced
            // mesh receives a new identity. Dynamic/time-dependent inputs fall back.
            t.frame.shadow_stamp = stamp;
            if t.frame.shadow_reuse {
                t.frame.shadow_counts[usize::from(reused)] += 1;
                let total = t.frame.shadow_counts.iter().sum::<u64>();
                if total.is_multiple_of(60) {
                    eprintln!(
                        "PlusD shadow cache: {} redraws, {} exact hits",
                        t.frame.shadow_counts[0], t.frame.shadow_counts[1]
                    );
                }
            }
            if plan.runs(Pass::Sun) {
                for (index, (shadow, shadow_size, light_cam)) in directional.chain(spot).enumerate()
                {
                    if index == 3
                        && let Some(timer) = &self.timer
                    {
                        timer.end(command, Pass::Sun);
                    }
                    use crate::pipeline::CasterSelection;
                    let mut selection = CasterSelection::All;
                    // When the light camera keeps changing, draw normally. Only
                    // build a copyable map after observing a stable key twice.
                    let settled = index < 3
                        && static_candidates[index].is_some()
                        && t.frame.static_observed[index] == static_candidates[index];
                    if index < 3 {
                        t.frame.static_observed[index] = static_candidates[index].clone();
                    }
                    let attachment = if settled
                        && let Some(candidate) = &static_candidates[index]
                        && let Some(static_maps) = &t.frame.static_depth
                    {
                        let static_map = &static_maps[index];
                        let hit = t.frame.static_stamps[index].as_ref() == Some(candidate);
                        t.frame.static_counts[usize::from(hit)] += 1;
                        if !hit {
                            let static_attachment = static_map.attachment(command);
                            let static_info = vk::RenderingInfo::default()
                                .layer_count(1)
                                .render_area(vk::Rect2D::default().extent(shadow_size))
                                .depth_attachment(&static_attachment);
                            // SAFETY: static map owns the same depth format and extent.
                            unsafe {
                                self.device.cmd_begin_rendering(command, &static_info);
                            }
                            t.shadow_pipeline.draw_selected(
                                command,
                                shadow_size,
                                &self.actor_walk,
                                &compose_params,
                                &self.daylight,
                                Some((&t.mesh, &light_cam, &t.layers, f32::NEG_INFINITY, None)),
                                CasterSelection::StaticOnly,
                            );
                            unsafe {
                                self.device.cmd_end_rendering(command);
                            }
                            static_map.prepare_static_depth_copy(command);
                            t.frame.static_stamps[index] = Some(candidate.clone());
                        }
                        selection = CasterSelection::DynamicOnly;
                        shadow.copy_static_depth(command, static_map, shadow_size)
                    } else {
                        if index < 3 {
                            t.frame.static_stamps[index] = None;
                        }
                        shadow.attachment(command)
                    };
                    let shadow_info = vk::RenderingInfo::default()
                        .layer_count(1)
                        .render_area(vk::Rect2D {
                            offset: vk::Offset2D::default(),
                            extent: shadow_size,
                        })
                        .depth_attachment(&attachment);
                    unsafe {
                        self.device.cmd_begin_rendering(command, &shadow_info);
                    }
                    t.shadow_pipeline.draw_selected_prepared(
                        command,
                        shadow_size,
                        &self.actor_walk,
                        &compose_params,
                        &self.daylight,
                        Some((&t.mesh, &light_cam, &t.layers, f32::NEG_INFINITY, None)),
                        selection,
                        prepared.as_ref().and_then(|p| p.pass(index)),
                    );
                    unsafe {
                        self.device.cmd_end_rendering(command);
                    }
                    shadow.sample_shadow(command);
                }
            }
            let total_static = t.frame.static_counts.iter().sum::<u64>();
            if !reused && total_static > 0 && total_static.is_multiple_of(180) {
                eprintln!(
                    "PlusD static shadow cache: {} redraws, {} exact cascade hits",
                    t.frame.static_counts[0], t.frame.static_counts[1]
                );
            }
            if let Some(timer) = &self.timer {
                if !plan.runs(Pass::Spot) {
                    timer.end(command, Pass::Sun);
                }
                timer.end(command, Pass::Spot);
            }
            if let (Some(target), Some(pipeline)) = (&t.frame.planar, &t.planar_pipeline)
                && plan.runs(Pass::Planar)
            {
                let mut reflected = cam;
                reflected[0][1] = 2.0 * level - reflected[0][1];
                for basis in &mut reflected[1..] {
                    basis[1] = -basis[1];
                }
                target.color.color_transition(command, false);
                let color = [attachment.image_view(target.color.view)];
                let depth = target.depth.attachment(command);
                let planar_info = info
                    .render_area(vk::Rect2D::default().extent(target.extent))
                    .color_attachments(&color)
                    .depth_attachment(&depth);
                // SAFETY: the reflected pass has one compatible HDR image and a matching depth image.
                unsafe {
                    self.device.cmd_begin_rendering(command, &planar_info);
                }
                pipeline.draw(
                    command,
                    target.extent,
                    &self.actor_walk,
                    &compose_params,
                    &self.daylight,
                    Some((&t.mesh, &reflected, &t.layers, level, None)),
                );
                unsafe {
                    self.device.cmd_end_rendering(command);
                }
                target.color.color_transition(command, true);
                compose_params[25] = 1.0;
            } else if let Some(target) = &t.frame.planar {
                target.color.prepare_history(command);
            }
            // Winter has no planar water; use its compose slot for storm density.
            if t.winter_footprints.is_some() {
                compose_params[25] = -t.winter_weather[0];
            }
            if let Some(timer) = &self.timer {
                timer.end(command, Pass::Planar);
            }
            // Write scene color, geometry, motion and split lighting for composition.
            let f = &t.frame;
            f.hdr.color_transition(command, false);
            f.geometry.color_transition(command, false);
            f.motion.color_transition(command, false);
            f.light.color_transition(command, false);
            let targets = [
                attachment.image_view(f.hdr.view),
                attachment
                    .image_view(f.geometry.view)
                    .clear_value(vk::ClearValue {
                        color: vk::ClearColorValue { float32: [0.0; 4] },
                    }),
                attachment
                    .image_view(f.motion.view)
                    .clear_value(vk::ClearValue {
                        color: vk::ClearColorValue { float32: [0.0; 4] },
                    }),
                attachment
                    .image_view(f.light.view)
                    .clear_value(vk::ClearValue {
                        color: vk::ClearColorValue { float32: [0.0; 4] },
                    }),
            ];
            let depth = t.depth.attachment(command);
            let scene_info = info.color_attachments(&targets).depth_attachment(&depth);
            unsafe {
                self.device.cmd_begin_rendering(command, &scene_info);
            }
            rays.map_or(&self.pipeline, |rt| &rt.pipeline).draw(
                command,
                self.swapchain.extent(),
                &self.actor_walk,
                &compose_params,
                &self.daylight,
                Some((
                    &t.mesh,
                    &cam,
                    &t.layers,
                    level,
                    t.eyes.as_ref().map(|(id, _)| *id),
                )),
            );
            if let Some((id, eyes)) = &t.eyes
                && let Some(mesh) = t.layers.get(id)
            {
                eyes.draw(command, mesh);
            }
            unsafe {
                self.device.cmd_end_rendering(command);
            }
            f.hdr.color_transition(command, true);
            f.geometry.color_transition(command, true);
            f.motion.color_transition(command, true);
            f.light.color_transition(command, true);
            if let Some(timer) = &self.timer {
                timer.end(command, Pass::Scene);
            }
            // Slots 23 and 24 provided the scene clocks. Composition reads eye height
            // and the reference plane at these same push-constant offsets.
            // Flags in this composition word are whole integers. A fraction in [0, 0.25]
            // carries night-vision amount without expanding the 128-byte push constants.
            compose_params[22] += 0.25 * self.night_vision_amount;
            // Bits 3–4 belong only to composition; lower bits retain debugger and history settings.
            compose_params[22] += 8.0 * f32::from(self.adaptive_bounce);
            // Bit 5 is an independent, opt-in exact composition candidate.
            compose_params[22] += 32.0 * f32::from(self.compose_exact_sun);
            // Bit 6 skips only zero-weight PCF taps; night fraction and lower flags remain.
            compose_params[22] += 64.0 * f32::from(self.compose_exact_pcf);
            compose_params[22] += 128.0 * f32::from(self.compose_pcf_rect);
            // Profile only: disable one family for a differential GPU timestamp.
            compose_params[22] += 256.0 * f32::from(self.compose_profile);
            // Candidate bits 11-12; avoid quantising fractional night-vision state.
            if self.night_vision_amount == 0.0 {
                compose_params[22] += 2048.0 * f32::from(self.compose_ao);
                compose_params[22] += 8192.0 * f32::from(self.compose_bounce_zero);
                compose_params[22] += 16384.0 * f32::from(self.compose_coverage);
            }
            compose_params[23] = cam[0][1];
            compose_params[24] = level;
            compose_params[26] = f32::from_bits(pack_direction(view_axis([0.0, 1.0, 0.0])));
        }
        // Selective source-radiance preparation is included in total Compose time.
        if let Some(t) = &self.terrain
            && let Some(cache) = &t.frame.radiance_points
            && self.material_view == 0
            && self.night_vision_amount == 0.0
            && self.compose_coverage == 0
            && self.compose_profile == 0
            && self.show_scene_motion == 0
        {
            let mut packet = compose_params;
            packet[5] = 30.0;
            if let Some(count) = cache.compact_count {
                packet[5] = 31.0;
                packet[9] = self.swapchain.extent().width as f32;
                packet[10] = self.swapchain.extent().height as f32;
                packet[11] = count as f32;
            }
            cache.image.color_transition(command, false);
            let target = [attachment
                .image_view(cache.image.view)
                .load_op(vk::AttachmentLoadOp::CLEAR)
                .clear_value(vk::ClearValue {
                    color: vk::ClearColorValue { float32: [0.0; 4] },
                })];
            let prepare_info = info.color_attachments(&target);
            unsafe {
                self.device.cmd_begin_rendering(command, &prepare_info);
            }
            cache.prepare.draw(
                command,
                self.swapchain.extent(),
                &self.actor_walk,
                &packet,
                &self.daylight,
                None,
            );
            unsafe {
                self.device.cmd_end_rendering(command);
            }
            cache.image.color_transition(command, true);
            compose_params[22] += 524288.0;
        }
        // Composition reads the scene, shadows and prior history, and writes the swapchain.
        // SAFETY: el attachment apunta a la vista de la imagen adquirida y el área cabe en ella.
        unsafe { self.device.cmd_begin_rendering(command, &info) };
        self.terrain
            .as_ref()
            .map_or(&self.pipeline, |t| &t.frame.compose)
            .draw(
                command,
                self.swapchain.extent(),
                &self.actor_walk,
                &compose_params,
                &self.daylight,
                None,
            );
        if let (Some(t), Some(camera)) = (&self.terrain, camera)
            && let (Some(snow), Some(seed)) = (&t.frame.snow, t.winter_snow_seed)
            && t.winter_weather[0] > 0.015
            && self.material_view == 0
            && self.compose_coverage == 0
        {
            let [mut lower, mut upper] = t.winter_shelter.unwrap_or_default();
            lower[3] = f32::from_bits(seed);
            // Bounded candidates; reserve even slots for two fall-speed families.
            let slots = super::storm_slots(t.winter_weather[0], t.snow_load);
            upper[3] = if t.winter_shelter.is_some() {
                slots as f32
            } else {
                -(slots as f32)
            };
            // The authored refuge box describes the walls; extend it to reject flakes in the roof.
            upper[1] += 0.72;
            let mut up = camera[2];
            up[3] = t.winter_weather[0];
            let mut forward = camera[3];
            forward[3] = t.winter_weather[3];
            snow.draw_particles(
                command,
                &[
                    camera[0],
                    camera[1],
                    up,
                    forward,
                    lower,
                    upper,
                    [
                        t.winter_air[0],
                        t.winter_air[1],
                        super::storm_budget(t.winter_weather[0], t.snow_load),
                        0.0,
                    ],
                ],
                9 * 9 * 9 * slots,
            );
        }
        if let (Some(t), Some(camera)) = (&self.terrain, camera)
            && let Some(particles) = &t.frame.snow
            && self.material_view == 0
            && self.compose_coverage == 0
        {
            if let Some(trail) = t.smoke_trail {
                let mut forward = camera[3];
                forward[3] = trail.seconds;
                let [x, y, z] = trail.origin;
                particles.draw_particles(
                    command,
                    &[
                        camera[0],
                        camera[1],
                        camera[2],
                        forward,
                        [x, y, z, 0.0],
                        [0.19, 0.20, 0.23, 0.0],
                        [
                            trail.radius,
                            trail.strength,
                            f32::from(trail.probe_lighting),
                            -2.0,
                        ],
                    ],
                    super::SmokeTrail::INSTANCES,
                );
            }
            for (burst, boot, world) in [
                (t.fracture_burst, false, None),
                (t.rubble_snow_burst, false, None),
                (t.step_snow_burst, true, None),
            ]
            .into_iter()
            .chain(
                t.world_bursts
                    .iter()
                    .flatten()
                    .map(|b| (Some(b.burst), false, Some((b.scale, b.flavor)))),
            ) {
                let Some(burst) = burst else { continue };
                let mut cover = burst.snow_cover.map_or(
                    [0.0, 0.0, 0.0, if boot { 2.0 } else { 0.0 }],
                    |[packed, feather, depth]| {
                        [packed, feather, depth, if boot { 2.0 } else { 1.0 }]
                    },
                );
                if let Some((scale, flavor)) = world {
                    cover = [scale, 0., f32::from(flavor), -1.];
                }
                let mut up = camera[2];
                up[3] = -burst.strength;
                let mut forward = camera[3];
                forward[3] = burst.seconds;
                let [x, y, z] = burst.origin;
                let [r, g, b] = burst.tint;
                particles.draw_particles(
                    command,
                    &[
                        camera[0],
                        camera[1],
                        up,
                        forward,
                        [x, y, z, burst.ground],
                        [
                            r,
                            g,
                            b,
                            if boot {
                                burst.boot_hardness
                            } else {
                                f32::from(burst.fibres)
                            },
                        ],
                        cover,
                    ],
                    if boot {
                        super::FractureBurst::boot_candidates(burst.boot_hardness)
                    } else {
                        super::FractureBurst::CANDIDATES
                    },
                );
            }
        }
        // SAFETY: el mismo command buffer tiene una instancia de rendering abierta.
        unsafe { self.device.cmd_end_rendering(command) };

        // Publish this frame as history after composition finishes reading it.
        if let Some(t) = &self.terrain {
            if let Some(timer) = &self.timer {
                timer.end(command, Pass::Compose);
            }
            t.frame
                .hdr
                .save_history(command, &t.frame.history, self.swapchain.extent());
            t.frame.geometry.save_history(
                command,
                &t.frame.previous_geometry,
                self.swapchain.extent(),
            );
        }
        if self.terrain.is_some()
            && let Some(timer) = &self.timer
        {
            timer.end(command, Pass::History);
        }
    }
}

fn pack_direction([x, y, z]: [f32; 3]) -> u32 {
    let inverse = (x.abs() + y.abs() + z.abs()).recip();
    let [mut u, mut v] = [x * inverse, y * inverse];
    if z < 0.0 {
        let sign = |value: f32| if value < 0.0 { -1.0 } else { 1.0 };
        (u, v) = ((1.0 - v.abs()) * sign(u), (1.0 - u.abs()) * sign(v));
    }
    let words = [u, v].map(|value| (value.clamp(-1.0, 1.0) * 32767.0).round() as i16 as u16);
    u32::from(words[0]) | (u32::from(words[1]) << 16)
}

fn continuous_view(current: &CameraData, previous: &CameraData) -> bool {
    let travel_sq: f32 = (0..3)
        .map(|axis| (current[0][axis] - previous[0][axis]).powi(2))
        .sum();
    let alignment: f32 = (0..3)
        .map(|axis| current[3][axis] * previous[3][axis])
        .sum();
    let zoom_change = (current[1][3] - previous[1][3]).abs();
    travel_sq <= 4.0 && alignment >= 0.866 && zoom_change <= 0.1 * previous[1][3]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_camera_teleport_turn_and_lens_cut() {
        let original = [
            [0.0, 0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0, 1.8],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
        ];
        let mut moved = original;
        moved[0][0] = 0.1;
        assert!(continuous_view(&moved, &original));
        moved[0][0] = 20.0;
        assert!(!continuous_view(&moved, &original));
        moved = original;
        moved[3] = [1.0, 0.0, 0.0, 0.0];
        assert!(!continuous_view(&moved, &original));
        moved = original;
        moved[1][3] = 3.0;
        assert!(!continuous_view(&moved, &original));
    }
}
