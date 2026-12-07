#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod installer_core;

use std::path::PathBuf;
use std::process::Command;

use eframe::egui::{self, Align, Color32, Frame, Layout, Margin, RichText, Rounding, Stroke, Vec2};

use crate::installer_core::{default_install_dir, run_install, run_uninstall, user_data_dir, InstallOptions, APP_VERSION};

static PAYLOAD_GZ: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/paddy_store_app.exe.gz"));

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lang {
    En,
    Si,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WizardStage {
    ConfigureInstall,
    InstallDone,
    ConfirmUninstall,
    UninstallDone,
}

struct SetupApp {
    lang: Lang,
    stage: WizardStage,
    install_dir_text: String,
    create_desktop: bool,
    create_start_menu: bool,
    launch_after: bool,
    delete_user_data: bool,
    installed_exe: Option<PathBuf>,
    error_msg: Option<String>,
}

impl SetupApp {
    fn new(uninstall_mode: bool) -> Self {
        let mut default_dir = default_install_dir();
        if uninstall_mode {
            if let Ok(exe) = std::env::current_exe() {
                if let Some(parent) = exe.parent() {
                    default_dir = parent.to_path_buf();
                }
            }
        }
        Self {
            lang: Lang::En,
            stage: if uninstall_mode {
                WizardStage::ConfirmUninstall
            } else {
                WizardStage::ConfigureInstall
            },
            install_dir_text: default_dir.display().to_string(),
            create_desktop: true,
            create_start_menu: true,
            launch_after: true,
            delete_user_data: false,
            installed_exe: None,
            error_msg: None,
        }
    }
}

impl eframe::App for SetupApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let page_bg = Color32::from_rgb(0xF8, 0xF6, 0xF1);
        let header_bg = Color32::from_rgb(0xFB, 0xF7, 0xEE);
        let card_bg = Color32::WHITE;
        let card_stroke = Color32::from_rgb(0xEB, 0xE2, 0xD2);
        let text_primary = Color32::from_rgb(0x1E, 0x19, 0x15);
        let text_secondary = Color32::from_rgb(0x5B, 0x52, 0x47);
        let gold = Color32::from_rgb(0xC9, 0x97, 0x2C);
        let dark_btn = Color32::from_rgb(0x2C, 0x26, 0x23);
        let crimson = Color32::from_rgb(0xBA, 0x23, 0x23);
        let green = Color32::from_rgb(0x1B, 0x6B, 0x3A);

        egui::TopBottomPanel::top("setup_header")
            .frame(
                Frame::none()
                    .fill(header_bg)
                    .inner_margin(Margin::symmetric(18.0, 12.0))
                    .stroke(Stroke::new(1.0_f32, card_stroke)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        let title = match (self.lang, self.stage) {
                            (Lang::En, WizardStage::ConfirmUninstall | WizardStage::UninstallDone) => {
                                "Paddy Store — Uninstall"
                            }
                            (Lang::Si, WizardStage::ConfirmUninstall | WizardStage::UninstallDone) => {
                                "වී ගබඩාව — ඉවත් කිරීම"
                            }
                            (Lang::En, _) => "Paddy Store Setup",
                            (Lang::Si, _) => "වී ගබඩාව ස්ථාපකය",
                        };
                        ui.label(RichText::new(title).size(19.0).strong().color(text_primary));
                        let sub = match self.lang {
                            Lang::En => format!("Standalone Windows Installer · v{}", APP_VERSION),
                            Lang::Si => format!("Windows ස්ථාපන මෘදුකාංගය · v{}", APP_VERSION),
                        };
                        ui.label(RichText::new(sub).size(12.5).color(text_secondary));
                    });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let pill_txt = match self.lang {
                            Lang::En => "සිංහල",
                            Lang::Si => "English",
                        };
                        let btn = egui::Button::new(
                            RichText::new(pill_txt).size(12.5).strong().color(text_primary),
                        )
                        .fill(Color32::from_rgb(0xEF, 0xE7, 0xD6))
                        .stroke(Stroke::new(1.0_f32, card_stroke))
                        .rounding(Rounding::same(16.0))
                        .min_size(Vec2::new(72.0, 30.0));
                        if ui.add(btn).clicked() {
                            self.lang = match self.lang {
                                Lang::En => Lang::Si,
                                Lang::Si => Lang::En,
                            };
                        }
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(Frame::none().fill(page_bg).inner_margin(Margin::same(18.0)))
            .show(ctx, |ui| {
                Frame::none()
                    .fill(card_bg)
                    .stroke(Stroke::new(1.0_f32, card_stroke))
                    .rounding(Rounding::same(16.0))
                    .inner_margin(Margin::same(18.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());

                        match self.stage {
                            WizardStage::ConfigureInstall => {
                                let intro = match self.lang {
                                    Lang::En => "Install Paddy Store on this Windows computer. All data stays 100% offline with built-in SQLite storage and automatic local backups.",
                                    Lang::Si => "මෙම Windows පරිගණකයේ වී ගබඩාව ස්ථාපනය කරන්න. සියලු දත්ත SQLite සහ ස්වයංක්‍රීය බැකප් සමඟ 100% offline ලෙස සුරැකේ.",
                                };
                                ui.label(RichText::new(intro).size(13.5).color(text_secondary));
                                ui.add_space(12.0);

                                let dir_lbl = match self.lang {
                                    Lang::En => "Install Location",
                                    Lang::Si => "ස්ථාපනය කරන ස්ථානය",
                                };
                                ui.label(RichText::new(dir_lbl).size(13.0).strong().color(text_primary));
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    let edit_w = (ui.available_width() - 96.0).max(160.0);
                                    ui.add_sized(
                                        [edit_w, 32.0],
                                        egui::TextEdit::singleline(&mut self.install_dir_text)
                                            .margin(Margin::symmetric(10.0, 7.0)),
                                    );
                                    let browse_lbl = match self.lang {
                                        Lang::En => "Browse...",
                                        Lang::Si => "තෝරන්න...",
                                    };
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(browse_lbl).size(13.0).color(text_primary),
                                            )
                                            .rounding(Rounding::same(10.0))
                                            .min_size(Vec2::new(88.0, 32.0)),
                                        )
                                        .clicked()
                                    {
                                        if let Some(dir) = rfd::FileDialog::new()
                                            .set_directory(&self.install_dir_text)
                                            .pick_folder()
                                        {
                                            self.install_dir_text = dir.display().to_string();
                                        }
                                    }
                                });

                                ui.add_space(12.0);
                                let cb1 = match self.lang {
                                    Lang::En => "Create Desktop shortcut",
                                    Lang::Si => "Desktop මත කෙටිමඟක් (Shortcut) සාදන්න",
                                };
                                let cb2 = match self.lang {
                                    Lang::En => "Create Start Menu shortcut",
                                    Lang::Si => "Start Menu හි කෙටිමඟක් සාදන්න",
                                };
                                let cb3 = match self.lang {
                                    Lang::En => "Launch Paddy Store after installation",
                                    Lang::Si => "ස්ථාපනයෙන් පසු යෙදුම විවෘත කරන්න",
                                };
                                ui.checkbox(&mut self.create_desktop, cb1);
                                ui.checkbox(&mut self.create_start_menu, cb2);
                                ui.checkbox(&mut self.launch_after, cb3);

                                if let Some(err) = &self.error_msg {
                                    ui.add_space(8.0);
                                    ui.label(RichText::new(err).size(12.5).color(crimson));
                                }

                                ui.add_space(16.0);
                                ui.horizontal(|ui| {
                                    let half = (ui.available_width() - 10.0) / 2.0;
                                    let cancel_lbl = match self.lang {
                                        Lang::En => "Cancel",
                                        Lang::Si => "අවලංගු",
                                    };
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(cancel_lbl).size(14.0).color(text_primary),
                                            )
                                            .rounding(Rounding::same(12.0))
                                            .min_size(Vec2::new(half, 40.0)),
                                        )
                                        .clicked()
                                    {
                                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                    }

                                    let install_lbl = match self.lang {
                                        Lang::En => "Install",
                                        Lang::Si => "ස්ථාපනය කරන්න",
                                    };
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(install_lbl)
                                                    .size(14.0)
                                                    .strong()
                                                    .color(Color32::from_rgb(0xFB, 0xF7, 0xEE)),
                                            )
                                            .fill(dark_btn)
                                            .rounding(Rounding::same(12.0))
                                            .min_size(Vec2::new(half, 40.0)),
                                        )
                                        .clicked()
                                    {
                                        let dir = PathBuf::from(self.install_dir_text.trim());
                                        if self.install_dir_text.trim().is_empty() {
                                            self.error_msg = Some("Please select an install folder.".to_string());
                                        } else {
                                            let opts = InstallOptions {
                                                install_dir: dir,
                                                create_desktop_shortcut: self.create_desktop,
                                                create_start_menu_shortcut: self.create_start_menu,
                                            };
                                            match run_install(PAYLOAD_GZ, &opts) {
                                                Ok(exe_path) => {
                                                    self.error_msg = None;
                                                    self.installed_exe = Some(exe_path);
                                                    self.stage = WizardStage::InstallDone;
                                                }
                                                Err(e) => self.error_msg = Some(e),
                                            }
                                        }
                                    }
                                });
                            }
                            WizardStage::InstallDone => {
                                let ok_title = match self.lang {
                                    Lang::En => "Installation Complete!",
                                    Lang::Si => "ස්ථාපනය සම්පූර්ණයි!",
                                };
                                ui.label(RichText::new(ok_title).size(17.0).strong().color(green));
                                ui.add_space(6.0);
                                let details = match self.lang {
                                    Lang::En => format!(
                                        "Paddy Store has been installed to:\n{}",
                                        self.install_dir_text
                                    ),
                                    Lang::Si => format!(
                                        "වී ගබඩාව මෙම ස්ථානයේ ස්ථාපනය කරන ලදී:\n{}",
                                        self.install_dir_text
                                    ),
                                };
                                ui.label(RichText::new(details).size(13.5).color(text_secondary));
                                ui.add_space(18.0);

                                let finish_lbl = match self.lang {
                                    Lang::En => "Finish",
                                    Lang::Si => "අවසන්",
                                };
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(finish_lbl)
                                                .size(14.0)
                                                .strong()
                                                .color(Color32::from_rgb(0x1C, 0x16, 0x11)),
                                        )
                                        .fill(gold)
                                        .rounding(Rounding::same(12.0))
                                        .min_size(Vec2::new(ui.available_width(), 40.0)),
                                    )
                                    .clicked()
                                {
                                    if self.launch_after {
                                        if let Some(exe) = &self.installed_exe {
                                            let _ = Command::new(exe).spawn();
                                        }
                                    }
                                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                }
                            }
                            WizardStage::ConfirmUninstall => {
                                let msg = match self.lang {
                                    Lang::En => format!(
                                        "This will uninstall Paddy Store from:\n{}\n\nYour stored ledger records stay safe unless you check the option below.",
                                        self.install_dir_text
                                    ),
                                    Lang::Si => format!(
                                        "මෙම ස්ථානයෙන් වී ගබඩාව ඉවත් කෙරේ:\n{}\n\nපහත කොටුව තෝරා නොමැති නම් ඔබේ දත්ත සුරක්ෂිතව පවතී.",
                                        self.install_dir_text
                                    ),
                                };
                                ui.label(RichText::new(msg).size(13.5).color(text_secondary));
                                ui.add_space(10.0);

                                let data_lbl = match self.lang {
                                    Lang::En => format!(
                                        "Also remove stored ledger data ({})",
                                        user_data_dir().display()
                                    ),
                                    Lang::Si => format!(
                                        "ගබඩා කළ සියලු දත්තද මකන්න ({})",
                                        user_data_dir().display()
                                    ),
                                };
                                ui.checkbox(&mut self.delete_user_data, data_lbl);

                                if let Some(err) = &self.error_msg {
                                    ui.add_space(8.0);
                                    ui.label(RichText::new(err).size(12.5).color(crimson));
                                }

                                ui.add_space(16.0);
                                ui.horizontal(|ui| {
                                    let half = (ui.available_width() - 10.0) / 2.0;
                                    let cancel_lbl = match self.lang {
                                        Lang::En => "Cancel",
                                        Lang::Si => "අවලංගු",
                                    };
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(cancel_lbl).size(14.0).color(text_primary),
                                            )
                                            .rounding(Rounding::same(12.0))
                                            .min_size(Vec2::new(half, 40.0)),
                                        )
                                        .clicked()
                                    {
                                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                    }

                                    let un_lbl = match self.lang {
                                        Lang::En => "Uninstall",
                                        Lang::Si => "ඉවත් කරන්න",
                                    };
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(un_lbl).size(14.0).strong().color(Color32::WHITE),
                                            )
                                            .fill(crimson)
                                            .rounding(Rounding::same(12.0))
                                            .min_size(Vec2::new(half, 40.0)),
                                        )
                                        .clicked()
                                    {
                                        let dir = PathBuf::from(self.install_dir_text.trim());
                                        match run_uninstall(&dir, self.delete_user_data) {
                                            Ok(()) => {
                                                self.error_msg = None;
                                                self.stage = WizardStage::UninstallDone;
                                            }
                                            Err(e) => self.error_msg = Some(e),
                                        }
                                    }
                                });
                            }
                            WizardStage::UninstallDone => {
                                let done_title = match self.lang {
                                    Lang::En => "Paddy Store Uninstalled",
                                    Lang::Si => "වී ගබඩාව ඉවත් කරන ලදී",
                                };
                                ui.label(RichText::new(done_title).size(17.0).strong().color(green));
                                ui.add_space(16.0);
                                let close_lbl = match self.lang {
                                    Lang::En => "Close",
                                    Lang::Si => "වසන්න",
                                };
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(close_lbl).size(14.0).strong().color(text_primary),
                                        )
                                        .rounding(Rounding::same(12.0))
                                        .min_size(Vec2::new(ui.available_width(), 40.0)),
                                    )
                                    .clicked()
                                {
                                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                }
                            }
                        }
                    });
            });
    }
}

fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let mut added_nirmala = false;
    for path in [r"C:\Windows\Fonts\Nirmala.ttc", r"C:\Windows\Fonts\Nirmala.ttf"] {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("Nirmala".to_owned(), egui::FontData::from_owned(bytes).into());
            added_nirmala = true;
            break;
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
    }
    ctx.set_fonts(fonts);
}

fn load_icon() -> Option<egui::IconData> {
    let bytes: &[u8] = include_bytes!("../../../app/src/main/res/mipmap-xxxhdpi/ic_launcher.png");
    let img = image::load_from_memory(bytes).ok()?.into_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let silent = args.iter().any(|a| a.eq_ignore_ascii_case("/S") || a == "--silent");
    let uninstall = args.iter().any(|a| a == "--uninstall");

    if silent && !uninstall {
        let dir = default_install_dir();
        let opts = InstallOptions {
            install_dir: dir,
            create_desktop_shortcut: true,
            create_start_menu_shortcut: true,
        };
        if let Err(e) = run_install(PAYLOAD_GZ, &opts) {
            eprintln!("Silent install failed: {}", e);
            std::process::exit(1);
        }
        return Ok(());
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([520.0, 360.0])
        .with_resizable(false)
        .with_title("Paddy Store Setup — v1.16.0");

    if let Some(icon) = load_icon() {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Paddy Store Setup",
        options,
        Box::new(move |cc| {
            configure_fonts(&cc.egui_ctx);
            Ok(Box::new(SetupApp::new(uninstall)))
        }),
    )
}
