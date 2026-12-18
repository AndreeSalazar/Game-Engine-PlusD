//! Native Nieves app. CPU pages/GLBs are prepared off the presentation thread.
mod bench;
mod materials;
mod props_pbr;
mod scene;
mod walk;

use plusd_scene::View;
use plusd_vulkan::{Context, Present, TerrainView};
use plusd_window::{Event, Key, Window, WindowConfig};
use serde_json::json;
use std::{
    ffi::OsString,
    path::PathBuf,
    sync::{Arc, mpsc},
    thread,
    time::{Duration, Instant},
};

use crate::{
    atlas_workers::{self, PageWorkers},
    nieves_fixture::LABELS,
};
use bench::{Action, Run};
use scene::{AnyError, Ground, Props, Scene, ms};
use walk::Walk;

const REFUGE_ROUTE: [[f32; 2]; 3] = [[-1.2, 15.0], [-2.0, 7.0], [-9.2, 6.0]];

struct Options {
    directory: PathBuf,
    cycles: Option<u16>,
    per_pixel: bool,
    pbr_props: bool,
    fab_local: bool,
    resident: bool,
    cache_ground: bool,
    walk_check: bool,
}
impl Options {
    fn parse(mut args: impl Iterator<Item = OsString>) -> Result<Self, AnyError> {
        let directory = args
            .next()
            .ok_or("--nieves requires a project directory")?
            .into();
        let mut cycles = None;
        let mut resident = false;
        let mut cache_ground = true;
        let mut walk_check = false;
        let mut per_pixel = true;
        let mut pbr_props = true;
        let mut fab_local = false;
        while let Some(flag) = args.next() {
            if flag == "--fab-local" {
                fab_local = true;
                continue;
            }
            if flag == "--walk-check" {
                walk_check = true;
                continue;
            }
            let value = args.next().ok_or("missing Nieves option value")?;
            match (flag.to_str(), value.to_str()) {
                (Some("--cycles"),Some(value)) if cycles.is_none() => {
                    cycles=Some(value.parse().ok().filter(|v|(1..=100).contains(v))
                        .ok_or("--cycles must be in 1..=100")?);
                }
                (Some("--assets"),Some("resident"))=>resident=true,
                (Some("--assets"),Some("streamed"))=>resident=false,
                (Some("--terrain"),Some("cache"))=>cache_ground=true,
                (Some("--terrain"),Some("rebuild"))=>cache_ground=false,
                (Some("--surface"),Some("pbr"))=>per_pixel=true,
                (Some("--surface"),Some("vertex"))=>per_pixel=false,
                (Some("--prop-material"),Some("pbr"))=>pbr_props=true,
                (Some("--prop-material"),Some("vertex"))=>pbr_props=false,
                _=>return Err("usage: plusd-vulkan --nieves <project> [--cycles 1..=100] [--assets resident|streamed] [--terrain cache|rebuild] [--surface pbr|vertex] [--prop-material pbr|vertex] [--fab-local] [--walk-check]".into())
            }
        }
        if walk_check && cycles.is_some() {
            return Err("--walk-check is separate from --cycles".into());
        }
        Ok(Self {
            directory,
            walk_check,
            cycles,
            per_pixel,
            pbr_props,
            fab_local,
            resident,
            cache_ground,
        })
    }
}

struct Job {
    index: usize,
    props: bool,
    ground: bool,
}
struct Ready {
    ground: Option<Ground>,
    props: Option<Props>,
    payload_ms: f64,
}
struct Pending {
    index: usize,
    requested: Instant,
}

fn enqueue(
    sender: &mpsc::SyncSender<Job>,
    loaded: [bool; 2],
    eyes: [Option<[f32; 3]>; 2],
    index: usize,
    requested: Instant,
) -> Result<Pending, AnyError> {
    if !loaded[index] || eyes[index].is_none() {
        sender.try_send(Job {
            index,
            props: !loaded[index],
            ground: eyes[index].is_none(),
        })?;
    }
    Ok(Pending { index, requested })
}

struct Arrival {
    index: usize,
    requested: Instant,
    from: [f64; 2],
    target: [f64; 2],
    build_ms: f64,
    payload_ms: f64,
    terrain_submit_ms: f64,
    read_decode_ms: f64,
    assemble_ms: f64,
    model_submit_ms: f64,
    activation_ms: f64,
    pages: usize,
    workers: usize,
    models: usize,
}

#[cfg(test)]
impl Default for Arrival {
    fn default() -> Self {
        Self {
            index: 0,
            requested: Instant::now(),
            from: [0.0; 2],
            target: [0.0; 2],
            build_ms: 0.0,
            payload_ms: 0.0,
            terrain_submit_ms: 0.0,
            read_decode_ms: 0.0,
            assemble_ms: 0.0,
            model_submit_ms: 0.0,
            activation_ms: 0.0,
            pages: 0,
            workers: 0,
            models: 0,
        }
    }
}

struct Runtime {
    gpu: Present<Window>,
    eye: [f32; 3],
    walk: Option<Walk>,
    cache_ground: bool,
    eyes: [Option<[f32; 3]>; 2],
}
impl Runtime {
    fn draw(&mut self) -> Result<(), plusd_vulkan::Error> {
        let View {
            eye,
            right,
            up,
            forward,
        } = {
            let (eye, yaw, pitch) = self.walk.as_ref().map_or((self.eye, 0.0, 0.13), Walk::view);
            View::from_eye(eye, yaw, pitch)
        };
        self.gpu.draw_terrain(
            [0.31, 0.43, 0.62, 1.0],
            TerrainView {
                basis: [eye, right, up, forward],
                focal: 1.5,
                near: 0.1,
                far: 520.0,
            },
        )
    }

    fn load_props(
        &mut self,
        index: usize,
        props: Props,
    ) -> Result<(usize, f64, f64, f64), AnyError> {
        let start = Instant::now();
        self.gpu.prepare_static_props(
            index,
            &props.mesh.vertices,
            &props.mesh.indices,
            (!props.mesh.uvs.is_empty()).then_some(props.mesh.uvs.as_slice()),
        )?;
        Ok((
            props.models,
            props.read_decode_ms,
            props.assemble_ms,
            ms(start),
        ))
    }

    fn activate(
        &mut self,
        pending: Pending,
        result: Ready,
        from: [f64; 2],
        target: [f64; 2],
    ) -> Result<Arrival, AnyError> {
        let start = Instant::now();
        let index = pending.index;
        let (build_ms, pages, workers, terrain_submit_ms) = if let Some(ground) = result.ground {
            if self.cache_ground {
                self.gpu.prepare_static_ground(
                    index,
                    &ground.mesh.vertices,
                    &ground.mesh.indices,
                )?;
                self.eyes[index] = Some(ground.eye);
            } else {
                self.gpu
                    .replace_static_terrain(&ground.mesh.vertices, &ground.mesh.indices)?;
            }
            self.eye = ground.eye;
            (ground.build_ms, ground.pages, ground.workers, ms(start))
        } else {
            self.eye = self.eyes[index].ok_or("Nieves cached camera missing")?;
            (0.0, 0, 0, 0.0)
        };
        let (models, read_decode_ms, assemble_ms, model_submit_ms) = result
            .props
            .map(|data| self.load_props(index, data))
            .transpose()?
            .unwrap_or_default();
        self.gpu.select_static_props(index)?;
        if self.cache_ground {
            self.gpu.select_static_ground(index)?;
        }
        if self.walk.is_some() {
            let point = target.map(|v| v as f32);
            self.walk = Some(Walk::new(point, point, self.eye[1] - 7.5));
        }
        Ok(Arrival {
            index,
            requested: pending.requested,
            from,
            target,
            build_ms,
            payload_ms: result.payload_ms,
            terrain_submit_ms,
            read_decode_ms,
            assemble_ms,
            model_submit_ms,
            activation_ms: ms(start),
            pages,
            workers,
            models,
        })
    }
}

pub(crate) fn run(args: impl Iterator<Item = OsString>) -> Result<(), AnyError> {
    let options = Options::parse(args)?;
    let mut scene = Scene::load(
        &options.directory,
        options.per_pixel,
        options.pbr_props,
        options.fab_local,
    )?;
    let mut prop_maps = scene.prop_maps.take();
    let mut surface_maps = scene.surface_maps.take();
    let scene = Arc::new(scene);
    let worker_limit = atlas_workers::configured_count()?;
    let workers = PageWorkers::new(worker_limit)?;
    let manual = options.cycles.is_none();
    let mut position = if manual {
        scene.targets[0]
    } else {
        scene.midpoint
    };
    let mut first_ground = Some(scene.ground(position, &workers)?);
    let preload = if options.resident {
        [Some(scene.props(0)?), Some(scene.props(1)?)]
    } else if manual {
        [Some(scene.props(0)?), None]
    } else {
        [None, None]
    };
    let mut preload = preload;
    let mut loaded = preload.each_ref().map(Option::is_some);
    let mut run = options.cycles.map(Run::new);
    let (requests, inbox) = mpsc::sync_channel::<Job>(1);
    let (results, ready) = mpsc::sync_channel::<Result<Ready, String>>(1);
    let source = Arc::clone(&scene);
    thread::Builder::new()
        .name("plusd-nieves-ash".into())
        .spawn(move || {
            while let Ok(Job {
                index,
                props,
                ground,
            }) = inbox.recv()
            {
                let result = thread::scope(|scope| -> Result<Ready, AnyError> {
                    let prop_job = props
                        .then(|| scope.spawn(|| source.props(index).map_err(|e| e.to_string())));
                    let start = Instant::now();
                    let ground = ground
                        .then(|| source.ground(source.targets[index], &workers))
                        .transpose()?;
                    let payload_ms = ms(start);
                    let props = prop_job
                        .map(|task| task.join().map_err(|_| "Nieves prop worker stopped")?)
                        .transpose()?;
                    Ok(Ready {
                        ground,
                        props,
                        payload_ms,
                    })
                })
                .map_err(|err| err.to_string());
                if results.send(result).is_err() {
                    break;
                }
            }
        })?;
    let mut runtime = None;
    let mut pending: Option<Pending> = None;
    let mut arrival: Option<Arrival> = None;
    let mut index = 0;
    let mut ready_size = None;
    let mut frames = 0u32;
    let limit = std::env::var("PLUSD_VK_FRAMES")
        .ok()
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(0);
    let mut finished = false;
    let mut checkpoint = 0;
    let mut walk_last = None;
    let mut walk_gaps: Vec<f64> = Vec::new();
    plusd_window::run(
        WindowConfig {
            title: "PlusD | Nieves · Vulkan nativo",
            logical_size: scene.size,
        },
        |window, event| {
            match event {
                Event::Ready => {
                    if runtime.is_some() {
                        return Ok(());
                    }
                    let mut config = plusd_vulkan::validation_from_env();
                    config.presentation = true;
                    let context = Context::new(config)?;
                    let adapter = context.summary();
                    let mut gpu = Present::new(context, window.clone(), window.drawable_size())?;
                    let ground = first_ground.take().ok_or("missing Nieves start terrain")?;
                    let terrain_atlas = surface_maps.take();
                    let prop_atlas = prop_maps.take();
                    gpu.set_winter_scene(
                        &ground.mesh.vertices,
                        &ground.mesh.indices,
                        &scene.lights,
                        if manual { &scene.light_blockers } else { &[] },
                        terrain_atlas
                            .as_ref()
                            .map(|maps| maps.each_ref().map(Vec::as_slice)),
                        prop_atlas
                            .as_ref()
                            .map(|maps| maps.each_ref().map(Vec::as_slice)),
                    )?;
                    eprintln!(
                        "Nieves ash props: {} material tiles | {} local scans | atlas CPU {:.2} ms",
                        scene.prop_tiles, scene.local_props, scene.prop_preparation_ms
                    );
                    let mut eyes = [None; 2];
                    if manual && options.cache_ground {
                        gpu.remember_initial_static_ground(0)?;
                        eyes[0] = Some(ground.eye);
                    }
                    let walk = if manual {
                        Some(Walk::new(
                            scene.targets[0].map(|v| v as f32),
                            scene.spawn,
                            scene
                                .floor(scene.spawn)
                                .ok_or("invalid Nieves walking spawn")?,
                        ))
                    } else {
                        None
                    };
                    let mut state = Runtime {
                        gpu,
                        eye: ground.eye,
                        walk,
                        cache_ground: options.cache_ground,
                        eyes,
                    };
                    for (target, props) in preload.iter_mut().enumerate() {
                        if let Some(props) = props.take() {
                            let (models, read_decode, assemble, submit) =
                                state.load_props(target, props)?;
                            if !manual {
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
                    if manual {
                        state.gpu.select_static_props(0)?;
                    }
                    let size = state.gpu.extent();
                    eprintln!(
                        "Nieves ash: {adapter} | {}x{} | {} pages | {worker_limit} workers",
                        size[0], size[1], ground.pages
                    );
                    if let Some(run) = &run {
                        println!(
                            "{}",
                            json!({
                                "type":"nieves_config","level":"Nieves - Paso del Viento","mode":if options.resident {"resident"} else {"streamed"},
                                "api":"vulkan-ash","adapter":adapter,"resolution":size,"seed":scene.seed,
                                "cycles":run.cycles,"worker_limit":worker_limit,"targets_m":scene.targets,
                                "models_per_sector":scene.counts,"settle_frames_per_jump":20,
                                "terrain_selector":"cpu-distance-preview","materials":if options.per_pixel {"snow-rock-pbr"} else {"vertex-control"},"terrain_cache":options.cache_ground,
                                "prop_material":if options.pbr_props {"pbr"} else {"vertex-control"},
                                "prop_atlas_tiles":scene.prop_tiles,"fab_local_models":scene.local_props,
                                "prop_atlas_cpu_ms":scene.prop_preparation_ms
                            })
                        );
                    }
                    ready_size = Some(size);
                    runtime = Some(state);
                    if manual {
                        window.set_title(
                            "PlusD | Nieves - Refugio | WASD: caminar | clic: mirar | F6: altura | E: cruzar",
                        );
                    }
                    window.request_redraw();
                }
                Event::RedrawRequested => {
                    let Some(state) = runtime.as_mut() else {
                        return Ok(());
                    };
                    let size = window.drawable_size();
                    if !manual && ready_size != Some(size) {
                        return Err("Nieves benchmark interrupted: drawable size changed".into());
                    }
                    if size.contains(&0) {
                        if let Some(walk) = &mut state.walk {
                            walk.clear_input();
                        }
                        return Ok(());
                    }
                    if pending
                        .as_ref()
                        .is_some_and(|p| p.requested.elapsed() >= Duration::from_secs(30))
                    {
                        return Err("Nieves timed out waiting for prepared sector".into());
                    }
                    if pending.is_some() {
                        let prepared = if pending
                            .as_ref()
                            .is_some_and(|p| state.eyes[p.index].is_some() && loaded[p.index])
                        {
                            Ok(Ok(Ready {
                                ground: None,
                                props: None,
                                payload_ms: 0.0,
                            }))
                        } else {
                            ready.try_recv()
                        };
                        match prepared {
                            Ok(Ok(result)) => {
                                let request = pending.take().expect("pending checked");
                                index = request.index;
                                let target = scene.targets[index];
                                arrival = Some(state.activate(request, result, position, target)?);
                                position = target;
                                loaded[index] = true;
                                if manual {
                                    window.set_title(&format!(
                                        "PlusD | Nieves - {} | WASD: caminar | clic: mirar | F6: altura | E: cruzar",
                                        LABELS[index]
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
                    if let Some(walk) = &mut state.walk {
                        if options.walk_check {
                            if checkpoint < REFUGE_ROUTE.len()
                                && walk.guide(
                                    REFUGE_ROUTE[checkpoint],
                                    1.0 / 60.0,
                                    &scene.obstacles,
                                    |p| scene.floor(p),
                                )
                            {
                                checkpoint += 1;
                            }
                        } else {
                            walk.frame(Instant::now(), &scene.obstacles, |p| scene.floor(p));
                        }
                    }
                    window.pre_present_notify();
                    match state.draw() {
                        Ok(()) => {}
                        Err(plusd_vulkan::Error::OutOfDate) => {
                            state.gpu.recreate()?;
                            window.request_redraw();
                            return Ok(());
                        }
                        Err(err) => return Err(err.into()),
                    }
                    frames = frames.saturating_add(1);
                    let now = Instant::now();
                    let arrived = arrival.take();
                    if let Some(run) = &mut run {
                        match run.frame(now, pending.is_some(), arrived.as_ref()) {
                            Action::Draw => {}
                            Action::Jump(target) => {
                                pending =
                                    Some(enqueue(&requests, loaded, state.eyes, target, now)?);
                            }
                            Action::Finish => {
                                finished = true;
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
                    if options.walk_check {
                        if let Some(last) = walk_last.replace(now) {
                            walk_gaps.push((now - last).as_secs_f64() * 1000.0);
                        }
                        if checkpoint == REFUGE_ROUTE.len() {
                            let walk = state.walk.as_ref().ok_or("missing Nieves walk camera")?;
                            let rank = (walk_gaps.len() * 95).div_ceil(100);
                            walk_gaps.sort_unstable_by(f64::total_cmp);
                            println!(
                                "{}",
                                json!({
                                    "type":"nieves_walk_check","api":"vulkan-ash","route":"refuge_path",
                                    "start_m":scene.spawn,"end_m":walk.position(),"checkpoints":checkpoint,
                                    "frames_presented":frames,"resolution":ready_size,
                                    "lamp_blockers":scene.light_blockers.len(),
                                    "frame_gap_p95_ms":rank.checked_sub(1).map(|i|walk_gaps[i]),
                                })
                            );
                            window.request_exit();
                            return Ok(());
                        }
                        if frames > 720 {
                            return Err("Nieves walking check did not reach the refuge".into());
                        }
                    }
                    if manual && !options.walk_check && limit > 0 && frames >= limit {
                        eprintln!("Nieves ash: {frames} frames presented");
                        window.request_exit();
                        return Ok(());
                    }
                    window.request_redraw();
                }
                Event::Key {
                    key,
                    pressed,
                    repeat,
                } if manual && !options.walk_check => {
                    if pressed && matches!(key, Key::Escape) {
                        window.release_cursor();
                    }
                    if let Some(state) = &mut runtime {
                        if let Some(walk) = &mut state.walk {
                            walk.key(key, pressed, repeat);
                        }
                        if pressed
                            && !repeat
                            && matches!(key, Key::E)
                            && pending.is_none()
                            && arrival.is_none()
                        {
                            pending = Some(enqueue(
                                &requests,
                                loaded,
                                state.eyes,
                                1 - index,
                                Instant::now(),
                            )?);
                        }
                    }
                    window.request_redraw();
                }
                Event::PrimaryClick if manual && !options.walk_check => {
                    if let Err(err) = window.capture_cursor() {
                        eprintln!("Nieves ash cursor: {err}");
                    }
                }
                Event::MouseMotion { delta }
                    if manual && !options.walk_check && window.cursor_captured() =>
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
                    if let Some(state) = &mut runtime {
                        state.gpu.resize(window.drawable_size())?;
                    }
                    window.request_redraw();
                }
                Event::CloseRequested => {
                    if !manual && !finished {
                        return Err("Nieves benchmark closed before completion".into());
                    }
                    drop(runtime.take());
                }
                _ => {}
            }
            Ok(())
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn real_nieves_has_two_disjoint_dense_sectors_and_paged_ground() {
        let p =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("projects/Test 3D World/Labs/Nieves");
        let scene = Scene::load(&p, true, true, false).unwrap();
        assert_eq!(scene.counts, [43, 43]);
        assert_eq!(scene.light_blockers.len(), 1);
        assert_eq!(scene.obstacles.len(), 2);
        assert!(scene.floor(scene.spawn).is_some());
        assert!(scene.lights[0][0][2] > scene.light_blockers[0][1][2]);
        let workers = PageWorkers::new(5).unwrap();
        for (i, target) in scene.targets.into_iter().enumerate() {
            let terrain = scene.ground(target, &workers).unwrap();
            assert_eq!((terrain.pages, terrain.workers), (169, 5));
            assert!(
                terrain
                    .mesh
                    .vertices
                    .iter()
                    .all(|v| v[6] == 16.0 && (0.0..=1.0).contains(&v[7]))
            );
            let props = scene.props(i).unwrap();
            assert_eq!(props.models, 43);
            assert_eq!(props.mesh.uvs.len(), props.mesh.vertices.len());
            assert!(props.mesh.vertices.iter().all(|v| v[6] == 17.0));
            assert!(
                props
                    .mesh
                    .uvs
                    .iter()
                    .all(|uv| (0.0..576.0).contains(&uv[2]))
            );
            assert!(!props.mesh.indices.is_empty());
            assert!(
                props
                    .mesh
                    .indices
                    .iter()
                    .all(|&i| (i as usize) < props.mesh.vertices.len())
            );
        }
    }
}
