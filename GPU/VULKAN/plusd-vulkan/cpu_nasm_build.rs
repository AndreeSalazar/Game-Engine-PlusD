//! Optional NASM Win64 leaf routine; unavailable toolchain keeps Rust portable.
use std::{env, path::PathBuf, process::Command};
pub fn configure() {
    println!("cargo:rustc-check-cfg=cfg(plusd_nasm_win64)");
    println!("cargo:rerun-if-changed=src/scene/pack_win64.asm");
    println!("cargo:rerun-if-env-changed=PLUSD_MSVC_LIB");
    println!("cargo:rerun-if-env-changed=PLUSD_NASM");
    if env::var_os("CARGO_FEATURE_CPU_NASM").is_none() {
        return;
    }
    if env::var("TARGET").as_deref() != Ok("x86_64-pc-windows-msvc") {
        println!("cargo:warning=NASM candidate unavailable on this target; Rust fallback");
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo OUT_DIR"));
    let obj = out.join("plusd_pack.obj");
    let lib = out.join("plusd_pack.lib");
    let nasm = env::var_os("PLUSD_NASM").unwrap_or_else(|| "nasm".into());
    let lib_exe = env::var_os("PLUSD_MSVC_LIB")
        .map(PathBuf::from)
        .or_else(find_lib);
    let Some(lib_exe) = lib_exe else {
        println!("cargo:warning=MSVC librarian unavailable; Rust fallback");
        return;
    };
    if !Command::new(nasm)
        .args(["-f", "win64", "src/scene/pack_win64.asm", "-o"])
        .arg(&obj)
        .status()
        .is_ok_and(|s| s.success())
    {
        println!("cargo:warning=NASM failed or missing; Rust fallback");
        return;
    }
    if !Command::new(lib_exe)
        .arg("/nologo")
        .arg(format!("/OUT:{}", lib.display()))
        .arg(&obj)
        .status()
        .is_ok_and(|s| s.success())
    {
        println!("cargo:warning=MSVC librarian failed; Rust fallback");
        return;
    }
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=plusd_pack");
    println!("cargo:rustc-cfg=plusd_nasm_win64");
}
fn find_lib() -> Option<PathBuf> {
    let pf = env::var_os("ProgramFiles(x86)")?;
    let vswhere = PathBuf::from(pf).join("Microsoft Visual Studio/Installer/vswhere.exe");
    let o = Command::new(vswhere)
        .args([
            "-latest",
            "-products",
            "*",
            "-requires",
            "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
            "-find",
            "VC\\Tools\\MSVC\\**\\bin\\Hostx64\\x64\\lib.exe",
            "-utf8",
        ])
        .output()
        .ok()?;
    if !o.status.success() {
        return None;
    }
    String::from_utf8_lossy(&o.stdout)
        .lines()
        .map(|s| PathBuf::from(s.trim()))
        .rfind(|p| p.is_file())
}
