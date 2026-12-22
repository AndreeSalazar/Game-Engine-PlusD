//! Submit/present the prepared frame and collect capture/benchmark results.
use super::*;

impl AppState {
    pub(super) fn present_frame(
        &mut self,
        window: &Window,
        state: &mut Runtime,
        frame_start: Instant,
    ) -> Result<(), AnyError> {
        window.pre_present_notify();
        let capture_ready = self.options.capture.is_some()
            && self.frames >= self.seam_capture_frame
            && self
                .service_replay
                .as_ref()
                .is_none_or(service::Replay::ready)
            && (!self.options.deep_snow_roundtrip || self.seam_validated)
            && (!self.options.refuge_interior_check
                || self
                    .room_ready_frame
                    .is_some_and(|ready_frame| self.frames >= ready_frame))
            && self
                .shadow_sweep
                .as_ref()
                .is_none_or(|sweep| sweep.capture(self.frames));
        let cycle_ready = self.options.window_cycle.is_some()
            && self.index == 0
            && self
                .service_replay
                .as_ref()
                .is_some_and(service::Replay::ready);
        match state.draw(capture_ready || cycle_ready) {
            Ok(Some(rgba)) if cycle_ready => {
                if !state.gpu.has_local_spot_shadow() {
                    return Err("Nieves local shadow lost during window cycle".into());
                }
                let [w, h] = state.gpu.extent();
                let dir = self.options.window_cycle.as_ref().expect("cycle directory");
                let path = dir.join(format!("frame-{:06}-{w}x{h}.png", self.frames));
                let file = std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(path)?;
                use image::ImageEncoder;
                let mut writer = std::io::BufWriter::new(file);
                image::codecs::png::PngEncoder::new(&mut writer).write_image(
                    &rgba,
                    w,
                    h,
                    image::ExtendedColorType::Rgba8,
                )?;
                std::io::Write::flush(&mut writer)?;
                self.frames = self.frames.saturating_add(1);
                eprintln!("Nieves cycle presented {w}x{h} spot=active");
                if !self.cycle_rebuilt {
                    state.gpu.recover_out_of_date([w, h])?;
                    self.cycle_rebuilt = true;
                    eprintln!("Nieves cycle injected rebuild {w}x{h}");
                    window.request_redraw();
                }
                // Stop the continuous redraw once the porch is ready. The
                // next size event requests a real frame; Blender keeps GPU time.
                return Ok(());
            }
            Ok(Some(rgba))
                if self
                    .shadow_sweep
                    .as_ref()
                    .is_some_and(|sweep| !sweep.finished(self.frames)) =>
            {
                let sweep = self.shadow_sweep.as_ref().expect("sweep capture");
                sweep.write(self.frames, state.gpu.extent(), &rgba)?;
            }
            Ok(Some(rgba)) => {
                if let Some(sweep) = &self.shadow_sweep {
                    println!("{}", sweep.report(self.frames));
                }
                if let Some(replay) = &self.service_replay {
                    println!(
                        "{}",
                        replay.report(&self.service_link, self.frames, self.index)?
                    );
                }
                if let Some(view) = self.options.practical_shot {
                    println!(
                        "{}",
                        json!({"type":"nieves_practical","view":view.name(),
                        "shaped":!self.options.practical_flat,"storm_art":!self.options.storm_art_flat && !self.options.practical_flat && !self.options.art_plain,"sector":self.index})
                    );
                }
                if let Some((view, local_room)) = self.options.focus_shot.zip(self.room.as_ref()) {
                    println!(
                        "{}",
                        json!({"type":"nieves_focus","view":view.name(),
                        "inside":state.walk.as_ref().is_some_and(|w| local_room.inside(w.position())),
                        "directed":self.studio_focus,"farol":local_room.lamp_gain()})
                    );
                }
                if let Some((shot, local_room)) = self.options.corner_shot.zip(self.room.as_ref()) {
                    println!(
                        "{}",
                        json!({"type":"nieves_corner","offset_m":local_room.case_offset(),
                        "farol":local_room.lamp_gain(),"side":shot.side,"case_shadow":shot.shadow})
                    );
                }
                if let Some((shot, local_room)) =
                    self.options.cup_shot.as_ref().zip(self.room.as_ref())
                {
                    println!(
                        "{}",
                        json!({"type":"nieves_cup","moved":shot.moved(),
                        "side":shot.side(),"area_shadow":shot.shadows(),"offset_m":local_room.cup_shift()})
                    );
                }
                if let Some((hour, night, ev, storm)) = self.night_report {
                    let opening = self
                        .room
                        .as_ref()
                        .zip(state.walk.as_ref())
                        .map_or(0.0, |(r, w)| r.draft(w.view().0).opening);
                    println!(
                        "{}",
                        json!({"type":"nieves_night","hour":hour,"night":night,
                        "eye_ev":ev,"storm":storm,"door_open":opening>0.5,
                        "valley_fog":!self.options.night_fog_off,"bloom":!self.options.service_no_bloom,
                        "practical_pools":!self.options.night_legacy_lights,"color_script":!self.options.art_plain,
                        "snow_mask":self.options.art_mask && self.options.art_shot,"studio_detail":!self.options.studio_legacy && !self.options.art_plain,
                        "studio_walk":self.options.art_studio && self.options.studio_walk,
                        "studio_walk_displacement_m":self.studio_walk_displacement})
                    );
                }
                if let Some(detail) = &self.bank_detail {
                    println!("{}", detail.stats());
                }
                if self.options.eyes_stats {
                    print_eyes(&state.gpu)?;
                }
                if self.options.deep_snow {
                    println!(
                        "{}",
                        json!({"type":"nieves_snow_detail","lod":self.snow_detail.stats()})
                    );
                }
                if self.options.collapse_demo
                    && let Some(cue) = self.rubble_cue
                {
                    println!(
                        "{}",
                        json!({"type":"nieves_rubble_snow_impact",
                        "aligned":cue.snow_cover.is_some(),"base_origin":cue.origin,
                        "sample":cue.snow_cover,"seconds":cue.seconds})
                    );
                }
                let path = self.options.capture.as_ref().expect("capture path");
                let file = std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(path)?;
                let [w, h] = state.gpu.extent();
                use image::ImageEncoder;
                let mut writer = std::io::BufWriter::new(file);
                image::codecs::png::PngEncoder::new(&mut writer).write_image(
                    &rgba,
                    w,
                    h,
                    image::ExtendedColorType::Rgba8,
                )?;
                std::io::Write::flush(&mut writer)?;
                // A queued Win32 redraw may arrive before request_exit is handled.
                self.capture_written = true;
                eprintln!("Nieves captured {w}x{h}: {}", path.display());
                window.request_exit();
                return Ok(());
            }
            Ok(None) => {}
            Err(plusd_vulkan::Error::OutOfDate) => {
                state.gpu.recover_out_of_date(window.drawable_size())?;
                window.request_redraw();
                return Ok(());
            }
            Err(err) => return Err(err.into()),
        }
        if let Some(replay) = &mut self.service_replay {
            replay.sample(
                frame_start,
                Instant::now(),
                state.gpu.take_gpu_detailed_timing_sample(),
            );
        }
        self.frames = self.frames.saturating_add(1);
        if self.options.deep_snow && self.options.walk_check {
            self.snow_detail.presented();
        }
        if self.options.fracture_restore_check && self.options.capture.is_none() {
            window.request_exit();
            return Ok(());
        }
        let now = Instant::now();
        if self.options.beam_check || self.options.solid_check {
            if let Some(old) = self.beam_clock.replace(now)
                && self.frames > 20
            {
                self.beam_gaps.push((now - old).as_secs_f64() * 1000.0);
            }
            if self.frames >= 300 {
                self.beam_gaps.sort_unstable_by(f64::total_cmp);
                let p95 = self
                    .beam_gaps
                    .get((self.beam_gaps.len() * 95).div_ceil(100).saturating_sub(1));
                println!(
                    "{}",
                    json!({"type":if self.options.solid_check{"nieves_solid_check"}else{"nieves_beam_check"},
                    "frames":self.frames,"resolution":self.ready_size,"p95_ms":p95,"worst_ms":self.beam_gaps.last(),
                    "result":self.solid.as_ref().map(solid_lab::Lab::data)
                        .unwrap_or_else(||self.beam.as_ref().expect("beam check fixture").data())})
                );
                window.request_exit();
                return Ok(());
            }
        }
        let arrived = self.arrival.take();
        if self.options.deep_snow_roundtrip && self.pending.is_none() {
            if self.seam_phase == 0 && self.frames >= 32 {
                self.pending = Some(enqueue(&self.requests, self.loaded, state.eyes, 1, now)?);
                self.seam_phase = 1;
            } else if self.seam_phase == 1 && self.index == 1 && arrived.is_some() {
                self.pending = Some(enqueue(&self.requests, self.loaded, state.eyes, 0, now)?);
                self.seam_phase = 2;
            }
        }
        if let Some(local_run) = &mut self.run {
            match local_run.frame(now, self.pending.is_some(), arrived.as_ref()) {
                Action::Draw => {}
                Action::Jump(target) => {
                    self.pending = Some(enqueue(
                        &self.requests,
                        self.loaded,
                        state.eyes,
                        target,
                        now,
                    )?);
                }
                Action::Finish => {
                    self.finished = true;
                    window.request_exit();
                    return Ok(());
                }
            }
        } else if let Some(item) = arrived {
            eprintln!(
                "Nieves ash: {} presented in {:.2} ms",
                LABELS[item.index],
                ms(item.requested)
            );
        }
        if self.options.fracture_check {
            if let Some(last) = self.walk_last.replace(now) {
                let gap = (now - last).as_secs_f64() * 1000.0;
                self.walk_gaps.push(gap);
                if self.impact_benchmark_frames > 0 {
                    self.impact_frame_gaps.push(gap);
                }
            }
            if self.impact_benchmark_frames > 0 {
                self.impact_submit
                    .push(frame_start.elapsed().as_secs_f64() * 1000.0);
                self.impact_benchmark_frames -= 1;
            }
            if self.fracture_finished {
                if self.options.eyes_stats {
                    print_eyes(&state.gpu)?;
                }
                let check = self.fracture_check.as_ref().expect("fracture probe");
                let local_lab = self.lab.as_mut().expect("fracture lab");
                let (pieces, bonds, dynamic) = local_lab.counts();
                self.walk_gaps.sort_unstable_by(f64::total_cmp);
                let i = (self.walk_gaps.len() * 95).div_ceil(100).saturating_sub(1);
                println!(
                    "{}",
                    json!({"type":"nieves_fracture_check","generated":local_lab.generated,
                    "pieces":pieces,"bonds":bonds,"dynamic":dynamic,"broken_bonds":check.report.broken_bonds,
                    "blocked_m":check.blocked_at,"end_m":state.walk.as_ref().map(Walk::position),
                    "contacts":local_lab.contacts,"frames":self.frames,"p95_ms":self.walk_gaps.get(i),
                    "snow_load":self.options.snow_load,"forecast":self.forecast,"resolution":self.ready_size,
                    "push_m":check.push_m,"push_changed_bonds":false,
                    "imported_wall":self.options.fracture_wall,"mesh_cuts":local_lab.active_cut_count(),
                    "collapse_demo":self.options.collapse_demo,"snow_marks":local_lab.snow_mark_count(),
                    "sleeping":local_lab.rest_counts().0,"moving":local_lab.rest_counts().1,"convex_prisms":local_lab.prism_count(),"rubble_roles":local_lab.rubble_data(0),
                    "volumetric_fragments":local_lab.volume_count(),"peak_out_of_plane_deg":local_lab.out_of_plane_deg(),
                    "volume_cut":local_lab.last_cut,"volume_timing_ms":local_lab.volume_timing_ms,"structure_load":local_lab.support_data(),"structural_active_tick_max_ms":local_lab.support_tick_ms(),
                    "walk_route":if check.detour {"detour"}else{"breach"},
                    "rolled_deg":local_lab.rolled_deg(),"angular_contacts":local_lab.angular_contacts,"rubble_transfers":local_lab.transfers,
                    "worst_frame_ms":self.walk_gaps.last(),"impact_frame_ms":self.impact_frame_gaps.first(),
                    "impact_window_max_ms":self.impact_frame_gaps.iter().copied().reduce(f64::max),
                    "impact_cpu_submit_ms":self.impact_submit.first(),
                    "fracture_fx":check.report.cue.map(|c|format!("{:?}",c.debris))})
                );
                if self.options.fracture_proximity {
                    local_lab.verify_proximity_return(&mut state.gpu, &self.scene)?;
                }
                if let Some(path) = &self.options.fracture_save {
                    local_lab.save_ruins(path, &self.scene)?;
                }
                if self.options.rubble_roles {
                    local_lab.verify_role_wake()?;
                }
                if self.options.collapse_varied {
                    let walk = state.walk.as_ref().ok_or("missing rebuild check camera")?;
                    if !local_lab.set_reset(&mut state.gpu, &self.scene, walk)? {
                        return Err("verified walk did not leave room to rebuild".into());
                    }
                }
                window.request_exit();
                return Ok(());
            }
        }
        if self.options.walk_check {
            if let Some(last) = self.walk_last.replace(now) {
                self.walk_gaps.push((now - last).as_secs_f64() * 1000.0);
            }
            let goal = if self.options.tour_check {
                TOUR_REFUGE.len() + TOUR_TOWER.len()
            } else {
                REFUGE_ROUTE.len()
            };
            if self.checkpoint == goal {
                let walk = state.walk.as_ref().ok_or("missing Nieves walk camera")?;
                self.walk_gaps.sort_unstable_by(f64::total_cmp);
                let percentile = |p: usize| {
                    (self.walk_gaps.len() * p)
                        .div_ceil(100)
                        .checked_sub(1)
                        .map(|i| self.walk_gaps[i])
                };
                println!(
                    "{}",
                    json!({
                        "type":"nieves_walk_check","api":"vulkan-ash",
                        "route":if self.options.tour_check {"refuge_portal_tower"} else {"refuge_path"},
                        "look":if self.polished {"polished"} else {"original"},
                        "steps":state.tracks.as_ref().map(|t|t.steps),
                        "stored_prints":state.tracks.as_ref().map(|t|t.stored()),
                        "snow_lod":self.options.deep_snow.then(|| self.snow_detail.stats()),
                        "snow_boot_puffs":self.options.deep_snow.then_some(self.boot_puffs),
                        "snow_step_banks":self.snow_steps,
                        "weather":self.last_weather.map(|w| json!({
                            "seconds":w.seconds,"snowfall":w.snowfall,
                            "fresh_snow_mm":w.fresh_snow_mm,"wetness":w.wetness
                        })),
                        "sound":state.sound.as_ref().map(|s| {
                            let stats=s.stats();
                            json!({ "callbacks":stats.callbacks,"signal_frames":stats.signal_frames,
                                "completed_voices":stats.completed_voices,"dropped_voices":stats.dropped_voices,
                                "stream_errors":stats.stream_errors })
                        }),
                        "start_m":self.scene.spawn,"end_m":walk.position(),"checkpoints":self.checkpoint,
                        "frames_presented":self.frames,"resolution":self.ready_size,
                        "lamp_blockers":self.scene.light_blockers.len(),
                        "frame_gap_p95_ms":percentile(95),"frame_gap_p99_ms":percentile(99),
                        "frame_gap_max_ms":self.walk_gaps.last(),
                    })
                );
                window.request_exit();
                return Ok(());
            }
            if self.frames > if self.options.tour_check { 2200 } else { 720 } {
                return Err("Nieves walking check did not reach the refuge".into());
            }
        }
        if self.manual
            && self.options.capture.is_none()
            && !self.options.walk_check
            && !self.options.fracture_check
            && self.limit > 0
            && self.frames >= self.limit
        {
            eprintln!("Nieves ash: {} frames presented", self.frames);
            if let Some((hour, night, ev, storm)) = self.night_report {
                println!(
                    "{}",
                    json!({"type":"nieves_night_live",
                    "start_hour":self.options.solar_hour.unwrap_or(17.55),
                    "end_hour":hour,"night":night,"eye_ev":ev,"storm":storm,"frames":self.frames})
                );
            }
            window.request_exit();
            return Ok(());
        }
        window.request_redraw();
        Ok(())
    }
}
