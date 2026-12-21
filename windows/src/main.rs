#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod auto_translate;
mod backup;
mod db;
mod firebase;
mod formatters;
mod i18n;
mod models;
mod report;
mod sinhala_render;
mod theme;
mod validation;
mod winhttp;

use std::path::PathBuf;

use eframe::egui;

use crate::app::PaddyStoreApp;
use crate::db::StoreDb;

fn resolve_data_dir() -> PathBuf {
    let args: Vec<String> = std::env::args().collect();
    if let Some(pos) = args.iter().position(|a| a == "--data-dir") {
        if let Some(val) = args.get(pos + 1) {
            return PathBuf::from(val);
        }
    }
    if let Some(proj) = directories::ProjectDirs::from("com", "temple", "PaddyStore") {
        return proj.data_local_dir().to_path_buf();
    }
    std::env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("paddy_store_data")
}

fn load_app_icon() -> Option<egui::IconData> {
    let icon_bytes: &[u8] = include_bytes!("../../app/src/main/res/mipmap-xxxhdpi/ic_launcher.png");
    let img = image::load_from_memory(icon_bytes).ok()?.into_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    let mut added_nirmala = false;
    let regular_candidates = [
        r"C:\Windows\Fonts\Nirmala.ttc",
        r"C:\Windows\Fonts\Nirmala.ttf",
    ];
    for path in regular_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("Nirmala".to_owned(), egui::FontData::from_owned(bytes).into());
            added_nirmala = true;
            break;
        }
    }

    if !added_nirmala {
        if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\iskpota.ttf") {
            fonts
                .font_data
                .insert("Nirmala".to_owned(), egui::FontData::from_owned(bytes).into());
            added_nirmala = true;
        }
    }

    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
        fonts
            .font_data
            .insert("SegoeUI".to_owned(), egui::FontData::from_owned(bytes).into());
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .insert(0, "SegoeUI".to_owned());
    }

    if added_nirmala {
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .push("Nirmala".to_owned());
        fonts
            .families
            .entry(egui::FontFamily::Monospace)
            .or_default()
            .push("Nirmala".to_owned());
    }

    ctx.set_fonts(fonts);
}

fn main() -> eframe::Result<()> {
    let dir = resolve_data_dir();
    let db_path = dir.join("paddy_store.db");
    let db = StoreDb::open(&db_path).expect("Failed to initialize SQLite database");

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1280.0, 820.0])
        .with_min_inner_size([860.0, 600.0])
        .with_title("Paddy Store");

    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Paddy Store",
        options,
        Box::new(move |cc| {
            configure_fonts(&cc.egui_ctx);
            Ok(Box::new(PaddyStoreApp::new(cc, db, dir)))
        }),
    )
}
