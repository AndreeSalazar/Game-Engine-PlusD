//! Advance simulation, streaming, camera and frame inputs.
use super::*;

impl AppState {
    pub(super) fn on_redraw(
        &mut self,
        window: &Window,
        runtime: &mut Option<Runtime>,
    ) -> Result<(), AnyError> {
        if self.capture_written {
            return Ok(());
        }
        let Some(state) = runtime.as_mut() else {
            return Ok(());
        };
        let frame_start = Instant::now();
        let size = window.drawable_size();
        if !self.manual && self.ready_size != Some(size) {
            return Err("Nieves benchmark interrupted: drawable size changed".into());
        }
        if size.contains(&0) {
            if let Some(walk) = &mut state.walk {
                walk.clear_input();
            }
            return Ok(());
        }
        if self
            .pending
            .as_ref()
            .is_some_and(|p| p.requested.elapsed() >= Duration::from_secs(30))
        {
            return Err("Nieves timed out waiting for prepared sector".into());
        }
        if self.pending.is_some() {
            let prepared = if self
                .pending
                .as_ref()
                .is_some_and(|p| state.eyes[p.index].is_some() && self.loaded[p.index])
            {
                Ok(Ok(Ready {
                    ground: None,
                    props: None,
                    payload_ms: 0.0,
                }))
            } else {
                self.ready.try_recv()
            };
            match prepared {
                Ok(Ok(result)) => {
                    let request = self.pending.take().expect("pending checked");
                    self.index = request.index;
                    let target = self.scene.targets[self.index];
                    self.arrival = Some(state.activate(request, result, self.position, target)?);
                    self.position = target;
                    if self.options.snow_banks {
                        self.bank_detail = Some(snow_banks::Detail::upload(
                            &mut state.gpu,
                            &self.scene,
                            self.index,
                            self.options.deep_snow,
                            self.options.snow_banks_classic,
                        )?);
                    }
                    if self.options.deep_snow {
                        self.boot_puff = None;
                        state.gpu.set_step_snow_burst(None);
                        self.snow_patch = deep_snow::Patch::new(
                            &self.scene,
                            self.index,
                            self.options.collapse_demo,
                        );
                        self.snow_detail.reset(deep_snow::upload(
                            &mut state.gpu,
                            &self.scene,
                            self.index,
                            self.snow_patch,
                            self.snow_policy,
                        )?);
                    }
                    if self.options.ground_snow {
                        let (rect, grid) = spindrift::grid(&self.scene, self.index)?;
                        state.gpu.set_winter_ground_snow(rect, &grid);
                    }
                    self.loaded[self.index] = true;
                    if self.options.deep_snow_roundtrip && self.seam_phase == 2 && self.index == 0 {
                        state.walk = Some(deep_snow::seam_camera(&self.scene, 0)?);
                        self.seam_phase = 3;
                        self.seam_capture_frame = self.frames.saturating_add(32);
                    }
                    if self.manual {
                        window.set_title(&format!(
                            "PlusD | Nieves - {} | WASD: caminar | clic: mirar | F: usar | F6: altura | E: cruzar",
                            LABELS[self.index]
                        ));
                    }
                }
                Ok(Err(err)) => return Err(err.into()),
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => {
                    return Err("Nieves CPU worker stopped".into());
                }
            }
        }
        let service_now = if self.service_replay.is_some() {
            f64::from(self.frames) / 60.0
        } else {
            service::seconds(self.service_clock)
        };
        if let Some(replay) = &mut self.service_replay
            && let Some(walk) = &mut state.walk
        {
            match replay.step(
                &self.scene,
                &mut self.service_link,
                walk,
                self.index,
                self.frames,
            )? {
                service::ReplayAction::None => {
                    if self.options.art_studio
                        && self.options.studio_walk
                        && let Some(t) = replay.studio_walk_time()
                        && let Some(local_room) = &self.room
                    {
                        let [x, z] = *self.studio_walk_start.get_or_insert(walk.position());
                        local_room.studio_walk(&self.scene, walk, t, &mut self.collision_view);
                        let [a, b] = walk.position();
                        self.studio_walk_displacement =
                            self.studio_walk_displacement.max((a - x).hypot(b - z));
                    }
                }
                service::ReplayAction::Studio => {
                    let local_room = self.room.as_mut().ok_or("studio shot requires room")?;
                    *walk = if let Some(view) = self.options.practical_shot {
                        local_room.practical_camera(&self.scene, view)?
                    } else if let Some(view) = self.options.focus_shot {
                        local_room.focus_camera(&self.scene, view)?
                    } else if let Some(shot) = self.options.corner_shot {
                        local_room.corner_camera(&self.scene, shot.moved, shot.warm, shot.side)?
                    } else if let Some(shot) = &self.options.cup_shot {
                        local_room.cup_camera(&self.scene, shot.moved(), shot.side())?
                    } else {
                        local_room.studio_camera(&self.scene)?
                    };
                }
                service::ReplayAction::Art => {
                    *walk = self
                        .room
                        .as_mut()
                        .ok_or("art shot requires room")?
                        .art_camera(&self.scene, self.options.art_mask || self.options.art_close)?;
                }
                service::ReplayAction::Doorway => {
                    *walk = self
                        .room
                        .as_mut()
                        .ok_or("night shot requires room")?
                        .night_camera(&self.scene, !self.options.night_door_closed)?;
                }
                service::ReplayAction::Cross(next) => {
                    self.pending = Some(enqueue(
                        &self.requests,
                        self.loaded,
                        state.eyes,
                        next,
                        Instant::now(),
                    )?);
                }
                service::ReplayAction::Sound(cue) => {
                    if let Some(sound) = &mut state.sound {
                        sound.service(cue);
                    }
                }
            }
        }
        if let Some(sweep) = &mut self.shadow_sweep
            && self
                .service_replay
                .as_ref()
                .is_some_and(service::Replay::ready)
            && self.index == 0
        {
            let offset = sweep.advance(self.frames);
            let room = self.room.as_mut().ok_or("porch sweep requires room")?;
            state.walk = Some(room.practical_camera_offset(
                &self.scene,
                refuge_room::PracticalView::Porch,
                offset,
            )?);
        }
        if self.options.weather_demo || self.options.weather_at.is_some() {
            let seconds = if let Some(t) = self.options.weather_at {
                f64::from(t)
            } else if self.options.weather_dynamic {
                let now = Instant::now();
                if let Some(old) = self.dynamic_clock.0.replace(now) {
                    self.dynamic_clock.1 +=
                        now.saturating_duration_since(old).as_secs_f64().min(0.15);
                }
                self.dynamic_clock.1
            } else {
                self.weather_start
                    .map_or(0.0, |t| t.elapsed().as_secs_f64())
                    .min(f64::from(plusd_game::WINTER_DEMO_SECONDS))
            };
            let tick = (seconds * f64::from(plusd_game::WEATHER_HZ)) as u32;
            let sample = self.weather.advance_to(tick);
            let seconds = if self.options.weather_at.is_some() {
                sample.seconds
            } else {
                // Preserve sub-tick flake motion without jumping the weather clock after a pause.
                sample.seconds + (seconds - f64::from(sample.seconds)).clamp(0.0, 0.099) as f32
            };
            if self.options.weather_dynamic {
                state.gpu.set_winter_clouds([
                    1.0 + self.forecast as f32 * 0.0139,
                    sample.cloud_cover,
                    if self.options.cloud_motion_off {
                        0.0
                    } else {
                        sample.wind_travel_m * 1.23 + seconds * 2.8
                    },
                    if self.options.cloud_motion_off {
                        0.0
                    } else {
                        sample.high_cloud_travel_m
                    },
                ]);
            }
            self.last_weather = Some(sample);
            let sub = seconds - sample.seconds;
            state.gpu.set_winter_air(
                sample.wind_travel_m + sub * sample.wind_mps,
                sample.wind_mps,
            );
            state.gpu.set_winter_weather([
                sample.snowfall,
                sample.fresh_snow_mm,
                sample.wetness,
                seconds,
            ]);
            if self.options.capture.is_some() && self.frames == 0 {
                println!(
                    "{}",
                    json!({"type":"nieves_weather","seconds":sample.seconds,
                        "snowfall":sample.snowfall,"fresh_snow_mm":sample.fresh_snow_mm,"wetness":sample.wetness,
                        "deposition_mm":sample.deposition_mm,"wind_mps":sample.wind_mps,"wind_travel_m":sample.wind_travel_m,
                        "candidate_flakes":plusd_vulkan::storm_slots(sample.snowfall,self.options.snow_load)*729,
                        "forecast":self.forecast,"dynamic":self.options.weather_dynamic,
                        "cloud_cover":sample.cloud_cover,"high_cloud_travel_m":sample.high_cloud_travel_m,
                    })
                );
            }
        }
        if let Some(walk) = &mut state.walk {
            if let Some(sample) = self.last_weather {
                let force = spindrift::force(sample);
                let wake = spindrift::wake(&self.scene, walk.view().0);
                let inside = self
                    .room
                    .as_ref()
                    .is_some_and(|r| self.index == 0 && r.inside(walk.position()));
                let gain =
                    spindrift::wind_gain(sample.wind_mps, wake) * if inside { 0.20 } else { 1.0 };
                if self.options.ground_snow {
                    state.gpu.set_winter_ground_force(force);
                }
                if !(self.index == 0 && self.room.is_some())
                    && let Some(sound) = &state.sound
                {
                    sound.wind_level(gain);
                }
                if self.options.spindrift_shot.is_some() && self.frames == 0 {
                    println!(
                        "{}",
                        json!({"type":"nieves_spindrift","force":force,"wake":wake,
                        "wind_gain":gain,"enabled":self.options.ground_snow,"wind_mps":sample.wind_mps})
                    );
                }
            }
            let from = walk.position();
            if let Some(local_solid) = &mut self.solid {
                if let Some(frame) = self.options.solid_frame {
                    if !self.beam_shot_ready {
                        local_solid.toggle();
                        for _ in 0..frame * 2 {
                            local_solid.step()?;
                        }
                        println!("{}", local_solid.data());
                        if let Some(path) = &self.options.solid_export {
                            local_solid.export(path)?;
                        }
                        self.beam_shot_ready = true;
                    }
                } else if self.options.solid_check {
                    if self.frames == 0 {
                        local_solid.toggle();
                    }
                    for _ in 0..2 {
                        local_solid.step()?;
                    }
                } else {
                    local_solid.advance(Instant::now())?;
                    self.collision_view.clear();
                    self.collision_view.extend_from_slice(&self.scene.obstacles);
                    local_solid.obstacles(&self.scene, from, &mut self.collision_view);
                    walk.frame(Instant::now(), &self.collision_view, |p| {
                        self.scene.floor(p)
                    });
                }
                local_solid.upload(&mut state.gpu)?;
            } else if let Some(local_beam) = &mut self.beam {
                if let Some(frame) = self.options.beam_frame {
                    if !self.beam_shot_ready {
                        local_beam.toggle_load();
                        for _ in 0..frame * 2 {
                            local_beam.step(&self.scene, from)?;
                        }
                        println!("{}", local_beam.data());
                        self.beam_shot_ready = true;
                    }
                } else if self.options.beam_check {
                    if self.frames == 0 {
                        local_beam.toggle_load();
                    }
                    for _ in 0..2 {
                        local_beam.step(&self.scene, from)?;
                    }
                } else {
                    local_beam.advance(&self.scene, from, Instant::now())?;
                    self.collision_view.clear();
                    self.collision_view.extend_from_slice(&self.scene.obstacles);
                    local_beam.obstacles(&self.scene, from, &mut self.collision_view);
                    walk.frame(Instant::now(), &self.collision_view, |p| {
                        self.scene.floor(p)
                    });
                }
                local_beam.upload(&mut state.gpu)?;
            } else if let Some(local_lab) = &mut self.lab {
                local_lab.stream(&mut state.gpu, &self.scene, self.index, from)?;
                if self.options.fracture_restore_check && self.frames == 0 {
                    println!(
                        "{}",
                        local_lab.verify_restored_ruin(
                            &state.gpu,
                            &self.scene,
                            self.index,
                            from,
                            self.options.fracture_restore_far
                        )?
                    );
                }
                if let Some(stage) = self.options.fracture_preview
                    && !self.fracture_preview_ready
                {
                    if stage != FracturePreview::Intact {
                        let y = self
                            .scene
                            .floor(fracture_lab::Lab::anchor(&self.scene, self.index))
                            .ok_or("preview floor")?;
                        let report = if self.options.structural_control {
                            plusd_destruction::BreakReport::default()
                        } else {
                            local_lab.hit_test(&self.scene, self.index, y)
                        };
                        if report.detached == 0
                            && self.options.fracture_power.is_none()
                            && self.options.structural_load.is_none()
                        {
                            return Err("capture did not fracture".into());
                        }
                        println!(
                            "{}",
                            json!({"type":"nieves_fracture_preview","chipped":report.chipped,
                            "detached":report.detached,"detailed":!self.options.fracture_boxes && !self.options.fracture_flat,
                            "imported_wall":self.options.fracture_wall})
                        );
                        let ticks = self.options.fracture_frame.map_or_else(
                            || {
                                if stage == FracturePreview::Broken {
                                    520
                                } else {
                                    26
                                }
                            },
                            |frame| frame * (plusd_destruction::STEP_HZ / 60),
                        );
                        for _ in 0..ticks {
                            local_lab.simulated_tick(&self.scene, from);
                        }
                        if let Some(frame) = self.options.fracture_frame {
                            let wake = if self.options.collapse_wake {
                                Some(local_lab.wake_probe(&self.scene, from)?)
                            } else {
                                None
                            };
                            println!(
                                "{}",
                                local_lab.frame_data(
                                    frame,
                                    ticks,
                                    report,
                                    self.options.fracture_fx,
                                    wake
                                )
                            );
                        }
                    }
                    self.fracture_preview_ready = true;
                }
                if self.options.fracture_check {
                    for _ in 0..2 {
                        local_lab.simulated_tick(&self.scene, from);
                    }
                } else if self.options.fracture_preview.is_none()
                    && !self.options.fracture_restore_check
                {
                    local_lab.frame(&self.scene, from, Instant::now());
                }
                self.collision_view.clear();
                self.collision_view.extend_from_slice(&self.scene.obstacles);
                local_lab.block_walk(&self.scene, from, &mut self.collision_view);
                if let Some(check) = &mut self.fracture_check {
                    let before = check.blocked_at.is_some();
                    self.fracture_finished =
                        check.frame(local_lab, &self.scene, walk, &self.collision_view)?;
                    if self.options.collapse_demo && !before && check.blocked_at.is_some() {
                        self.impact_benchmark_frames = 6;
                    }
                } else if self.options.capture.is_none() {
                    walk.frame(Instant::now(), &self.collision_view, |p| {
                        self.scene.floor(p)
                    });
                }
                local_lab.upload(&mut state.gpu, &self.scene)?;
                let age = self
                    .options
                    .fracture_frame
                    .map(|n| n as f32 / 60.0)
                    .or_else(|| {
                        self.options.fracture_preview.map(|stage| {
                            if stage == FracturePreview::Impact {
                                26.0 / plusd_destruction::STEP_HZ as f32
                            } else {
                                3.0
                            }
                        })
                    });
                self.rubble_cue = local_lab.publish_burst(
                    &mut state.gpu,
                    &self.scene,
                    age,
                    self.options.fracture_fx,
                    self.options.deep_snow.then_some(self.snow_patch),
                );
                state.gpu.set_eye_torch(self.torch);
            } else if self.options.walk_check {
                let destination = if !self.options.tour_check {
                    REFUGE_ROUTE.get(self.checkpoint).copied()
                } else if self.index == 0 {
                    TOUR_REFUGE.get(self.checkpoint).copied()
                } else {
                    TOUR_TOWER
                        .get(self.checkpoint - TOUR_REFUGE.len())
                        .map(|p| std::array::from_fn(|a| p[a] + self.scene.origins[1][a]))
                };
                if let Some(goal) = destination {
                    if walk.guide(goal, 1.0 / 60.0, &self.scene.obstacles, |p| {
                        self.scene.floor(p)
                    }) {
                        self.checkpoint += 1;
                    }
                } else if self.options.tour_check && !self.portal_crossed {
                    self.pending = Some(enqueue(
                        &self.requests,
                        self.loaded,
                        state.eyes,
                        1,
                        Instant::now(),
                    )?);
                    self.portal_crossed = true;
                }
            } else if let Some(local_room) = &mut self.room
                && self.index == 0
            {
                local_room.frame(
                    walk.position(),
                    self.options.refuge_interior_check
                        || self.options.cup_shot.is_some()
                        || self.options.corner_shot.is_some(),
                );
                self.collision_view.clear();
                self.collision_view.extend_from_slice(&self.scene.obstacles);
                local_room.obstacles(&mut self.collision_view);
                if self.options.refuge_interior_check {
                    if self.room_ready_frame.is_none()
                        && local_room.check(
                            &self.scene,
                            walk,
                            &self.collision_view,
                            &mut self.room_check_phase,
                            self.frames,
                        )?
                    {
                        self.room_ready_frame = Some(self.frames + 16);
                    }
                } else {
                    walk.frame(Instant::now(), &self.collision_view, |p| {
                        local_room.floor(&self.scene, p)
                    });
                }
            } else {
                walk.frame(Instant::now(), &self.scene.obstacles, |p| {
                    self.scene.floor(p)
                });
            }
            if self.options.deep_snow {
                self.snow_detail.select(
                    &mut state.gpu,
                    self.snow_patch,
                    walk.position(),
                    self.snow_policy,
                )?;
            }
            let floor = self
                .room
                .as_ref()
                .filter(|_| self.index == 0)
                .map_or(wet_trail::Floor::Snow, |r| {
                    r.walking_surface(walk.position())
                });
            let indoors = floor == wet_trail::Floor::Wood;
            if self.index != 0 {
                self.boot_water.leave_sector();
            }
            if self.scene.snow_step_response && self.options.capture.is_none() {
                let p = walk.position();
                let snow = self.last_weather.map_or(0.0, |w| w.fresh_snow_mm);
                let above = if indoors {
                    0.0
                } else {
                    let lee = if self.index == 0 {
                        self.scene
                            .lee_snow_contact
                            .get()
                            .and_then(|g| g.sample(p, snow))
                    } else {
                        None
                    };
                    let deep = self
                        .snow_patch
                        .contact(&self.scene, p)
                        .map_or(0.0, |[_, edge, h]| h * edge);
                    lee.unwrap_or(0.0).max(deep)
                };
                walk.snow_support(Instant::now(), above);
            }
            if let Some(tracks) = &mut state.tracks {
                let surface = snow_surface::Surface {
                    mode: self.options.snow_surface,
                    weather: self.last_weather,
                };
                let now = if self.options.deep_snow_seam {
                    *self.seam_time.get_or_insert_with(Instant::now)
                } else {
                    Instant::now()
                };
                if let Some(seconds) = self.options.burial_shot {
                    if self.frames == 0 {
                        // Hold camera, pose and sky unchanged; only the recorded deposition advances.
                        let dose = plusd_game::WinterFront::new(self.scene.seed)
                            .advance_to(seconds * plusd_game::WEATHER_HZ)
                            .deposition_mm;
                        for (i, p) in deep_snow::burial_points(&self.scene)
                            .into_iter()
                            .enumerate()
                        {
                            let y = self.scene.floor(p).ok_or("burial probe floor")?;
                            let retention = snow_burial::retention(&self.scene, p, y);
                            if !self.options.burial_clean {
                                tracks.stamp_probe(p, y, 0.30, now, retention);
                            }
                            println!(
                                "{}",
                                json!({"type":"nieves_burial_probe","name":if i==0{"sheltered"}else{"open"},"xz":p,
                                "seconds":seconds,"dose_mm":dose,"retention":retention,"fill_m":snow_burial::fill_metres(retention,0.0,dose)})
                            );
                        }
                        tracks.set_deposition(dose);
                    }
                } else {
                    tracks.set_deposition(self.last_weather.map_or(0.0, |w| w.deposition_mm));
                }
                if self.options.snow_step_shot && self.frames == 0 {
                    let landings = snow_step_probe::stamp(&self.scene, tracks, now, surface);
                    if let Some(path) = &self.options.snow_step_audio {
                        sound::export_landings(path, &landings)
                            .map_err(|e| format!("could not export snow transition audio: {e}"))?;
                    }
                }
                if self.options.deep_snow_shot && self.frames == 0 {
                    if self.options.deep_snow_seam {
                        let p = deep_snow::stamp_seam(tracks, &self.scene, now, surface)?;
                        if let Some(aligned) = self.options.deep_snow_impact {
                            let y = self.scene.floor(p).ok_or("impact probe floor")?;
                            let sample = self
                                .snow_patch
                                .contact(&self.scene, p)
                                .ok_or("impact probe cover")?;
                            // Exactly the same event and intensity; change only the reference surface.
                            let mut event = deep_snow::boot_puff(
                                [p[0], y, p[1]],
                                0.10,
                                Some(sample),
                                if self.options.snow_surface == snow_surface::Mode::Auto {
                                    0.25
                                } else {
                                    surface.hardness(sample[0], p)
                                },
                            );
                            if !aligned {
                                event.snow_cover = None;
                            }
                            state.gpu.set_step_snow_burst(Some(event));
                            println!(
                                "{}",
                                json!({"type":"nieves_snow_impact","aligned":aligned,"xz":p,"base_ground":y,"sample":sample,"seconds":event.seconds})
                            );
                        }
                        println!("{}", json!({"type":"nieves_snow_seam_stamp","world_xz":p}));
                    } else {
                        deep_snow::stamp_capture(tracks, &self.scene, now, surface);
                    }
                    println!(
                        "{}",
                        json!({"type":"nieves_deep_snow_shot","steps":tracks.steps,"geometry":self.deep_relief,"sole_polish":self.sole_polish,"overhead":self.options.deep_snow_overhead,
                            "surface":format!("{:?}",self.options.snow_surface),
                            "hardness_at_seam":surface.hardness(1.0,[0.0,21.0]),
                            "powder_candidates_at_seam":plusd_vulkan::FractureBurst::boot_candidates(surface.hardness(1.0,[0.0,21.0])),
                        })
                    );
                }
                if floor != wet_trail::Floor::Snow
                    && self.options.refuge_wet_shot.is_none()
                    && let Some(contact) = tracks.stride(from, walk.position(), now)
                {
                    let material = self
                        .room
                        .as_ref()
                        .map_or(floor, |r| r.walking_surface(contact.at));
                    let mut moisture = self.boot_water.solid(contact, material, now);
                    if material == wet_trail::Floor::Snow {
                        moisture = 0.0;
                    }
                    if let Some(sound) = &mut state.sound {
                        sound.foot_solid(material, moisture, contact.pressure);
                    }
                }
                if floor == wet_trail::Floor::Snow
                    && self.options.refuge_wet_shot.is_none()
                    && !self.options.snow_step_shot
                    && let Some(step) =
                        tracks.step(from, walk.position(), now, &self.scene, surface)
                {
                    let point = step.point;
                    if self.index == 0
                        && let Some(r) = &self.room
                        && r.walking_surface([point[0], point[2]]) == wet_trail::Floor::Snow
                    {
                        self.boot_water.snow(step.foot, step.landing, now);
                    }
                    self.snow_steps[snow_surface::foley(step.hardness) as usize] += 1;
                    if self.scene.snow_step_response {
                        walk.snow_land(now, step.landing.sink);
                    }
                    if let Some(sound) = &mut state.sound {
                        if self.scene.snow_step_response {
                            sound.foot_landing(step.landing);
                        } else {
                            sound.foot(step.hardness);
                        }
                    }
                    if self.options.deep_snow
                        && !self.options.deep_snow_shot
                        && (self.scene.snow_step_response || step.landing.cover.is_some())
                    {
                        let mut puff =
                            deep_snow::boot_puff(point, 0.0, step.landing.cover, step.hardness);
                        if self.scene.snow_step_response {
                            // Loose snow yields a short spray; packed snow only chips.
                            puff.strength *=
                                0.46 + 0.54 * (step.landing.sink / 0.068).clamp(0.0, 1.0);
                        }
                        self.boot_puffs[self.index] += 1;
                        self.boot_puff = Some((puff, now));
                    }
                }
                if self.options.deep_snow && !self.options.deep_snow_shot {
                    if self.boot_puff.is_some_and(|(_, start)| {
                        now.saturating_duration_since(start).as_secs_f32() >= 0.48
                    }) {
                        self.boot_puff = None;
                    }
                    state
                        .gpu
                        .set_step_snow_burst(self.boot_puff.map(|(mut event, start)| {
                            event.seconds = now.saturating_duration_since(start).as_secs_f32();
                            event
                        }));
                }
                let (mut marks, mut fill) = tracks.snapshot(now, walk.position());
                if self.options.deep_snow_roundtrip {
                    if self.seam_phase == 0 && self.seam_packet.is_none() {
                        self.seam_packet = Some((marks, fill));
                    } else if self.index == 1 && marks.iter().any(|m| m[1][2] > 0.0) {
                        return Err("refuge prints leaked into the tower snow sector".into());
                    } else if self.seam_phase == 3 && !self.seam_validated {
                        if self.seam_packet != Some((marks, fill))
                            || marks.iter().filter(|m| m[1][2] > 0.0).count() != 1
                        {
                            return Err("the same seam print did not return in the refuge".into());
                        }
                        self.seam_validated = true;
                        println!(
                            "{}",
                            json!({"type":"nieves_snow_return","same_print":true,"stored":tracks.stored()})
                        );
                    }
                }
                if let Some(local_lab) = &self.lab {
                    local_lab.add_snow_marks(&mut marks, &mut fill);
                }
                state.gpu.set_winter_footprints(&marks, &fill);
            }
        }
        if let Some(detail) = &mut self.bank_detail
            && let Some(walk) = &state.walk
        {
            detail.select(&mut state.gpu, walk.position())?;
        }
        if let Some(local_room) = &mut self.room {
            state.gpu.set_refuge_room(local_room.packet(
                self.index == 0,
                self.options.cup_shot.as_ref().is_none_or(CupShot::shadows),
                self.options.corner_shot.is_none_or(|shot| shot.shadow)
                    && self.options.cup_shot.is_none(),
            ));
            state
                .gpu
                .set_refuge_route(local_room.route_packet(&self.scene, self.index == 0));
            state.gpu.set_refuge_wet(self.boot_water.packet(
                self.wet_compare_time.unwrap_or_else(Instant::now),
                self.index == 0,
            ));
            state
                .gpu
                .set_refuge_draft(self.index == 0 && self.options.refuge_draft_shot != Some(2));
            if self.index == 0
                && let Some(walk) = &state.walk
            {
                let eye = walk.view().0;
                let draft = local_room.draft(eye);
                let cue = local_room.take_cue();
                if let Some(sound) = &mut state.sound {
                    let open_gain = self.last_weather.map_or(0.63, |sample| {
                        spindrift::wind_gain(sample.wind_mps, spindrift::wake(&self.scene, eye))
                    });
                    sound.wind_profile(draft.gain * open_gain, draft.tone);
                    if let Some(cue) = cue {
                        let p = local_room.world_xz([0.95, 2.64]);
                        sound.door(cue, (eye[0] - p[0]).hypot(eye[2] - p[1]));
                    }
                }
                if self.options.refuge_draft_shot.is_some() && self.frames == 0 {
                    println!(
                        "{}",
                        json!({"type":"nieves_refuge_draft","opening":draft.opening,
                        "wind_gain":draft.gain,"tone":draft.tone,"force":self.last_weather.map_or(0.0,spindrift::force),
                        "visual":self.options.refuge_draft_shot!=Some(2),"eye":eye})
                    );
                }
            }
        }
        if let Some(layout) = &self.scene.service {
            state.gpu.set_service_lights(layout.frame(
                self.index,
                self.service_link.stage(service_now),
                service::LightLook {
                    bloom: !self.options.service_no_bloom,
                    studio_detail: self.studio_detail,
                    studio_focus: self.studio_focus,
                    practicals: !self.options.practical_flat,
                    storm_art: !self.options.storm_art_flat
                        && !self.options.practical_flat
                        && !self.options.art_plain
                        && self.night_active
                        && self.options.cup_shot.is_none()
                        && self.options.corner_shot.is_none(),
                },
            ));
            if let Some(walk) = &state.walk
                && let Some(cue) = self.service_link.arrival(
                    layout,
                    self.index,
                    self.room
                        .as_ref()
                        .is_some_and(|r| r.inside(walk.position())),
                    walk,
                    service_now,
                )
            {
                if let Some(sound) = &mut state.sound {
                    sound.service(cue);
                }
                eprintln!("Nieves: el refugio recibe la señal del relé");
            }
        } else if self.options.service_no_bloom {
            let mut bypass = [[0.0; 4]; service::GUIDES + 1];
            bypass[0][1] = 1.0;
            state.gpu.set_service_lights(bypass);
        }
        if let Some(rock) = &mut self.fab_rock {
            rock.frame(&mut state.gpu, self.index, Instant::now())?;
        }
        if self.night_active {
            let elapsed = self
                .solar_frame
                .replace(frame_start)
                .map_or(0.0, |old| {
                    frame_start.saturating_duration_since(old).as_secs_f64()
                })
                .min(0.15);
            self.solar_elapsed += elapsed;
            let hour = self
                .options
                .solar_hour
                .unwrap_or(if self.options.night_shot { 22.2 } else { 17.55 })
                + if self.options.night_cycle && !self.options.night_shot {
                    24.0 * (self.solar_elapsed / f64::from(self.options.day_length)) as f32
                } else {
                    0.0
                };
            let (cloud, storm, travel) = self.last_weather.map_or((0.10, 0.0, 0.0), |w| {
                (w.cloud_cover, w.snowfall, w.wind_travel_m)
            });
            let light = night::Light::sample(hour, cloud, storm);
            let weight = self
                .room
                .as_ref()
                .zip(state.walk.as_ref())
                .filter(|_| self.index == 0)
                .map_or(0.0, |(r, w)| {
                    let powered = self.studio_focus
                        && self.service_link.stage(service_now) == plusd_game::SignalStage::Online;
                    r.adaptation_weight(w.view().0, powered)
                });
            let target_ev = light.target_ev(weight);
            let ev = if self.options.practical_shot.is_some() {
                -0.32
            } else if self.options.focus_shot.is_some() {
                -0.36
            } else if self.options.corner_shot.is_some() {
                target_ev
            } else {
                self.eye_response.update(frame_start, target_ev)
            };
            let travel = if self.options.weather_at.is_some() {
                travel
            } else {
                self.last_weather
                    .map_or(self.solar_elapsed as f32 * 0.42, |w| w.wind_travel_m)
            };
            state.gpu.set_daylight(light.packed(ev));
            state.gpu.set_winter_night(light.packet(
                self.valley_floor[self.index],
                storm,
                travel,
                night::Look {
                    fog: !self.options.night_fog_off,
                    pools: !self.options.night_legacy_lights,
                    art: !self.options.art_plain,
                    mask: self.options.art_mask && self.options.art_shot,
                },
            ));
            self.night_report = Some((light.hour, light.night, ev, storm));
        }
        self.present_frame(window, state, frame_start)
    }
}
