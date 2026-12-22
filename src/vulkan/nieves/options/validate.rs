//! Cross-option validation and conversion to runtime configuration.
use super::*;

impl RawOptions {
    pub(super) fn finish(self, directory: PathBuf) -> Result<Options, AnyError> {
        let Self {
            cycles,
            resident,
            cache_ground,
            walk_check,
            tour_check,
            polished,
            mute,
            sound_check,
            capture,
            mut weather_demo,
            weather_dynamic,
            cloud_motion_off,
            sky_shot,
            ground_snow,
            spindrift_shot,
            snow_drifts,
            snow_drifts_shot,
            snow_banks,
            snow_banks_classic,
            snow_banks_shot,
            weather_at,
            snow_off,
            snow_contact_off,
            deep_snow,
            deep_snow_flat,
            deep_snow_shot,
            deep_snow_overhead,
            deep_snow_classic,
            deep_snow_seam,
            deep_snow_roundtrip,
            deep_snow_fixed,
            deep_snow_mixed,
            deep_snow_impact,
            snow_surface,
            burial_shot,
            burial_close,
            burial_clean,
            snow_foley_export,
            refuge_classic,
            refuge_wood_classic,
            refuge_interior,
            refuge_interior_start,
            refuge_interior_check,
            refuge_shot,
            refuge_no_window_light,
            capture_yaw,
            fracture_lab,
            solid_lab_enabled,
            solid_mode,
            solid_strain,
            solid_grid,
            solid_frame,
            solid_export,
            solid_check,
            solid_notch,
            solid_section,
            solid_heat,
            beam_mode,
            beam_frame,
            beam_check,
            beam_force,
            beam_spread,
            beam_at,
            beam_surface,
            beam_overlay,
            beam_notch,
            beam_dynamic,
            beam_pulse,
            fracture_wall,
            fracture_wall_baked,
            collapse_demo,
            mut collapse_varied,
            collapse_chaos,
            collapse_generation,
            collapse_wake,
            fracture_cells,
            fracture_volume,
            fracture_proximity,
            fracture_variation,
            rubble_roles,
            fracture_save,
            fracture_restore_check,
            fracture_restore_far,
            structural_mode,
            structural_stress,
            structural_pressure_pa,
            structural_control,
            structural_overlay,
            random_seed_selected,
            collapse_no_snow,
            fracture_material,
            fracture_no_live_cut,
            fracture_seed,
            fracture_hit,
            fracture_power,
            fracture_check,
            mut fracture_preview,
            fracture_frame,
            fracture_fx,
            fracture_boxes,
            fracture_flat,
            forecast,
            snow_load,
            wind_scale,
            eyes_off,
            eyes_stats,
            torch,
            per_pixel,
            pbr_props,
            fab_local,
            fab_contact_classic,
            snow_mold,
            snow_mold_islands,
            snow_mold_seed,
            snow_mold_shot,
            snow_step_classic,
            snow_step_shot,
            snow_step_audio,
            refuge_finish,
            refuge_finish_shot,
            refuge_draft_shot,
            refuge_wet_shot,
            refuge_lamp_shot,
            refuge_map_shot,
            service_shot,
            service_wav,
            service_no_bloom,
            studio_legacy,
            studio_walk,
            cup_shot,
            corner_shot,
            focus_shot,
            focus_flat,
            practical_flat,
            storm_art_flat,
            practical_shot,
            night_cycle,
            solar_hour,
            day_length,
            night_shot,
            night_door_closed,
            night_fog_off,
            night_legacy_lights,
            art_shot,
            art_plain,
            art_mask,
            art_close,
            art_studio,
            service_off,
            refuge_door_wav,
            fab_contact_shot,
            fab_fracture,
            fab_fracture_shot,
        } = self;
        if refuge_interior
            && (!polished
                || !pbr_props
                || !per_pixel
                || refuge_classic
                || cycles.is_some()
                || solid_lab_enabled
                || beam_mode
                || fracture_lab
                || walk_check)
        {
            return Err("--refuge-interior needs the polished PBR walking scene".into());
        }
        if refuge_interior_check
            && (capture.is_none()
                || sky_shot
                || refuge_shot
                || deep_snow_shot
                || burial_shot.is_some()
                || snow_banks_shot.is_some()
                || snow_drifts_shot.is_some()
                || spindrift_shot.is_some())
        {
            return Err("--refuge-interior-check needs a dedicated --capture".into());
        }
        if walk_check && cycles.is_some() {
            return Err("--walk-check is separate from --cycles".into());
        }
        if sound_check && (!walk_check || mute || !polished) {
            return Err("--sound-check requires a polished guided walk with sound enabled".into());
        }
        if capture.is_some() && (walk_check || cycles.is_some()) {
            return Err("--capture is a separate static camera run".into());
        }
        if snow_banks && (!polished || !per_pixel || cycles.is_some()) {
            return Err("--snow-banks needs the polished PBR scene".into());
        }
        if snow_banks_shot.is_some()
            && (capture.is_none()
                || !polished
                || !per_pixel
                || spindrift_shot.is_some()
                || sky_shot
                || refuge_shot
                || deep_snow_shot
                || snow_drifts_shot.is_some()
                || burial_shot.is_some()
                || solid_lab_enabled
                || beam_mode
                || fracture_lab)
        {
            return Err("--snow-banks-shot needs a dedicated outdoor capture".into());
        }
        if snow_drifts && (!polished || !per_pixel || cycles.is_some()) {
            return Err("--snow-drifts needs the polished PBR scene".into());
        }
        if snow_drifts_shot.is_some()
            && (capture.is_none()
                || !polished
                || !per_pixel
                || spindrift_shot.is_some()
                || sky_shot
                || refuge_shot
                || deep_snow_shot
                || burial_shot.is_some()
                || solid_lab_enabled
                || beam_mode
                || fracture_lab)
        {
            return Err("--snow-drifts-shot needs a dedicated outdoor capture".into());
        }
        if spindrift_shot.is_some()
            && (capture.is_none()
                || sky_shot
                || refuge_shot
                || deep_snow_shot
                || burial_shot.is_some()
                || solid_lab_enabled
                || beam_mode
                || fracture_lab)
        {
            return Err("--spindrift-shot needs a dedicated outdoor capture".into());
        }
        if sky_shot
            && (capture.is_none()
                || deep_snow_shot
                || burial_shot.is_some()
                || refuge_shot
                || fracture_lab
                || solid_lab_enabled
                || beam_mode)
        {
            return Err("--sky-shot needs a separate outdoor capture".into());
        }
        if weather_dynamic && weather_at.is_none() {
            weather_demo = true;
        }
        if !weather_dynamic
            && (cloud_motion_off || weather_at.is_some_and(|n| n > plusd_game::WINTER_DEMO_SECONDS))
        {
            return Err("long snapshots and cloud controls require --weather-dynamic".into());
        }
        if (weather_demo || weather_at.is_some())
            && (!polished
                || !per_pixel
                || cycles.is_some()
                || (weather_demo && weather_at.is_some())
                || (weather_demo && capture.is_some()))
        {
            return Err("weather needs the polished PBR walk; capture with --weather-at and keep --cycles unchanged".into());
        }
        if deep_snow && (!polished || cycles.is_some())
            || deep_snow_shot
                && (capture.is_none() || fracture_lab || solid_lab_enabled || beam_mode)
        {
            return Err(
                "deep snow needs polished Nieves; the snow shot needs a plain walking capture"
                    .into(),
            );
        }
        if (burial_clean || burial_close.is_some()) && burial_shot.is_none()
            || burial_shot.is_some()
                && (capture.is_none()
                    || refuge_shot
                    || deep_snow_shot
                    || fracture_lab
                    || beam_mode
                    || solid_lab_enabled)
        {
            return Err("--snow-burial-shot needs its own outdoor capture".into());
        }
        if refuge_shot
            && (capture.is_none()
                || deep_snow_shot
                || fracture_lab
                || beam_mode
                || solid_lab_enabled)
        {
            return Err("--refuge-shot needs a dedicated outdoor capture".into());
        }
        if capture_yaw.is_some() && capture.is_none() {
            return Err("--capture-yaw requires --capture".into());
        }
        if !solid_lab_enabled
            && (solid_mode.is_some()
                || solid_strain.is_some()
                || solid_grid.is_some()
                || solid_frame.is_some()
                || solid_export.is_some()
                || solid_check
                || solid_notch
                || solid_section
                || solid_heat != solid_lab::Heat::Off)
        {
            return Err("solid options require --solid-lab".into());
        }
        if solid_lab_enabled
            && (beam_mode
                || fracture_lab
                || cycles.is_some()
                || walk_check
                || solid_frame.is_some() != capture.is_some()
                || (solid_export.is_some() && solid_frame.is_none())
                || (solid_check && capture.is_some()))
        {
            return Err(
                "solid lab is separate from beam and wall physics; captures require --solid-frame"
                    .into(),
            );
        }
        if !beam_mode
            && (beam_frame.is_some()
                || beam_check
                || beam_force.is_some()
                || beam_spread.is_some()
                || beam_at.is_some()
                || beam_surface.is_some()
                || beam_overlay
                || !beam_notch
                || beam_dynamic)
        {
            return Err("beam options require --beam-lab".into());
        }
        if beam_mode
            && (fracture_lab
                || cycles.is_some()
                || walk_check
                || beam_frame.is_some() != capture.is_some()
                || (beam_check && capture.is_some()))
        {
            return Err("beam lab is separate from fracture, tour and cycles; captures require --beam-frame".into());
        }
        if fracture_frame.is_some() {
            if fracture_preview.is_some() || capture.is_none() {
                return Err(
                    "--fracture-frame needs --capture and cannot mix with --fracture-preview"
                        .into(),
                );
            }
            fracture_preview = Some(FracturePreview::Impact);
        }
        if fracture_lab
            && (!polished
                || cycles.is_some()
                || walk_check
                || (capture.is_some() && fracture_preview.is_none() && !fracture_restore_check)
                || (fracture_preview.is_some() && (capture.is_none() || fracture_check)))
        {
            return Err("fracture lab is a separate polished walking route; use --fracture-preview with --capture".into());
        }
        if fracture_proximity
            && (structural_mode || fracture_preview.is_some() || fracture_wall_baked)
        {
            return Err("--fracture-proximity is a walking mode for the procedural 3D wall".into());
        }
        if fracture_check && capture.is_some() {
            return Err("fracture checking and capture are separate".into());
        }
        if (forecast.is_some() || snow_load > 1 || wind_scale != 1.0)
            && !weather_demo
            && weather_at.is_none()
        {
            return Err("--forecast and --snow-load require a weather mode".into());
        }
        if (eyes_off || eyes_stats || torch) && !fracture_lab {
            return Err("eye rule switches are for the fracture lab".into());
        }
        if collapse_varied && !collapse_demo {
            return Err("--collapse-varied needs --collapse-demo".into());
        }
        if fracture_variation.is_some() && !fracture_volume {
            return Err("--fracture-variation needs volumetric fracture".into());
        }
        if rubble_roles && !fracture_proximity {
            return Err("--rubble-roles requires --fracture-proximity".into());
        }
        if (fracture_save.is_some()
            && (!fracture_proximity
                || random_seed_selected
                || (collapse_varied && (!collapse_chaos || fracture_seed.is_none()))))
            || (fracture_restore_check && (fracture_save.is_none() || fracture_check))
            || (fracture_restore_far && !fracture_restore_check)
        {
            return Err("ruins save needs --fracture-proximity and a stable recipe; restore check is separate".into());
        }
        collapse_varied |= collapse_demo
            && fracture_save.is_none()
            && (random_seed_selected
                || fracture_seed.is_none() && capture.is_none() && !fracture_check);
        if fracture_volume && (!collapse_demo || fracture_no_live_cut || fracture_cells) {
            return Err(
                "--fracture-volume needs live collapse and is separate from the XY cell control"
                    .into(),
            );
        }
        if (structural_mode && !fracture_volume)
            || ((structural_stress.is_some()
                || structural_overlay
                || structural_pressure_pa.is_some())
                && !structural_mode)
            || (structural_pressure_pa.is_some() && fracture_check)
            || (structural_control && (!structural_mode || fracture_frame.is_none()))
        {
            return Err(
                "structural load needs --fracture-volume; control needs --fracture-frame".into(),
            );
        }
        if fracture_cells && (!collapse_demo || fracture_no_live_cut) {
            return Err("--fracture-cells needs --collapse-demo and live fracture".into());
        }
        if collapse_wake && (!collapse_demo || fracture_frame.is_none_or(|n| n < 60)) {
            return Err(
                "--collapse-wake is a diagnostic for collapse captures at frame 60 or later".into(),
            );
        }
        if collapse_generation.is_some()
            && (!collapse_varied || capture.is_none() && !(collapse_chaos && fracture_check))
        {
            return Err("--collapse-generation needs a varied collapse capture".into());
        }
        if (collapse_no_snow || fracture_material.is_some()) && !collapse_demo {
            return Err("material and new snow controls require --collapse-demo".into());
        }
        if collapse_demo && fracture_wall_baked {
            return Err(
                "--collapse-demo requires the generated wall, not the baked control".into(),
            );
        }
        if fracture_no_live_cut && (!fracture_wall || fracture_wall_baked) {
            return Err("--fracture-no-live-cut is for the generated wall".into());
        }
        if fracture_seed.is_some() && (!fracture_wall || fracture_wall_baked) {
            return Err("--fracture-seed is for the generated wall".into());
        }
        if fracture_hit.is_some()
            && (!fracture_wall
                || (fracture_preview.is_none() && !(fracture_check && structural_mode)))
        {
            return Err("--fracture-hit is for wall captures; in-game aim the camera".into());
        }
        if fracture_power.is_some() && (!fracture_wall || fracture_check) {
            return Err(
                "--fracture-power is for free play and captures, not the walking check".into(),
            );
        }
        if fracture_flat && !fracture_wall {
            return Err("--fracture-flat is only for the imported wall".into());
        }
        if fracture_wall && (eyes_stats || fracture_boxes) {
            return Err(
                "the imported wall uses its cooked triangles, not the workshop box route".into(),
            );
        }
        if eyes_stats && (eyes_off || (!fracture_check && capture.is_none())) {
            return Err(
                "--eyes-stats requires an enabled eye rule and a diagnostic capture or check"
                    .into(),
            );
        }
        Ok(Options {
            directory,
            window_cycle: None,
            eyes_off,
            eyes_stats,
            torch,
            solid: solid_lab_enabled.then_some(solid_lab::Config {
                mode: solid_mode.unwrap_or_default(),
                strain: solid_strain.unwrap_or(0.06),
                notched: solid_notch,
                grid: solid_grid.unwrap_or_default(),
                section: solid_section,
                heat: solid_heat,
            }),
            solid_frame,
            solid_export,
            solid_check,
            beam: beam_mode.then_some(beam_lab::Config {
                force_n: beam_force.unwrap_or(1800.),
                spread_n_m: beam_spread.unwrap_or(0.),
                at: beam_at.unwrap_or(1.),
                surface: beam_surface.unwrap_or_default(),
                overlay: beam_overlay,
                notch: beam_notch,
                dynamic: beam_dynamic,
                pulse: beam_pulse,
            }),
            beam_frame,
            beam_check,
            fracture_lab,
            fracture_wall,
            fracture_wall_baked,
            collapse_demo,
            collapse_varied,
            collapse_chaos,
            collapse_generation,
            collapse_wake,
            fracture_cells,
            fracture_volume,
            fracture_proximity,
            fracture_variation,
            rubble_roles,
            fracture_save,
            fracture_restore_check,
            fracture_restore_far,
            structural_load: structural_mode.then_some(structural_stress.unwrap_or(38_000.0)),
            structural_control,
            structural_reserve: structural_stress.is_none(),
            structural_pressure_pa,
            structural_overlay,
            collapse_no_snow,
            fracture_material,
            fracture_no_live_cut,
            fracture_seed,
            fracture_hit,
            fracture_power,
            fracture_check,
            fracture_preview,
            fracture_frame,
            fracture_fx,
            fracture_boxes,
            fracture_flat,
            forecast,
            snow_load,
            wind_scale,
            snow_off,
            snow_contact_off,
            deep_snow,
            deep_snow_flat,
            deep_snow_shot,
            deep_snow_overhead,
            deep_snow_classic,
            deep_snow_seam,
            deep_snow_roundtrip,
            deep_snow_fixed,
            deep_snow_mixed,
            deep_snow_impact,
            snow_surface,
            burial_shot,
            burial_close,
            burial_clean,
            snow_foley_export,
            refuge_classic,
            refuge_wood_classic,
            refuge_interior,
            refuge_interior_start,
            refuge_interior_check,
            refuge_shot,
            refuge_no_window_light,
            capture_yaw,
            weather_demo,
            weather_dynamic,
            cloud_motion_off,
            sky_shot,
            ground_snow,
            spindrift_shot,
            snow_drifts,
            snow_drifts_shot,
            snow_banks,
            snow_banks_classic,
            snow_banks_shot,
            weather_at,
            walk_check,
            capture,
            tour_check,
            polished,
            mute,
            sound_check,
            cycles,
            per_pixel,
            pbr_props,
            fab_local,
            fab_contact_classic,
            snow_mold,
            snow_mold_islands,
            snow_mold_seed,
            snow_mold_shot,
            snow_step_classic,
            snow_step_shot,
            snow_step_audio,
            refuge_finish,
            refuge_finish_shot,
            refuge_draft_shot,
            refuge_wet_shot,
            refuge_lamp_shot,
            refuge_map_shot,
            service_shot,
            service_wav,
            service_no_bloom,
            studio_legacy,
            studio_walk,
            cup_shot,
            corner_shot,
            focus_shot,
            focus_flat,
            practical_flat,
            storm_art_flat,
            practical_shot,
            night_cycle,
            solar_hour,
            day_length,
            night_shot,
            night_door_closed,
            night_fog_off,
            night_legacy_lights,
            art_shot,
            art_plain,
            art_mask,
            art_close,
            art_studio,
            service_off,
            refuge_door_wav,
            fab_contact_shot,
            fab_fracture,
            fab_fracture_shot,
            resident,
            cache_ground,
        })
    }
}
