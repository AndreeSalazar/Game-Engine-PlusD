use std::{error::Error, path::PathBuf, process::ExitCode, time::Instant};

use plusd_game::{ConstructionConfig, InteractionTarget};
use plusd_render::{Backend, Renderer, Reticle};
use plusd_scene::View;
use plusd_visibility::Frustum;
use plusd_window::{Event, Key, Window, WindowConfig};

mod animated_prop;
#[path = "atlas/atlas_workers.rs"]
mod atlas_workers;
mod audio;
mod benchmarks;
mod explore;
mod grass;
mod ground_layout;
mod local_lighting;
mod model_asset;
mod nieves_fixture;
#[path = "atlas/paged_terrain.rs"]
mod paged_terrain;
mod play;
#[path = "atlas/portal_stream.rs"]
mod portal_stream;
mod project;
mod scene_service;
mod shadows;
mod terrain_view;
mod tree;
mod view_profile;
#[path = "atlas/world_stream.rs"]
mod world_stream;

use benchmarks::{atlas_bench, nieves_bench};
use model_asset::StaticProp;
use project::Project;
use terrain_view::TerrainView;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Game PlusD: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let options = options()?;
    let project = match &options.project_path {
        Some(path) => {
            let project = Project::load(path)?;
            eprintln!("Game PlusD project: {} ({})", project.name, path.display());
            project
        }
        None => Project::default(),
    };
    if options.nieves_bench.is_some() && project.trial.is_some() {
        return Err("--nieves-bench requires the Nieves explore project".into());
    }
    if options.atlas_bench.is_some() && project.trial.is_some() {
        return Err("--atlas-bench requires an Atlas explore project".into());
    }
    let seed = options.seed.unwrap_or(project.seed);
    let Some((layout, prop_position)) = project.trial else {
        return explore::run(project, options);
    };
    let mut decorations = model_asset::load_decorations(&project.decorations, |x, z| {
        plusd_terrain::ground_at(seed, x, z)
    })?;
    let local_lighting =
        local_lighting::LocalLighting::from_decorations(&project.decorations, |x, z| {
            plusd_terrain::ground_at(seed, x, z)
        })?;
    let terrain_lod_pixels = options
        .terrain_lod_pixels
        .unwrap_or(project.terrain_lod_pixels);
    let mut output = audio::SceneAudio::open(
        project.feed_sound.as_deref(),
        project.step_sounds.as_deref(),
        project.audio_gain,
    )?;
    let model_path = options.model_path.or(project.pup_model);
    let prop_path = options.prop_path.or(project.prop_model);
    let construction = project
        .day
        .as_ref()
        .and_then(|day| day.bed_wood_required)
        .map(|wood_required| ConstructionConfig {
            wood: prop_position,
            wood_required,
        });
    let mut play = play::Play::new(
        seed,
        layout,
        project.day.as_ref().map(|day| day.config),
        construction,
    )
    .ok_or("invalid playtest layout, bed or wood source")?;
    let mut food_asset = project
        .food_model
        .as_deref()
        .map(|path| StaticProp::load(Some(path), &[], play.food_origin()))
        .transpose()?;
    let mut food_model = None;
    let mut food_visible = true;
    let asset = match &model_path {
        Some(path) => plusd_assets::load_glb(path)?,
        None => plusd_assets::decode_glb(include_bytes!("../assets/demo/pup.glb"))?,
    };
    let (mut pup, upload) =
        animated_prop::AnimatedProp::new(asset).map_err(|error| match &model_path {
            Some(path) => format!("{}: {error}", path.display()),
            None => format!("built-in pup: {error}"),
        })?;
    if let Some(path) = &model_path {
        eprintln!("Game PlusD animated model: {}", path.display());
    }
    let mut upload = Some(upload);
    let [log_x, log_z] = prop_position;
    let log_origin = [
        log_x,
        plusd_terrain::ground_at(seed, log_x, log_z).ok_or("prop is outside the valley")?,
        log_z,
    ];
    let mut log = Some(StaticProp::load(
        prop_path.as_deref(),
        include_bytes!("../assets/demo/log.glb"),
        log_origin,
    )?);
    let (mut bed, sleep_origin) = if let Some(day) = &project.day {
        let [x, z] = day.config.bed;
        let y = plusd_terrain::ground_at(seed, x, z).ok_or("bed is outside the valley")?;
        let bed = StaticProp::load(
            day.bed_model.as_deref(),
            include_bytes!("../assets/demo/bed.glb"),
            [x, y, z],
        )?;
        (Some(bed), Some([x, y + day.bed_surface_height, z]))
    } else {
        (None, None)
    };
    let mut bed_model = None;
    let mut bed_visible = play.bed_visible();
    let mut markers = Vec::with_capacity(2);
    let surface = |x: f32, z: f32| {
        let y = plusd_terrain::ground_at(seed, x, z)?;
        (!project.water.is_some_and(|body| {
            (body.min[0]..=body.max[0]).contains(&x)
                && (body.min[1]..=body.max[1]).contains(&z)
                && y < body.level + 0.06
        }))
        .then_some(y)
    };
    let mut tree_asset = project
        .tree
        .as_ref()
        .map(|tree| -> Result<_, Box<dyn Error>> {
            let plants = project
                .trees
                .map(|patch| {
                    patch.place(seed, |x, z| {
                        ((x - tree.position[0]).hypot(z - tree.position[1]) >= 7.0
                            && (x - layout.pup[0]).hypot(z - layout.pup[1]) >= 10.0)
                            .then(|| surface(x, z))
                            .flatten()
                    })
                })
                .transpose()?
                .unwrap_or_default();
            tree::TreeAsset::load(tree, plants, seed)
        })
        .transpose()?;
    let mut tree = None;
    let mut grass = None;
    let [x, z] = layout.pup;
    let pup_origin = [
        x,
        plusd_terrain::ground_at(seed, x, z).ok_or("pup is outside the valley")?,
        z,
    ];
    let mut view_profile = view_profile::ViewProfile::default();
    let title = view_profile.title(&play.title(&project.name, false));
    let mut current_title = title.clone();
    let mut update_title =
        |window: &Window, play: &play::Play, profile: &view_profile::ViewProfile| {
            let next = profile.title(&play.title(&project.name, window.cursor_captured()));
            if next != current_title {
                window.set_title(&next);
                current_title = next;
            }
        };

    let mut renderer = None;
    let mut terrain = TerrainView::default();
    let mut last_presented_size = None;
    let mut last_reported_view = None;
    let mut effects_phase = 0.0;
    let mut effects_tick: Option<Instant> = None;
    let mut last_vegetation_view = None;
    let mut vegetation_counts = ([0; 2], 0);
    let mut last_hud = None;
    let mut last_shadow_cascades: Option<[plusd_render::ShadowCascade; 3]> = None;
    let mut hud_layout = Vec::new();
    let mut hud_rects = Vec::new();
    let mut hud_atlas = project
        .hud_atlas
        .as_deref()
        .map(plusd_assets::load_png)
        .transpose()?;
    let original_hud = hud_atlas.is_some();
    if hud_atlas
        .as_ref()
        .is_some_and(|atlas| atlas.size != plusd_ui::ATLAS_SIZE)
    {
        return Err("invalid Family Time HUD atlas dimensions".into());
    }
    plusd_window::run(
        WindowConfig {
            title: &title,
            logical_size: project.window_size,
        },
        |window, event| {
            match event {
                Event::Ready => {
                    let mut gpu =
                        pollster::block_on(Renderer::new(window.clone(), options.backend))?;
                    eprintln!("Game PlusD GPU: {}", gpu.adapter_summary());
                    eprintln!(
                        "Game PlusD timings: {}",
                        if gpu.timing_enabled() {
                            "GPU timestamps every 60 frames"
                        } else {
                            "unsupported by this adapter"
                        }
                    );
                    if let Some(atlas) = hud_atlas.take() {
                        gpu.set_hud_atlas(&plusd_render::TextureData {
                            size: atlas.size,
                            rgba8: &atlas.rgba8,
                            wrap: [plusd_render::Wrap::Clamp; 2],
                            min: plusd_render::Filter::Linear,
                            mag: plusd_render::Filter::Linear,
                        })?;
                        eprintln!("Game PlusD HUD atlas: {}x{}", atlas.size[0], atlas.size[1]);
                    }
                    let mesh = plusd_terrain::generate(seed);
                    gpu.set_mesh(&mesh.vertices, &mesh.indices)?;
                    gpu.set_atmosphere(project.atmosphere)?;
                    gpu.set_sun(project.sun)?;
                    gpu.set_terrain_surface(project.terrain_surface)?;
                    local_lighting.upload(&mut gpu)?;
                    if let Some(resolution) = project.shadow_resolution {
                        gpu.set_shadow_resolution(resolution)?;
                        eprintln!("Game PlusD shadow map: {resolution}x{resolution}");
                    }
                    if let Some(water) = project.water {
                        gpu.set_water(Some(water))?;
                        eprintln!(
                            "Game PlusD water: {:?} to {:?}, level {:.2} m",
                            water.min, water.max, water.level
                        );
                    }
                    let pup_id = upload
                        .take()
                        .ok_or("model was already uploaded")?
                        .submit(|data| gpu.add_model(data))?;
                    if let Some(log) = log.take() {
                        log.submit(&mut gpu)?;
                    }
                    for decoration in decorations.drain(..) {
                        decoration.submit(&mut gpu)?;
                    }
                    bed_model = bed
                        .take()
                        .map(|prop| prop.submit_with_id(&mut gpu))
                        .transpose()?;
                    if let Some(id) = bed_model {
                        gpu.set_model_visible(id, bed_visible)?;
                    }
                    food_model = food_asset
                        .take()
                        .map(|prop| prop.submit_with_id(&mut gpu))
                        .transpose()?;
                    tree = tree_asset
                        .take()
                        .map(|asset| asset.submit(&mut gpu))
                        .transpose()?;
                    if let Some(patch) = project.grass {
                        grass = Some(grass::Grass::new(
                            &mut gpu,
                            patch.place(seed ^ 0x97a3_864b, surface)?,
                        )?);
                    }
                    eprintln!(
                        "Game PlusD terrain: seed {seed}, {} m, {} vertices, {} triangles",
                        plusd_terrain::WORLD_SIZE,
                        mesh.vertices.len(),
                        mesh.chunks.last().map_or(0, |chunk| chunk.indices.end / 3),
                    );
                    terrain = TerrainView::new(mesh.chunks);
                    renderer = Some((gpu, pup_id));
                }
                Event::RedrawRequested => {
                    let size = window.drawable_size();
                    if size.contains(&0) {
                        play.clear_input();
                        pup.pause();
                        effects_tick = None;
                        return Ok(());
                    }
                    let tick = play.tick();
                    if tick.phase_changed {
                        update_title(window, &play, &view_profile);
                    }
                    if tick.footstep
                        && let Some(output) = &mut output
                    {
                        output.footstep();
                    }
                    let view = play.view();
                    if let Some((gpu, pup_id)) = renderer.as_mut() {
                        if let Some(id) = bed_model {
                            let visible = play.bed_visible();
                            if bed_visible != visible {
                                gpu.set_model_visible(id, visible)?;
                                bed_visible = visible;
                            }
                        }
                        if let Some(id) = food_model {
                            let visible = play.food_available();
                            if food_visible != visible {
                                gpu.set_model_visible(id, visible)?;
                                food_visible = visible;
                            }
                        }
                        if project.water.is_some() || tree.is_some() || grass.is_some() {
                            let now = Instant::now();
                            if let Some(last) = effects_tick.replace(now) {
                                effects_phase = (effects_phase
                                    + (now - last).as_secs_f32().min(0.1) / 20.0)
                                    % 1.0;
                            }
                            gpu.set_water_phase(effects_phase);
                            gpu.set_wind_phase(effects_phase);
                        }
                        let sleeping = play.sleeping();
                        let origin = if sleeping {
                            sleep_origin.unwrap_or(pup_origin)
                        } else {
                            pup_origin
                        };
                        let pose = pup.advance(play.fed(), sleeping)?;
                        if let Some(vertices) = pose.vertices {
                            gpu.set_model_vertices(*pup_id, vertices)?;
                        }
                        gpu.set_model_pose(*pup_id, pose.nodes, origin)?;
                        gpu.set_lighting(play.lighting())?;
                        let dpi = window.scale_factor() as f32;
                        let hud = play.hud().map(|status| (status, size, dpi));
                        if last_hud != hud {
                            hud_rects.clear();
                            if let Some((status, size, dpi)) = hud {
                                if original_hud {
                                    plusd_ui::original_layout(&mut hud_layout, status, size, dpi);
                                } else {
                                    plusd_ui::layout(&mut hud_layout, status, size, dpi);
                                }
                                hud_rects.extend(
                                    hud_layout
                                        .iter()
                                        .map(|rect| [rect.bounds, rect.color, rect.uv]),
                                );
                                eprintln!(
                                    "Game PlusD HUD: {:?}, {:?}, children={}",
                                    status.phase, status.ration, status.children
                                );
                            }
                            gpu.set_hud_rects(&hud_rects)?;
                            last_hud = hud;
                        }
                        gpu.set_reticle((!play.is_orbital()).then(|| {
                            if play.target(&view).is_some() || play.hammer_aimed(&view) {
                                Reticle::Ready
                            } else {
                                Reticle::Idle
                            }
                        }));
                        let View {
                            eye,
                            right,
                            up,
                            forward,
                        } = view;
                        let camera = [eye, right, up, forward];
                        let projection = view_profile.projection();
                        let terrain_lod_pixels = view_profile.lod(terrain_lod_pixels);
                        view_profile.apply(gpu, true)?;
                        let shadow_cascades = project
                            .shadow_resolution
                            .filter(|_| !play.is_orbital() && !play.is_night())
                            .map(|resolution| {
                                shadows::cascades(
                                    eye,
                                    forward,
                                    project.sun,
                                    project.shadow_splits,
                                    resolution,
                                )
                            })
                            .transpose()?;
                        if shadow_cascades != last_shadow_cascades {
                            gpu.set_shadow_cascades(shadow_cascades)?;
                            if let (Some(tree), Some(list)) = (&mut tree, shadow_cascades) {
                                tree.update_shadow(gpu, &list.map(|cascade| cascade.projection))?;
                            }
                            last_shadow_cascades = shadow_cascades;
                        }
                        if (tree.is_some() || grass.is_some())
                            && last_vegetation_view != Some((camera, size, projection))
                        {
                            let aspect = size[0] as f32 / size[1] as f32;
                            let frustum = Frustum::perspective(camera, aspect, projection);
                            if let Some(tree) = &mut tree {
                                vegetation_counts.0 = tree.update(gpu, &frustum, eye, size[1])?;
                            }
                            if let Some(grass) = &mut grass {
                                vegetation_counts.1 = grass.update(gpu, &frustum, eye)?;
                            }
                            last_vegetation_view = Some((camera, size, projection));
                        }
                        let total = terrain.total();
                        let (ranges, stats) = terrain.select(
                            camera,
                            size,
                            projection,
                            options.terrain_culling,
                            terrain_lod_pixels,
                        );
                        markers.clear();
                        if food_model.is_none() {
                            markers.extend(play.food_marker());
                        }
                        markers.extend(play.blueprint_marker());
                        if let Some(format) =
                            gpu.draw_terrain(size, camera, &markers, ranges, || {
                                window.pre_present_notify()
                            })?
                        {
                            if last_presented_size != Some(size) {
                                eprintln!(
                                    "Game PlusD presented: {}x{} {format:?}",
                                    size[0], size[1]
                                );
                                let [fine, medium, coarse] = stats.levels;
                                eprintln!(
                                    "Game PlusD terrain LOD: {terrain_lod_pixels} px, L0={fine} L1={medium} L2={coarse}"
                                );
                                last_presented_size = Some(size);
                            }
                            view_profile.presented();
                            if let Some(report) = gpu.timing_report() {
                                eprintln!("Game PlusD {report}");
                            }
                            let view_mode = (size, play.is_orbital(), projection[0]);
                            if last_reported_view != Some(view_mode) {
                                eprintln!(
                                    "Game PlusD terrain submitted: {}/{} chunks, {}/{} triangles, {} draws",
                                    stats.chunks,
                                    total.chunks,
                                    stats.triangles,
                                    total.triangles,
                                    stats.draws
                                );
                                if last_vegetation_view.is_some() {
                                    let ([near, far], grass) = vegetation_counts;
                                    eprintln!(
                                        "Game PlusD vegetation: {near} tree meshes, {far} impostors, {grass} grass instances"
                                    );
                                }
                                last_reported_view = Some(view_mode);
                            }
                        }
                        window.request_redraw();
                    }
                }
                Event::Resized | Event::ScaleFactorChanged => {
                    last_presented_size = None;
                    if window.drawable_size().contains(&0) {
                        play.clear_input();
                        pup.pause();
                        effects_tick = None;
                    }
                    update_title(window, &play, &view_profile);
                }
                Event::FocusLost => {
                    play.clear_input();
                    update_title(window, &play, &view_profile);
                }
                Event::PrimaryClick => {
                    if !play.is_orbital() {
                        if let Err(error) = window.capture_cursor() {
                            eprintln!("Game PlusD window: could not capture cursor: {error}");
                        }
                        update_title(window, &play, &view_profile);
                    }
                }
                Event::MouseMotion { delta } => {
                    play.mouse_look(delta, project.mouse_sensitivity);
                    window.request_redraw();
                }
                Event::Key {
                    key,
                    pressed,
                    repeat,
                } => {
                    if play.key(key, pressed, repeat) == Some(InteractionTarget::Pup)
                        && let Some(output) = &mut output
                    {
                        output.feed();
                    }
                    if pressed && !repeat {
                        view_profile.key(key);
                        match key {
                            Key::H if play.can_headpat() => pup.headpats()?,
                            Key::R if !play.is_orbital() => pup.reset()?,
                            _ => {}
                        }
                    }
                    if play.is_orbital() || (matches!(key, Key::Escape) && pressed) {
                        window.release_cursor();
                    }
                    update_title(window, &play, &view_profile);
                    window.request_redraw();
                }
                Event::CloseRequested => {
                    if let Some(output) = output.take() {
                        output.report();
                    }
                    drop(renderer.take());
                }
            }
            Ok(())
        },
    )
}

struct Options {
    backend: Backend,
    seed: Option<u32>,
    project_path: Option<PathBuf>,
    model_path: Option<PathBuf>,
    prop_path: Option<PathBuf>,
    terrain_culling: bool,
    terrain_lod_pixels: Option<f32>,
    atlas_bench: Option<u16>,
    nieves_bench: Option<u16>,
    nieves_assets: Option<nieves_bench::Assets>,
}

fn options() -> Result<Options, Box<dyn Error>> {
    let mut options = Options {
        backend: Backend::Dx12,
        seed: None,
        project_path: None,
        model_path: None,
        prop_path: None,
        terrain_culling: true,
        terrain_lod_pixels: None,
        atlas_bench: None,
        nieves_bench: None,
        nieves_assets: None,
    };
    let mut args = std::env::args().skip(1);
    while let Some(argument) = args.next() {
        match (argument.as_str(), args.next().as_deref()) {
            ("--backend", Some("dx12")) => options.backend = Backend::Dx12,
            ("--backend", Some("vulkan")) => options.backend = Backend::Vulkan,
            ("--seed", Some(value)) => {
                options.seed = Some(value.parse().map_err(|_| "seed must be a u32")?)
            }
            ("--atlas-bench", Some(value)) => {
                options.atlas_bench = Some(
                    value
                        .parse()
                        .ok()
                        .filter(|cycles| (1..=atlas_bench::MAX_CYCLES).contains(cycles))
                        .ok_or("--atlas-bench takes 1..=100 cycles")?,
                );
            }
            ("--nieves-bench", Some(value)) => {
                options.nieves_bench = Some(
                    value
                        .parse()
                        .ok()
                        .filter(|cycles| (1..=atlas_bench::MAX_CYCLES).contains(cycles))
                        .ok_or("--nieves-bench takes 1..=100 cycles")?,
                );
            }
            ("--nieves-assets", Some("resident")) => {
                options.nieves_assets = Some(nieves_bench::Assets::Resident);
            }
            ("--nieves-assets", Some("streamed")) => {
                options.nieves_assets = Some(nieves_bench::Assets::Streamed);
            }
            ("--project", Some(path)) => options.project_path = Some(PathBuf::from(path)),
            ("--model", Some(path)) => options.model_path = Some(PathBuf::from(path)),
            ("--prop", Some(path)) => options.prop_path = Some(PathBuf::from(path)),
            ("--terrain-culling", Some("on")) => options.terrain_culling = true,
            ("--terrain-culling", Some("off")) => options.terrain_culling = false,
            ("--terrain-lod-pixels", Some(value)) => {
                options.terrain_lod_pixels = Some(
                    value
                        .parse()
                        .ok()
                        .filter(|value| project::valid_terrain_lod(*value))
                        .ok_or("terrain LOD error must be finite and nonnegative")?,
                );
            }
            _ => {
                return Err(
                    "usage: sandbox [--project <directory>] [--backend dx12|vulkan] [--seed <u32>] [--model <glb>] [--prop <glb>] [--terrain-culling on|off] [--terrain-lod-pixels <pixels>] [--atlas-bench <cycles> | --nieves-bench <cycles> [--nieves-assets resident|streamed]]".into(),
                );
            }
        }
    }
    if options.nieves_bench.is_some() && options.atlas_bench.is_some() {
        return Err("--nieves-bench and --atlas-bench cannot be combined".into());
    }
    if options.nieves_assets.is_some() && options.nieves_bench.is_none() {
        return Err("--nieves-assets requires --nieves-bench".into());
    }
    Ok(options)
}
