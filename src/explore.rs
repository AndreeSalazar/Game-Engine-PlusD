//! Free scene viewer. Composes engine crates without instantiating a game.
use std::{error::Error, time::Instant};

use plusd_render::Renderer;
use plusd_scene::View;
use plusd_visibility::Frustum;
use plusd_window::{Event, Key, WindowConfig};

use crate::{
    Options, Project, TerrainView,
    atlas_bench::{Action, Jump, JumpBuild, Samples, Schedule, Stop, TIMEOUT},
    atlas_workers,
    grass::Grass,
    ground_layout, model_asset,
    nieves_bench::NievesBench,
    paged_terrain::PageWindow,
    portal_stream::{PortalStream, arrival},
    tree::TreeAsset,
    view_profile::ViewProfile,
    world_stream::{WorldStream, advance},
};

pub fn run(mut project: Project, options: Options) -> Result<(), Box<dyn Error>> {
    if options.model_path.is_some() || options.prop_path.is_some() {
        return Err("explore uses scene decorations instead of game model overrides".into());
    }
    let seed = options.seed.unwrap_or(project.seed);
    let lod = options
        .terrain_lod_pixels
        .unwrap_or(project.terrain_lod_pixels);
    let terrace = project
        .grading
        .as_ref()
        .map(|grading| ground_layout::prepare(seed, grading))
        .transpose()?;
    let atlas_ground = |x, z| match terrace {
        Some(site) => site.atlas_ground_at(x, z),
        None => plusd_terrain::page_ground_at(seed, x, z),
    };
    let benchmark_ground = |x: f32, z: f32| atlas_ground(x.into(), z.into());
    let mut nieves = options
        .nieves_bench
        .map(|cycles| {
            NievesBench::new(
                &mut project,
                cycles,
                options.nieves_assets.unwrap_or_default(),
                benchmark_ground,
            )
        })
        .transpose()?;
    let ground = |x, z| {
        terrace.map_or_else(
            || plusd_terrain::ground_at(seed, x, z),
            |site| site.ground_at(x, z),
        )
    };
    let local_lighting =
        crate::local_lighting::LocalLighting::from_decorations(&project.decorations, ground)?;
    let mut snow_maps = project
        .snow_textures
        .as_ref()
        .map(|paths| {
            paths
                .iter()
                .map(|path| plusd_assets::load_png(path))
                .collect::<Result<Vec<_>, _>>()
        })
        .transpose()?;
    let surface = |x: f32, z: f32| {
        if project
            .grading
            .as_ref()
            .is_some_and(|grading| grading.paths.iter().any(|path| path.contains(x, z)))
            || project.decorations.iter().any(|item| {
                item.clearance.is_some_and(|[w, d]| {
                    (item.position[0] - x).abs() <= w && (item.position[1] - z).abs() <= d
                })
            })
        {
            return None;
        }
        let y = ground(x, z)?;
        (!project.water.is_some_and(|water| {
            (water.min[0]..=water.max[0]).contains(&x)
                && (water.min[1]..=water.max[1]).contains(&z)
                && y < water.level + 0.06
        }))
        .then_some(y)
    };
    let [x, z] = project.spawn;
    let mut atlas = project.atlas_origin_m.map(|origin| {
        let world = [
            origin[0] as f64 + f64::from(x),
            origin[1] as f64 + f64::from(z),
        ];
        (PageWindow::default(), world)
    });
    if options.atlas_bench.is_some()
        && (project.atlas_portal.is_some()
            || !atlas
                .as_ref()
                .is_some_and(|(_, world)| *world == Stop::Origin.world()))
    {
        return Err("--atlas-bench requires a portal-free Atlas scene starting at [0, 0]".into());
    }
    let worker_count = if atlas.is_some() {
        atlas_workers::configured_count()?
    } else {
        1
    };
    let mut schedule = options.atlas_bench.map(Schedule::new);
    let benchmark = schedule.is_some() || nieves.is_some();
    let mut samples = Samples::new(atlas.as_ref().map(|(_, world)| *world));
    let mut eye = [
        x,
        if let Some((_, world)) = &atlas {
            atlas_ground(world[0], world[1]).ok_or("invalid atlas spawn")? + 1.75
        } else if project.terrain {
            ground(x, z).ok_or("explore spawn is outside terrain")? + 1.75
        } else {
            1.75
        },
        z,
    ];
    let (mut yaw, mut pitch) = (0.0_f32, if nieves.is_some() { 0.13_f32 } else { 0.0 });
    let mut held = [false; 6];
    let mut tick = None;
    let mut water_phase = 0.0;
    let mut gpu = None;
    let mut terrain = TerrainView::default();
    let mut terrain_on_gpu = false;
    let mut portal_stream = None;
    let mut world_stream = None;
    let mut atlas_jump: Option<Jump> = None;
    let mut portal_request = None;
    let mut portal_frame: Option<Instant> = None;
    let mut grass = None;
    let mut tree = None;
    let mut vegetation_view = None;
    let mut view_profile = ViewProfile::default();
    let mut presented = None;
    let mut shadow: Option<[plusd_render::ShadowCascade; 3]> = None;
    let mut decorations = model_asset::load_decorations(&project.decorations, ground)?;
    if let Some(portal) = &project.atlas_portal {
        for [x, z] in portal.ends {
            let y = atlas_ground(f64::from(x), f64::from(z)).ok_or("invalid portal ground")?;
            decorations.push(model_asset::StaticProp::load(
                Some(&portal.model),
                &[],
                [x, y, z],
            )?);
        }
    }
    let mut placed = Vec::new();
    let mut tree_asset = project
        .tree
        .as_ref()
        .map(|tree| {
            let plants = project
                .trees
                .map(|patch| patch.place(seed, surface))
                .transpose()?
                .unwrap_or_default();
            TreeAsset::load(tree, plants, seed)
        })
        .transpose()?;
    let label = project.level_name.as_ref().map_or_else(
        || project.name.clone(),
        |name| format!("{} | {name}", project.name),
    );
    let title = format!(
        "{} | Escena libre | WASD · ↑/↓ altura · Clic: mirar · Esc: soltar ratón",
        label
    );
    let title = if project.atlas_portal.is_some() {
        format!("{title} · E: cruzar el marco cercano")
    } else if atlas.is_some() {
        format!("{title} · F1: siguiente sector")
    } else {
        title
    };
    let initial_title = view_profile.title(&title);
    eprintln!("PlusD explore level: {label}");
    plusd_window::run(
        WindowConfig {
            title: &initial_title,
            logical_size: project.window_size,
        },
        |window, event| {
            match event {
                Event::Ready => {
                    let mut renderer =
                        pollster::block_on(Renderer::new(window.clone(), options.backend))?;
                    eprintln!("PlusD explore GPU: {}", renderer.adapter_summary());
                    eprintln!(
                        "PlusD explore timings: {}",
                        if renderer.timing_enabled() {
                            "GPU timestamps every 60 frames"
                        } else {
                            "unsupported by this adapter"
                        }
                    );
                    if project.terrain {
                        if let Some((pages, world)) = &mut atlas {
                            terrain_on_gpu = std::env::var_os("PLUSD_ATLAS_CPU").is_none()
                                && renderer.supports_terrain_kernel();
                            terrain = update_atlas(
                                &mut renderer,
                                pages,
                                seed,
                                *world,
                                terrace,
                                terrain_on_gpu,
                            )?
                            .ok_or("atlas initial mesh is missing")?;
                            let selector = if terrain_on_gpu {
                                "GPU indirect"
                            } else {
                                "CPU"
                            };
                            eprintln!("PlusD atlas terrain selection: {selector}");
                        } else {
                            let mesh = terrace.map_or_else(
                                || plusd_terrain::generate(seed),
                                |site| site.generate(),
                            );
                            renderer.set_mesh(&mesh.vertices, &mesh.indices)?;
                            terrain = TerrainView::new(mesh.chunks);
                        }
                        renderer.set_atmosphere(project.atmosphere)?;
                        renderer.set_sun(project.sun)?;
                        renderer.set_terrain_surface(project.terrain_surface)?;
                        renderer.set_snow_trail(&project.snow_trail)?;
                        if let Some(maps) = snow_maps.take() {
                            let maps: [plusd_assets::Texture; 5] =
                                maps.try_into().map_err(|_| "expected five snow maps")?;
                            let textures = maps.each_ref().map(|map| plusd_render::TextureData {
                                size: map.size,
                                rgba8: &map.rgba8,
                                wrap: [plusd_render::Wrap::Repeat; 2],
                                min: plusd_render::Filter::Linear,
                                mag: plusd_render::Filter::Linear,
                            });
                            let bytes = renderer.set_snow_textures(textures.each_ref())?;
                            eprintln!("PlusD snow material: {bytes} bytes of RGBA8 mips");
                        }
                        if matches!(project.terrain_surface, plusd_render::TerrainSurface::Snow) {
                            eprintln!("PlusD explore terrain surface: snow");
                        }
                        if project.atmosphere.is_some() {
                            eprintln!("PlusD explore atmosphere: scene profile");
                        }
                        if atlas.is_none() {
                            local_lighting.upload(&mut renderer)?;
                        }
                        if atlas.is_none()
                            && let (Some(grading), Some(site)) = (&project.grading, terrace)
                        {
                            ground_layout::upload_paths(
                                &mut renderer,
                                grading,
                                site,
                                matches!(
                                    project.terrain_surface,
                                    plusd_render::TerrainSurface::Snow
                                ),
                            )?;
                            eprintln!("PlusD explore paths: {}", grading.paths.len());
                        }
                        if let Some(resolution) = project.shadow_resolution {
                            renderer.set_shadow_resolution(resolution)?;
                        }
                        if atlas.is_none() && project.water.is_some() {
                            renderer.set_water(project.water)?;
                        }
                        if let Some((pages, _)) = &atlas {
                            for decoration in decorations.drain(..) {
                                placed.push(decoration.submit_placed(&mut renderer)?);
                            }
                            rebase_content(
                                &mut renderer,
                                &placed,
                                &local_lighting,
                                pages,
                                project.water,
                            )?;
                            if let Some(bench) = &mut nieves {
                                bench.preload(&mut renderer, pages, benchmark_ground)?;
                            }
                        } else {
                            for decoration in decorations.drain(..) {
                                decoration.submit(&mut renderer)?;
                            }
                        }
                        if let Some(asset) = tree_asset.take() {
                            tree = Some(asset.submit(&mut renderer)?);
                        }
                        if let Some(patch) = project.grass {
                            grass = Some(Grass::new(
                                &mut renderer,
                                patch.place(seed ^ 0x97a3_864b, surface)?,
                            )?);
                        }
                    }
                    eprintln!("PlusD explore decorations: {}", project.decorations.len());
                    if nieves.is_none()
                        && let Some(portal) = &project.atlas_portal
                    {
                        match PortalStream::start(
                            renderer.terrain_uploader(),
                            portal.ends,
                            portal.preload_radius_m,
                            seed,
                            terrace,
                        ) {
                            Ok(stream) => portal_stream = Some(stream),
                            Err(error) => eprintln!("PlusD portal preload: {error}"),
                        }
                    }
                    if atlas.is_some() {
                        world_stream = Some(WorldStream::start(
                            renderer.terrain_uploader(),
                            seed,
                            terrace,
                            worker_count,
                        )?);
                        eprintln!("PlusD Atlas terrain worker limit: {worker_count}");
                    }
                    gpu = Some(renderer);
                }
                Event::RedrawRequested => {
                    let size = window.drawable_size();
                    if benchmark && presented.is_some_and(|initial| initial != size) {
                        return Err("benchmark interrupted: drawable size changed".into());
                    }
                    if benchmark
                        && atlas_jump
                            .as_ref()
                            .is_some_and(|jump| jump.requested.elapsed() >= TIMEOUT)
                    {
                        return Err("benchmark timed out waiting for a destination frame".into());
                    }
                    if size.contains(&0) {
                        held.fill(false);
                        tick = None;
                        return Ok(());
                    }
                    if let (Some(stream), Some((_, world))) = (&mut portal_stream, &atlas) {
                        stream.update(*world, eye[1], atlas_ground);
                    }
                    if let (
                        Some((source, requested)),
                        Some((pages, world)),
                        Some(portal),
                        Some(renderer),
                    ) = (portal_request, &mut atlas, &project.atlas_portal, &mut gpu)
                    {
                        let target = 1 - source;
                        if portal_source(portal.ends, *world, eye[1], atlas_ground) != Some(source)
                        {
                            portal_request = None;
                        } else if let Some(prepared) = portal_stream
                            .as_ref()
                            .map_or(Some(None), |stream| stream.target(target))
                        {
                            let start = Instant::now();
                            let destination = arrival(portal.ends[target]);
                            let height = atlas_ground(destination[0], destination[1])
                                .ok_or("invalid portal arrival")?;
                            let mode = if let Some(prepared) = prepared {
                                renderer.activate_prepared_terrain(&prepared.terrain)?;
                                terrain = bind_atlas_view(
                                    renderer,
                                    prepared.pages.origin(),
                                    &prepared.chunks,
                                    terrain_on_gpu,
                                )?;
                                *pages = prepared.pages.clone();
                                "prepared"
                            } else {
                                if let Some(next) = update_atlas(
                                    renderer,
                                    pages,
                                    seed,
                                    destination,
                                    terrace,
                                    terrain_on_gpu,
                                )? {
                                    terrain = next;
                                }
                                "synchronous fallback"
                            };
                            rebase_content(
                                renderer,
                                &placed,
                                &local_lighting,
                                pages,
                                project.water,
                            )?;
                            *world = destination;
                            eye[1] = height + 1.75;
                            yaw = 0.0;
                            pitch = 0.0;
                            tick = None;
                            portal_request = None;
                            portal_frame = Some(requested);
                            eprintln!(
                                "PlusD portal: {} → {} ({mode}), {} us activation",
                                source + 1,
                                target + 1,
                                start.elapsed().as_micros()
                            );
                        }
                    }
                    let now = Instant::now();
                    let dt = tick
                        .replace(now)
                        .map_or(0.0, |last: Instant| (now - last).as_secs_f32().min(0.1));
                    if let Some(renderer) = &mut gpu
                        && project.water.is_some()
                    {
                        water_phase = (water_phase + dt / 20.0) % 1.0;
                        renderer.set_water_phase(water_phase);
                    }
                    let axis = |positive: usize, negative: usize| {
                        f32::from(u8::from(held[positive])) - f32::from(u8::from(held[negative]))
                    };
                    let motion = [axis(1, 0), axis(4, 5), axis(3, 2)];
                    let speed = 8.0 / motion[0].hypot(motion[1]).hypot(motion[2]).max(1.0);
                    let flat = View::from_eye(eye, yaw, 0.0);
                    let velocity: [f32; 3] = std::array::from_fn(|i| {
                        speed
                            * (flat.right[i] * motion[0]
                                + flat.up[i] * motion[1]
                                + flat.forward[i] * motion[2])
                    });
                    let delta = velocity.map(|axis| axis * dt);
                    if let Some((pages, world)) = &mut atlas {
                        let horizontal = [velocity[0], velocity[2]];
                        let target = atlas_jump
                            .as_ref()
                            .map_or_else(|| advance(*world, horizontal, dt), Jump::target);
                        let forecast = atlas_jump
                            .as_ref()
                            .map_or_else(|| advance(*world, horizontal, 1.5), Jump::target);
                        if let (Some(renderer), Some(stream)) = (&mut gpu, &mut world_stream)
                            && let Some(next) = stream
                                .update(pages, target, forecast, || renderer.terrain_snapshot())?
                        {
                            let start = Instant::now();
                            renderer.activate_prepared_terrain(&next.terrain)?;
                            terrain = bind_atlas_view(
                                renderer,
                                next.pages.origin(),
                                &next.chunks,
                                terrain_on_gpu,
                            )?;
                            rebase_content(
                                renderer,
                                &placed,
                                &local_lighting,
                                &next.pages,
                                project.water,
                            )?;
                            if let Some(bench) = &mut nieves {
                                bench.activate(renderer, &next, benchmark_ground, start)?;
                            }
                            *pages = next.pages;
                            if let Some(jump) = &mut atlas_jump
                                && pages.center() == Some(PageWindow::address(jump.target()))
                            {
                                eye[1] = atlas_ground(target[0], target[1])
                                    .ok_or("invalid atlas destination")?
                                    + if nieves.is_some() { 7.5 } else { 1.75 };
                                *world = target;
                                jump.activated = Some(JumpBuild {
                                    workers: next.workers,
                                    generated: next.generated,
                                    mesh_build_ms: next.build_ms,
                                });
                            }
                            eprintln!(
                                "PlusD world stream: page {:?}, origin {:?}, {} generated, {} host geometry bytes, {} workers, {} ms build, {} ms buffer preparation, {} us activation",
                                pages.center(),
                                pages.origin(),
                                next.generated,
                                next.bytes,
                                next.workers,
                                next.build_ms,
                                next.buffer_ms,
                                start.elapsed().as_micros()
                            );
                        }
                        if atlas_jump.is_none() && pages.covers_movement(target) {
                            *world = target;
                        }
                        let [ox, oz] = pages.origin();
                        eye[0] = (world[0] - ox) as f32;
                        eye[2] = (world[1] - oz) as f32;
                        let ground =
                            atlas_ground(world[0], world[1]).ok_or("invalid atlas ground query")?;
                        eye[1] = (eye[1] + delta[1]).max(ground + 1.0);
                    } else {
                        for (coordinate, movement) in eye.iter_mut().zip(delta) {
                            *coordinate += movement;
                        }
                        if let Some(height) =
                            project.terrain.then(|| ground(eye[0], eye[2])).flatten()
                        {
                            eye[1] = eye[1].max(height + 1.0);
                        }
                    }
                    let View {
                        eye,
                        right,
                        up,
                        forward,
                    } = View::from_eye(eye, yaw, pitch);
                    let camera = [eye, right, up, forward];
                    if let Some(renderer) = &mut gpu {
                        let projection = view_profile.projection();
                        let error_pixels = view_profile.lod(lod);
                        view_profile.apply(renderer, project.terrain)?;
                        if project.terrain && vegetation_view != Some((camera, size, projection)) {
                            let light_cascades = project
                                .shadow_resolution
                                .map(|resolution| {
                                    crate::shadows::cascades(
                                        eye,
                                        forward,
                                        project.sun,
                                        project.shadow_splits,
                                        resolution,
                                    )
                                })
                                .transpose()?;
                            if shadow != light_cascades {
                                renderer.set_shadow_cascades(light_cascades)?;
                                if let (Some(tree), Some(list)) = (&mut tree, light_cascades) {
                                    tree.update_shadow(
                                        renderer,
                                        &list.map(|cascade| cascade.projection),
                                    )?;
                                }
                                shadow = light_cascades;
                            }
                            let frustum = Frustum::perspective(
                                camera,
                                size[0] as f32 / size[1] as f32,
                                projection,
                            );
                            if let Some(grass) = &mut grass {
                                grass.update(renderer, &frustum, eye)?;
                            }
                            if let Some(tree) = &mut tree {
                                tree.update(renderer, &frustum, eye, size[1])?;
                            }
                            vegetation_view = Some((camera, size, projection));
                        }
                        let draw = if terrain_on_gpu {
                            plusd_render::TerrainDraw::Gpu {
                                culling: options.terrain_culling,
                                error_pixels,
                            }
                        } else {
                            terrain
                                .select(
                                    camera,
                                    size,
                                    projection,
                                    options.terrain_culling,
                                    error_pixels,
                                )
                                .0
                        };
                        if let Some(format) =
                            renderer.draw_terrain(size, camera, &[], draw, || {
                                window.pre_present_notify()
                            })?
                        {
                            let frame_at = Instant::now();
                            if let Some(jump) = &mut atlas_jump {
                                jump.submitted_frame(frame_at);
                            }
                            let arrived = atlas_jump.take_if(|jump| jump.activated.is_some());
                            let completed = arrived.is_some();
                            if let Some(jump) = arrived {
                                if let Some(bench) = &mut nieves {
                                    bench.arrived(&jump, frame_at)?;
                                } else {
                                    samples.record(jump, frame_at);
                                }
                            }
                            if presented != Some(size) {
                                if let Some(bench) = &nieves {
                                    bench.config(
                                        &label,
                                        seed,
                                        size,
                                        &renderer.adapter_summary().to_string(),
                                        (worker_count, terrain_on_gpu, lod),
                                    );
                                } else if schedule.is_some() {
                                    println!(
                                        "{}",
                                        serde_json::json!({
                                            "type": "atlas_config", "seed": seed, "resolution": size,
                                            "adapter": renderer.adapter_summary().to_string(),
                                            "cycles": options.atlas_bench,
                                            "worker_limit": worker_count,
                                            "terrain_lod_pixels": lod,
                                            "terrain_selector": if terrain_on_gpu { "gpu" } else { "cpu" },
                                        })
                                    );
                                }
                                eprintln!(
                                    "PlusD explore presented: {}x{} {format:?}",
                                    size[0], size[1]
                                );
                                presented = Some(size);
                            }
                            view_profile.presented();
                            if let Some(report) = renderer.timing_report() {
                                eprintln!("PlusD explore {report}");
                            }
                            if let Some(requested) = portal_frame.take() {
                                eprintln!(
                                    "PlusD portal frame submitted: {} ms since request",
                                    requested.elapsed().as_millis()
                                );
                            }
                            if let Some(bench) = &mut nieves {
                                match bench.frame(atlas_jump.is_some(), completed, frame_at) {
                                    Action::Wait => {}
                                    Action::Jump => {
                                        let (_, world) =
                                            atlas.as_ref().ok_or("Nieves atlas is missing")?;
                                        atlas_jump = Some(bench.jump(*world, frame_at));
                                    }
                                    Action::Finish => {
                                        bench.summarize();
                                        window.request_exit();
                                        return Ok(());
                                    }
                                }
                            }
                            if let Some(run) = &mut schedule {
                                match run.frame(atlas_jump.is_some(), completed) {
                                    Action::Wait => {}
                                    Action::Jump => {
                                        let (_, world) =
                                            atlas.as_ref().expect("validated Atlas scene");
                                        atlas_jump = Some(Jump::new(*world, Instant::now()));
                                    }
                                    Action::Finish => {
                                        samples.summarize();
                                        window.request_exit();
                                        return Ok(());
                                    }
                                }
                            }
                        }
                        window.request_redraw();
                    }
                }
                Event::PrimaryClick | Event::MouseMotion { .. } | Event::Key { .. }
                    if benchmark => {}
                Event::PrimaryClick => {
                    if let Err(error) = window.capture_cursor() {
                        eprintln!("PlusD explore cursor: {error}");
                    }
                }
                Event::MouseMotion { delta } if window.cursor_captured() => {
                    let [x, y] = delta.map(|value| value as f32 * project.mouse_sensitivity);
                    if x.is_finite() && y.is_finite() {
                        yaw = (yaw - x).rem_euclid(core::f32::consts::TAU);
                        pitch = (pitch + y).clamp(-1.52, 1.52);
                    }
                }
                Event::Key {
                    key,
                    pressed,
                    repeat,
                } => match key {
                    Key::A => held[0] = pressed,
                    Key::D => held[1] = pressed,
                    Key::S => held[2] = pressed,
                    Key::W => held[3] = pressed,
                    Key::Up => held[4] = pressed,
                    Key::Down => held[5] = pressed,
                    Key::Escape if pressed => window.release_cursor(),
                    key if pressed && !repeat && view_profile.key(key) => {
                        window.set_title(&view_profile.title(&title));
                        window.request_redraw();
                    }
                    Key::E if pressed && !repeat => {
                        if portal_request.is_none()
                            && let (Some((_, world)), Some(portal)) =
                                (&atlas, &project.atlas_portal)
                            && let Some(source) =
                                portal_source(portal.ends, *world, eye[1], atlas_ground)
                        {
                            portal_request = Some((source, Instant::now()));
                        }
                    }
                    Key::F1 if pressed && !repeat && project.atlas_portal.is_none() => {
                        if let Some((_, world)) = &atlas
                            && atlas_jump.is_none()
                        {
                            atlas_jump = Some(Jump::new(*world, Instant::now()));
                        }
                    }
                    _ => {}
                },
                Event::FocusLost => {
                    held.fill(false);
                    tick = None;
                }
                Event::Resized | Event::ScaleFactorChanged => {
                    window.request_redraw();
                }
                Event::CloseRequested => {
                    if benchmark {
                        return Err("benchmark closed before collecting all samples".into());
                    }
                    drop(gpu.take());
                }
                _ => {}
            }
            Ok(())
        },
    )
}

fn update_atlas(
    renderer: &mut Renderer<plusd_window::Window>,
    pages: &mut PageWindow,
    seed: u32,
    world: [f64; 2],
    terrace: Option<plusd_terrain::Terrace>,
    terrain_on_gpu: bool,
) -> Result<Option<TerrainView>, Box<dyn Error>> {
    let start = Instant::now();
    let Some((mesh, generated)) = pages.update(seed, world, terrace)? else {
        return Ok(None);
    };
    renderer.set_mesh(&mesh.vertices, &mesh.indices)?;
    let view = bind_atlas_view(renderer, pages.origin(), &mesh.chunks, terrain_on_gpu)?;
    eprintln!(
        "PlusD atlas: origin {:?}, {} pages, {generated} generated, {} ms CPU submission",
        pages.origin(),
        mesh.chunks.len(),
        start.elapsed().as_millis()
    );
    Ok(Some(view))
}

fn bind_atlas_view(
    renderer: &mut Renderer<plusd_window::Window>,
    origin: [f64; 2],
    bounds: &[plusd_terrain::Chunk],
    terrain_on_gpu: bool,
) -> Result<TerrainView, Box<dyn Error>> {
    renderer.set_atlas_origin(origin.map(|coordinate| coordinate as f32))?;
    if terrain_on_gpu {
        let chunks: Vec<_> = bounds
            .iter()
            .map(|chunk| plusd_render::TerrainChunk {
                min: chunk.min,
                max: chunk.max,
                indices: [
                    chunk.indices.clone(),
                    chunk.lods[0].indices.clone(),
                    chunk.lods[1].indices.clone(),
                ],
                errors: chunk.lods.each_ref().map(|lod| lod.error_meters),
            })
            .collect();
        renderer.set_terrain_chunks(plusd_kernel_gpu::TERRAIN_VISIBILITY, &chunks)?;
        Ok(TerrainView::default())
    } else {
        Ok(TerrainView::new(bounds.to_vec()))
    }
}

fn portal_source(
    ends: [[f32; 2]; 2],
    world: [f64; 2],
    eye_height: f32,
    ground_at: impl Fn(f64, f64) -> Option<f32>,
) -> Option<usize> {
    ends.iter().position(|&end| {
        let [x, z] = end.map(f64::from);
        (world[0] - x).hypot(world[1] - z) <= 3.0
            && ground_at(x, z).is_some_and(|floor| (0.7..=3.5).contains(&(eye_height - floor)))
    })
}

fn rebase_content(
    renderer: &mut Renderer<plusd_window::Window>,
    props: &[model_asset::PlacedProp],
    lighting: &crate::local_lighting::LocalLighting,
    pages: &PageWindow,
    water: Option<plusd_render::WaterBody>,
) -> Result<(), Box<dyn Error>> {
    let origin = pages.origin().map(|value| value as f32);
    if let Some(body) = water {
        let local = pages
            .overlaps(body.min, body.max)
            .then(|| plusd_render::WaterBody {
                min: core::array::from_fn(|i| body.min[i] - origin[i]),
                max: core::array::from_fn(|i| body.max[i] - origin[i]),
                ..body
            });
        renderer.set_water(local)?;
    }
    let center = pages.center_meters().map(|value| value as f32);
    for prop in props {
        prop.rebase(renderer, origin, center)?;
    }
    lighting.upload_rebased(renderer, origin, center)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{arrival, portal_source};

    #[test]
    fn portal_round_trip_spawns_outside_the_activation_radius() {
        let ends = [[0.0, 14.0], [1024.0, -16.0]];
        let ground = |_, _| Some(10.0);
        assert_eq!(arrival(ends[1]), [1024.0, -12.0]);
        assert_eq!(arrival(ends[0]), [0.0, 18.0]);
        assert_eq!(portal_source(ends, [0.0, 15.0], 11.75, ground), Some(0));
        assert!(portal_source(ends, [1024.0, -12.0], 11.75, ground).is_none());
        assert!(portal_source(ends, [1024.0, -15.0], 14.0, ground).is_none());
        assert_eq!(portal_source(ends, [1024.0, -15.0], 11.75, ground), Some(1));
    }
}
