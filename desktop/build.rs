use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn find_msvc_rc() -> PathBuf {
    if Command::new("rc.exe")
        .arg("/?")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok()
    {
        return PathBuf::from("rc.exe");
    }

    for env_key in ["ProgramFiles(x86)", "ProgramFiles"] {
        let Some(base) = env::var_os(env_key) else {
            continue;
        };
        let bin_dir = PathBuf::from(base).join("Windows Kits").join("10").join("bin");
        let Ok(entries) = fs::read_dir(&bin_dir) else {
            continue;
        };
        let mut versions: Vec<String> = entries
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|name| name.starts_with("10."))
            .collect();
        versions.sort_by(|a, b| b.cmp(a));
        for ver in versions {
            let candidate = bin_dir.join(ver).join("x64").join("rc.exe");
            if candidate.exists() {
                return candidate;
            }
        }
    }

    PathBuf::from("llvm-rc")
}

fn main() {
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=assets/logo.svg");
    println!("cargo:rerun-if-changed=assets/tray-32.rgba");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let assets_dir = manifest_dir.join("assets");
    let rc_path = assets_dir.join("app.rc");
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();

    if target_env == "msvc" {
        let out_res = out_dir.join("app.res");
        let rc_bin = find_msvc_rc();
        let status = Command::new(&rc_bin)
            .current_dir(&assets_dir)
            .args(["/nologo", "/fo"])
            .arg(&out_res)
            .arg(&rc_path)
            .status()
            .unwrap_or_else(|e| panic!("failed to invoke {} to compile assets/app.rc: {e}", rc_bin.display()));
        if !status.success() {
            panic!("resource compiler {} failed with exit status {status}", rc_bin.display());
        }
        println!(
            "cargo:rustc-link-arg-bin=clash-traffic-stats-desktop={}",
            out_res.display()
        );
    } else {
        let out_obj = out_dir.join("app.o");
        let status = Command::new("windres")
            .current_dir(&assets_dir)
            .args(["--input"])
            .arg(&rc_path)
            .args(["--output"])
            .arg(&out_obj)
            .args(["--output-format=coff"])
            .status()
            .expect("failed to invoke windres to compile assets/app.rc");
        if !status.success() {
            panic!("windres failed with exit status {status}");
        }
        println!(
            "cargo:rustc-link-arg-bin=clash-traffic-stats-desktop={}",
            out_obj.display()
        );
    }
}
