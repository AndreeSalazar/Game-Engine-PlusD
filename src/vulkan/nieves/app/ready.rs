//! Initialize GPU resources and the first sector.
use super::*;

impl AppState {
    pub(super) fn on_ready(
        &mut self,
        window: &Window,
        runtime: &mut Option<Runtime>,
    ) -> Result<(), AnyError> {
        if runtime.is_some() {
            return Ok(());
        }
        let mut config = plusd_vulkan::validation_from_env();
        config.presentation = true;
        let context = Context::new(config)?;
        let adapter = context.summary();
        let mut gpu = Present::new(context, window.clone(), window.drawable_size())?;
        let ground = self
            .first_ground
            .take()
            .ok_or("missing Nieves start terrain")?;
        let terrain_atlas = self.surface_maps.take();
        let prop_atlas = self.prop_maps.take();
        let spot = if self.manual && std::env::var_os("PLUSD_NO_LOCAL_SPOT_SHADOW").is_none() {
            self.scene
                .porch_light
                .map(|light_index| plusd_vulkan::LocalSpotShadow {
                    light_index,
                    direction: [0.0, -1.0, 0.28],
                    half_angle_degrees: 72.0,
                })
        } else {
            None
        };
        if self.options.window_cycle.is_some() && spot.is_none() {
            return Err("Nieves window cycle requires geometric local shadow".into());
        }
        gpu.set_winter_scene_with_spot_shadow(
            &ground.mesh.vertices,
            &ground.mesh.indices,
            &self.scene.lights,
            if self.manual {
                &self.scene.light_blockers
            } else {
                &[]
            },
            terrain_atlas
                .as_ref()
                .map(|maps| maps.each_ref().map(Vec::as_slice)),
            prop_atlas
                .as_ref()
                .map(|maps| maps.each_ref().map(Vec::as_slice)),
            self.polished.then(|| plusd_vulkan::WinterLook {
                origins: self.scene.origins,
                contacts: self.scene.contacts.each_ref().map(Vec::as_slice),
            }),
            spot,
        )?;
        if let Some(settings) = spot {
            println!(
                "Nieves ash local shadow: light {} | 1024x1024 perspective | half angle {} deg",
                settings.light_index, settings.half_angle_degrees
            );
        }
        if std::env::var_os("PLUSD_SHADOW_VISIBILITY").is_some() {
            gpu.set_material_view(13);
        }
        if let Ok(stage) = std::env::var("PLUSD_SHADOW_STAGE") {
            gpu.set_material_view(match stage.as_str() {
                "directional" => 13,
                "ambient" => 6,
                "no-ambient" => 14,
                "local-direct" => 15,
                "precompose" => 16,
                "local-shadow" => 17,
                _ => return Err(format!("unknown shadow diagnostic stage: {stage}").into()),
            });
        }
        gpu.set_winter_contact_look(self.snow_contact);
        gpu.set_winter_refuge_finish(self.finish >= 2, self.finish >= 4);
        gpu.set_winter_deep_relief(self.deep_relief);
        gpu.set_winter_sole_polish(self.sole_polish);
        if self.options.snow_banks {
            self.bank_detail = Some(snow_banks::Detail::upload(
                &mut gpu,
                &self.scene,
                0,
                self.options.deep_snow,
                self.options.snow_banks_classic,
            )?);
        }
        if self.options.deep_snow {
            self.snow_detail.reset(deep_snow::upload(
                &mut gpu,
                &self.scene,
                0,
                self.snow_patch,
                self.snow_policy,
            )?);
        }
        if (self.options.weather_demo || self.options.weather_at.is_some())
            && !self.options.snow_off
        {
            gpu.set_winter_snow_seed(Some(self.scene.seed));
            gpu.set_winter_snow_load(self.options.snow_load);
        }
        eprintln!(
            "Nieves ash props: {} material tiles | {} local scans | atlas CPU {:.2} ms",
            self.scene.prop_tiles, self.scene.local_props, self.scene.prop_preparation_ms
        );
        let mut eyes = [None; 2];
        if self.manual && self.options.cache_ground {
            gpu.remember_initial_static_ground(0)?;
            eyes[0] = Some(ground.eye);
        }
        if self.options.ground_snow {
            let (rect, grid) = spindrift::grid(&self.scene, 0)?;
            gpu.set_winter_ground_snow(rect, &grid);
        }
        let walk = if self.manual {
            let start = if self.options.refuge_interior_start
                && let Some(local_room) = &self.room
            {
                local_room.start()
            } else if self.options.refuge_shot {
                let [x, z] = self.scene.refuge_position;
                [x + 5.15, z + 12.70]
            } else if self.options.deep_snow_shot {
                deep_snow::camera(&self.scene, self.options.deep_snow_overhead)
            } else if self.options.solid.is_some() {
                solid_lab::Lab::camera(&self.scene).0
            } else if self.options.beam.is_some() {
                beam_lab::Lab::camera(&self.scene).0
            } else if self.options.fracture_restore_check {
                let z = if self.options.fracture_restore_far {
                    fracture_lab::DISTANT_PROBE_M
                } else if self.options.capture.is_some() {
                    7.2
                } else {
                    3.3
                };
                fracture_lab::Lab::test_point(&self.scene, 0, z)
            } else if self.options.fracture_proximity && self.options.fracture_check {
                fracture_lab::Lab::test_point(&self.scene, 0, 25.5)
            } else if self.options.fracture_preview.is_some() {
                fracture_lab::Lab::test_point(&self.scene, 0, 7.2)
            } else {
                self.scene.spawn
            };
            let mut walk = Walk::new(
                self.scene.targets[0].map(|v| v as f32),
                start,
                self.scene
                    .floor(start)
                    .ok_or("invalid Nieves walking spawn")?,
            );
            if self.options.refuge_interior_start
                && let Some(local_room) = &self.room
            {
                let [x, z] = local_room.world_xz([1.0, 2.6]);
                walk.face([x, z]);
            }
            if let Some(sheltered) = self.options.spindrift_shot {
                walk = spindrift::probe(&self.scene, sheltered)?;
            } else if let Some(far) = self.options.snow_banks_shot {
                walk = snow_banks::camera(&self.scene, far)?;
            } else if let Some(refuge) = self.options.snow_drifts_shot {
                walk = snow_drifts::camera(&self.scene, refuge)?;
            } else if self.options.sky_shot {
                let [x, z] = self.scene.refuge_position;
                walk.face([x + 1.2, z]);
                walk.set_photo_pose(2.45, -0.28);
            } else if self.options.burial_shot.is_some() {
                walk = deep_snow::burial_camera(&self.scene, self.options.burial_close)?;
            } else if self.options.refuge_shot {
                let [x, z] = self.scene.refuge_position;
                walk.face([x + 0.35, z + 0.4]);
                walk.set_photo_pose(4.5, 0.18);
            } else if self.options.deep_snow_seam {
                walk = deep_snow::seam_camera(&self.scene, 0)?;
            } else if self.options.deep_snow_shot {
                deep_snow::aim(&mut walk, &self.scene, self.options.deep_snow_overhead);
            } else if self.options.solid.is_some() {
                walk.face(solid_lab::Lab::camera(&self.scene).1);
            } else if self.options.beam.is_some() {
                walk.face(beam_lab::Lab::camera(&self.scene).1);
            } else if self.options.fracture_restore_check {
                let [x, z] = fracture_lab::Lab::anchor(&self.scene, 0);
                walk.face([x, z + 2.20]);
            } else if self.options.fracture_preview.is_some() {
                walk.face(fracture_lab::Lab::anchor(&self.scene, 0));
            }
            if let Some(stage) = self.options.refuge_draft_shot
                && let Some(r) = &mut self.room
            {
                walk = r.door_camera(&self.scene)?;
                if stage != 0 {
                    r.aim_door(&mut walk);
                    if r.interact(&walk) != Some(refuge_room::Use::Door) {
                        return Err("door camera failed to open the leaf".into());
                    }
                    for _ in 0..40 {
                        r.tick(1.0 / 60.0, walk.position());
                    }
                    let _ = r.take_cue();
                    walk = r.door_camera(&self.scene)?;
                }
            }
            if let Some(open) = self.options.refuge_map_shot
                && let Some(r) = &mut self.room
            {
                walk = r.map_camera(&self.scene, open)?;
                println!(
                    "{}",
                    json!({"type":"nieves_route","visible":r.reading_map(),
                    "start":self.scene.refuge_position,"portal":self.scene.origins[0],"arrival":self.scene.targets[1],"relay":self.scene.relay_position})
                );
            }
            if let Some((on, side)) = self.options.refuge_lamp_shot
                && let Some(r) = &mut self.room
            {
                walk = r.lamp_camera(&self.scene, on, side)?;
            }
            if let Some((dry, age)) = self.options.refuge_wet_shot
                && let Some(r) = &mut self.room
            {
                self.wet_compare_time = Some(wet_probe::run(
                    &self.scene,
                    r,
                    &mut self.boot_water,
                    dry,
                    age,
                )?);
                walk = wet_probe::camera(&self.scene, r)?;
            }
            if self.options.snow_step_shot {
                walk = snow_step_probe::camera(&self.scene)?;
            }
            if self.options.snow_mold_shot {
                walk = self.scene.snow_mold_camera()?;
            }
            if self.options.refuge_finish_shot {
                walk = self.scene.refuge_finish_camera()?;
            }
            if let Some(entry) = self.options.fab_contact_shot {
                walk = self.scene.fab_contact_camera(entry)?;
            }
            if self.options.fab_fracture_shot.is_some()
                && let Some(rock) = &self.fab_rock
            {
                walk = rock.camera(&self.scene)?;
            }
            if let Some(yaw) = self.options.capture_yaw {
                let (s, c) = yaw.to_radians().sin_cos();
                walk.face([start[0] - s, start[1] - c]);
            }
            Some(walk)
        } else {
            None
        };
        let sound = if self.polished
            && !self.options.mute
            && (!self.options.walk_check || self.options.sound_check)
            && self.options.capture.is_none()
            && !self.options.fracture_check
        {
            match sound::Sound::open(self.scene.service.is_some()) {
                Ok(sound) => Some(sound),
                Err(err) if self.options.sound_check => return Err(err),
                Err(err) => {
                    eprintln!("Nieves sound unavailable: {err}");
                    None
                }
            }
        } else {
            None
        };
        let mut state = Runtime {
            gpu,
            eye: ground.eye,
            walk,
            tracks: self
                .polished
                .then(|| tracks::Tracks::new(self.options.deep_snow)),
            sound,
            cache_ground: self.options.cache_ground,
            eyes,
        };
        if let Some(rock) = &mut self.fab_rock {
            rock.upload(&mut state.gpu)?;
            if let Some(Some(seed)) = self.options.fab_fracture_shot {
                let settled = Instant::now() - Duration::from_secs(1);
                if !rock.hit(
                    &self.scene,
                    state.walk.as_ref().ok_or("missing Fab camera")?,
                    &mut state.gpu,
                    settled,
                    Some(seed),
                )? {
                    return Err("Fab test camera did not fracture the scan".into());
                }
            }
        }
        for (target, props) in self.preload.iter_mut().enumerate() {
            if let Some(props) = props.take() {
                let (models, read_decode, assemble, submit) = state.load_props(target, props)?;
                if !self.manual {
                    println!(
                        "{}",
                        json!({
                            "type":"nieves_preload","sector":LABELS[target],"models_loaded":models,
                            "read_decode_ms":read_decode,"model_assemble_cpu_ms":assemble,"model_submit_cpu_ms":submit
                        })
                    );
                }
            }
        }
        if self.manual {
            state.gpu.select_static_props(0)?;
        }
        let size = state.gpu.extent();
        eprintln!(
            "Nieves ash: {adapter} | {}x{} | {} pages | {worker_limit} workers",
            size[0],
            size[1],
            ground.pages,
            worker_limit = self.worker_limit
        );
        if let Some(local_run) = &self.run {
            println!(
                "{}",
                json!({
                    "type":"nieves_config","level":"Nieves - Paso del Viento","mode":if self.options.resident {"resident"} else {"streamed"},
                    "api":"vulkan-ash","adapter":adapter,"resolution":size,"seed":self.scene.seed,
                    "cycles":local_run.cycles,"worker_limit":self.worker_limit,"targets_m":self.scene.targets,
                    "models_per_sector":self.scene.counts,"settle_frames_per_jump":20,
                    "terrain_selector":"cpu-distance-preview","materials":if self.options.per_pixel {"snow-rock-pbr"} else {"vertex-control"},"terrain_cache":self.options.cache_ground,
                    "prop_material":if self.options.pbr_props {"pbr"} else {"vertex-control"},
                    "prop_atlas_tiles":self.scene.prop_tiles,"fab_local_models":self.scene.local_props,
                    "prop_atlas_cpu_ms":self.scene.prop_preparation_ms
                })
            );
        }
        self.ready_size = Some(size);
        self.weather_start = Some(Instant::now());
        *runtime = Some(state);
        if self.manual {
            window.set_title(
                if self.options.solid.is_some() {
                    "PlusD | Nieves - Solido FEM | R: carga/descarga | B: reiniciar | F8: seccion | F9: tensiones"
                } else if self.options.beam.is_some() {
                    "PlusD | Nieves - Viga FEM | R: carga y descarga | B: reiniciar | F9: tensiones"
                } else if self.options.structural_pressure_pa.is_some() {
                    "PlusD | Nieves - Presion | R: aplicar carga | B: rehacer | F9: mapa de cargas"
                } else if self.options.structural_load.is_some() {
                    "PlusD | Nieves - Estructura | R: quitar apoyo | B: rehacer | F9: mapa de cargas"
                } else if self.options.fracture_lab {
                    "PlusD | Nieves - Fractura | P: empujar | R: romper | B: rehacer | F8: linterna"
                } else if self.fab_rock.is_some() {
                    "PlusD | Nieves - Roca Fab | R: romper al apuntar | B: rehacer | F: usar | E: cruzar"
                } else if self.room.is_some() {
                    "PlusD | Nieves - Refugio | WASD: caminar | clic: mirar | F: usar | E: cruzar"
                } else {
                    "PlusD | Nieves - Refugio | WASD: caminar | clic: mirar | F6: altura | E: cruzar"
                },
            );
        }
        window.request_redraw();
        Ok(())
    }
}
