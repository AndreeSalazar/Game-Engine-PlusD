//! Persistent application state and event routing for the Nieves window.
use super::*;

mod input;
mod present;
mod ready;
mod redraw;
mod shadow_sweep;
pub(super) use shadow_sweep::ShadowSweep;

pub(super) struct AppState {
    pub(super) options: Options,
    pub(super) manual: bool,
    pub(super) polished: bool,
    pub(super) finish: u8,
    pub(super) scene: Arc<Scene>,
    pub(super) service_clock: Instant,
    pub(super) service_link: service::Link,
    pub(super) service_replay: Option<service::Replay>,
    pub(super) shadow_sweep: Option<ShadowSweep>,
    pub(super) night_active: bool,
    pub(super) studio_detail: bool,
    pub(super) studio_focus: bool,
    pub(super) solar_elapsed: f64,
    pub(super) studio_walk_start: Option<[f32; 2]>,
    pub(super) studio_walk_displacement: f32,
    pub(super) solar_frame: Option<Instant>,
    pub(super) eye_response: night::Eye,
    pub(super) valley_floor: [f32; 2],
    pub(super) night_report: Option<(f32, f32, f32, f32)>,
    pub(super) fab_rock: Option<fab_rock::Rock>,
    pub(super) prop_maps: Option<[Vec<u8>; 2]>,
    pub(super) surface_maps: Option<[Vec<u8>; 4]>,
    pub(super) room: Option<refuge_room::Room>,
    pub(super) boot_water: wet_trail::WetTrail,
    pub(super) wet_compare_time: Option<Instant>,
    pub(super) room_check_phase: u8,
    pub(super) room_ready_frame: Option<u32>,
    pub(super) worker_limit: usize,
    pub(super) position: [f64; 2],
    pub(super) first_ground: Option<Ground>,
    pub(super) preload: [Option<Props>; 2],
    pub(super) loaded: [bool; 2],
    pub(super) run: Option<Run>,
    pub(super) pending: Option<Pending>,
    pub(super) arrival: Option<Arrival>,
    pub(super) index: usize,
    pub(super) ready_size: Option<[u32; 2]>,
    pub(super) cycle_rebuilt: bool,
    pub(super) frames: u32,
    pub(super) capture_written: bool,
    pub(super) limit: u32,
    pub(super) finished: bool,
    pub(super) checkpoint: usize,
    pub(super) forecast: u32,
    pub(super) weather: plusd_game::WinterFront,
    pub(super) snow_contact: bool,
    pub(super) deep_relief: bool,
    pub(super) sole_polish: bool,
    pub(super) snow_policy: deep_snow::Policy,
    pub(super) snow_detail: deep_snow::Detail,
    pub(super) bank_detail: Option<snow_banks::Detail>,
    pub(super) snow_patch: deep_snow::Patch,
    pub(super) rubble_cue: Option<plusd_vulkan::FractureBurst>,
    pub(super) boot_puffs: [u32; 2],
    pub(super) snow_steps: [u32; 3],
    pub(super) boot_puff: Option<(plusd_vulkan::FractureBurst, Instant)>,
    pub(super) seam_time: Option<Instant>,
    pub(super) seam_packet: Option<([tracks::Mark; 16], [f32; 16])>,
    pub(super) seam_phase: u8,
    pub(super) seam_capture_frame: u32,
    pub(super) seam_validated: bool,
    pub(super) lab: Option<fracture_lab::Lab>,
    pub(super) beam: Option<beam_lab::Lab>,
    pub(super) solid: Option<solid_lab::Lab>,
    pub(super) beam_shot_ready: bool,
    pub(super) beam_clock: Option<Instant>,
    pub(super) beam_gaps: Vec<f64>,
    pub(super) torch: bool,
    pub(super) fracture_check: Option<fracture_lab::FractureCheck>,
    pub(super) fracture_finished: bool,
    pub(super) fracture_preview_ready: bool,
    pub(super) collision_view: Vec<walk::Obstacle>,
    pub(super) weather_start: Option<Instant>,
    pub(super) dynamic_clock: (Option<Instant>, f64),
    pub(super) last_weather: Option<plusd_game::WinterSample>,
    pub(super) portal_crossed: bool,
    pub(super) walk_last: Option<Instant>,
    pub(super) impact_submit: Vec<f64>,
    pub(super) impact_frame_gaps: Vec<f64>,
    pub(super) impact_benchmark_frames: u32,
    pub(super) walk_gaps: Vec<f64>,
    pub(super) requests: mpsc::SyncSender<Job>,
    pub(super) ready: mpsc::Receiver<Result<Ready, String>>,
}

impl AppState {
    pub(super) fn event(
        &mut self,
        runtime: &mut Option<Runtime>,
        window: &Window,
        event: Event,
    ) -> Result<(), AnyError> {
        match event {
            Event::Ready => self.on_ready(window, runtime)?,
            Event::RedrawRequested => self.on_redraw(window, runtime)?,
            Event::Key {
                key,
                pressed,
                repeat,
            } if self.manual
                && self.options.window_cycle.is_none()
                && !self.options.walk_check
                && !self.options.fracture_check
                && !self.options.fracture_restore_check
                && self.options.capture.is_none() =>
            {
                self.on_key(window, runtime, key, pressed, repeat)?
            }
            Event::PrimaryClick
                if self.manual
                    && self.options.window_cycle.is_none()
                    && !self.options.walk_check
                    && self.options.capture.is_none() =>
            {
                if let Err(err) = window.capture_cursor() {
                    eprintln!("Nieves ash cursor: {err}");
                }
            }
            Event::MouseMotion { delta }
                if self.manual
                    && self.options.window_cycle.is_none()
                    && !self.options.walk_check
                    && self.options.capture.is_none()
                    && window.cursor_captured()
                    && !self
                        .room
                        .as_ref()
                        .is_some_and(refuge_room::Room::reading_map) =>
            {
                if let Some(walk) = runtime.as_mut().and_then(|state| state.walk.as_mut()) {
                    walk.look_mouse(delta);
                }
            }
            Event::FocusLost => {
                if let Some(walk) = runtime.as_mut().and_then(|state| state.walk.as_mut()) {
                    walk.clear_input();
                }
            }
            Event::Resized | Event::ScaleFactorChanged => {
                if let Some(state) = runtime.as_mut() {
                    let size = window.drawable_size();
                    state.gpu.resize(size)?;
                    if self.options.window_cycle.is_some() {
                        eprintln!("Nieves cycle size {}x{}", size[0], size[1]);
                    }
                }
                window.request_redraw();
            }
            Event::CloseRequested => {
                if self.options.window_cycle.is_some() {
                    eprintln!("Nieves cycle close");
                }
                if !self.manual && !self.finished {
                    return Err("Nieves benchmark closed before completion".into());
                }
                if !self.options.fracture_check
                    && !self.options.fracture_restore_check
                    && let (Some(local_lab), Some(path)) = (&self.lab, &self.options.fracture_save)
                {
                    local_lab.save_ruins(path, &self.scene)?;
                }
                drop(runtime.take());
            }
            _ => {}
        }
        Ok(())
    }
}
