use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());

    let live_cfg = manifest_dir.join("..").join("firebase-config.json");
    let example_cfg = manifest_dir.join("..").join("firebase-config.example.json");
    println!("cargo:rerun-if-changed={}", live_cfg.display());
    println!("cargo:rerun-if-changed={}", example_cfg.display());
    let src_cfg = if live_cfg.exists() { &live_cfg } else { &example_cfg };
    let dst_cfg = out_dir.join("firebase-config.json");
    let cfg_bytes = std::fs::read(src_cfg).unwrap_or_else(|_| b"{}".to_vec());
    let _ = std::fs::write(&dst_cfg, cfg_bytes);

    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-changed=assets/app.manifest");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let rc_path = manifest_dir.join("assets").join("app.rc");
    let res_path = out_dir.join("app.res");

    let windres_candidates = ["windres", "windres.exe", "x86_64-w64-mingw32-windres"];
    let mut compiled = false;
    for bin in windres_candidates {
        if let Ok(status) = Command::new(bin)
            .arg("-i")
            .arg(&rc_path)
            .arg("-O")
            .arg("coff")
            .arg("-o")
            .arg(&res_path)
            .status()
        {
            if status.success() {
                compiled = true;
                break;
            }
        }
    }

    if !compiled {
        let fallback_res = manifest_dir.join("assets").join("app.res");
        if fallback_res.exists() {
            let _ = std::fs::copy(&fallback_res, &res_path);
            compiled = res_path.exists();
        }
    }

    if compiled {
        println!("cargo:rustc-link-arg-bins={}", res_path.display());
    }
}
