//! Owner-carril for sector streaming, activation and deferred Vulkan retirement.
use super::{Coast, Error, Present, Window, WorldLighting, world_lighting_eligible};

fn stream_phase(frame: u32) -> &'static str {
    if frame == 0 { "initial" } else { "travel" }
}
impl Coast {
    pub(crate) fn prime_cold_stream(&mut self, pos: [f32; 2]) {
        if self.world_walk
            && self.lvc_pilot.is_none()
            && let Some(cache) = &mut self.stream_cache
            && cache.cold_pipeline()
        {
            cache.schedule_cold(&self.layers, pos);
        }
    }

    pub fn stream(
        &mut self,
        pos: [f32; 2],
        forecast: [f32; 2],
        present: &mut Present<Window>,
        frame: u32,
    ) -> Result<(), Box<dyn Error>> {
        let phase = stream_phase(frame);
        if let Some(cache) = &mut self.stream_cache {
            cache.observe_cadence(frame);
            if cache.vectorial_enabled() {
                cache.observe_previous_view(pos, present.previous_scene_view());
            }
            cache.poll(&self.layers, pos, forecast);
            for id in cache.gpu_expired(&self.layers, pos, forecast) {
                present.release_world_layer(id)?;
                cache.gpu_revoke(id);
                eprintln!("C07_GPU_REVOKE id={id} frame={frame} phase={phase}");
            }
        }
        let cold = self.lvc_pilot.is_none()
            && self.world_walk
            && self
                .stream_cache
                .as_mut()
                .is_some_and(|cache| cache.begin_stream());
        let mut mandatory_upload = false;
        if let Some(pilot) = &mut self.lvc_pilot
            && !pilot.ensure_base(&mut self.layers, present)?
        {
            self.lvc_pilot = None;
        }
        for id in 0..self.layers.len() {
            if cold && let Some(cache) = &mut self.stream_cache {
                cache.poll(&self.layers, pos, forecast);
                cache.schedule_cold(&self.layers, pos);
            }
            let layer = &mut self.layers[id];
            if self.lvc_pilot.as_ref().is_some_and(|p| p.contains(id)) {
                continue;
            }
            let [x, z, xx, zz] = layer.bounds;
            let distance = (pos[0] - pos[0].clamp(x, xx)).hypot(pos[1] - pos[1].clamp(z, zz));
            let radius = layer.ambient.as_ref().map_or(64.0, |c| c.radius);
            if distance < radius && !layer.resident {
                if let Some(cache) = &mut self.stream_cache
                    && cache.gpu_contains(id)
                {
                    let timer = std::time::Instant::now();
                    present.set_world_layer_visible(id, true)?;
                    cache.gpu_release(id);
                    layer.resident = true;
                    eprintln!(
                        "C07_GPU_ACTIVATE id={id} activate_us={} pos_x={} pos_z={} frame={frame} phase={phase}",
                        timer.elapsed().as_micros(),
                        pos[0],
                        pos[1]
                    );
                    if self.loading_audit {
                        eprintln!(
                            "C07_STREAM id={id} hit=true prepare_us=0 upload_us=0 pos_x={} pos_z={} frame={frame} phase={phase}",
                            pos[0], pos[1]
                        );
                    }
                    continue;
                }
                mandatory_upload = true;
                let timing = self.loading_audit.then(std::time::Instant::now);
                let ready = self.stream_cache.as_mut().and_then(|cache| cache.take(id));
                let hit = ready.is_some();
                let mesh = match ready {
                    Some(mesh) => {
                        eprintln!("PlusD prefetch hit {id}");
                        mesh
                    }
                    None => {
                        if self.stream_cache.is_some() {
                            eprintln!("PlusD stream synchronous fallback {id}");
                        }
                        layer.prepare()?
                    }
                };
                let prepare_us = timing.map_or(0, |t| t.elapsed().as_micros());
                let upload = self.loading_audit.then(std::time::Instant::now);
                present.load_world_layer_with_uv(
                    id,
                    &mesh.vertices,
                    &mesh.indices,
                    mesh.uv.as_deref(),
                )?;
                if world_lighting_eligible(layer) {
                    match self.world_lighting {
                        WorldLighting::Classic => eprintln!("PlusD · iluminación clásica"),
                        WorldLighting::Raster | WorldLighting::Selective => {
                            if let Err(error) = present.light_world_layer(
                                id,
                                &mesh.vertices,
                                &mesh.indices,
                                mesh.uv.as_deref(),
                                self.world_lighting == WorldLighting::Selective,
                            ) {
                                eprintln!("PlusD · rayos desactivados, sigue raster · {error}");
                            }
                        }
                    }
                }
                if let Some(t) = upload {
                    eprintln!(
                        "C07_STREAM id={id} hit={hit} prepare_us={prepare_us} upload_us={} pos_x={} pos_z={} frame={frame} phase={phase}",
                        t.elapsed().as_micros(),
                        pos[0],
                        pos[1]
                    );
                }
                layer.resident = true;
                eprintln!(
                    "Paseo · cargar {} · {} triángulos",
                    layer.file,
                    mesh.indices.len() / 3
                );
            } else if distance > radius + 16.0 && layer.resident {
                present.release_world_layer(id)?;
                layer.resident = false;
                if let Some(c) = &mut layer.ambient {
                    c.last = None;
                    c.reset_temporal();
                }
                eprintln!("Paseo · descargar {}", layer.file);
                if self.loading_audit {
                    eprintln!("C07_RELEASE id={id} frame={frame} phase={phase}");
                }
            }
        }
        if cold {
            eprintln!("C07_COLD_PIPELINE completed initial residency pass");
        }
        self.refresh_cine_group(present)?;
        let temporal_view = if std::env::var("PLUSD_TEMPORAL_LOD").as_deref() == Ok("1") {
            let [width, height] = present.extent();
            present
                .previous_scene_view()
                .map(|(v, _)| plusd_lvc::priority::Camera {
                    basis: v.basis.map(|r| r.map(f64::from)),
                    focal: f64::from(v.focal),
                    width,
                    height,
                })
        } else {
            None
        };
        let reflection_level = present.planar_water_level().map(f64::from);
        let forecast_delta = [
            f64::from(forecast[0] - pos[0]),
            f64::from(forecast[1] - pos[1]),
        ];
        for (id, layer) in self
            .layers
            .iter_mut()
            .enumerate()
            .filter(|(_, l)| l.resident)
        {
            if let Some(clip) = &mut layer.ambient {
                let (first, count, mode) = clip.visual_window(
                    self.ambient_seconds,
                    temporal_view,
                    forecast_delta,
                    reflection_level,
                );
                if let Some(mode) = mode {
                    eprintln!(
                        "LVC_TEMPORAL id={id} stride={} clock={:.4}",
                        mode.stride(),
                        self.ambient_seconds
                    );
                }
                if clip.last != Some(first) {
                    present.set_world_layer_animated_window(id, first, count)?;
                    if clip.last.is_none() {
                        eprintln!(
                            "PlusD ambient active {} frames={} indices={count}",
                            layer.file, clip.frames
                        );
                    }
                    if std::env::var("PLUSD_TEMPORAL_LOD_TRACE").as_deref() == Ok("1") {
                        eprintln!(
                            "LVC_TEMPORAL_SAMPLE id={id} first={first} clock={:.4}",
                            self.ambient_seconds
                        );
                    }
                    clip.last = Some(first);
                }
            }
        }
        if let Some(cache) = &mut self.stream_cache {
            if !mandatory_upload
                && let Some((id, n)) = cache.gpu_candidate(&self.layers, pos, forecast)
                && cache.gpu_time_admitted()
                && let Some(mesh) = cache.gpu_admit(id, n, present.loading_geometry_headroom())
            {
                let timer = std::time::Instant::now();
                match present.load_world_layer_with_uv(
                    id,
                    &mesh.vertices,
                    &mesh.indices,
                    mesh.uv.as_deref(),
                ) {
                    Ok(()) => {
                        if let Err(e) = present.set_world_layer_visible(id, false) {
                            present.release_world_layer(id)?;
                            cache.gpu_release(id);
                            cache.gpu_disable();
                            eprintln!("C07_GPU_STAGE_DISABLED: {e}");
                        } else {
                            cache.record_gpu_upload(timer.elapsed());
                            eprintln!(
                                "C07_GPU_STAGE id={id} upload_us={} pos_x={} pos_z={} frame={frame} phase={phase}",
                                timer.elapsed().as_micros(),
                                pos[0],
                                pos[1]
                            );
                        }
                    }
                    Err(e) => {
                        cache.gpu_release(id);
                        cache.gpu_disable();
                        eprintln!("C07_GPU_STAGE_DISABLED: {e}");
                    }
                }
            }
            cache.schedule(&self.layers, pos, forecast);
            if let Some(pilot) = &mut self.lvc_pilot {
                pilot.update(cache, present, !mandatory_upload, pos, forecast)?;
            }
        }
        if let Some(mut life) = self.life.take() {
            let result = life.upload(pos, present, |p| self.ground(p));
            self.life = Some(life);
            result?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::stream_phase;

    #[test]
    fn classification_uses_frame_not_camera_position() {
        assert_eq!(stream_phase(0), "initial");
        assert_eq!(stream_phase(1), "travel");
        assert_eq!(stream_phase(u32::MAX), "travel");
    }
}
