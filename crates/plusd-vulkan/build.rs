use std::{env, path::Path, process::Command};

fn main() {
    if env::var_os("CARGO_FEATURE_PREVIEW").is_none() {
        return;
    }
    let out = env::var_os("OUT_DIR").expect("Cargo supplies OUT_DIR");
    println!("cargo:rerun-if-env-changed=VULKAN_SDK");
    let sdk = env::var_os("VULKAN_SDK");
    let tool = |name: &str| {
        sdk.as_ref().map_or_else(
            || name.into(),
            |sdk| Path::new(sdk).join("Bin").join(name).into_os_string(),
        )
    };
    let suffix = env::consts::EXE_SUFFIX;
    for stage in ["vert", "frag"] {
        let source = format!("shaders/scene/preview.{stage}");
        let output = Path::new(&out).join(format!("preview.{stage}.spv"));
        println!("cargo:rerun-if-changed={source}");
        run(Command::new(tool(&format!("glslc{suffix}")))
            .args(["--target-env=vulkan1.3", &source, "-o"])
            .arg(&output));
        run(Command::new(tool(&format!("spirv-val{suffix}")))
            .args(["--target-env", "vulkan1.3"])
            .arg(&output));
    }
}

fn run(command: &mut Command) {
    let status = command.status().unwrap_or_else(|error| {
        panic!("No se pudo ejecutar {command:?}: {error}. Instala el Vulkan SDK.")
    });
    assert!(status.success(), "{command:?} terminó con {status}");
}
