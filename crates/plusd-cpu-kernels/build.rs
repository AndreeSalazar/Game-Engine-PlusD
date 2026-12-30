//! Optional, independently compiled NASM leaf routines on Win64 MSVC.
use std::{env, path::PathBuf, process::Command};
fn main() {
    for (src, cfg) in [
        ("pack_win64.asm", "plusd_nasm_win64"),
        ("ash2_win64.asm", "plusd_nasm_ash2_win64"),
        ("bounds_win64.asm", "plusd_nasm_bounds_win64"),
        ("frustum_win64.asm", "plusd_nasm_frustum_win64"),
    ] {
        println!("cargo:rustc-check-cfg=cfg({cfg})");
        println!("cargo:rerun-if-changed=src/{src}");
    }
    println!("cargo:rerun-if-env-changed=PLUSD_MSVC_LIB");
    println!("cargo:rerun-if-env-changed=PLUSD_NASM");
    if env::var_os("CARGO_FEATURE_NASM").is_none() {
        return;
    }
    if env::var("TARGET").as_deref() != Ok("x86_64-pc-windows-msvc") {
        println!("cargo:warning=NASM unavailable for target; Rust fallback");
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo OUT_DIR"));
    let nasm = env::var_os("PLUSD_NASM").unwrap_or_else(|| "nasm".into());
    let Some(lib_exe) = env::var_os("PLUSD_MSVC_LIB")
        .map(PathBuf::from)
        .or_else(find_lib)
    else {
        println!("cargo:warning=MSVC librarian unavailable; Rust fallback");
        return;
    };
    let mut objects = Vec::new();
    let mut cfgs = Vec::new();
    for (source, stem, cfg) in [
        ("src/pack_win64.asm", "plusd_pack", "plusd_nasm_win64"),
        ("src/ash2_win64.asm", "plusd_ash2", "plusd_nasm_ash2_win64"),
        (
            "src/bounds_win64.asm",
            "plusd_bounds",
            "plusd_nasm_bounds_win64",
        ),
        (
            "src/frustum_win64.asm",
            "plusd_frustum",
            "plusd_nasm_frustum_win64",
        ),
    ] {
        let obj = out.join(format!("{stem}.obj"));
        if Command::new(&nasm)
            .args(["-f", "win64", source, "-o"])
            .arg(&obj)
            .status()
            .is_ok_and(|s| s.success())
        {
            objects.push(obj);
            cfgs.push(cfg);
        } else {
            println!("cargo:warning={source} unavailable; only its Rust fallback");
        }
    }
    if objects.is_empty() {
        return;
    }
    let lib = out.join("plusd_cpu_native.lib");
    if !Command::new(lib_exe)
        .arg("/nologo")
        .arg(format!("/OUT:{}", lib.display()))
        .args(&objects)
        .status()
        .is_ok_and(|s| s.success())
    {
        println!("cargo:warning=MSVC librarian failed; Rust fallback");
        return;
    }
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=plusd_cpu_native");
    for cfg in cfgs {
        println!("cargo:rustc-cfg={cfg}");
    }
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
