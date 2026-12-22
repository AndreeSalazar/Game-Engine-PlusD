//! Parse flags in the supplied order, preserving aliases and argument handling.
use super::*;

impl RawOptions {
    pub(super) fn read(
        &mut self,
        mut args: impl Iterator<Item = OsString>,
    ) -> Result<(), AnyError> {
        while let Some(flag) = args.next() {
            if flag == "--snow-step-classic" {
                self.snow_step_classic = true;
                continue;
            }
            if flag == "--night-cycle" {
                self.night_cycle = true;
                continue;
            }
            if flag == "--night-shot" {
                self.night_shot = true;
                self.refuge_interior = true;
                self.service_no_bloom = true;
                continue;
            }
            if matches!(
                flag.to_str(),
                Some("--art-shot" | "--art-studio-shot" | "--art-studio-bloom-shot")
            ) {
                self.art_studio = flag != "--art-shot";
                self.art_shot = true;
                self.night_shot = true;
                self.refuge_interior = true;
                self.service_no_bloom |= flag != "--art-studio-bloom-shot";
                continue;
            }
            if flag == "--art-close" {
                self.art_close = true;
                continue;
            }
            if flag == "--art-surface-mask" {
                self.art_mask = true;
                continue;
            }
            if flag == "--storm-art-flat" {
                self.storm_art_flat = true;
                continue;
            }
            if flag == "--practical-flat" {
                self.practical_flat = true;
                continue;
            }
            if flag == "--practical-shot" {
                self.practical_shot = Some(
                    match args.next().and_then(|s| s.into_string().ok()).as_deref() {
                        Some("approach") => refuge_room::PracticalView::Approach,
                        Some("porch") => refuge_room::PracticalView::Porch,
                        Some("beacon") => refuge_room::PracticalView::Beacon,
                        Some("floor") => refuge_room::PracticalView::Floor,
                        Some("floor-side") => refuge_room::PracticalView::FloorSide,
                        Some("relay") => refuge_room::PracticalView::Relay,
                        _ => {
                            return Err(
                                "--practical-shot expects approach|porch|beacon|floor|floor-side|relay"
                                    .into(),
                            );
                        }
                    },
                );
                self.art_studio = true;
                self.art_shot = true;
                self.night_shot = true;
                self.refuge_interior = true;
                self.service_no_bloom = true;
                continue;
            }
            if flag == "--focus-flat" {
                self.focus_flat = true;
                continue;
            }
            if flag == "--focus-shot" {
                self.focus_shot = Some(
                    match args.next().and_then(|s| s.into_string().ok()).as_deref() {
                        Some("entry") => refuge_room::FocusView::Entry,
                        Some("desk") => refuge_room::FocusView::Desk,
                        Some("return") => refuge_room::FocusView::Return,
                        _ => return Err("--focus-shot expects entry|desk|return".into()),
                    },
                );
                self.art_studio = true;
                self.art_shot = true;
                self.night_shot = true;
                self.refuge_interior = true;
                self.service_no_bloom = true;
                continue;
            }
            if flag == "--corner-shot" {
                self.corner_shot = Some(
                    args.next()
                        .and_then(|s| s.into_string().ok())
                        .as_deref()
                        .and_then(CornerShot::parse)
                        .ok_or(
                            "--corner-shot expects home|cyan|both|side, optionally suffixed -ref",
                        )?,
                );
                self.art_studio = true;
                self.art_shot = true;
                self.night_shot = true;
                self.refuge_interior = true;
                self.service_no_bloom = true;
                continue;
            }
            if flag == "--cup-shot" {
                self.cup_shot = Some(
                    match args.next().and_then(|s| s.into_string().ok()).as_deref() {
                        Some("home") => CupShot::Home,
                        Some("moved") => CupShot::Moved,
                        Some("control") => CupShot::Control,
                        Some("side") => CupShot::Side,
                        Some("side-control") => CupShot::SideControl,
                        Some("home-control") => CupShot::HomeControl,
                        _ => return Err(
                            "--cup-shot expects home|moved|control|side|side-control|home-control"
                                .into(),
                        ),
                    },
                );
                self.art_studio = true;
                self.art_shot = true;
                self.night_shot = true;
                self.refuge_interior = true;
                self.service_no_bloom = true;
                continue;
            }
            if flag == "--studio-walk" {
                self.studio_walk = true;
                continue;
            }
            if flag == "--studio-legacy" {
                self.studio_legacy = true;
                continue;
            }
            if flag == "--night-plain-art" {
                self.art_plain = true;
                continue;
            }
            if flag == "--night-legacy-lights" {
                self.night_legacy_lights = true;
                continue;
            }
            if flag == "--night-fog-off" {
                self.night_fog_off = true;
                continue;
            }
            if flag == "--night-door-closed" {
                self.night_door_closed = true;
                continue;
            }
            if flag == "--solar-hour" || flag == "--day-length" {
                let v: f32 = args
                    .next()
                    .and_then(|s| s.into_string().ok())
                    .and_then(|s| s.parse().ok())
                    .ok_or("expected a numeric solar hour or day length")?;
                if flag == "--solar-hour" && (0.0..24.0).contains(&v) {
                    self.solar_hour = Some(v);
                } else if flag == "--day-length" && (60.0..=3600.0).contains(&v) {
                    self.day_length = v;
                } else {
                    return Err(
                        "solar hour must be in [0,24) and day length in [60,3600] seconds".into(),
                    );
                }
                continue;
            }
            if flag == "--service-no-bloom" {
                self.service_no_bloom = true;
                continue;
            }
            if flag == "--service-off" {
                self.service_off = true;
                continue;
            }
            if flag == "--service-wav" {
                self.service_wav = Some(PathBuf::from(
                    args.next().ok_or("--service-wav requires a WAV path")?,
                ));
                continue;
            }
            if flag == "--service-shot" {
                self.service_shot = Some(match args.next().as_deref().and_then(|v| v.to_str()) {
                    Some("dark") => service::Shot::Dark,
                    Some("lit") => service::Shot::Lit,
                    Some("tower") => service::Shot::Tower,
                    Some("radio") => service::Shot::Radio,
                    _ => return Err("--service-shot requires dark, lit, tower or radio".into()),
                });
                self.refuge_interior = true;
                continue;
            }
            if flag == "--refuge-map-shot" {
                self.refuge_map_shot =
                    Some(match args.next().as_deref().and_then(|v| v.to_str()) {
                        Some("open") => true,
                        Some("closed") => false,
                        _ => return Err("--refuge-map-shot requires open or closed".into()),
                    });
                self.refuge_interior = true;
                continue;
            }
            if flag == "--refuge-lamp-shot" {
                self.refuge_lamp_shot =
                    Some(match args.next().as_deref().and_then(|v| v.to_str()) {
                        Some("on") => (true, false),
                        Some("off") => (false, false),
                        Some("side") => (true, true),
                        _ => return Err("--refuge-lamp-shot requires on, off or side".into()),
                    });
                self.refuge_interior = true;
                continue;
            }
            if flag == "--refuge-wet-shot" {
                self.refuge_wet_shot =
                    Some(match args.next().as_deref().and_then(|v| v.to_str()) {
                        Some("dry") => (true, 0),
                        Some("fresh") => (false, 0),
                        Some("thaw") => (false, 7),
                        Some("gone") => (false, 34),
                        _ => {
                            return Err(
                                "--refuge-wet-shot requires dry, fresh, thaw or gone".into()
                            );
                        }
                    });
                self.refuge_interior = true;
                continue;
            }
            if flag == "--refuge-door-wav" {
                self.refuge_door_wav = Some(PathBuf::from(
                    args.next()
                        .ok_or("--refuge-door-wav requires a new WAV path")?,
                ));
                continue;
            }
            if flag == "--refuge-draft-shot" {
                self.refuge_draft_shot =
                    Some(match args.next().as_deref().and_then(|v| v.to_str()) {
                        Some("closed") => 0,
                        Some("open") => 1,
                        Some("open-dry") => 2,
                        _ => {
                            return Err(
                                "--refuge-draft-shot requires closed, open or open-dry".into()
                            );
                        }
                    });
                self.refuge_interior = true;
                self.ground_snow = true;
                continue;
            }
            if flag == "--snow-step-audio" {
                self.snow_step_audio = Some(PathBuf::from(
                    args.next()
                        .ok_or("--snow-step-audio requires a new WAV path")?,
                ));
                self.snow_step_shot = true;
                self.deep_snow = true;
                self.fab_local = true;
                continue;
            }
            if flag == "--snow-step-shot" {
                self.snow_step_shot = true;
                self.deep_snow = true;
                self.fab_local = true;
                continue;
            }
            if flag == "--snow-mold-islands" {
                self.snow_mold_islands = true;
                continue;
            }
            if flag == "--snow-mold-off" {
                self.snow_mold = false;
                continue;
            }
            if flag == "--snow-mold-seed" {
                self.snow_mold_seed = Some(
                    args.next()
                        .and_then(|x| x.to_str().and_then(|s| s.parse::<u32>().ok()))
                        .ok_or("--snow-mold-seed requires an unsigned integer")?,
                );
                self.fab_local = true;
                continue;
            }
            if flag == "--snow-mold-shot" {
                self.snow_mold_shot = true;
                self.fab_local = true;
                continue;
            }
            if flag == "--refuge-finish" {
                self.refuge_finish = match args.next().as_deref().and_then(|v| v.to_str()) {
                    Some("baseline") => 0,
                    Some("detail") => 1,
                    Some("light") => 2,
                    Some("foliage") => 3,
                    Some("final") => 4,
                    _ => {
                        return Err(
                            "--refuge-finish needs baseline, detail, light, foliage or final"
                                .into(),
                        );
                    }
                };
                continue;
            }
            if flag == "--refuge-finish-shot" {
                self.refuge_finish_shot = true;
                continue;
            }
            if flag == "--fab-contact-shot" {
                let arg = args
                    .next()
                    .ok_or("--fab-contact-shot requires trail or entry")?;
                self.fab_contact_shot = Some(match arg.to_str() {
                    Some("trail") => false,
                    Some("entry") => true,
                    _ => return Err("--fab-contact-shot requires trail or entry".into()),
                });
                self.fab_local = true;
                continue;
            }
            if flag == "--fab-contact-classic" {
                self.fab_contact_classic = true;
                continue;
            }
            if flag == "--fab-fracture" {
                self.fab_fracture = true;
                self.fab_local = true;
                continue;
            }
            if flag == "--fab-fracture-shot" {
                let value = args
                    .next()
                    .ok_or("expected intact or a numeric Fab fracture seed")?;
                let value = value.to_str().ok_or("invalid Fab fracture shot")?;
                self.fab_fracture_shot = Some(if value == "intact" {
                    None
                } else {
                    Some(value.parse::<u32>()?)
                });
                self.fab_fracture = true;
                self.fab_local = true;
                continue;
            }
            if flag == "--fab-local" {
                self.fab_local = true;
                continue;
            }
            if flag == "--walk-check" || flag == "--tour-check" {
                self.walk_check = true;
                self.tour_check |= flag == "--tour-check";
                continue;
            }
            if flag == "--mute" {
                self.mute = true;
                continue;
            }
            if flag == "--sound-check" {
                self.sound_check = true;
                continue;
            }
            if flag == "--weather-demo" {
                self.weather_demo = true;
                continue;
            }
            if flag == "--solid-lab" {
                self.solid_lab_enabled = true;
                continue;
            }
            if flag == "--solid-check" {
                self.solid_check = true;
                continue;
            }
            if flag == "--solid-notch" {
                self.solid_notch = true;
                continue;
            }
            if flag == "--solid-cutaway" {
                self.solid_section = true;
                continue;
            }
            if flag == "--solid-stress" {
                self.solid_heat = solid_lab::Heat::Tension;
                continue;
            }
            if flag == "--solid-mises" {
                self.solid_heat = solid_lab::Heat::Mises;
                continue;
            }
            if flag == "--beam-lab" {
                self.beam_mode = true;
                continue;
            }
            if flag == "--beam-check" {
                self.beam_check = true;
                continue;
            }
            if flag == "--beam-stress" {
                self.beam_overlay = true;
                continue;
            }
            if flag == "--beam-dynamic" {
                self.beam_dynamic = true;
                continue;
            }
            if flag == "--beam-pulse" {
                self.beam_dynamic = true;
                self.beam_pulse = true;
                continue;
            }
            if flag == "--beam-uniform-material" {
                self.beam_notch = false;
                continue;
            }
            if flag == "--fracture-lab" || flag == "--fracture-check" {
                self.fracture_lab = true;
                self.fracture_check |= flag == "--fracture-check";
                continue;
            }
            if flag == "--collapse-demo" {
                self.collapse_demo = true;
                self.fracture_wall = true;
                self.fracture_lab = true;
                continue;
            }
            if flag == "--structural-load" {
                self.structural_mode = true;
                continue;
            }
            if flag == "--structural-overlay" {
                self.structural_overlay = true;
                continue;
            }
            if flag == "--structural-control" {
                self.structural_control = true;
                continue;
            }
            if matches!(
                flag.to_str(),
                Some(
                    "--deep-snow"
                        | "--deep-snow-flat"
                        | "--deep-snow-shot"
                        | "--deep-snow-overhead"
                        | "--deep-snow-classic"
                        | "--deep-snow-seam"
                        | "--deep-snow-roundtrip"
                        | "--deep-snow-fixed"
                        | "--deep-snow-mixed-seam"
                        | "--deep-snow-impact"
                        | "--deep-snow-impact-base"
                )
            ) {
                self.deep_snow = true;
                self.deep_snow_flat |= flag == "--deep-snow-flat";
                self.deep_snow_overhead |= flag == "--deep-snow-overhead";
                self.deep_snow_classic |= flag == "--deep-snow-classic";
                self.deep_snow_roundtrip |= flag == "--deep-snow-roundtrip";
                self.deep_snow_fixed |= flag == "--deep-snow-fixed";
                self.deep_snow_mixed |= flag == "--deep-snow-mixed-seam";
                if flag == "--deep-snow-impact" || flag == "--deep-snow-impact-base" {
                    self.deep_snow_impact = Some(flag == "--deep-snow-impact");
                }
                self.deep_snow_seam |= flag == "--deep-snow-seam"
                    || self.deep_snow_roundtrip
                    || self.deep_snow_mixed
                    || self.deep_snow_impact.is_some();
                self.deep_snow_shot |=
                    flag == "--deep-snow-shot" || self.deep_snow_overhead || self.deep_snow_seam;
                continue;
            }
            if flag == "--refuge-classic"
                || flag == "--refuge-shot"
                || flag == "--refuge-no-window-light"
            {
                self.refuge_classic |= flag == "--refuge-classic";
                self.refuge_shot |= flag == "--refuge-shot";
                self.refuge_no_window_light |= flag == "--refuge-no-window-light";
                continue;
            }
            if flag == "--snow-burial-clean" {
                self.burial_clean = true;
                continue;
            }
            if flag == "--snow-contact-off" {
                self.snow_contact_off = true;
                continue;
            }
            if flag == "--rubble-roles" {
                self.rubble_roles = true;
                continue;
            }
            if flag == "--fracture-restore-far" {
                self.fracture_restore_far = true;
                continue;
            }
            if flag == "--fracture-restore-check" {
                self.fracture_restore_check = true;
                continue;
            }
            if flag == "--fracture-proximity" {
                self.fracture_proximity = true;
                self.fracture_volume = true;
                self.collapse_demo = true;
                self.fracture_wall = true;
                self.fracture_lab = true;
                continue;
            }
            if flag == "--fracture-volume" {
                self.fracture_volume = true;
                continue;
            }
            if flag == "--fracture-cells" {
                self.fracture_cells = true;
                continue;
            }
            if flag == "--collapse-wake" {
                self.collapse_wake = true;
                continue;
            }
            if flag == "--collapse-chaos" {
                self.collapse_varied = true;
                self.collapse_chaos = true;
                continue;
            }
            if flag == "--collapse-varied" {
                self.collapse_varied = true;
                continue;
            }
            if flag == "--collapse-no-snow" {
                self.collapse_no_snow = true;
                continue;
            }
            if flag == "--fracture-wall" || flag == "--fracture-wall-baked" {
                self.fracture_lab = true;
                self.fracture_wall = true;
                self.fracture_wall_baked |= flag == "--fracture-wall-baked";
                continue;
            }
            if flag == "--eyes-off" {
                self.eyes_off = true;
                continue;
            }
            if flag == "--eyes-stats" {
                self.eyes_stats = true;
                continue;
            }
            if flag == "--torch" {
                self.torch = true;
                continue;
            }
            if flag == "--fracture-no-live-cut" {
                self.fracture_no_live_cut = true;
                continue;
            }
            if flag == "--fracture-flat" {
                self.fracture_flat = true;
                continue;
            }
            if flag == "--fracture-boxes" {
                self.fracture_boxes = true;
                continue;
            }
            if flag == "--no-fracture-fx" {
                self.fracture_fx = false;
                continue;
            }
            if flag == "--weather-dynamic" || flag == "--cloud-motion-off" {
                self.weather_dynamic |= flag == "--weather-dynamic";
                self.cloud_motion_off |= flag == "--cloud-motion-off";
                continue;
            }
            if flag == "--sky-shot" {
                self.sky_shot = true;
                continue;
            }
            if flag == "--ground-snow" || flag == "--ground-snow-off" {
                self.ground_snow = flag == "--ground-snow";
                continue;
            }
            if flag == "--refuge-interior"
                || flag == "--refuge-interior-start"
                || flag == "--refuge-interior-check"
            {
                self.refuge_interior = true;
                self.refuge_interior_check |= flag == "--refuge-interior-check";
                self.refuge_interior_start |= flag != "--refuge-interior";
                continue;
            }
            if flag == "--refuge-no-interior" {
                self.refuge_interior = false;
                self.refuge_interior_start = false;
                self.refuge_interior_check = false;
                continue;
            }
            if flag == "--refuge-wood-classic" {
                self.refuge_wood_classic = true;
                continue;
            }
            if flag == "--snow-banks-classic" {
                self.snow_banks_classic = true;
                continue;
            }
            if flag == "--snow-banks" || flag == "--snow-banks-off" {
                self.snow_banks = flag == "--snow-banks";
                continue;
            }
            if flag == "--snow-drifts" || flag == "--snow-drifts-off" {
                self.snow_drifts = flag == "--snow-drifts";
                continue;
            }
            if flag == "--snow-off" {
                self.snow_off = true;
                continue;
            }
            let value = args.next().ok_or("missing Nieves option value")?;
            match (flag.to_str(), value.to_str()) {
                (Some("--cycles"),Some(value)) if self.cycles.is_none() => {
                    self.cycles=Some(value.parse().ok().filter(|v|(1..=100).contains(v))
                        .ok_or("--cycles must be in 1..=100")?);
                }
                (Some("--assets"),Some("resident"))=>self.resident=true,
                (Some("--assets"),Some("streamed"))=>self.resident=false,
                (Some("--terrain"),Some("cache"))=>self.cache_ground=true,
                (Some("--terrain"),Some("rebuild"))=>self.cache_ground=false,
                (Some("--surface"),Some("pbr"))=>self.per_pixel=true,
                (Some("--surface"),Some("vertex"))=>self.per_pixel=false,
                (Some("--prop-material"),Some("pbr"))=>self.pbr_props=true,
                (Some("--prop-material"),Some("vertex"))=>self.pbr_props=false,
                (Some("--look"),Some("original"))=>self.polished=false,
                (Some("--look"),Some("polished"))=>self.polished=true,
                (Some("--capture"),Some(_)) if self.capture.is_none()=>self.capture=Some(PathBuf::from(value)),
                (Some("--solid-export"),Some(_)) if self.solid_export.is_none()=>self.solid_export=Some(PathBuf::from(value)),
                (Some("--solid-frame"),Some(value)) if self.solid_frame.is_none() => {
                    self.solid_frame=Some(value.parse::<u32>().ok().filter(|f|*f<=600).ok_or("--solid-frame needs 0..=600")?);
                }
                (Some("--fracture-variation"),Some(value)) if self.fracture_variation.is_none() => {
                    self.fracture_variation=Some(value.parse::<u32>().map_err(|_| "--fracture-variation needs an unsigned integer")?);
                }
                (Some("--fracture-save"),Some(value)) if self.fracture_save.is_none() => {
                    self.fracture_save=Some(PathBuf::from(value));
                }
                (Some("--solid-mesh"),Some(value)) if self.solid_grid.is_none() => {
                    use plusd_destruction::solid::Grid;
                    self.solid_grid=Some(match value{
                        "coarse"=>Grid::Coarse,"fine"=>Grid::Fine,"mirrored"=>Grid::Mirrored,
                        _=>return Err("--solid-mesh needs coarse, fine or mirrored".into()),
                    });
                }
                (Some("--solid-strain"),Some(value)) if self.solid_strain.is_none() => {
                    self.solid_strain=Some(value.parse::<f64>().ok().filter(|f|(0.0..=0.10).contains(f)).ok_or("--solid-strain needs 0.0..=0.10")?);
                }
                (Some("--solid-mode"),Some(value)) if self.solid_mode.is_none() => {
                    self.solid_mode=Some(match value{
                        "tension"=>solid_lab::Mode::Tension,
                        "compression"=>solid_lab::Mode::Compression,
                        "spin"=>solid_lab::Mode::Spin,
                        "rotated-tension"=>solid_lab::Mode::RotatedTension,
                        _=>return Err("--solid-mode needs tension, compression, spin or rotated-tension".into()),
                    });
                }
                (Some("--beam-frame"),Some(value)) if self.beam_frame.is_none() => {
                    self.beam_frame=Some(value.parse::<u32>().ok().filter(|f|*f<=600).ok_or("--beam-frame needs 0..=600")?);
                }
                (Some("--beam-force"),Some(value)) if self.beam_force.is_none() => {
                    self.beam_force=Some(value.parse::<f64>().ok().filter(|f|(0.0..=8000.0).contains(f)).ok_or("--beam-force needs 0..=8000 N")?);
                }
                (Some("--beam-spread"),Some(value)) if self.beam_spread.is_none() => {
                    self.beam_spread=Some(value.parse::<f64>().ok().filter(|f|(0.0..=2000.0).contains(f)).ok_or("--beam-spread needs 0..=2000 N/m")?);
                }
                (Some("--beam-point"),Some(value)) if self.beam_at.is_none() => {
                    self.beam_at=Some(value.parse::<f64>().ok().filter(|f|(0.1..=1.0).contains(f)).ok_or("--beam-point needs 0.1..=1.0 of the span")?);
                }
                (Some("--beam-material"),Some(value)) if self.beam_surface.is_none() => {
                    self.beam_surface=Some(match value{
                        "timber"=>beam_lab::Surface::Timber,
                        "stone"=>beam_lab::Surface::Stone,
                        "steel"=>beam_lab::Surface::Steel,
                        _=>return Err("--beam-material needs timber, stone or steel".into()),
                    });
                }
                (Some("--fracture-preview"),Some("intact"))=>{self.fracture_lab=true;self.fracture_preview=Some(FracturePreview::Intact);}
                (Some("--fracture-preview"),Some("broken"))=>{self.fracture_lab=true;self.fracture_preview=Some(FracturePreview::Broken);}
                (Some("--fracture-preview"),Some("impact"))=>{self.fracture_lab=true;self.fracture_preview=Some(FracturePreview::Impact);}
                (Some("--fracture-material"),Some(value)) if self.fracture_material.is_none() => {
                    use plusd_destruction::Material::*;
                    self.fracture_material=Some(match value{
                        "brick"=>Masonry,"stone"=>Stone,"wood"=>Timber,
                        _=>return Err("--fracture-material needs brick, stone or wood".into()),
                    });
                }
                (Some("--collapse-generation"),Some(value)) if self.collapse_generation.is_none() => {
                    self.collapse_generation=Some(value.parse().ok().filter(|n|(0..=999).contains(n))
                        .ok_or("--collapse-generation requires 0..=999")?);
                }
                (Some("--fracture-seed"),Some(value)) if self.fracture_seed.is_none() => {
                    self.fracture_seed=Some(if value=="random" {
                        self.random_seed_selected=true;
                        let seed=random_wall_seed()?;
                        eprintln!("Nieves fracture seed: {seed}");
                        seed
                    } else {
                        value.parse().map_err(|_|"--fracture-seed requires a u32 or random")?
                    });
                }
                (Some("--fracture-hit"),Some(value)) if self.fracture_hit.is_none() => {
                    use fracture_lab::HitPosition::*;
                    self.fracture_hit=Some(match value {
                        "left"=>Left,"center"=>Center,"right"=>Right,"high"=>High,
                        _=>return Err("--fracture-hit must be left, center, right or high".into()),
                    });
                }
                (Some("--fracture-power"),Some(value)) if self.fracture_power.is_none() => {
                    self.fracture_power=Some(value.parse().ok().filter(|v|(0.25..=8.0).contains(v))
                        .ok_or("--fracture-power requires 0.25..=8.0")?);
                }
                (Some("--structural-pressure"),Some(value)) if self.structural_pressure_pa.is_none() => {
                    self.structural_pressure_pa=Some(value.parse::<f64>().ok().filter(|x| (1.0..=100_000.0).contains(x)).ok_or("structural pressure must be 1..=100000 Pa")?);
                }
                (Some("--structural-stress"),Some(value)) if self.structural_stress.is_none() => {
                    self.structural_stress=Some(value.parse::<f64>().ok().filter(|x| (100.0..=1.0e7).contains(x)).ok_or("structural stress must be 100..=10000000 Pa")?);
                }
                (Some("--fracture-frame"),Some(value)) if self.fracture_frame.is_none() => {
                    self.fracture_lab=true;
                    self.fracture_frame=Some(value.parse::<u32>().ok().filter(|n|*n<=600)
                        .ok_or("--fracture-frame requires 0..=600 at 60 fps")?);
                }
                (Some("--forecast"),Some(value))=>self.forecast=Some(value.parse().ok().filter(|n|*n<=9999).ok_or("forecast must be in 0..=9999")?),
                (Some("--snow-load"),Some(value))=>self.snow_load=value.parse().ok().filter(|n|(1..=4).contains(n)).ok_or("snow-load must be in 1..=4")?,
                (Some("--wind-scale"),Some(value))=>self.wind_scale=value.parse().ok().filter(|n|(0.5..=3.0).contains(n)).ok_or("wind-scale must be in 0.5..=3")?,
                (Some("--snow-banks-shot"),Some(value))=>{
                    self.snow_banks_shot=Some(match value { "far"=>true,"near"=>false,
                        _=>return Err("--snow-banks-shot needs near or far".into()) });
                }
                (Some("--snow-drifts-shot"),Some(value))=>{
                    self.snow_drifts_shot=Some(match value { "refuge"=>true,"valley"=>false,
                        _=>return Err("--snow-drifts-shot needs refuge or valley".into()) });
                }
                (Some("--spindrift-shot"),Some(value))=>{
                    self.spindrift_shot=Some(match value { "sheltered"=>true,"open"=>false,
                        _=>return Err("--spindrift-shot needs sheltered or open".into()) });
                }
                (Some("--snow-burial-close"),Some(value))=>{
                    self.burial_close=Some(match value { "sheltered"=>0,"open"=>1,
                        _=>return Err("--snow-burial-close needs sheltered or open".into()) });
                }
                (Some("--snow-burial-shot"),Some(value))=>{
                    self.burial_shot=Some(value.parse().ok().filter(|v| *v <= plusd_game::WINTER_DEMO_SECONDS)
                        .ok_or("--snow-burial-shot needs elapsed demo seconds in 0..=64")?);
                    self.deep_snow=true;
                }
                (Some("--snow-surface"),Some(value))=>{
                    self.snow_surface=match value {
                        "auto"=>snow_surface::Mode::Auto, "powder"=>snow_surface::Mode::Powder,
                        "crust"=>snow_surface::Mode::Crust,_=>return Err("--snow-surface needs auto, powder or crust".into()),
                    };
                    self.deep_snow=true;
                }
                (Some("--snow-foley-export"),Some(value)) if self.snow_foley_export.is_none()=>{
                    self.snow_foley_export=Some(PathBuf::from(value));
                }
                (Some("--capture-yaw"),Some(value)) if self.capture_yaw.is_none()=>{
                    self.capture_yaw=Some(value.parse().ok().filter(|v|(-180.0..=180.0).contains(v))
                        .ok_or("--capture-yaw requires degrees in -180..=180")?);
                }
                (Some("--weather-at"),Some(value)) if self.weather_at.is_none()=>{
                    self.weather_at=Some(value.parse().ok().filter(|n|*n<=3600)
                        .ok_or("--weather-at requires whole seconds in 0..=3600")?);
                }
                _=>return Err("usage: plusd-vulkan --nieves <project> [--cycles 1..=100] [--assets resident|streamed] [--terrain cache|rebuild] [--surface pbr|vertex] [--prop-material pbr|vertex] [--fab-local] [--walk-check|--tour-check] [--look original|polished] [--mute|--sound-check] [--capture <png>] [--weather-demo|--weather-dynamic] [--weather-at <seconds>] [--cloud-motion-off] [--sky-shot] [--ground-snow|--ground-snow-off] [--spindrift-shot open|sheltered] [--snow-drifts|--snow-drifts-off] [--snow-drifts-shot refuge|valley] [--snow-banks|--snow-banks-off] [--snow-banks-classic] [--snow-banks-shot near|far] [--snow-off] [--snow-contact-off] [--deep-snow|--deep-snow-flat|--deep-snow-classic|--deep-snow-shot|--deep-snow-overhead|--deep-snow-seam|--deep-snow-roundtrip|--deep-snow-fixed|--deep-snow-mixed-seam|--deep-snow-impact|--deep-snow-impact-base] [--capture-yaw <deg>] [--refuge-classic|--refuge-wood-classic|--refuge-no-window-light] [--refuge-interior|--refuge-interior-start|--refuge-interior-check|--refuge-no-interior] [--refuge-shot] [--snow-surface auto|powder|crust] [--snow-burial-shot <0..64> [--snow-burial-close sheltered|open] [--snow-burial-clean]] [--snow-foley-export <wav>] [--solid-lab [--solid-mode tension|compression|spin|rotated-tension] [--solid-strain <fraction>] [--solid-mesh coarse|fine|mirrored] [--solid-notch] [--solid-cutaway] [--solid-stress|--solid-mises] [--solid-frame <0..600>|--solid-check] [--solid-export <json>]] [--beam-lab [--beam-force <N>] [--beam-spread <N/m>] [--beam-point <fraction>] [--beam-material timber|stone|steel] [--beam-uniform-material] [--beam-dynamic|--beam-pulse] [--beam-stress] [--beam-frame <0..600>|--beam-check]] [--fracture-lab|--fracture-check] [--fracture-wall|--fracture-wall-baked|--collapse-demo] [--fracture-material brick|stone|wood] [--collapse-no-snow] [--collapse-varied|--collapse-chaos] [--collapse-generation 0..=999] [--collapse-wake] [--fracture-cells|--fracture-volume] [--structural-load [--structural-stress <Pa>] [--structural-pressure <Pa>] [--structural-overlay] [--structural-control]] [--fracture-seed <u32|random>] [--fracture-no-live-cut] [--fracture-hit left|center|right|high] [--fracture-power 0.25..=8] [--fracture-preview intact|broken|impact|--fracture-frame 0..=600] [--no-fracture-fx] [--fracture-boxes|--fracture-flat] [--forecast 0..=9999] [--snow-load 1..=4] [--wind-scale 0.5..=3] [--eyes-off|--eyes-stats] [--torch]".into())
            }
        }
        Ok(())
    }
}
