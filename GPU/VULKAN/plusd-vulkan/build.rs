use std::{env, path::Path, process::Command};

fn main() {
    if env::var_os("CARGO_FEATURE_PREVIEW").is_none() {
        return;
    }
    let out = env::var_os("OUT_DIR").expect("Cargo supplies OUT_DIR");
    println!("cargo:rerun-if-env-changed=VULKAN_SDK");
    println!("cargo:rerun-if-env-changed=PLUSD_VK_SHADER_TARGET");
    let target = env::var("PLUSD_VK_SHADER_TARGET").unwrap_or_else(|_| "vulkan1.4".into());
    assert!(
        matches!(target.as_str(), "vulkan1.3" | "vulkan1.4"),
        "PLUSD_VK_SHADER_TARGET admite vulkan1.3 o vulkan1.4"
    );
    println!("cargo:rustc-env=PLUSD_COMPILED_VK_SHADER_TARGET={target}");
    let glsl_target = format!("--target-env={target}");
    let sdk = env::var_os("VULKAN_SDK");
    let tool = |name: &str| {
        sdk.as_ref().map_or_else(
            || name.into(),
            |sdk| {
                Path::new(sdk)
                    .join(if cfg!(windows) { "Bin" } else { "bin" })
                    .join(name)
                    .into_os_string()
            },
        )
    };
    let suffix = env::consts::EXE_SUFFIX;
    println!("cargo:rerun-if-changed=shaders/scene/materials/muelle.glsl");
    println!("cargo:rerun-if-changed=shaders/scene/materials/vegetacion.glsl");
    println!("cargo:rerun-if-changed=shaders/scene/materials/suelo.glsl");
    println!("cargo:rerun-if-changed=shaders/scene/materials/nieve.glsl");
    println!("cargo:rerun-if-changed=shaders/scene/materials/snow-finish.glsl");
    println!("cargo:rerun-if-changed=shaders/scene/materials/winter-look.glsl");
    println!("cargo:rerun-if-changed=shaders/scene/materials/props-nieves.glsl");
    println!("cargo:rerun-if-changed=shaders/scene/materials/world-atlas.glsl");
    println!("cargo:rerun-if-changed=shaders/scene/materials/refugio-madera.glsl");
    println!("cargo:rerun-if-changed=shaders/shadow/cascades.glsl");
    println!("cargo:rerun-if-changed=shaders/shadow/local-spot.glsl");
    println!("cargo:rerun-if-changed=shaders/water/costa.glsl");
    println!("cargo:rerun-if-changed=shaders/water/reflejo-pantalla.glsl");
    println!("cargo:rerun-if-changed=shaders/scene/materials/piel-difusion.glsl");
    for material in [
        "personaje_base.glsl",
        "personaje_piel.glsl",
        "personaje_tela.glsl",
        "personaje_ojos.glsl",
        "personaje_cabello.glsl",
        "personaje_dispatch.glsl",
    ] {
        println!("cargo:rerun-if-changed=shaders/scene/materials/{material}");
    }
    println!("cargo:rerun-if-changed=shaders/scene/software-ray.glsl");
    println!("cargo:rerun-if-changed=shaders/scene/cine-emission.glsl");
    println!("cargo:rerun-if-changed=shaders/scene/world-light.glsl");
    println!("cargo:rerun-if-changed=shaders/scene/oclusion.glsl");
    println!("cargo:rerun-if-changed=shaders/scene/atmosfera.glsl");
    println!("cargo:rerun-if-changed=shaders/post/night-vision.glsl");
    println!("cargo:rerun-if-changed=shaders/scene/weather-field.glsl");
    println!("cargo:rerun-if-changed=shaders/scene/lluvia.glsl");
    println!("cargo:rerun-if-changed=shaders/scene/niebla.glsl");
    println!("cargo:rerun-if-changed=shaders/scene/spindrift.glsl");
    println!("cargo:rerun-if-changed=shaders/scene/rebote.glsl");
    println!("cargo:rerun-if-changed=shaders/scene/sondas.glsl");
    println!("cargo:rerun-if-changed=shaders/scene/clustered-local.glsl");
    println!("cargo:rerun-if-changed=shaders/scene/refuge-studio.glsl");
    println!("cargo:rerun-if-changed=shaders/scene/practical-shape.glsl");
    println!("cargo:rerun-if-changed=shaders/scene/refuge-studio-detail.glsl");
    println!("cargo:rerun-if-changed=shaders/scene/refuge-studio-air.glsl");
    println!("cargo:rerun-if-changed=shaders/scene/storm-practicals-air.glsl");
    for include in [
        "refuge-room.glsl",
        "refuge-lamp.glsl",
        "refuge-night.glsl",
        "refuge-map.glsl",
        "ink-impact.glsl",
        "ink-contour.glsl",
    ] {
        println!("cargo:rerun-if-changed=shaders/scene/{include}");
    }
    println!("cargo:rerun-if-changed=shaders/scene/scene-probe-data.glsl");
    println!("cargo:rerun-if-changed=shaders/scene/materials/cobertura-fina.glsl");
    println!("cargo:rerun-if-changed=shaders/scene/materials/winter-wind.glsl");
    for shader in [
        "eyes.comp",
        "rvs-reconstruct.comp",
        "edge-samples.comp",
        "rvs-shade.comp",
        "rvs-shade-tile.comp",
        "rvs-shade-compact.comp",
        "rvs-live.comp",
        "cine-path-filter.comp",
        "cine-path-fused.comp",
        "cine-path-filter.frag",
        "snow.vert",
        "snow.frag",
        "glass-pane.frag",
        "compose.vert",
        "external.vert",
        "external.frag",
        "external-overlay.frag",
        "spatial-upscale.frag",
        "pixel-rate.frag",
        "compose.frag",
        "bloom-prefilter.frag",
        "preview.vert",
        "preview.frag",
        "terrain.vert",
        "terrain.frag",
    ] {
        let source = format!("shaders/scene/{shader}");
        let output = Path::new(&out).join(format!("{shader}.spv"));
        println!("cargo:rerun-if-changed={source}");
        run(Command::new(tool(&format!("glslc{suffix}")))
            .args([&glsl_target, &source, "-o"])
            .arg(&output));
        run(Command::new(tool(&format!("spirv-val{suffix}")))
            .args(["--target-env", &target])
            .arg(&output));
    }
    println!("cargo:rerun-if-changed=shaders/scene/bloom-source.glsl");
    let lv_source = "shaders/scene/vector-lantern.comp";
    let lv_output = Path::new(&out).join("vector-lantern.comp.spv");
    println!("cargo:rerun-if-changed={lv_source}");
    run(Command::new(tool(&format!("glslc{suffix}")))
        .args(["--target-env=vulkan1.1", lv_source, "-o"])
        .arg(&lv_output));
    run(Command::new(tool(&format!("spirv-val{suffix}")))
        .args(["--target-env", "vulkan1.1"])
        .arg(&lv_output));
    // Shaders dedicados del caster de sombra (plantilla reutilizable: un modelo nuevo no crea shader nuevo).
    println!("cargo:rerun-if-changed=shaders/scene/materials/prop-atlas.glsl");
    for shader in ["shadow_caster.vert", "shadow_caster.frag", "prop-mask.frag"] {
        let source = format!("shaders/shadow/{shader}");
        let output = Path::new(&out).join(format!("{shader}.spv"));
        println!("cargo:rerun-if-changed={source}");
        run(Command::new(tool(&format!("glslc{suffix}")))
            .args([&glsl_target, &source, "-o"])
            .arg(&output));
        run(Command::new(tool(&format!("spirv-val{suffix}")))
            .args(["--target-env", &target])
            .arg(&output));
    }
    let shadow_vertex = Path::new(&out).join("terrain-mask-shadow.vert.spv");
    run(Command::new(tool(&format!("glslc{suffix}")))
        .args([
            &glsl_target,
            "-DPLUSD_MASK_SHADOW=1",
            "shaders/scene/terrain.vert",
            "-o",
        ])
        .arg(&shadow_vertex));
    run(Command::new(tool(&format!("spirv-val{suffix}")))
        .args(["--target-env", &target])
        .arg(&shadow_vertex));
    // Reuse the same deformation source but allow dead normal/lighting outputs
    // in the opaque shadow caster to be eliminated from SPIR-V.
    let depth_vertex = Path::new(&out).join("terrain-depth-shadow.vert.spv");
    run(Command::new(tool(&format!("glslc{suffix}")))
        .args([
            &glsl_target,
            "-O",
            "-DPLUSD_DEPTH_SHADOW=1",
            "shaders/scene/terrain.vert",
            "-o",
        ])
        .arg(&depth_vertex));
    run(Command::new(tool(&format!("spirv-val{suffix}")))
        .args(["--target-env", &target])
        .arg(&depth_vertex));
    // SSR general para superficies reflectivas opacas (metal, vidrio, suelo mojado).
    // Módulo de inclusión: se compila indirectamente desde scene/compose.frag.
    println!("cargo:rerun-if-changed=shaders/post/ssr.frag");
    let software_ray = Path::new(&out).join("terrain-software-ray.frag.spv");
    run(Command::new(tool(&format!("glslc{suffix}")))
        .args([
            &glsl_target,
            "-DPLUSD_SOFTWARE_RT=1",
            "shaders/scene/terrain.frag",
            "-o",
        ])
        .arg(&software_ray));
    run(Command::new(tool(&format!("spirv-val{suffix}")))
        .args(["--target-env", &target])
        .arg(&software_ray));
    // Path experiment has a dedicated fragment module. Normal software RT
    // never loads its additional traversal code.
    let cine_path = Path::new(&out).join("terrain-cine-path.frag.spv");
    run(Command::new(tool(&format!("glslc{suffix}")))
        .args([
            &glsl_target,
            "-DPLUSD_SOFTWARE_RT=1",
            "-DPLUSD_CINE_PATH=1",
            "shaders/scene/terrain.frag",
            "-o",
        ])
        .arg(&cine_path));
    run(Command::new(tool(&format!("spirv-val{suffix}")))
        .args(["--target-env", &target])
        .arg(&cine_path));

    let fast_source = "shaders/scene/cine-path-fast.frag";
    let fast_out = Path::new(&out).join("cine-path-fast.frag.spv");
    println!("cargo:rerun-if-changed={fast_source}");
    run(Command::new(tool(&format!("glslc{suffix}")))
        .args([&glsl_target, "-O", fast_source, "-o"])
        .arg(&fast_out));
    run(Command::new(tool(&format!("spirv-val{suffix}")))
        .args(["--target-env", &target])
        .arg(&fast_out));
    let fast_compose = Path::new(&out).join("compose-path-fast.frag.spv");
    run(Command::new(tool(&format!("glslc{suffix}")))
        .args([
            &glsl_target,
            "-DPLUSD_CINE_FILTER=1",
            "-DPLUSD_CINE_FAST=1",
            "shaders/scene/compose.frag",
            "-o",
        ])
        .arg(&fast_compose));
    run(Command::new(tool(&format!("spirv-val{suffix}")))
        .args(["--target-env", &target])
        .arg(&fast_compose));
    let delta_pass = Path::new(&out).join("cine-path-delta.frag.spv");
    run(Command::new(tool(&format!("glslc{suffix}")))
        .args([
            &glsl_target,
            "-DPLUSD_CINE_DELTA_PASS=1",
            "shaders/scene/cine-path-filter.frag",
            "-o",
        ])
        .arg(&delta_pass));
    run(Command::new(tool(&format!("spirv-val{suffix}")))
        .args(["--target-env", &target])
        .arg(&delta_pass));
    let delta_compose = Path::new(&out).join("compose-path-delta.frag.spv");
    run(Command::new(tool(&format!("glslc{suffix}")))
        .args([
            &glsl_target,
            "-DPLUSD_CINE_FILTER=1",
            "-DPLUSD_CINE_DELTA=1",
            "shaders/scene/compose.frag",
            "-o",
        ])
        .arg(&delta_compose));
    run(Command::new(tool(&format!("spirv-val{suffix}")))
        .args(["--target-env", &target])
        .arg(&delta_compose));

    println!("cargo:rerun-if-changed=shaders/scene/rvs-guide.glsl");
    let rvs_terrain = Path::new(&out).join("terrain-rvs-live.frag.spv");
    run(Command::new(tool(&format!("glslc{suffix}")))
        .args([
            &glsl_target,
            "-DPLUSD_RVS_LIVE=1",
            "shaders/scene/terrain.frag",
            "-o",
        ])
        .arg(&rvs_terrain));
    run(Command::new(tool(&format!("spirv-val{suffix}")))
        .args(["--target-env", &target])
        .arg(&rvs_terrain));
    // Additional MRT variants are opt-in. Existing shader binaries stay unchanged.
    for (name, flags) in [
        ("terrain-filter.frag.spv", vec![]),
        ("terrain-ray-filter.frag.spv", vec!["-DPLUSD_SOFTWARE_RT=1"]),
        (
            "terrain-path-filter.frag.spv",
            vec!["-DPLUSD_SOFTWARE_RT=1", "-DPLUSD_CINE_PATH=1"],
        ),
        (
            "world-atlas-filter.frag.spv",
            vec!["-DPLUSD_SOFTWARE_RT=1", "-DPLUSD_ATLAS_ONLY=1"],
        ),
        ("compose-path-filter.frag.spv", vec![]),
    ] {
        let file = Path::new(&out).join(name);
        let source = if name.starts_with("compose") {
            "shaders/scene/compose.frag"
        } else {
            "shaders/scene/terrain.frag"
        };
        run(Command::new(tool(&format!("glslc{suffix}")))
            .args([&glsl_target, "-DPLUSD_CINE_FILTER=1"])
            .args(flags)
            .args([source, "-o"])
            .arg(&file));
        run(Command::new(tool(&format!("spirv-val{suffix}")))
            .args(["--target-env", &target])
            .arg(&file));
    }
    // Same material source and descriptors, restricted to opaque world draws.
    let atlas = Path::new(&out).join("world-atlas.frag.spv");
    run(Command::new(tool(&format!("glslc{suffix}")))
        .args([
            &glsl_target,
            "-DPLUSD_SOFTWARE_RT=1",
            "-DPLUSD_ATLAS_ONLY=1",
            "shaders/scene/terrain.frag",
            "-o",
        ])
        .arg(&atlas));
    run(Command::new(tool(&format!("spirv-val{suffix}")))
        .args(["--target-env", &target])
        .arg(&atlas));
    let reflection = Path::new(&out).join("planar.frag.spv");
    run(Command::new(tool(&format!("glslc{suffix}")))
        .args([
            &glsl_target,
            "-DPLUSD_PLANAR=1",
            "shaders/scene/terrain.frag",
            "-o",
        ])
        .arg(&reflection));
    run(Command::new(tool(&format!("spirv-val{suffix}")))
        .args(["--target-env", &target])
        .arg(&reflection));
}

fn run(command: &mut Command) {
    let status = command.status().unwrap_or_else(|error| {
        panic!("No se pudo ejecutar {command:?}: {error}. Instala el Vulkan SDK.")
    });
    assert!(status.success(), "{command:?} terminó con {status}");
}
