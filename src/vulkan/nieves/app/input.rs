//! Interpret the player keyboard input.
use super::*;

impl AppState {
    pub(super) fn on_key(
        &mut self,
        window: &Window,
        runtime: &mut Option<Runtime>,
        key: Key,
        pressed: bool,
        repeat: bool,
    ) -> Result<(), AnyError> {
        if let Some(r) = &mut self.room
            && r.reading_map()
        {
            if pressed && !repeat && matches!(key, Key::F | Key::Escape) {
                r.close_map();
            }
            window.request_redraw();
            return Ok(());
        }
        if pressed
            && !repeat
            && matches!(key, Key::F7)
            && self.options.weather_demo
            && !self.options.weather_dynamic
        {
            if self.options.fracture_lab || self.forecast > 0 {
                self.forecast = 1 + self.forecast % 9999;
                eprintln!("Nieves weather forecast {}", self.forecast);
            }
            self.weather = plusd_game::WinterFront::forecast(self.scene.seed, self.forecast)
                .with_wind_scale(self.options.wind_scale);
            self.weather_start = Some(Instant::now());
        }
        if pressed && !repeat && self.polished && matches!(key, Key::F1) {
            self.snow_contact = !self.snow_contact;
            if let Some(state) = runtime.as_mut() {
                state.gpu.set_winter_contact_look(self.snow_contact);
            }
            println!(
                "{}",
                json!({"type":"nieves_snow_contact","enhanced":self.snow_contact})
            );
        }
        if pressed && !repeat && self.options.deep_snow && matches!(key, Key::F3) {
            self.sole_polish = !self.sole_polish;
            if let Some(state) = runtime.as_mut() {
                state.gpu.set_winter_sole_polish(self.sole_polish);
            }
            println!(
                "{}",
                json!({"type":"nieves_snow_sole","polished":self.sole_polish})
            );
        }
        if pressed && !repeat && self.options.deep_snow && matches!(key, Key::F2) {
            self.deep_relief = !self.deep_relief;
            if let Some(state) = runtime.as_mut() {
                state.gpu.set_winter_deep_relief(self.deep_relief);
            }
            println!(
                "{}",
                json!({"type":"nieves_deep_snow","geometry":self.deep_relief})
            );
        }
        if pressed && !repeat && self.options.fracture_lab && matches!(key, Key::F8) {
            self.torch = !self.torch;
        }
        if pressed && matches!(key, Key::Escape) {
            window.release_cursor();
        }
        if let Some(state) = runtime.as_mut() {
            if let Some(walk) = &mut state.walk {
                walk.key(key, pressed, repeat);
                if self.index == 0
                    && pressed
                    && !repeat
                    && let Some(rock) = &mut self.fab_rock
                {
                    match key {
                        Key::R => {
                            rock.hit(&self.scene, walk, &mut state.gpu, Instant::now(), None)?;
                        }
                        Key::B => rock.reset(&mut state.gpu)?,
                        _ => {}
                    }
                }
                if pressed && !repeat && matches!(key, Key::F) {
                    let inside = self
                        .room
                        .as_ref()
                        .is_some_and(|r| r.inside(walk.position()));
                    let cue = self.scene.service.as_ref().and_then(|layout| {
                        self.service_link.press(
                            layout,
                            self.index,
                            inside,
                            walk,
                            service::seconds(self.service_clock),
                        )
                    });
                    if let Some(cue) = cue {
                        if let Some(sound) = &mut state.sound {
                            sound.service(cue);
                        }
                        let label = match cue {
                            service::Cue::Start => {
                                "Relé arrancando. Las balizas marcarán el regreso."
                            }
                            service::Cue::RadioClear => "Radio: señal recibida.",
                            service::Cue::RadioStatic => "Radio: sin señal.",
                            service::Cue::RadioSearching => "Radio: buscando...",
                        };
                        eprintln!("Nieves: {label}");
                        window.set_title(&format!("PlusD | Nieves | {label} | E: cruzar"));
                    } else if self.index == 0
                        && let Some(local_room) = &mut self.room
                        && let Some(used) = local_room.interact(walk)
                    {
                        if used == refuge_room::Use::Map {
                            walk.clear_input();
                        }
                        println!("Nieves: {}.", used.name());
                    }
                }
                if pressed
                    && !repeat
                    && let Some(local_solid) = &mut self.solid
                {
                    if matches!(key, Key::R) {
                        local_solid.toggle();
                    } else if matches!(key, Key::F8) {
                        local_solid.section();
                    } else if matches!(key, Key::F9) {
                        local_solid.heat();
                    } else if matches!(key, Key::F10) {
                        println!("{}", local_solid.data());
                    } else if matches!(key, Key::B) {
                        local_solid.reset(&self.scene)?;
                    }
                }
                if pressed
                    && !repeat
                    && let Some(local_beam) = &mut self.beam
                {
                    if matches!(key, Key::R) {
                        local_beam.toggle_load();
                    } else if matches!(key, Key::F9) {
                        local_beam.toggle_overlay();
                    } else if matches!(key, Key::B) {
                        local_beam.reset(walk.position())?;
                    }
                }
                if pressed
                    && !repeat
                    && let Some(local_lab) = &mut self.lab
                {
                    if matches!(key, Key::F9)
                        && let Some(path) = &self.options.fracture_save
                    {
                        if let Err(e) = local_lab.save_ruins(path, &self.scene) {
                            eprintln!("Nieves could not save ruins: {e}");
                        }
                    } else if matches!(key, Key::F9) && self.options.structural_load.is_some() {
                        local_lab.support_overlay = !local_lab.support_overlay;
                    } else if matches!(key, Key::F10) && self.options.fracture_proximity {
                        if let Some(data) = local_lab.proximity_data(self.index) {
                            println!("{data}");
                        }
                        if let Some(data) = local_lab.rubble_data(self.index) {
                            println!("{data}");
                        }
                    } else if matches!(key, Key::P) {
                        if local_lab.push_view(walk) {
                            eprintln!("Nieves: objeto empujado, sin romper uniones");
                        }
                    } else if matches!(key, Key::R) {
                        let hit = local_lab.hit_view(&self.scene, walk);
                        if let Some(cut) = &local_lab.last_cut {
                            eprintln!("Nieves live mesh cut: {cut}");
                        }
                        if hit.detached > 0 || hit.broken_bonds > 0 || hit.chipped > 0 {
                            eprintln!(
                                "Nieves fracture: {} detached, {} bonds broken, {} chipped",
                                hit.detached, hit.broken_bonds, hit.chipped
                            );
                        }
                    } else if matches!(key, Key::B)
                        && local_lab.set_reset(&mut state.gpu, &self.scene, walk)?
                    {
                        eprintln!("Nieves fracture: shelter rebuilt");
                    }
                }
            }
            if pressed
                && !repeat
                && matches!(key, Key::E)
                && self.options.beam.is_none()
                && self.options.solid.is_none()
                && self.pending.is_none()
                && self.arrival.is_none()
            {
                self.pending = Some(enqueue(
                    &self.requests,
                    self.loaded,
                    state.eyes,
                    1 - self.index,
                    Instant::now(),
                )?);
            }
        }
        window.request_redraw();
        Ok(())
    }
}
