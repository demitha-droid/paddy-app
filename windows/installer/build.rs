use std::env;
use std::fs::File;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::Command;

use flate2::write::GzEncoder;
use flate2::Compression;

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());

    let app_exe = manifest_dir
        .parent()
        .unwrap()
        .join("target")
        .join("release")
        .join("paddy-store-windows.exe");

    println!("cargo:rerun-if-changed={}", app_exe.display());
    println!("cargo:rerun-if-changed=assets/setup.rc");
    println!("cargo:rerun-if-changed=../assets/app.ico");

    let compressed_out = out_dir.join("paddy_store_app.exe.gz");
    if app_exe.exists() {
        let mut src = File::open(&app_exe).expect("Failed to open paddy-store-windows.exe");
        let mut raw = Vec::new();
        src.read_to_end(&mut raw).expect("Failed to read paddy-store-windows.exe");

        let dest = File::create(&compressed_out).expect("Failed to create compressed payload");
        let mut encoder = GzEncoder::new(dest, Compression::best());
        encoder.write_all(&raw).expect("Failed to compress exe");
        encoder.finish().expect("Failed to finalize gzip payload");
    } else if env::var("CARGO_CFG_TEST").is_err() {
        panic!(
            "Main binary missing at {}. Build windows release binary first.",
            app_exe.display()
        );
    } else {
        // Fallback placeholder when running unit tests before release exe exists.
        let dest = File::create(&compressed_out).unwrap();
        let mut encoder = GzEncoder::new(dest, Compression::fast());
        let _ = encoder.write_all(b"test-payload");
        let _ = encoder.finish();
    }

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let rc_path = manifest_dir.join("assets").join("setup.rc");
        let res_path = out_dir.join("setup.res");
        let windres_candidates = ["windres", "windres.exe", "x86_64-w64-mingw32-windres"];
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
                    println!("cargo:rustc-link-arg-bins={}", res_path.display());
                    break;
                }
            }
        }
    }
}
