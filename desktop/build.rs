use std::env;
use std::path::PathBuf;
use std::process::Command;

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
        let status = Command::new("rc.exe")
            .current_dir(&assets_dir)
            .args(["/nologo", "/fo"])
            .arg(&out_res)
            .arg(&rc_path)
            .status()
            .or_else(|_| {
                Command::new("llvm-rc")
                    .current_dir(&assets_dir)
                    .arg("/fo")
                    .arg(&out_res)
                    .arg(&rc_path)
                    .status()
            })
            .expect("failed to invoke rc.exe or llvm-rc to compile assets/app.rc");
        if !status.success() {
            panic!("resource compiler failed with exit status {status}");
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
