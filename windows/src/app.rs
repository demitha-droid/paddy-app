use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::{Datelike, Local};
use eframe::egui::epaint::PathShape;
use eframe::egui::{
    self, Align, Color32, Frame, Key, Layout, Margin, Pos2, Rect, Rounding, Sense, Stroke, Vec2,
};

use crate::backup;
use crate::db::{StoreDb, MACHINE_SERVICE_INTERVAL_KG};
use crate::firebase::{self, FirebaseSyncClient, SyncEvent};
use crate::formatters;
use crate::i18n;
use crate::models::{
    AppPrefs, Commodity, HistoryItem, Lang, LedgerEntry, MillingDetail, PeriodSummary, Section,
    StockBalances, ThemeMode,
};
use crate::report;
use crate::sinhala_render;
use crate::theme::{self, Palette};
use crate::validation;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RiceFormMode {
    OfferingIn,
    IssueOut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SummaryMode {
    Monthly,
    Yearly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HistoryFilter {
    All,
    Paddy,
    Rice,
    Broken,
    Husk,
    Milling,
}

struct ToastState {
    message: String,
    is_error: bool,
    expires_at: Instant,
}

struct CorrectDialogState {
    commodity: Commodity,
    date: String,
    kg_input: String,
    bags_input: String,
    note: String,
    error: Option<String>,
}

enum DetailModal {
    Ledger(LedgerEntry),
    Milling(MillingDetail),
}

pub struct PaddyStoreApp {
    db: StoreDb,
    data_dir: PathBuf,
    prefs: AppPrefs,
    section: Section,

    balances: StockBalances,
    service_progress_kg: f64,
    recent_history: Vec<HistoryItem>,
    full_history: Vec<HistoryItem>,
    current_month_summary: PeriodSummary,
    varieties: Vec<String>,
    destinations: Vec<String>,
    donor_names: Vec<String>,

    // Firebase & Editor Mode (starts in View-Only Mode by default)
    firebase: Arc<FirebaseSyncClient>,
    is_editor: bool,
    editor_email: Option<String>,
    show_editor_login: bool,
    login_email: String,
    login_password: String,
    login_error: Option<String>,
    login_busy: bool,

    // Modals
    correct_dialog: Option<CorrectDialogState>,
    detail_modal: Option<DetailModal>,
    detail_error: Option<String>,
    reset_step: u8,

    // Forms
    paddy_date: String,
    paddy_variety: String,
    paddy_bags: String,
    paddy_kg: String,
    paddy_donor_name: String,
    paddy_donor_phone: String,
    paddy_donor_address: String,
    paddy_note: String,

    rice_mode: RiceFormMode,
    rice_date: String,
    rice_label: String,
    rice_kg: String,
    rice_note: String,

    broken_date: String,
    broken_dest: String,
    broken_kg: String,
    broken_note: String,

    husk_date: String,
    husk_dest: String,
    husk_bags: String,
    husk_note: String,

    mill_date: String,
    mill_paddy_kg: String,
    mill_paddy_bags: String,
    mill_rice_kg: String,
    mill_broken_kg: String,
    mill_husk_bags: String,
    mill_service_done: bool,
    mill_note: String,

    // History Filter
    history_filter: HistoryFilter,
    history_search: String,

    // Summary & Report
    summary_mode: SummaryMode,
    summary_year: i32,
    summary_month: u32,
    summary_data: PeriodSummary,
    cached_report_text: String,

    auto_backup_status: String,
    toast: Option<ToastState>,
    pending_theme: Option<ThemeMode>,
    applied_window_lang: Option<Lang>,
    applied_window_theme: Option<ThemeMode>,
    screenshot_out: Option<PathBuf>,
    screenshot_frame: u8,
}

impl PaddyStoreApp {
    pub fn new(cc: &eframe::CreationContext<'_>, db: StoreDb, data_dir: PathBuf) -> Self {
        let prefs = load_prefs(&data_dir);
        theme::apply_theme(&cc.egui_ctx, prefs.theme);
        let firebase = FirebaseSyncClient::start(data_dir.clone(), cc.egui_ctx.clone());

        let now = Local::now();
        let today = formatters::today_iso();

        let mut app = Self {
            db,
            data_dir,
            prefs,
            section: Section::Dashboard,
            balances: StockBalances::default(),
            service_progress_kg: 0.0,
            recent_history: Vec::new(),
            full_history: Vec::new(),
            current_month_summary: PeriodSummary::default(),
            varieties: Vec::new(),
            destinations: Vec::new(),
            donor_names: Vec::new(),

            firebase,
            is_editor: false,
            editor_email: None,
            show_editor_login: false,
            login_email: String::new(),
            login_password: String::new(),
            login_error: None,
            login_busy: false,

            correct_dialog: None,
            detail_modal: None,
            detail_error: None,
            reset_step: 0,

            paddy_date: today.clone(),
            paddy_variety: String::new(),
            paddy_bags: String::new(),
            paddy_kg: String::new(),
            paddy_donor_name: String::new(),
            paddy_donor_phone: String::new(),
            paddy_donor_address: String::new(),
            paddy_note: String::new(),

            rice_mode: RiceFormMode::OfferingIn,
            rice_date: today.clone(),
            rice_label: String::new(),
            rice_kg: String::new(),
            rice_note: String::new(),

            broken_date: today.clone(),
            broken_dest: String::new(),
            broken_kg: String::new(),
            broken_note: String::new(),

            husk_date: today.clone(),
            husk_dest: String::new(),
            husk_bags: String::new(),
            husk_note: String::new(),

            mill_date: today,
            mill_paddy_kg: String::new(),
            mill_paddy_bags: String::new(),
            mill_rice_kg: String::new(),
            mill_broken_kg: String::new(),
            mill_husk_bags: String::new(),
            mill_service_done: false,
            mill_note: String::new(),

            history_filter: HistoryFilter::All,
            history_search: String::new(),

            summary_mode: SummaryMode::Monthly,
            summary_year: now.year(),
            summary_month: now.month(),
            summary_data: PeriodSummary::default(),
            cached_report_text: String::new(),
            auto_backup_status: String::new(),
            toast: None,
            pending_theme: None,
            applied_window_lang: None,
            applied_window_theme: None,
            screenshot_out: parse_cli_arg("--screenshot-out").map(PathBuf::from),
            screenshot_frame: 0,
        };

        if let Some(sec_name) = parse_cli_arg("--section") {
            app.section = match sec_name.as_str() {
                "paddy" => Section::Paddy,
                "rice" => Section::Rice,
                "broken" => Section::Broken,
                "husk" => Section::Husk,
                "milling" => Section::Milling,
                "summary" => Section::Summary,
                "history" => Section::History,
                "report" => Section::Report,
                "backup" => Section::Backup,
                "settings" => Section::Settings,
                _ => Section::Dashboard,
            };
        }

        app.reload_all();
        app.write_auto_backup();
        app
    }

    fn lang(&self) -> Lang {
        self.prefs.lang
    }

    fn auto_backup_path(&self) -> PathBuf {
        self.data_dir
            .join("auto-backup")
            .join("paddy-store-auto-backup.json")
    }

    fn set_toast(&mut self, message: impl Into<String>, is_error: bool) {
        self.toast = Some(ToastState {
            message: message.into(),
            is_error,
            expires_at: Instant::now() + Duration::from_secs(4),
        });
    }

    fn reload_all(&mut self) {
        if let Ok(b) = self.db.get_balances() {
            self.balances = b;
        }
        if let Ok(s) = self.db.get_machine_service_progress_kg() {
            self.service_progress_kg = s;
        }
        if let Ok(h) = self.db.get_history(10) {
            self.recent_history = h;
        }
        if let Ok(all) = self.db.get_history(400) {
            self.full_history = all;
        }
        if let Ok(v) = self.db.get_distinct_varieties() {
            self.varieties = v;
        }
        if let Ok(d) = self.db.get_distinct_destinations() {
            self.destinations = d;
        }
        if let Ok(dn) = self.db.get_distinct_donor_names() {
            self.donor_names = dn;
        }
        self.refresh_summary_and_report();
    }

    fn refresh_summary_and_report(&mut self) {
        let prefix = match self.summary_mode {
            SummaryMode::Monthly => format!("{:04}-{:02}", self.summary_year, self.summary_month),
            SummaryMode::Yearly => format!("{:04}", self.summary_year),
        };
        if let Ok(s) = self.db.get_period_summary(&prefix) {
            self.summary_data = s;
        }

        let now = Local::now();
        let cur_month_prefix = format!("{:04}-{:02}", now.year(), now.month());
        let cur_year_prefix = format!("{:04}", now.year());
        let monthly = self.db.get_period_summary(&cur_month_prefix).unwrap_or_default();
        self.current_month_summary = monthly.clone();
        let yearly = self.db.get_period_summary(&cur_year_prefix).unwrap_or_default();
        let month_label = format!(
            "{} {}",
            formatters::month_full(self.lang(), now.month()),
            now.year()
        );
        self.cached_report_text = report::generate_report(
            self.lang(),
            &formatters::today_iso(),
            &month_label,
            &cur_year_prefix,
            &monthly,
            &yearly,
            &self.balances,
        );
    }

    fn write_auto_backup(&mut self) {
        let path = self.auto_backup_path();
        match self.db.export_snapshot() {
            Ok(snap) => match backup::write_atomic_backup_file(&path, &snap) {
                Ok(()) => {
                    self.auto_backup_status = format!(
                        "{} ({} records · {})",
                        path.display(),
                        snap.ledger_entries.len() + snap.millings.len(),
                        Local::now().format("%H:%M:%S")
                    );
                }
                Err(e) => self.auto_backup_status = format!("Auto-backup error: {}", e),
            },
            Err(e) => self.auto_backup_status = format!("Auto-backup query error: {}", e),
        }
    }

    fn after_mutation(&mut self, msg: impl Into<String>) {
        self.reload_all();
        self.write_auto_backup();
        if self.is_editor {
            if let Ok(snap) = self.db.export_snapshot() {
                self.firebase
                    .queue_editor_push(&snap, &self.balances, self.service_progress_kg);
            }
        }
        self.set_toast(msg, false);
    }

    fn is_editor_section(section: Section) -> bool {
        matches!(
            section,
            Section::Paddy | Section::Rice | Section::Broken | Section::Husk | Section::Milling
        )
    }

    fn open_editor_login(&mut self) {
        self.login_error = None;
        self.login_password.clear();
        self.show_editor_login = true;
    }

    fn process_firebase_events(&mut self) {
        let lang = self.lang();
        while let Some(ev) = self.firebase.try_recv_event() {
            match ev {
                SyncEvent::AuthUpdated {
                    is_editor,
                    email,
                    unauthorized,
                } => {
                    let was_editor = self.is_editor;
                    self.is_editor = is_editor;
                    self.editor_email = email;
                    if !is_editor && Self::is_editor_section(self.section) {
                        self.navigate_to(Section::Dashboard);
                    }
                    if unauthorized {
                        self.set_toast("Not an authorized editor device.", true);
                    } else if was_editor && !is_editor {
                        self.set_toast(i18n::toast_signed_out(lang), false);
                    }
                }
                SyncEvent::SignInResult { ok, email, error } => {
                    self.login_busy = false;
                    if ok {
                        self.is_editor = true;
                        self.editor_email = email.clone();
                        self.show_editor_login = false;
                        self.login_password.clear();
                        self.login_error = None;
                        let who = email.as_deref().unwrap_or("editor");
                        self.set_toast(i18n::toast_editor_unlocked(lang, who), false);
                    } else {
                        self.login_error = error;
                    }
                }
                SyncEvent::PasswordResetResult { ok, error } => {
                    self.login_busy = false;
                    if ok {
                        self.login_error = None;
                        self.set_toast(i18n::msg_password_reset_sent(lang), false);
                    } else {
                        self.login_error = error;
                    }
                }
                SyncEvent::RemoteSnapshot {
                    snapshot,
                    remote_initialized,
                } => {
                    match firebase::apply_cloud_snapshot_if_changed(
                        &mut self.db,
                        &snapshot,
                        remote_initialized,
                    ) {
                        Ok(true) => {
                            self.reload_all();
                            self.write_auto_backup();
                        }
                        Ok(false) => {}
                        Err(e) => self.set_toast(e, true),
                    }
                }
            }
        }
    }

    fn switch_lang(&mut self, lang: Lang) {
        self.prefs.lang = lang;
        save_prefs(&self.data_dir, &self.prefs);
        self.refresh_summary_and_report();
    }

    fn request_theme_switch(&mut self, mode: ThemeMode) {
        if self.prefs.theme != mode {
            self.pending_theme = Some(mode);
        }
    }

    fn open_correct_dialog(&mut self, commodity: Commodity) {
        let (kg_s, bags_s) = match commodity {
            Commodity::Paddy => (
                formatters::format_plain_kg_input(self.balances.paddy_kg),
                self.balances.paddy_bags.to_string(),
            ),
            Commodity::Rice => (
                formatters::format_plain_kg_input(self.balances.rice_kg),
                String::new(),
            ),
            Commodity::Broken => (
                formatters::format_plain_kg_input(self.balances.broken_kg),
                String::new(),
            ),
            Commodity::Husk => (String::new(), self.balances.husk_bags.to_string()),
        };
        self.correct_dialog = Some(CorrectDialogState {
            commodity,
            date: formatters::today_iso(),
            kg_input: kg_s,
            bags_input: bags_s,
            note: String::new(),
            error: None,
        });
    }

    fn navigate_to(&mut self, section: Section) {
        if !self.is_editor && Self::is_editor_section(section) {
            self.section = Section::Dashboard;
            return;
        }
        self.section = section;
        if matches!(section, Section::Summary | Section::Report) {
            self.refresh_summary_and_report();
        }
    }
}

impl eframe::App for PaddyStoreApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(mode) = self.pending_theme.take() {
            self.prefs.theme = mode;
            save_prefs(&self.data_dir, &self.prefs);
            theme::apply_theme(ctx, mode);
            self.applied_window_theme = None;
            ctx.request_repaint();
        }

        let cur_lang = self.lang();
        if self.applied_window_lang != Some(cur_lang) {
            self.applied_window_lang = Some(cur_lang);
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(
                i18n::app_name(cur_lang).to_string(),
            ));
        }

        if self.applied_window_theme != Some(self.prefs.theme) {
            if theme::apply_windows_titlebar_theme(self.prefs.theme) {
                self.applied_window_theme = Some(self.prefs.theme);
            }
        }

        self.process_firebase_events();

        if let Some(t) = &self.toast {
            if Instant::now() >= t.expires_at {
                self.toast = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(250));
            }
        }

        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if self.show_editor_login && !self.login_busy {
                self.show_editor_login = false;
            } else if self.reset_step > 0 {
                self.reset_step = 0;
            } else if self.detail_modal.is_some() {
                self.detail_modal = None;
                self.detail_error = None;
            } else if self.correct_dialog.is_some() {
                self.correct_dialog = None;
            } else if self.section != Section::Dashboard {
                self.navigate_to(Section::Dashboard);
            }
        }

        let p = theme::palette(self.prefs.theme);

        // Full-Height Left Navigation Sidebar
        egui::SidePanel::left("desktop_sidebar")
            .resizable(false)
            .exact_width(236.0)
            .frame(
                Frame::none()
                    .fill(p.sidebar_bg)
                    .inner_margin(Margin::symmetric(14.0, 16.0))
                    .stroke(Stroke::new(1.0_f32, p.divider)),
            )
            .show(ctx, |ui| {
                self.draw_sidebar(ui, &p);
            });

        // Clean Top Action Header (for main content pane)
        egui::TopBottomPanel::top("top_header")
            .frame(
                Frame::none()
                    .fill(p.header_bg)
                    .inner_margin(Margin::symmetric(24.0, 12.0))
                    .stroke(Stroke::new(1.0_f32, p.divider)),
            )
            .show(ctx, |ui| {
                self.draw_header(ui, &p);
            });

        // Full-Canvas Main Area (fills 100% of remaining width & height seamlessly)
        egui::CentralPanel::default()
            .frame(Frame::none().fill(p.page_bg).inner_margin(Margin {
                left: 24.0,
                right: 24.0,
                top: 18.0,
                bottom: 18.0,
            }))
            .show(ctx, |ui| {
                if let Some(toast) = &self.toast {
                    let bg = if toast.is_error {
                        p.accent_crimson.gamma_multiply(0.14)
                    } else {
                        p.accent_green.gamma_multiply(0.14)
                    };
                    let fg = if toast.is_error {
                        p.accent_crimson
                    } else {
                        p.accent_green
                    };
                    Frame::none()
                        .fill(bg)
                        .stroke(Stroke::new(1.0_f32, fg))
                        .rounding(Rounding::same(10.0))
                        .inner_margin(Margin::symmetric(14.0, 9.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            txt(ui, &toast.message, 13.5, true, fg);
                        });
                    ui.add_space(12.0);
                }

                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let active_section = if !self.is_editor && Self::is_editor_section(self.section) {
                            Section::Dashboard
                        } else {
                            self.section
                        };
                        match active_section {
                            Section::Dashboard => self.draw_dashboard(ui, &p),
                            Section::Paddy => self.draw_paddy_in(ui, &p),
                            Section::Rice => self.draw_rice(ui, &p),
                            Section::Broken => self.draw_broken_out(ui, &p),
                            Section::Husk => self.draw_husk_out(ui, &p),
                            Section::Milling => self.draw_milling(ui, &p),
                            Section::Summary => self.draw_summary(ui, &p),
                            Section::History => self.draw_history(ui, &p),
                            Section::Report => self.draw_report(ui, &p),
                            Section::Backup => self.draw_backup(ui, &p),
                            Section::Settings => self.draw_settings(ui, &p),
                        }
                        ui.add_space(12.0);
                    });
            });

        self.draw_correct_modal(ctx, &p);
        self.draw_detail_modal(ctx, &p);
        self.draw_reset_modals(ctx, &p);
        self.draw_editor_login_modal(ctx, &p);

        if let Some(out_path) = self.screenshot_out.clone() {
            self.screenshot_frame = self.screenshot_frame.saturating_add(1);
            if self.screenshot_frame == 3 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
            }
            let captured = ctx.input(|i| {
                i.events.iter().find_map(|ev| match ev {
                    egui::Event::Screenshot { image, .. } => Some(image.clone()),
                    _ => None,
                })
            });
            if let Some(img) = captured {
                let rgba: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
                let _ = image::save_buffer(
                    &out_path,
                    &rgba,
                    img.width() as u32,
                    img.height() as u32,
                    image::ColorType::Rgba8,
                );
                self.screenshot_out = None;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else {
                ctx.request_repaint();
            }
        }
    }
}

impl PaddyStoreApp {
    fn draw_sidebar(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let lang = self.lang();

        // Brand Identity (Serene 3-petal Lotus + App Name)
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(38.0, 38.0), Sense::hover());
            draw_lotus_emblem(ui.painter(), rect, p);
            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                txt(ui, i18n::app_name(lang), 16.5, true, p.sidebar_text);
                txt(ui, i18n::sidebar_subtitle(lang), 11.0, false, p.sidebar_muted);
            });
        });

        ui.add_space(14.0);

        // Reserve space for pinned bottom Service Meter + Theme pills so nav never clips/collides
        let footer_reserve = 104.0;
        let nav_height = (ui.available_height() - footer_reserve).max(120.0);
        egui::ScrollArea::vertical()
            .id_salt("sidebar_nav_scroll")
            .max_height(nav_height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                txt(
                    ui,
                    match lang {
                        Lang::En => "OPERATIONS",
                        Lang::Si => "මෙහෙයුම්",
                    },
                    10.5,
                    true,
                    p.sidebar_muted,
                );
                ui.add_space(4.0);

                let ops: &[Section] = if self.is_editor {
                    &[
                        Section::Dashboard,
                        Section::Paddy,
                        Section::Rice,
                        Section::Broken,
                        Section::Husk,
                        Section::Milling,
                    ]
                } else {
                    &[Section::Dashboard]
                };
                for &sec in ops {
                    if sidebar_nav_btn(ui, i18n::section_title(lang, sec), self.section == sec, p)
                        .clicked()
                    {
                        self.navigate_to(sec);
                    }
                }

                ui.add_space(14.0);
                txt(
                    ui,
                    match lang {
                        Lang::En => "RECORDS & TOOLS",
                        Lang::Si => "වාර්තා සහ මෙවලම්",
                    },
                    10.5,
                    true,
                    p.sidebar_muted,
                );
                ui.add_space(4.0);

                let tools = [
                    Section::Summary,
                    Section::History,
                    Section::Report,
                    Section::Backup,
                    Section::Settings,
                ];
                for sec in tools {
                    if sidebar_nav_btn(ui, i18n::section_title(lang, sec), self.section == sec, p)
                        .clicked()
                    {
                        self.navigate_to(sec);
                    }
                }
            });

        // Pin bottom quick theme & live service status cleanly inside sidebar bounds
        ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
            ui.add_space(2.0);
            let avail_w = ui.available_width();
            let gap = 6.0_f32;
            let btn_w = ((avail_w - 2.0 * gap) / 3.0).floor().max(46.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                let modes = [
                    ThemeMode::Default,
                    ThemeMode::Light,
                    ThemeMode::Amoled,
                ];
                for m in modes {
                    let lbl = i18n::theme_short_label(lang, m);
                    let active = self.prefs.theme == m;
                    let fill = if active {
                        p.sidebar_active_bg
                    } else {
                        Color32::from_rgba_unmultiplied(255, 255, 255, 18)
                    };
                    let hover_fill = if active {
                        p.sidebar_active_bg
                    } else {
                        Color32::from_rgba_unmultiplied(255, 255, 255, 32)
                    };
                    let fg = if active {
                        p.sidebar_active_fg
                    } else {
                        p.sidebar_text.gamma_multiply(0.85)
                    };
                    if styled_btn(
                        ui,
                        lbl,
                        btn_w,
                        28.0,
                        8.0,
                        fill,
                        hover_fill,
                        Stroke::NONE,
                        11.0,
                        active,
                        fg,
                    )
                    .clicked()
                    {
                        self.request_theme_switch(m);
                    }
                }
            });
            ui.add_space(6.0);

            // Live Service Pill in sidebar footer
            let pct = ((self.service_progress_kg / MACHINE_SERVICE_INTERVAL_KG) * 100.0).round() as i64;
            let dot_color = if self.service_progress_kg >= MACHINE_SERVICE_INTERVAL_KG {
                p.accent_crimson
            } else if pct >= 85 {
                p.accent_orange
            } else {
                p.accent_gold
            };
            Frame::none()
                .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 12))
                .rounding(Rounding::same(10.0))
                .inner_margin(Margin::symmetric(10.0, 8.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    txt(ui, i18n::dash_service_title(lang), 11.0, false, p.sidebar_muted);
                    txt(
                        ui,
                        &format!(
                            "{} / 15,000 kg ({}%)",
                            formatters::format_kg(self.service_progress_kg),
                            pct
                        ),
                        12.5,
                        true,
                        dot_color,
                    );
                });
        });
    }

    fn draw_header(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let lang = self.lang();
        let today_date = Local::now().date_naive();
        ui.horizontal(|ui| {
            if self.section != Section::Dashboard {
                if styled_btn(
                    ui,
                    "←",
                    34.0,
                    34.0,
                    8.0,
                    p.pill_bg,
                    p.card_alt_bg,
                    Stroke::new(1.0_f32, p.card_stroke),
                    15.0,
                    true,
                    p.text_primary,
                )
                .clicked()
                {
                    self.navigate_to(Section::Dashboard);
                }
                ui.add_space(6.0);
            }

            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                txt(
                    ui,
                    i18n::section_title(lang, self.section),
                    20.0,
                    true,
                    p.text_primary,
                );
                txt(
                    ui,
                    &formatters::format_header_date(lang, today_date),
                    12.5,
                    false,
                    p.text_muted,
                );
            });

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if styled_btn(
                    ui,
                    i18n::switch_lang_button(lang),
                    88.0,
                    34.0,
                    17.0,
                    p.pill_bg,
                    p.card_alt_bg,
                    Stroke::new(1.0_f32, p.card_stroke),
                    13.0,
                    true,
                    p.text_primary,
                )
                .clicked()
                {
                    let next = match lang {
                        Lang::En => Lang::Si,
                        Lang::Si => Lang::En,
                    };
                    self.switch_lang(next);
                }

                ui.add_space(6.0);

                if self.is_editor {
                    let sign_out_w = if lang == Lang::Si { 100.0 } else { 86.0 };
                    if styled_btn(
                        ui,
                        i18n::editor_sign_out_btn(lang),
                        sign_out_w,
                        34.0,
                        17.0,
                        p.pill_bg,
                        p.card_alt_bg,
                        Stroke::new(1.0_f32, p.card_stroke),
                        12.5,
                        true,
                        p.text_primary,
                    )
                    .clicked()
                    {
                        self.firebase.sign_out();
                    }

                    ui.add_space(6.0);
                    Frame::none()
                        .fill(p.accent_green.gamma_multiply(0.14))
                        .stroke(Stroke::new(1.0_f32, p.accent_green.gamma_multiply(0.5)))
                        .rounding(Rounding::same(16.0))
                        .inner_margin(Margin::symmetric(12.0, 6.0))
                        .show(ui, |ui| {
                            txt(
                                ui,
                                i18n::editor_badge_active(lang),
                                12.5,
                                true,
                                p.accent_green,
                            );
                        });
                } else {
                    let login_w = if lang == Lang::Si { 164.0 } else { 112.0 };
                    if styled_btn(
                        ui,
                        i18n::editor_login_btn(lang),
                        login_w,
                        34.0,
                        17.0,
                        p.pill_bg,
                        p.card_alt_bg,
                        Stroke::new(1.0_f32, p.card_stroke),
                        12.5,
                        true,
                        p.text_secondary,
                    )
                    .clicked()
                    {
                        self.open_editor_login();
                    }
                }

                if self.is_editor {
                    ui.add_space(6.0);
                    if self.section != Section::Milling {
                        if header_quick_btn(ui, i18n::dash_new_milling(lang), false, p).clicked() {
                            self.navigate_to(Section::Milling);
                        }
                        ui.add_space(6.0);
                    }
                    if self.section != Section::Paddy {
                        if header_quick_btn(ui, i18n::dash_add_paddy(lang), true, p).clicked() {
                            self.navigate_to(Section::Paddy);
                        }
                    }
                }
            });
        });
    }

    fn draw_dashboard(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let lang = self.lang();
        let avail_w = ui.available_width();

        // Top KPI Row: 4 exact-width cards side-by-side on wide canvas (>= 840px), or 2x2 if narrower
        let kpi_gap = ui.spacing().item_spacing.x;
        if avail_w >= 840.0 {
            let card_w = (avail_w - 3.0 * kpi_gap) / 4.0;
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(Vec2::new(card_w, 0.0), Layout::top_down(Align::LEFT), |ui| {
                    self.bento_paddy_card(ui, p);
                });
                ui.allocate_ui_with_layout(Vec2::new(card_w, 0.0), Layout::top_down(Align::LEFT), |ui| {
                    self.bento_rice_card(ui, p);
                });
                ui.allocate_ui_with_layout(Vec2::new(card_w, 0.0), Layout::top_down(Align::LEFT), |ui| {
                    self.bento_broken_card(ui, p);
                });
                ui.allocate_ui_with_layout(Vec2::new(card_w, 0.0), Layout::top_down(Align::LEFT), |ui| {
                    self.bento_husk_card(ui, p);
                });
            });
        } else {
            let card_w = (avail_w - kpi_gap) / 2.0;
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(Vec2::new(card_w, 0.0), Layout::top_down(Align::LEFT), |ui| {
                    self.bento_paddy_card(ui, p);
                });
                ui.allocate_ui_with_layout(Vec2::new(card_w, 0.0), Layout::top_down(Align::LEFT), |ui| {
                    self.bento_rice_card(ui, p);
                });
            });
            ui.add_space(12.0);
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(Vec2::new(card_w, 0.0), Layout::top_down(Align::LEFT), |ui| {
                    self.bento_broken_card(ui, p);
                });
                ui.allocate_ui_with_layout(Vec2::new(card_w, 0.0), Layout::top_down(Align::LEFT), |ui| {
                    self.bento_husk_card(ui, p);
                });
            });
        }

        ui.add_space(16.0);

        // Main Workspace 2-Column Split filling full canvas
        let gap = ui.spacing().item_spacing.x;
        if avail_w >= 820.0 {
            let left_w = ((avail_w - gap) * 0.43).clamp(340.0, 500.0);
            let right_w = (avail_w - gap - left_w).max(360.0);
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(left_w, 0.0),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        self.draw_dashboard_left_col(ui, p);
                    },
                );
                ui.allocate_ui_with_layout(
                    Vec2::new(right_w, 0.0),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        self.draw_dashboard_history_card(ui, p, lang);
                    },
                );
            });
        } else {
            self.draw_dashboard_left_col(ui, p);
            ui.add_space(14.0);
            self.draw_dashboard_history_card(ui, p, lang);
        }
    }

    fn draw_dashboard_left_col(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let lang = self.lang();

        // 15,000 kg Machine Service Meter Card
        card_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let pct_raw = (self.service_progress_kg / MACHINE_SERVICE_INTERVAL_KG) * 100.0;
            let pct = pct_raw.round() as i64;
            let meter_color = if self.service_progress_kg >= MACHINE_SERVICE_INTERVAL_KG {
                p.accent_crimson
            } else if pct_raw >= 85.0 {
                p.accent_orange
            } else {
                p.accent_gold
            };

            ui.horizontal(|ui| {
                txt(ui, i18n::dash_service_title(lang), 15.5, true, p.text_primary);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    Frame::none()
                        .fill(meter_color.gamma_multiply(0.16))
                        .rounding(Rounding::same(10.0))
                        .inner_margin(Margin::symmetric(8.0, 3.0))
                        .show(ui, |ui| {
                            txt(ui, &format!("{}%", pct), 12.0, true, meter_color);
                        });
                });
            });
            ui.add_space(8.0);
            txt(
                ui,
                &format!(
                    "{} / 15,000 kg",
                    formatters::format_kg(self.service_progress_kg)
                ),
                20.0,
                true,
                p.text_primary,
            );
            ui.add_space(8.0);

            let ratio =
                (self.service_progress_kg / MACHINE_SERVICE_INTERVAL_KG).clamp(0.0, 1.0) as f32;
            let (bar_rect, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 12.0), Sense::hover());
            ui.painter()
                .rect_filled(bar_rect, Rounding::same(6.0), p.pill_bg);
            if ratio > 0.0 {
                let fill_rect = Rect::from_min_size(
                    bar_rect.min,
                    Vec2::new((bar_rect.width() * ratio).max(8.0), bar_rect.height()),
                );
                ui.painter()
                    .rect_filled(fill_rect, Rounding::same(6.0), meter_color);
            }
            ui.add_space(8.0);
            let status_text = if self.service_progress_kg >= MACHINE_SERVICE_INTERVAL_KG {
                let over =
                    formatters::format_kg(self.service_progress_kg - MACHINE_SERVICE_INTERVAL_KG);
                i18n::dash_service_due(lang, &over)
            } else if pct_raw >= 85.0 {
                let rem =
                    formatters::format_kg(MACHINE_SERVICE_INTERVAL_KG - self.service_progress_kg);
                i18n::dash_service_soon(lang, &rem, pct)
            } else {
                let rem =
                    formatters::format_kg(MACHINE_SERVICE_INTERVAL_KG - self.service_progress_kg);
                i18n::dash_service_remaining(lang, &rem, pct)
            };
            txt(ui, &status_text, 12.5, false, meter_color);
        });

        ui.add_space(14.0);

        // Quick Actions + Monthly Pulse Card
        card_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let now = Local::now();
            let month_heading = format!(
                "{} — {} {}",
                i18n::section_title(lang, Section::Summary),
                formatters::month_full(lang, now.month()),
                now.year()
            );
            ui.horizontal(|ui| {
                txt(ui, &month_heading, 15.0, true, p.text_primary);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if text_link_btn(ui, i18n::dash_history_view_all(lang), p.accent_gold).clicked()
                    {
                        self.navigate_to(Section::Summary);
                    }
                });
            });
            ui.add_space(10.0);

            let m = &self.current_month_summary;
            ui.columns(2, |cols| {
                mini_stat(
                    &mut cols[0],
                    i18n::summary_paddy_in(lang),
                    &formatters::format_kg_unit(m.paddy_in_kg),
                    p.accent_gold,
                    p,
                );
                mini_stat(
                    &mut cols[1],
                    i18n::summary_paddy_milled(lang),
                    &formatters::format_kg_unit(m.milling_paddy_kg),
                    p.accent_orange,
                    p,
                );
            });
            ui.add_space(8.0);
            ui.columns(2, |cols| {
                mini_stat(
                    &mut cols[0],
                    i18n::summary_rice_milled(lang),
                    &formatters::format_kg_unit(m.milling_rice_kg),
                    p.accent_green,
                    p,
                );
                mini_stat(
                    &mut cols[1],
                    i18n::summary_rice_out(lang),
                    &formatters::format_kg_unit(m.rice_out_kg),
                    p.accent_blue,
                    p,
                );
            });

            if self.is_editor {
                ui.add_space(12.0);
                ui.columns(2, |cols| {
                    if primary_btn(&mut cols[0], i18n::dash_add_paddy(lang), 0.0, p).clicked() {
                        self.navigate_to(Section::Paddy);
                    }
                    if secondary_btn(&mut cols[1], i18n::dash_new_milling(lang), 0.0, p).clicked() {
                        self.navigate_to(Section::Milling);
                    }
                });
            }
        });
    }

    fn draw_dashboard_history_card(&mut self, ui: &mut egui::Ui, p: &Palette, lang: Lang) {
        card_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(352.0);
            ui.horizontal(|ui| {
                txt(ui, i18n::dash_history_title(lang), 15.5, true, p.text_primary);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if text_link_btn(ui, i18n::dash_history_view_all(lang), p.accent_gold).clicked()
                    {
                        self.navigate_to(Section::History);
                    }
                });
            });
            ui.add_space(10.0);

            if self.recent_history.is_empty() {
                ui.add_space(18.0);
                ui.vertical_centered(|ui| {
                    txt(ui, i18n::dash_history_empty(lang), 13.5, false, p.text_muted);
                });
                ui.add_space(18.0);
            } else {
                let items = self.recent_history.clone();
                for (idx, item) in items.iter().enumerate() {
                    if idx > 0 {
                        ui.add_space(6.0);
                    }
                    self.draw_history_row(ui, item, p);
                }
            }
        });
    }

    fn bento_paddy_card(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let lang = self.lang();
        let (corr_lbl, act_lbl) = if self.is_editor {
            (i18n::correct_short(lang), i18n::dash_add_paddy(lang))
        } else {
            ("", "")
        };
        let (corr, open) = kpi_card(
            ui,
            p,
            p.accent_gold,
            i18n::commodity_label(lang, Commodity::Paddy),
            &formatters::format_kg_unit(self.balances.paddy_kg),
            &i18n::bags_fmt(lang, &formatters::format_bags(self.balances.paddy_bags)),
            corr_lbl,
            act_lbl,
        );
        if self.is_editor {
            if corr {
                self.open_correct_dialog(Commodity::Paddy);
            } else if open {
                self.navigate_to(Section::Paddy);
            }
        }
    }

    fn bento_rice_card(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let lang = self.lang();
        let (corr_lbl, act_lbl) = if self.is_editor {
            (i18n::correct_short(lang), i18n::dash_open_rice(lang))
        } else {
            ("", "")
        };
        let (corr, open) = kpi_card(
            ui,
            p,
            p.accent_green,
            i18n::commodity_label(lang, Commodity::Rice),
            &formatters::format_kg_unit(self.balances.rice_kg),
            i18n::rice_mode_offering(lang),
            corr_lbl,
            act_lbl,
        );
        if self.is_editor {
            if corr {
                self.open_correct_dialog(Commodity::Rice);
            } else if open {
                self.navigate_to(Section::Rice);
            }
        }
    }

    fn bento_broken_card(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let lang = self.lang();
        let (corr_lbl, act_lbl) = if self.is_editor {
            (i18n::correct_short(lang), i18n::dash_open_out(lang))
        } else {
            ("", "")
        };
        let (corr, open) = kpi_card(
            ui,
            p,
            p.accent_amber,
            i18n::commodity_label(lang, Commodity::Broken),
            &formatters::format_kg_unit(self.balances.broken_kg),
            i18n::section_title(lang, Section::Milling),
            corr_lbl,
            act_lbl,
        );
        if self.is_editor {
            if corr {
                self.open_correct_dialog(Commodity::Broken);
            } else if open {
                self.navigate_to(Section::Broken);
            }
        }
    }

    fn bento_husk_card(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let lang = self.lang();
        let (corr_lbl, act_lbl) = if self.is_editor {
            (i18n::correct_short(lang), i18n::dash_open_out(lang))
        } else {
            ("", "")
        };
        let (corr, open) = kpi_card(
            ui,
            p,
            p.accent_blue,
            i18n::commodity_label(lang, Commodity::Husk),
            &i18n::bags_fmt(lang, &formatters::format_bags(self.balances.husk_bags)),
            i18n::section_title(lang, Section::Milling),
            corr_lbl,
            act_lbl,
        );
        if self.is_editor {
            if corr {
                self.open_correct_dialog(Commodity::Husk);
            } else if open {
                self.navigate_to(Section::Husk);
            }
        }
    }

    fn draw_history_row(&mut self, ui: &mut egui::Ui, item: &HistoryItem, p: &Palette) {
        let lang = self.lang();
        let (title, sub_note, amount_text, amount_color, date_str) = match item {
            HistoryItem::Milling { milling, .. } => (
                i18n::section_title(lang, Section::Milling).to_string(),
                format!(
                    "{} -> {}",
                    i18n::bags_fmt(lang, &formatters::format_bags(milling.paddy_bags)),
                    formatters::format_kg_unit(milling.broken_kg)
                ),
                format!(
                    "-{} · +{}",
                    formatters::format_kg_unit(milling.paddy_kg),
                    formatters::format_kg_unit(milling.rice_kg)
                ),
                p.accent_gold,
                milling.date.clone(),
            ),
            HistoryItem::Ledger(entry) => {
                let mut t = i18n::kind_label(lang, entry.kind).to_string();
                let detail = entry
                    .variety
                    .as_deref()
                    .or(entry.destination.as_deref())
                    .unwrap_or("");
                if !detail.is_empty() {
                    t.push_str(&format!(" · {}", detail));
                }
                let mut extra = String::new();
                if let Some(dn) = &entry.donor_name {
                    if !dn.is_empty() {
                        extra.push_str(dn);
                    }
                }
                if let Some(nt) = &entry.note {
                    if !nt.is_empty() {
                        if !extra.is_empty() {
                            extra.push_str(" · ");
                        }
                        extra.push_str(nt);
                    }
                }
                let qty = if entry.commodity == Commodity::Husk {
                    i18n::bags_fmt(lang, &formatters::format_signed_bags(entry.delta_bags))
                } else if entry.commodity == Commodity::Paddy {
                    if entry.delta_kg.abs() > validation::EPSILON {
                        format!(
                            "{} / {}",
                            formatters::format_signed_kg_unit(entry.delta_kg),
                            i18n::bags_fmt(lang, &formatters::format_signed_bags(entry.delta_bags))
                        )
                    } else {
                        i18n::bags_fmt(lang, &formatters::format_signed_bags(entry.delta_bags))
                    }
                } else {
                    formatters::format_signed_kg_unit(entry.delta_kg)
                };
                let color = if entry.delta_kg > validation::EPSILON || entry.delta_bags > 0 {
                    p.accent_green
                } else if entry.delta_kg < -validation::EPSILON || entry.delta_bags < 0 {
                    p.accent_orange
                } else {
                    p.text_secondary
                };
                (t, extra, qty, color, entry.date.clone())
            }
        };

        let resp = Frame::none()
            .fill(p.card_alt_bg)
            .stroke(Stroke::new(0.8_f32, p.card_stroke))
            .rounding(Rounding::same(10.0))
            .inner_margin(Margin::symmetric(12.0, 9.0))
            .show(ui, |ui| {
                let row_w = ui.available_width();
                ui.set_width(row_w);
                let qty_w = 186.0_f32.min(row_w * 0.40);
                let date_w = 82.0_f32;
                let mid_w = (row_w - qty_w - date_w - 16.0).max(80.0);

                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(
                        Vec2::new(date_w, 22.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            txt(ui, &date_str, 12.0, false, p.text_muted);
                        },
                    );
                    ui.allocate_ui_with_layout(
                        Vec2::new(mid_w, 0.0),
                        Layout::top_down(Align::LEFT),
                        |ui| {
                            txt_trunc(ui, &title, 13.0, false, p.text_primary);
                            if !sub_note.is_empty() {
                                txt_trunc(ui, &sub_note, 11.5, false, p.text_muted);
                            }
                        },
                    );
                    ui.allocate_ui_with_layout(
                        Vec2::new(qty_w, 22.0),
                        Layout::right_to_left(Align::Center),
                        |ui| {
                            txt_trunc(ui, &amount_text, 13.0, true, amount_color);
                        },
                    );
                });
            })
            .response
            .interact(Sense::click());

        if resp.clicked() {
            self.detail_error = None;
            match item {
                HistoryItem::Ledger(entry) => {
                    if let Ok(Some(fresh)) = self.db.get_ledger_entry(entry.id) {
                        self.detail_modal = Some(DetailModal::Ledger(fresh));
                    }
                }
                HistoryItem::Milling { milling, .. } => {
                    if let Ok(Some(detail)) = self.db.get_milling_detail(milling.id) {
                        self.detail_modal = Some(DetailModal::Milling(detail));
                    }
                }
            }
        }
    }

    fn draw_commodity_recent_panel(
        &mut self,
        ui: &mut egui::Ui,
        p: &Palette,
        filter: HistoryFilter,
    ) {
        let lang = self.lang();
        card_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            txt(ui, i18n::dash_history_title(lang), 15.0, true, p.text_primary);
            ui.add_space(8.0);
            let matching: Vec<HistoryItem> = self
                .full_history
                .iter()
                .filter(|it| matches_filter(it, filter))
                .take(7)
                .cloned()
                .collect();
            if matching.is_empty() {
                txt(ui, i18n::dash_history_empty(lang), 13.0, false, p.text_muted);
            } else {
                for (i, item) in matching.iter().enumerate() {
                    if i > 0 {
                        ui.add_space(6.0);
                    }
                    self.draw_history_row(ui, item, p);
                }
            }
        });
    }

    fn draw_paddy_in(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let lang = self.lang();
        let avail_w = ui.available_width();
        let wide = avail_w >= 860.0;
        let gap = ui.spacing().item_spacing.x;
        let left_w = if wide {
            ((avail_w - gap) * 0.58).max(460.0)
        } else {
            avail_w
        };
        let right_w = avail_w - gap - left_w;

        let draw_form = |app: &mut Self, ui: &mut egui::Ui| {
            card_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.columns(2, |cols| {
                    field_row(&mut cols[0], i18n::field_date(lang), &mut app.paddy_date, p);
                    field_row(
                        &mut cols[1],
                        i18n::field_paddy_variety(lang),
                        &mut app.paddy_variety,
                        p,
                    );
                });
                suggestion_chips(
                    ui,
                    i18n::quick_suggestions(lang),
                    &app.varieties.clone(),
                    &mut app.paddy_variety,
                    p,
                );
                ui.add_space(6.0);
                ui.columns(2, |cols| {
                    field_row(&mut cols[0], i18n::field_bags(lang), &mut app.paddy_bags, p);
                    field_row(&mut cols[1], i18n::field_weight_kg(lang), &mut app.paddy_kg, p);
                });

                ui.add_space(10.0);
                ui.separator();
                ui.add_space(8.0);

                ui.columns(2, |cols| {
                    field_row(
                        &mut cols[0],
                        i18n::field_donor_name(lang),
                        &mut app.paddy_donor_name,
                        p,
                    );
                    field_row(
                        &mut cols[1],
                        i18n::field_donor_phone(lang),
                        &mut app.paddy_donor_phone,
                        p,
                    );
                });
                suggestion_chips(
                    ui,
                    i18n::quick_suggestions(lang),
                    &app.donor_names.clone(),
                    &mut app.paddy_donor_name,
                    p,
                );
                ui.add_space(6.0);
                ui.columns(2, |cols| {
                    field_row(
                        &mut cols[0],
                        i18n::field_donor_address(lang),
                        &mut app.paddy_donor_address,
                        p,
                    );
                    field_row(
                        &mut cols[1],
                        i18n::field_note_optional(lang),
                        &mut app.paddy_note,
                        p,
                    );
                });

                ui.add_space(14.0);
                if primary_btn(ui, i18n::save_paddy_in_btn(lang), ui.available_width(), p).clicked()
                {
                    match (
                        validation::parse_positive_bags(&app.paddy_bags, i18n::field_bags(lang), lang),
                        validation::parse_positive_kg(
                            &app.paddy_kg,
                            i18n::field_weight_kg(lang),
                            lang,
                        ),
                    ) {
                        (Ok(bags), Ok(kg)) => {
                            match app.db.add_paddy_in(
                                &app.paddy_date,
                                &app.paddy_variety,
                                bags,
                                kg,
                                &app.paddy_donor_name,
                                &app.paddy_donor_phone,
                                &app.paddy_donor_address,
                                &app.paddy_note,
                                lang,
                            ) {
                                Ok(_) => {
                                    app.paddy_bags.clear();
                                    app.paddy_kg.clear();
                                    app.paddy_donor_name.clear();
                                    app.paddy_donor_phone.clear();
                                    app.paddy_donor_address.clear();
                                    app.paddy_note.clear();
                                    app.after_mutation(i18n::toast_saved(lang));
                                }
                                Err(e) => app.set_toast(e, true),
                            }
                        }
                        (Err(e), _) | (_, Err(e)) => app.set_toast(e, true),
                    }
                }
            });
        };

        let draw_side = |app: &mut Self, ui: &mut egui::Ui| {
            stock_banner(
                ui,
                p,
                i18n::available_stock_label(lang),
                &i18n::stock_kg_bags_fmt(
                    lang,
                    &formatters::format_kg(app.balances.paddy_kg),
                    &formatters::format_bags(app.balances.paddy_bags),
                ),
            );
            ui.add_space(12.0);
            app.draw_commodity_recent_panel(ui, p, HistoryFilter::Paddy);
        };

        if wide {
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(left_w, 0.0),
                    Layout::top_down(Align::LEFT),
                    |ui| draw_form(self, ui),
                );
                ui.allocate_ui_with_layout(
                    Vec2::new(right_w, 0.0),
                    Layout::top_down(Align::LEFT),
                    |ui| draw_side(self, ui),
                );
            });
        } else {
            stock_banner(
                ui,
                p,
                i18n::available_stock_label(lang),
                &i18n::stock_kg_bags_fmt(
                    lang,
                    &formatters::format_kg(self.balances.paddy_kg),
                    &formatters::format_bags(self.balances.paddy_bags),
                ),
            );
            ui.add_space(12.0);
            draw_form(self, ui);
        }
    }

    fn draw_rice(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let lang = self.lang();
        let avail_w = ui.available_width();
        let wide = avail_w >= 860.0;
        let gap = ui.spacing().item_spacing.x;
        let left_w = if wide {
            ((avail_w - gap) * 0.56).max(440.0)
        } else {
            avail_w
        };
        let right_w = avail_w - gap - left_w;

        let draw_form = |app: &mut Self, ui: &mut egui::Ui| {
            card_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.columns(2, |cols| {
                    if option_chip(
                        &mut cols[0],
                        i18n::rice_mode_offering(lang),
                        app.rice_mode == RiceFormMode::OfferingIn,
                        0.0,
                        p,
                    )
                    .clicked()
                    {
                        app.rice_mode = RiceFormMode::OfferingIn;
                    }
                    if option_chip(
                        &mut cols[1],
                        i18n::rice_mode_issue(lang),
                        app.rice_mode == RiceFormMode::IssueOut,
                        0.0,
                        p,
                    )
                    .clicked()
                    {
                        app.rice_mode = RiceFormMode::IssueOut;
                    }
                });
                ui.add_space(10.0);

                ui.columns(2, |cols| {
                    field_row(&mut cols[0], i18n::field_date(lang), &mut app.rice_date, p);
                    let lbl_title = match app.rice_mode {
                        RiceFormMode::OfferingIn => i18n::field_rice_source(lang),
                        RiceFormMode::IssueOut => i18n::field_destination(lang),
                    };
                    field_row(&mut cols[1], lbl_title, &mut app.rice_label, p);
                });
                suggestion_chips(
                    ui,
                    i18n::quick_suggestions(lang),
                    &app.destinations.clone(),
                    &mut app.rice_label,
                    p,
                );
                ui.add_space(6.0);
                ui.columns(2, |cols| {
                    field_row(&mut cols[0], i18n::field_weight_kg(lang), &mut app.rice_kg, p);
                    field_row(
                        &mut cols[1],
                        i18n::field_note_optional(lang),
                        &mut app.rice_note,
                        p,
                    );
                });

                if app.rice_mode == RiceFormMode::IssueOut {
                    if let Ok(req) = app.rice_kg.trim().parse::<f64>() {
                        if req > 0.0 {
                            ui.add_space(6.0);
                            let rem = validation::round_kg(app.balances.rice_kg - req);
                            if rem >= -validation::EPSILON {
                                txt(
                                    ui,
                                    &i18n::preview_rice_after(
                                        lang,
                                        &formatters::format_kg_unit(rem.max(0.0)),
                                    ),
                                    13.5,
                                    true,
                                    p.accent_green,
                                );
                            } else {
                                txt(
                                    ui,
                                    i18n::preview_rice_negative(lang),
                                    13.5,
                                    true,
                                    p.accent_crimson,
                                );
                            }
                        }
                    }
                }

                ui.add_space(14.0);
                let btn_label = match app.rice_mode {
                    RiceFormMode::OfferingIn => i18n::save_rice_in_btn(lang),
                    RiceFormMode::IssueOut => i18n::save_rice_out_btn(lang),
                };
                if primary_btn(ui, btn_label, ui.available_width(), p).clicked() {
                    match validation::parse_positive_kg(
                        &app.rice_kg,
                        i18n::field_weight_kg(lang),
                        lang,
                    ) {
                        Ok(kg) => {
                            let res = match app.rice_mode {
                                RiceFormMode::OfferingIn => app.db.add_rice_in(
                                    &app.rice_date,
                                    &app.rice_label,
                                    kg,
                                    &app.rice_note,
                                    lang,
                                ),
                                RiceFormMode::IssueOut => app.db.add_rice_out(
                                    &app.rice_date,
                                    &app.rice_label,
                                    kg,
                                    &app.rice_note,
                                    lang,
                                ),
                            };
                            match res {
                                Ok(_) => {
                                    app.rice_kg.clear();
                                    app.rice_note.clear();
                                    app.after_mutation(i18n::toast_saved(lang));
                                }
                                Err(e) => app.set_toast(e, true),
                            }
                        }
                        Err(e) => app.set_toast(e, true),
                    }
                }
            });
        };

        let draw_side = |app: &mut Self, ui: &mut egui::Ui| {
            stock_banner(
                ui,
                p,
                i18n::available_stock_label(lang),
                &formatters::format_kg_unit(app.balances.rice_kg),
            );
            ui.add_space(12.0);
            app.draw_commodity_recent_panel(ui, p, HistoryFilter::Rice);
        };

        if wide {
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(left_w, 0.0),
                    Layout::top_down(Align::LEFT),
                    |ui| draw_form(self, ui),
                );
                ui.allocate_ui_with_layout(
                    Vec2::new(right_w, 0.0),
                    Layout::top_down(Align::LEFT),
                    |ui| draw_side(self, ui),
                );
            });
        } else {
            stock_banner(
                ui,
                p,
                i18n::available_stock_label(lang),
                &formatters::format_kg_unit(self.balances.rice_kg),
            );
            ui.add_space(12.0);
            draw_form(self, ui);
        }
    }

    fn draw_broken_out(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let lang = self.lang();
        let avail_w = ui.available_width();
        let wide = avail_w >= 860.0;
        let gap = ui.spacing().item_spacing.x;
        let left_w = if wide {
            ((avail_w - gap) * 0.56).max(440.0)
        } else {
            avail_w
        };
        let right_w = avail_w - gap - left_w;

        let draw_form = |app: &mut Self, ui: &mut egui::Ui| {
            card_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.columns(2, |cols| {
                    field_row(&mut cols[0], i18n::field_date(lang), &mut app.broken_date, p);
                    field_row(
                        &mut cols[1],
                        i18n::field_reason_dest(lang),
                        &mut app.broken_dest,
                        p,
                    );
                });
                suggestion_chips(
                    ui,
                    i18n::quick_suggestions(lang),
                    &app.destinations.clone(),
                    &mut app.broken_dest,
                    p,
                );
                ui.add_space(6.0);
                ui.columns(2, |cols| {
                    field_row(
                        &mut cols[0],
                        i18n::field_weight_kg(lang),
                        &mut app.broken_kg,
                        p,
                    );
                    field_row(
                        &mut cols[1],
                        i18n::field_note_optional(lang),
                        &mut app.broken_note,
                        p,
                    );
                });
                ui.add_space(14.0);

                if primary_btn(ui, i18n::save_broken_out_btn(lang), ui.available_width(), p)
                    .clicked()
                {
                    match validation::parse_positive_kg(
                        &app.broken_kg,
                        i18n::field_weight_kg(lang),
                        lang,
                    ) {
                        Ok(kg) => match app.db.add_broken_out(
                            &app.broken_date,
                            &app.broken_dest,
                            kg,
                            &app.broken_note,
                            lang,
                        ) {
                            Ok(_) => {
                                app.broken_kg.clear();
                                app.broken_note.clear();
                                app.after_mutation(i18n::toast_saved(lang));
                            }
                            Err(e) => app.set_toast(e, true),
                        },
                        Err(e) => app.set_toast(e, true),
                    }
                }
            });
        };

        let draw_side = |app: &mut Self, ui: &mut egui::Ui| {
            stock_banner(
                ui,
                p,
                i18n::available_stock_label(lang),
                &formatters::format_kg_unit(app.balances.broken_kg),
            );
            ui.add_space(12.0);
            app.draw_commodity_recent_panel(ui, p, HistoryFilter::Broken);
        };

        if wide {
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(left_w, 0.0),
                    Layout::top_down(Align::LEFT),
                    |ui| draw_form(self, ui),
                );
                ui.allocate_ui_with_layout(
                    Vec2::new(right_w, 0.0),
                    Layout::top_down(Align::LEFT),
                    |ui| draw_side(self, ui),
                );
            });
        } else {
            stock_banner(
                ui,
                p,
                i18n::available_stock_label(lang),
                &formatters::format_kg_unit(self.balances.broken_kg),
            );
            ui.add_space(12.0);
            draw_form(self, ui);
        }
    }

    fn draw_husk_out(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let lang = self.lang();
        let avail_w = ui.available_width();
        let wide = avail_w >= 860.0;
        let gap = ui.spacing().item_spacing.x;
        let left_w = if wide {
            ((avail_w - gap) * 0.56).max(440.0)
        } else {
            avail_w
        };
        let right_w = avail_w - gap - left_w;

        let draw_form = |app: &mut Self, ui: &mut egui::Ui| {
            card_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.columns(2, |cols| {
                    field_row(&mut cols[0], i18n::field_date(lang), &mut app.husk_date, p);
                    field_row(
                        &mut cols[1],
                        i18n::field_reason_dest(lang),
                        &mut app.husk_dest,
                        p,
                    );
                });
                suggestion_chips(
                    ui,
                    i18n::quick_suggestions(lang),
                    &app.destinations.clone(),
                    &mut app.husk_dest,
                    p,
                );
                ui.add_space(6.0);
                ui.columns(2, |cols| {
                    field_row(&mut cols[0], i18n::field_bags(lang), &mut app.husk_bags, p);
                    field_row(
                        &mut cols[1],
                        i18n::field_note_optional(lang),
                        &mut app.husk_note,
                        p,
                    );
                });
                ui.add_space(14.0);

                if primary_btn(ui, i18n::save_husk_out_btn(lang), ui.available_width(), p)
                    .clicked()
                {
                    match validation::parse_positive_bags(
                        &app.husk_bags,
                        i18n::field_bags(lang),
                        lang,
                    ) {
                        Ok(bags) => match app.db.add_husk_out(
                            &app.husk_date,
                            &app.husk_dest,
                            bags,
                            &app.husk_note,
                            lang,
                        ) {
                            Ok(_) => {
                                app.husk_bags.clear();
                                app.husk_note.clear();
                                app.after_mutation(i18n::toast_saved(lang));
                            }
                            Err(e) => app.set_toast(e, true),
                        },
                        Err(e) => app.set_toast(e, true),
                    }
                }
            });
        };

        let draw_side = |app: &mut Self, ui: &mut egui::Ui| {
            stock_banner(
                ui,
                p,
                i18n::available_stock_label(lang),
                &i18n::bags_fmt(lang, &formatters::format_bags(app.balances.husk_bags)),
            );
            ui.add_space(12.0);
            app.draw_commodity_recent_panel(ui, p, HistoryFilter::Husk);
        };

        if wide {
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(left_w, 0.0),
                    Layout::top_down(Align::LEFT),
                    |ui| draw_form(self, ui),
                );
                ui.allocate_ui_with_layout(
                    Vec2::new(right_w, 0.0),
                    Layout::top_down(Align::LEFT),
                    |ui| draw_side(self, ui),
                );
            });
        } else {
            stock_banner(
                ui,
                p,
                i18n::available_stock_label(lang),
                &i18n::bags_fmt(lang, &formatters::format_bags(self.balances.husk_bags)),
            );
            ui.add_space(12.0);
            draw_form(self, ui);
        }
    }

    fn draw_milling(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let lang = self.lang();
        let avail_w = ui.available_width();
        let wide = avail_w >= 860.0;
        let gap = ui.spacing().item_spacing.x;
        let left_w = if wide {
            ((avail_w - gap) * 0.58).max(460.0)
        } else {
            avail_w
        };
        let right_w = avail_w - gap - left_w;

        let draw_form = |app: &mut Self, ui: &mut egui::Ui| {
            card_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.columns(2, |cols| {
                    field_row(&mut cols[0], i18n::field_date(lang), &mut app.mill_date, p);
                    field_row(
                        &mut cols[1],
                        i18n::field_note_optional(lang),
                        &mut app.mill_note,
                        p,
                    );
                });
                ui.add_space(6.0);
                ui.columns(2, |cols| {
                    field_row(
                        &mut cols[0],
                        i18n::field_paddy_taken_kg(lang),
                        &mut app.mill_paddy_kg,
                        p,
                    );
                    field_row(
                        &mut cols[1],
                        i18n::field_paddy_taken_bags(lang),
                        &mut app.mill_paddy_bags,
                        p,
                    );
                });
                ui.add_space(6.0);
                ui.columns(3, |cols| {
                    field_row(
                        &mut cols[0],
                        i18n::field_rice_produced_kg(lang),
                        &mut app.mill_rice_kg,
                        p,
                    );
                    field_row(
                        &mut cols[1],
                        i18n::field_broken_produced_kg(lang),
                        &mut app.mill_broken_kg,
                        p,
                    );
                    field_row(
                        &mut cols[2],
                        i18n::field_husk_produced_bags(lang),
                        &mut app.mill_husk_bags,
                        p,
                    );
                });

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.checkbox(&mut app.mill_service_done, "");
                    txt(ui, i18n::field_service_done(lang), 13.5, false, p.text_primary);
                });
                ui.add_space(12.0);

                if primary_btn(ui, i18n::save_milling_btn(lang), ui.available_width(), p).clicked()
                {
                    let res = (|| -> Result<(), String> {
                        let p_kg = validation::parse_positive_kg(
                            &app.mill_paddy_kg,
                            i18n::field_paddy_taken_kg(lang),
                            lang,
                        )?;
                        let p_bags = validation::parse_positive_bags(
                            &app.mill_paddy_bags,
                            i18n::field_paddy_taken_bags(lang),
                            lang,
                        )?;
                        let r_kg = validation::parse_positive_kg(
                            &app.mill_rice_kg,
                            i18n::field_rice_produced_kg(lang),
                            lang,
                        )?;
                        let b_kg = validation::parse_non_negative_kg(
                            &app.mill_broken_kg,
                            i18n::field_broken_produced_kg(lang),
                            true,
                            lang,
                        )?;
                        let h_bags = validation::parse_non_negative_bags(
                            &app.mill_husk_bags,
                            i18n::field_husk_produced_bags(lang),
                            true,
                            lang,
                        )?;
                        app.db.add_milling(
                            &app.mill_date,
                            p_kg,
                            p_bags,
                            r_kg,
                            b_kg,
                            h_bags,
                            app.mill_service_done,
                            &app.mill_note,
                            lang,
                        )?;
                        Ok(())
                    })();

                    match res {
                        Ok(()) => {
                            app.mill_paddy_kg.clear();
                            app.mill_paddy_bags.clear();
                            app.mill_rice_kg.clear();
                            app.mill_broken_kg.clear();
                            app.mill_husk_bags.clear();
                            app.mill_service_done = false;
                            app.mill_note.clear();
                            app.after_mutation(i18n::toast_saved(lang));
                        }
                        Err(e) => app.set_toast(e, true),
                    }
                }
            });
        };

        let draw_side = |app: &mut Self, ui: &mut egui::Ui| {
            stock_banner(
                ui,
                p,
                i18n::available_stock_label(lang),
                &i18n::stock_kg_bags_fmt(
                    lang,
                    &formatters::format_kg(app.balances.paddy_kg),
                    &formatters::format_bags(app.balances.paddy_bags),
                ),
            );
            ui.add_space(12.0);
            if let (Ok(pk), Ok(rk)) = (
                app.mill_paddy_kg.trim().parse::<f64>(),
                app.mill_rice_kg.trim().parse::<f64>(),
            ) {
                if pk > 0.0 && rk >= 0.0 {
                    card_frame(p).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let rec = (rk / pk) * 100.0;
                        detail_kv(
                            ui,
                            i18n::detail_recovery(lang),
                            &format!("{:.1}%", rec),
                            p,
                        );
                        let next_svc = if app.mill_service_done {
                            0.0
                        } else {
                            app.service_progress_kg + pk
                        };
                        detail_kv(
                            ui,
                            i18n::dash_service_title(lang),
                            &format!("{} / 15,000 kg", formatters::format_kg(next_svc)),
                            p,
                        );
                    });
                    ui.add_space(12.0);
                }
            }
            app.draw_commodity_recent_panel(ui, p, HistoryFilter::Milling);
        };

        if wide {
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(left_w, 0.0),
                    Layout::top_down(Align::LEFT),
                    |ui| draw_form(self, ui),
                );
                ui.allocate_ui_with_layout(
                    Vec2::new(right_w, 0.0),
                    Layout::top_down(Align::LEFT),
                    |ui| draw_side(self, ui),
                );
            });
        } else {
            stock_banner(
                ui,
                p,
                i18n::available_stock_label(lang),
                &i18n::stock_kg_bags_fmt(
                    lang,
                    &formatters::format_kg(self.balances.paddy_kg),
                    &formatters::format_bags(self.balances.paddy_bags),
                ),
            );
            ui.add_space(12.0);
            draw_form(self, ui);
        }
    }

    fn draw_summary(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let lang = self.lang();
        card_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let mut changed = false;
            ui.horizontal(|ui| {
                if option_chip(
                    ui,
                    i18n::period_monthly(lang),
                    self.summary_mode == SummaryMode::Monthly,
                    110.0,
                    p,
                )
                .clicked()
                {
                    self.summary_mode = SummaryMode::Monthly;
                    changed = true;
                }
                if option_chip(
                    ui,
                    i18n::period_yearly(lang),
                    self.summary_mode == SummaryMode::Yearly,
                    110.0,
                    p,
                )
                .clicked()
                {
                    self.summary_mode = SummaryMode::Yearly;
                    changed = true;
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if small_pill_btn(ui, ">", p).clicked() {
                        match self.summary_mode {
                            SummaryMode::Monthly => {
                                if self.summary_month == 12 {
                                    self.summary_month = 1;
                                    self.summary_year += 1;
                                } else {
                                    self.summary_month += 1;
                                }
                            }
                            SummaryMode::Yearly => self.summary_year += 1,
                        }
                        changed = true;
                    }
                    let label = match self.summary_mode {
                        SummaryMode::Monthly => format!(
                            "{} {}",
                            formatters::month_full(lang, self.summary_month),
                            self.summary_year
                        ),
                        SummaryMode::Yearly => format!("{}", self.summary_year),
                    };
                    txt(ui, &label, 16.0, true, p.text_primary);
                    if small_pill_btn(ui, "<", p).clicked() {
                        match self.summary_mode {
                            SummaryMode::Monthly => {
                                if self.summary_month == 1 {
                                    self.summary_month = 12;
                                    self.summary_year -= 1;
                                } else {
                                    self.summary_month -= 1;
                                }
                            }
                            SummaryMode::Yearly => self.summary_year -= 1,
                        }
                        changed = true;
                    }
                });
            });
            if changed {
                self.refresh_summary_and_report();
            }
        });

        ui.add_space(14.0);
        let s = &self.summary_data;
        let groups: [(&str, Color32, Vec<(&str, String)>); 3] = [
            (
                i18n::commodity_label(lang, Commodity::Paddy),
                p.accent_gold,
                vec![
                    (
                        i18n::summary_paddy_in(lang),
                        i18n::stock_kg_bags_fmt(
                            lang,
                            &formatters::format_kg(s.paddy_in_kg),
                            &formatters::format_bags(s.paddy_in_bags),
                        ),
                    ),
                    (
                        i18n::summary_paddy_milled(lang),
                        i18n::stock_kg_bags_fmt(
                            lang,
                            &formatters::format_kg(s.milling_paddy_kg),
                            &formatters::format_bags(s.milling_paddy_bags),
                        ),
                    ),
                    (i18n::summary_milling_count(lang), s.milling_count.to_string()),
                    (i18n::summary_service_count(lang), s.service_count.to_string()),
                ],
            ),
            (
                i18n::commodity_label(lang, Commodity::Rice),
                p.accent_green,
                vec![
                    (
                        i18n::summary_rice_milled(lang),
                        formatters::format_kg_unit(s.milling_rice_kg),
                    ),
                    (
                        i18n::summary_rice_offering(lang),
                        formatters::format_kg_unit(s.rice_in_kg),
                    ),
                    (
                        i18n::summary_rice_out(lang),
                        formatters::format_kg_unit(s.rice_out_kg),
                    ),
                ],
            ),
            (
                match lang {
                    Lang::En => "Rice Dust & Husk",
                    Lang::Si => "සහල් කුඩු සහ දහයියා",
                },
                p.accent_amber,
                vec![
                    (
                        i18n::summary_broken_in(lang),
                        formatters::format_kg_unit(s.milling_broken_kg),
                    ),
                    (
                        i18n::summary_broken_out(lang),
                        formatters::format_kg_unit(s.broken_out_kg),
                    ),
                    (
                        i18n::summary_husk_in(lang),
                        i18n::bags_fmt(lang, &formatters::format_bags(s.milling_husk_bags)),
                    ),
                    (
                        i18n::summary_husk_out(lang),
                        i18n::bags_fmt(lang, &formatters::format_bags(s.husk_out_bags)),
                    ),
                ],
            ),
        ];

        let avail_w = ui.available_width();
        if avail_w >= 860.0 {
            let gap = ui.spacing().item_spacing.x;
            let col_w = (avail_w - 2.0 * gap) / 3.0;
            ui.horizontal_top(|ui| {
                for (title, color, rows) in &groups {
                    ui.allocate_ui_with_layout(Vec2::new(col_w, 0.0), Layout::top_down(Align::LEFT), |ui| {
                        summary_group_card(ui, title, *color, rows, p);
                    });
                }
            });
        } else {
            for (title, color, rows) in &groups {
                summary_group_card(ui, title, *color, rows, p);
                ui.add_space(10.0);
            }
        }
    }

    fn draw_history(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let lang = self.lang();
        card_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let total_w = ui.available_width();
                let search_w = 220.0_f32.min((total_w * 0.30).max(160.0));
                let chips_w = (total_w - search_w - 12.0).max(260.0);

                ui.allocate_ui_with_layout(
                    Vec2::new(chips_w, 0.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.horizontal_wrapped(|ui| {
                            let filters = [
                                (HistoryFilter::All, i18n::filter_all(lang)),
                                (HistoryFilter::Paddy, i18n::commodity_label(lang, Commodity::Paddy)),
                                (HistoryFilter::Rice, i18n::commodity_label(lang, Commodity::Rice)),
                                (HistoryFilter::Broken, i18n::commodity_label(lang, Commodity::Broken)),
                                (HistoryFilter::Husk, i18n::commodity_label(lang, Commodity::Husk)),
                                (HistoryFilter::Milling, i18n::section_title(lang, Section::Milling)),
                            ];
                            for (f, lbl) in filters {
                                let chip_w = if lang == Lang::Si && f == HistoryFilter::Broken {
                                    114.0
                                } else {
                                    96.0
                                };
                                if option_chip(ui, lbl, self.history_filter == f, chip_w, p)
                                    .clicked()
                                {
                                    self.history_filter = f;
                                }
                            }
                        });
                    },
                );

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    Frame::none()
                        .fill(p.input_bg)
                        .stroke(Stroke::new(1.2_f32, p.card_stroke))
                        .rounding(Rounding::same(8.0))
                        .inner_margin(Margin::symmetric(10.0, 6.0))
                        .show(ui, |ui| {
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut self.history_search)
                                    .frame(false)
                                    .desired_width(search_w - 22.0),
                            );
                            if self.history_search.is_empty() && !resp.has_focus() {
                                sinhala_render::paint_text_left(
                                    ui,
                                    Pos2::new(resp.rect.min.x + 2.0, resp.rect.center().y),
                                    i18n::search_hint(lang),
                                    13.0,
                                    false,
                                    p.text_muted,
                                    resp.rect.width(),
                                );
                            }
                        });
                });
            });

            ui.add_space(12.0);
            let q = self.history_search.trim().to_lowercase();
            let filtered: Vec<HistoryItem> = self
                .full_history
                .iter()
                .filter(|it| matches_filter(it, self.history_filter))
                .filter(|it| q.is_empty() || matches_search(it, &q))
                .cloned()
                .collect();

            if filtered.is_empty() {
                txt(ui, i18n::dash_history_empty(lang), 13.5, false, p.text_muted);
            } else {
                for (idx, item) in filtered.iter().enumerate() {
                    if idx > 0 {
                        ui.add_space(6.0);
                    }
                    self.draw_history_row(ui, item, p);
                }
            }
        });
    }

    fn draw_report(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let lang = self.lang();
        let avail_w = ui.available_width();
        let wide = avail_w >= 840.0;
        let gap = ui.spacing().item_spacing.x;
        let left_w = if wide { (avail_w - gap) * 0.66 } else { avail_w };
        let right_w = avail_w - gap - left_w;

        let draw_preview = |app: &Self, ui: &mut egui::Ui| {
            card_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                Frame::none()
                    .fill(p.input_bg)
                    .stroke(Stroke::new(1.0_f32, p.card_stroke))
                    .rounding(Rounding::same(10.0))
                    .inner_margin(Margin::same(14.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        sinhala_render::show_report_text(
                            ui,
                            &app.cached_report_text,
                            13.0,
                            p.text_primary,
                        );
                    });
            });
        };

        let draw_actions = |app: &mut Self, ui: &mut egui::Ui| {
            card_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                txt(
                    ui,
                    i18n::report_current_stock(lang),
                    15.0,
                    true,
                    p.text_primary,
                );
                ui.add_space(8.0);
                detail_kv(
                    ui,
                    i18n::commodity_label(lang, Commodity::Paddy),
                    &i18n::stock_kg_bags_fmt(
                        lang,
                        &formatters::format_kg(app.balances.paddy_kg),
                        &formatters::format_bags(app.balances.paddy_bags),
                    ),
                    p,
                );
                detail_kv(
                    ui,
                    i18n::commodity_label(lang, Commodity::Rice),
                    &formatters::format_kg_unit(app.balances.rice_kg),
                    p,
                );
                detail_kv(
                    ui,
                    i18n::commodity_label(lang, Commodity::Broken),
                    &formatters::format_kg_unit(app.balances.broken_kg),
                    p,
                );
                detail_kv(
                    ui,
                    i18n::commodity_label(lang, Commodity::Husk),
                    &i18n::bags_fmt(lang, &formatters::format_bags(app.balances.husk_bags)),
                    p,
                );

                ui.add_space(12.0);
                if primary_btn(ui, i18n::btn_copy_report(lang), ui.available_width(), p).clicked() {
                    ui.ctx().copy_text(app.cached_report_text.clone());
                    app.set_toast(i18n::toast_copied(lang), false);
                }
                ui.add_space(8.0);
                if secondary_btn(ui, i18n::btn_save_report(lang), ui.available_width(), p).clicked()
                {
                    let default_name = format!("paddy-store-report-{}.txt", formatters::today_iso());
                    if let Some(path) = rfd::FileDialog::new()
                        .set_file_name(&default_name)
                        .add_filter("Text Report", &["txt"])
                        .save_file()
                    {
                        match std::fs::write(&path, app.cached_report_text.as_bytes()) {
                            Ok(()) => app.set_toast(i18n::toast_saved(lang), false),
                            Err(e) => app.set_toast(format!("Save error: {}", e), true),
                        }
                    }
                }
            });
        };

        if wide {
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(left_w, 0.0),
                    Layout::top_down(Align::LEFT),
                    |ui| draw_preview(self, ui),
                );
                ui.allocate_ui_with_layout(
                    Vec2::new(right_w, 0.0),
                    Layout::top_down(Align::LEFT),
                    |ui| draw_actions(self, ui),
                );
            });
        } else {
            draw_actions(self, ui);
            ui.add_space(12.0);
            draw_preview(self, ui);
        }
    }

    fn draw_backup(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let lang = self.lang();
        ui.columns(2, |cols| {
            card_frame(p).show(&mut cols[0], |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(210.0);
                txt(ui, i18n::backup_auto_title(lang), 16.0, true, p.text_primary);
                ui.add_space(6.0);
                txt(ui, i18n::backup_auto_desc(lang), 13.5, false, p.text_secondary);
                ui.add_space(10.0);
                Frame::none()
                    .fill(p.input_bg)
                    .stroke(Stroke::new(1.0_f32, p.card_stroke))
                    .rounding(Rounding::same(8.0))
                    .inner_margin(Margin::same(10.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        sinhala_render::show_report_text(
                            ui,
                            &self.auto_backup_status,
                            12.0,
                            p.text_muted,
                        );
                    });
            });

            card_frame(p).show(&mut cols[1], |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(210.0);
                txt(ui, i18n::backup_manual_title(lang), 16.0, true, p.text_primary);
                ui.add_space(6.0);
                txt(ui, i18n::backup_manual_desc(lang), 13.5, false, p.text_secondary);
                ui.add_space(16.0);

                if primary_btn(ui, i18n::btn_export_backup(lang), ui.available_width(), p)
                    .clicked()
                {
                    let default_name =
                        format!("paddy-store-backup-{}.json", formatters::today_iso());
                    if let Some(path) = rfd::FileDialog::new()
                        .set_file_name(&default_name)
                        .add_filter("Paddy Store Backup", &["json"])
                        .save_file()
                    {
                        let res = (|| -> Result<(), String> {
                            let snap = self.db.export_snapshot()?;
                            backup::write_atomic_backup_file(&path, &snap)
                        })();
                        match res {
                            Ok(()) => self.set_toast(i18n::toast_backup_saved(lang), false),
                            Err(e) => self.set_toast(e, true),
                        }
                    }
                }

                if self.is_editor {
                    ui.add_space(8.0);
                    if secondary_btn(ui, i18n::btn_restore_backup(lang), ui.available_width(), p)
                        .clicked()
                    {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("Paddy Store Backup", &["json"])
                            .pick_file()
                        {
                            let res = (|| -> Result<(), String> {
                                let raw = std::fs::read_to_string(&path)
                                    .map_err(|e| format!("Read backup failed: {}", e))?;
                                let snap = backup::decode_and_validate(&raw)?;
                                self.db.apply_validated_backup(&snap)?;
                                Ok(())
                            })();
                            match res {
                                Ok(()) => self.after_mutation(i18n::toast_backup_restored(lang)),
                                Err(e) => self.set_toast(e, true),
                            }
                        }
                    }
                }
            });
        });
    }

    fn draw_settings(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let lang = self.lang();
        ui.columns(2, |cols| {
            card_frame(p).show(&mut cols[0], |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(152.0);
                txt(ui, i18n::settings_language_title(lang), 16.0, true, p.text_primary);
                ui.add_space(6.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(ui.available_width(), 42.0),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        txt(ui, i18n::settings_language_desc(lang), 13.5, false, p.text_secondary);
                    },
                );
                ui.add_space(10.0);
                let gap = 8.0_f32;
                let w2 = ((ui.available_width() - gap) / 2.0).floor().max(80.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    if option_chip(ui, "English", lang == Lang::En, w2, p).clicked() {
                        self.switch_lang(Lang::En);
                    }
                    if option_chip(ui, "සිංහල", lang == Lang::Si, w2, p).clicked() {
                        self.switch_lang(Lang::Si);
                    }
                });
            });

            card_frame(p).show(&mut cols[1], |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(152.0);
                txt(ui, i18n::settings_theme_title(lang), 16.0, true, p.text_primary);
                ui.add_space(6.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(ui.available_width(), 42.0),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        txt(ui, i18n::settings_theme_desc(lang), 13.5, false, p.text_secondary);
                    },
                );
                ui.add_space(10.0);
                let gap = 8.0_f32;
                let w3 = ((ui.available_width() - 2.0 * gap) / 3.0).floor().max(64.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for mode in [ThemeMode::Default, ThemeMode::Light, ThemeMode::Amoled] {
                        if option_chip(
                            ui,
                            i18n::theme_label(lang, mode),
                            self.prefs.theme == mode,
                            w3,
                            p,
                        )
                        .clicked()
                        {
                            self.request_theme_switch(mode);
                        }
                    }
                });
            });
        });

        ui.add_space(14.0);

        card_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_max_width((ui.available_width() - 250.0).max(260.0));
                    txt(ui, i18n::settings_editor_title(lang), 16.0, true, p.text_primary);
                    ui.add_space(4.0);
                    let desc = if self.is_editor {
                        i18n::settings_editor_desc_unlocked(
                            lang,
                            self.editor_email.as_deref().unwrap_or("editor"),
                        )
                    } else {
                        i18n::settings_editor_desc_locked(lang).to_string()
                    };
                    txt(ui, &desc, 13.5, false, p.text_secondary);
                    if !self.firebase.is_configured() {
                        ui.add_space(6.0);
                        txt(ui, i18n::err_firebase_unconfigured(lang), 12.0, false, p.accent_orange);
                    }
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if self.is_editor {
                        if secondary_btn(ui, i18n::editor_sign_out_btn(lang), 220.0, p).clicked() {
                            self.firebase.sign_out();
                        }
                    } else if primary_btn(ui, i18n::editor_login_btn(lang), 220.0, p).clicked() {
                        self.open_editor_login();
                    }
                });
            });
        });

        if self.is_editor {
            ui.add_space(14.0);

            card_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.set_max_width((ui.available_width() - 250.0).max(260.0));
                        txt(ui, i18n::settings_reset_title(lang), 16.0, true, p.accent_crimson);
                        ui.add_space(4.0);
                        txt(ui, i18n::settings_reset_desc(lang), 13.5, false, p.text_secondary);
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if danger_btn(ui, i18n::btn_settings_reset(lang), 220.0, p).clicked() {
                            self.reset_step = 1;
                        }
                    });
                });
            });
        }
    }

    fn draw_correct_modal(&mut self, ctx: &egui::Context, p: &Palette) {
        let Some(mut dlg) = self.correct_dialog.take() else {
            return;
        };
        let lang = self.lang();
        let mut keep_open = true;
        let title = format!(
            "{} — {}",
            i18n::correct_stock_btn(lang),
            i18n::commodity_label(lang, dlg.commodity)
        );
        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(Vec2::new(400.0, 290.0))
            .show(ctx, |ui| {
                txt(
                    ui,
                    &format!(
                        "{} — {}",
                        i18n::correct_stock_btn(lang),
                        i18n::commodity_label(lang, dlg.commodity)
                    ),
                    16.0,
                    true,
                    p.text_primary,
                );
                ui.add_space(6.0);
                field_row(ui, i18n::field_date(lang), &mut dlg.date, p);
                if matches!(
                    dlg.commodity,
                    Commodity::Paddy | Commodity::Rice | Commodity::Broken
                ) {
                    field_row(ui, i18n::field_counted_kg(lang), &mut dlg.kg_input, p);
                }
                if matches!(dlg.commodity, Commodity::Paddy | Commodity::Husk) {
                    field_row(ui, i18n::field_counted_bags(lang), &mut dlg.bags_input, p);
                }
                field_row(ui, i18n::field_note_optional(lang), &mut dlg.note, p);

                if let Some(err) = &dlg.error {
                    txt(ui, err, 12.5, false, p.accent_crimson);
                }

                ui.add_space(10.0);
                ui.columns(2, |cols| {
                    if secondary_btn(&mut cols[0], i18n::cancel_btn(lang), 0.0, p).clicked() {
                        keep_open = false;
                    }
                    if primary_btn(&mut cols[1], i18n::apply_btn(lang), 0.0, p).clicked() {
                        let res = (|| -> Result<(), String> {
                            let new_kg = if matches!(
                                dlg.commodity,
                                Commodity::Paddy | Commodity::Rice | Commodity::Broken
                            ) {
                                Some(validation::parse_non_negative_kg(
                                    &dlg.kg_input,
                                    i18n::field_counted_kg(lang),
                                    false,
                                    lang,
                                )?)
                            } else {
                                None
                            };
                            let new_bags =
                                if matches!(dlg.commodity, Commodity::Paddy | Commodity::Husk) {
                                    Some(validation::parse_non_negative_bags(
                                        &dlg.bags_input,
                                        i18n::field_counted_bags(lang),
                                        false,
                                        lang,
                                    )?)
                                } else {
                                    None
                                };
                            self.db.correct_stock(
                                dlg.commodity,
                                &dlg.date,
                                new_kg,
                                new_bags,
                                &dlg.note,
                                lang,
                            )?;
                            Ok(())
                        })();
                        match res {
                            Ok(()) => {
                                keep_open = false;
                                self.after_mutation(i18n::toast_saved(lang));
                            }
                            Err(e) => dlg.error = Some(e),
                        }
                    }
                });
            });
        if keep_open {
            self.correct_dialog = Some(dlg);
        }
    }

    fn draw_detail_modal(&mut self, ctx: &egui::Context, p: &Palette) {
        let Some(modal) = self.detail_modal.take() else {
            return;
        };
        let lang = self.lang();
        let mut keep_open = true;

        match &modal {
            DetailModal::Ledger(entry) => {
                egui::Window::new(i18n::detail_entry_title(lang))
                    .collapsible(false)
                    .resizable(false)
                    .title_bar(false)
                    .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                    .fixed_size(Vec2::new(430.0, 340.0))
                    .show(ctx, |ui| {
                        txt(ui, i18n::detail_entry_title(lang), 16.0, true, p.text_primary);
                        ui.add_space(6.0);
                        detail_kv(ui, i18n::detail_date(lang), &entry.date, p);
                        detail_kv(ui, i18n::detail_type(lang), i18n::kind_label(lang, entry.kind), p);
                        detail_kv(
                            ui,
                            i18n::detail_commodity(lang),
                            i18n::commodity_label(lang, entry.commodity),
                            p,
                        );
                        if entry.delta_kg.abs() > validation::EPSILON {
                            detail_kv(
                                ui,
                                i18n::detail_weight(lang),
                                &formatters::format_signed_kg_unit(entry.delta_kg),
                                p,
                            );
                        }
                        if entry.delta_bags != 0 {
                            detail_kv(
                                ui,
                                i18n::detail_bags_label(lang),
                                &i18n::bags_fmt(
                                    lang,
                                    &formatters::format_signed_bags(entry.delta_bags),
                                ),
                                p,
                            );
                        }
                        if let Some(v) = entry.variety.as_deref().or(entry.destination.as_deref())
                        {
                            if !v.is_empty() {
                                detail_kv(ui, i18n::detail_label(lang), v, p);
                            }
                        }
                        if let Some(dn) = &entry.donor_name {
                            if !dn.is_empty() {
                                detail_kv(ui, i18n::field_donor_name(lang), dn, p);
                            }
                        }
                        if let Some(dp) = &entry.donor_phone {
                            if !dp.is_empty() {
                                detail_kv(ui, i18n::field_donor_phone(lang), dp, p);
                            }
                        }
                        if let Some(da) = &entry.donor_address {
                            if !da.is_empty() {
                                detail_kv(ui, i18n::field_donor_address(lang), da, p);
                            }
                        }
                        if let Some(note) = &entry.note {
                            if !note.is_empty() {
                                detail_kv(ui, i18n::field_note_optional(lang), note, p);
                            }
                        }
                        if let Some(err) = &self.detail_error {
                            ui.add_space(4.0);
                            txt(ui, err, 12.5, false, p.accent_crimson);
                        }
                        ui.add_space(10.0);
                        if self.is_editor {
                            ui.columns(2, |cols| {
                                if secondary_btn(&mut cols[0], i18n::close_label(lang), 0.0, p)
                                    .clicked()
                                {
                                    keep_open = false;
                                }
                                if danger_btn(&mut cols[1], i18n::delete_btn(lang), 0.0, p)
                                    .clicked()
                                {
                                    match self.db.delete_ledger_entry(entry.id, lang) {
                                        Ok(()) => {
                                            keep_open = false;
                                            self.after_mutation(i18n::toast_deleted(lang));
                                        }
                                        Err(e) => self.detail_error = Some(e),
                                    }
                                }
                            });
                        } else if secondary_btn(ui, i18n::close_label(lang), ui.available_width(), p)
                            .clicked()
                        {
                            keep_open = false;
                        }
                    });
            }
            DetailModal::Milling(detail) => {
                let m = &detail.milling;
                egui::Window::new(i18n::detail_milling_title(lang))
                    .collapsible(false)
                    .resizable(false)
                    .title_bar(false)
                    .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                    .fixed_size(Vec2::new(430.0, 360.0))
                    .show(ctx, |ui| {
                        txt(ui, i18n::detail_milling_title(lang), 16.0, true, p.text_primary);
                        ui.add_space(6.0);
                        detail_kv(ui, i18n::detail_date(lang), &m.date, p);
                        detail_kv(
                            ui,
                            i18n::field_paddy_taken_kg(lang),
                            &i18n::stock_kg_bags_fmt(
                                lang,
                                &formatters::format_kg(m.paddy_kg),
                                &formatters::format_bags(m.paddy_bags),
                            ),
                            p,
                        );
                        detail_kv(
                            ui,
                            i18n::field_rice_produced_kg(lang),
                            &formatters::format_kg_unit(m.rice_kg),
                            p,
                        );
                        detail_kv(
                            ui,
                            i18n::field_broken_produced_kg(lang),
                            &formatters::format_kg_unit(m.broken_kg),
                            p,
                        );
                        detail_kv(
                            ui,
                            i18n::field_husk_produced_bags(lang),
                            &i18n::bags_fmt(lang, &formatters::format_bags(m.husk_bags)),
                            p,
                        );
                        if m.paddy_kg > 0.0 {
                            detail_kv(
                                ui,
                                i18n::detail_recovery(lang),
                                &format!("{:.1}%", (m.rice_kg / m.paddy_kg) * 100.0),
                                p,
                            );
                        }
                        if m.service_done {
                            detail_kv(
                                ui,
                                i18n::dash_service_title(lang),
                                i18n::detail_service_done_yes(lang),
                                p,
                            );
                        }
                        detail_kv(
                            ui,
                            i18n::dash_service_title(lang),
                            &format!(
                                "{} / 15,000 kg",
                                formatters::format_kg(detail.milled_in_cycle_up_to_this_kg)
                            ),
                            p,
                        );
                        if let Some(err) = &self.detail_error {
                            ui.add_space(4.0);
                            txt(ui, err, 12.5, false, p.accent_crimson);
                        }
                        ui.add_space(10.0);
                        if self.is_editor {
                            ui.columns(2, |cols| {
                                if secondary_btn(&mut cols[0], i18n::close_label(lang), 0.0, p)
                                    .clicked()
                                {
                                    keep_open = false;
                                }
                                if danger_btn(&mut cols[1], i18n::delete_btn(lang), 0.0, p)
                                    .clicked()
                                {
                                    match self.db.delete_milling(m.id, lang) {
                                        Ok(()) => {
                                            keep_open = false;
                                            self.after_mutation(i18n::toast_deleted(lang));
                                        }
                                        Err(e) => self.detail_error = Some(e),
                                    }
                                }
                            });
                        } else if secondary_btn(ui, i18n::close_label(lang), ui.available_width(), p)
                            .clicked()
                        {
                            keep_open = false;
                        }
                    });
            }
        }

        if keep_open {
            self.detail_modal = Some(modal);
        } else {
            self.detail_error = None;
        }
    }

    fn draw_reset_modals(&mut self, ctx: &egui::Context, p: &Palette) {
        if self.reset_step == 0 {
            return;
        }
        let lang = self.lang();
        if self.reset_step == 1 {
            egui::Window::new(i18n::dialog_reset_1_title(lang))
                .collapsible(false)
                .resizable(false)
                .title_bar(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .fixed_size(Vec2::new(430.0, 220.0))
                .show(ctx, |ui| {
                    txt(ui, i18n::dialog_reset_1_title(lang), 16.0, true, p.text_primary);
                    ui.add_space(6.0);
                    txt(ui, i18n::dialog_reset_1_msg(lang), 13.5, false, p.text_primary);
                    ui.add_space(16.0);
                    ui.columns(2, |cols| {
                        if secondary_btn(&mut cols[0], i18n::cancel_btn(lang), 0.0, p).clicked() {
                            self.reset_step = 0;
                        }
                        if danger_btn(&mut cols[1], i18n::continue_btn(lang), 0.0, p).clicked() {
                            self.reset_step = 2;
                        }
                    });
                });
        } else if self.reset_step == 2 {
            egui::Window::new(i18n::dialog_reset_2_title(lang))
                .collapsible(false)
                .resizable(false)
                .title_bar(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .fixed_size(Vec2::new(430.0, 200.0))
                .show(ctx, |ui| {
                    txt(ui, i18n::dialog_reset_2_title(lang), 16.0, true, p.accent_crimson);
                    ui.add_space(6.0);
                    txt(ui, i18n::dialog_reset_2_msg(lang), 13.5, true, p.accent_crimson);
                    ui.add_space(16.0);
                    ui.columns(2, |cols| {
                        if secondary_btn(&mut cols[0], i18n::cancel_btn(lang), 0.0, p).clicked() {
                            self.reset_step = 0;
                        }
                        if danger_btn(&mut cols[1], i18n::btn_reset_confirm(lang), 0.0, p).clicked()
                        {
                            self.reset_step = 0;
                            match self.db.clear_all_data() {
                                Ok(()) => self.after_mutation(i18n::toast_all_data_cleared(lang)),
                                Err(e) => self.set_toast(e, true),
                            }
                        }
                    });
                });
        }
    }

    fn draw_editor_login_modal(&mut self, ctx: &egui::Context, p: &Palette) {
        if !self.show_editor_login {
            return;
        }
        let lang = self.lang();
        let mut keep_open = true;
        let mut submit_now = false;

        egui::Window::new(i18n::dialog_editor_login_title(lang))
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(Vec2::new(400.0, 250.0))
            .show(ctx, |ui| {
                txt(
                    ui,
                    i18n::dialog_editor_login_title(lang),
                    16.0,
                    true,
                    p.text_primary,
                );
                ui.add_space(6.0);
                field_row(ui, i18n::field_editor_email(lang), &mut self.login_email, p);

                ui.add_space(4.0);
                txt(ui, i18n::field_editor_password(lang), 12.5, false, p.text_secondary);
                ui.add_space(3.0);
                Frame::none()
                    .fill(p.input_bg)
                    .stroke(Stroke::new(1.2_f32, p.card_stroke))
                    .rounding(Rounding::same(8.0))
                    .inner_margin(Margin::symmetric(10.0, 7.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let pw_resp = ui.add(
                            egui::TextEdit::singleline(&mut self.login_password)
                                .password(true)
                                .frame(false)
                                .desired_width(f32::INFINITY),
                        );
                        if pw_resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                            submit_now = true;
                        }
                    });

                if let Some(err) = &self.login_error {
                    ui.add_space(6.0);
                    txt(ui, err, 12.5, false, p.accent_crimson);
                }

                let mut reset_now = false;
                ui.add_space(6.0);
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new(i18n::btn_forgot_password(lang))
                                .size(12.0)
                                .color(p.accent_gold),
                        )
                        .frame(false),
                    )
                    .clicked()
                    && !self.login_busy
                {
                    reset_now = true;
                }

                ui.add_space(12.0);
                ui.columns(2, |cols| {
                    if secondary_btn(&mut cols[0], i18n::cancel_btn(lang), 0.0, p).clicked()
                        && !self.login_busy
                    {
                        keep_open = false;
                    }
                    let btn_label = if self.login_busy {
                        "..."
                    } else {
                        i18n::btn_sign_in(lang)
                    };
                    if primary_btn(&mut cols[1], btn_label, 0.0, p).clicked() && !self.login_busy {
                        submit_now = true;
                    }
                });

                if reset_now && !self.login_busy {
                    let email = self.login_email.trim().to_string();
                    if email.is_empty() {
                        self.login_error = Some(i18n::err_enter_email_first(lang).to_string());
                    } else {
                        self.login_busy = true;
                        self.login_error = None;
                        self.firebase.send_password_reset_async(email);
                    }
                }
            });

        if submit_now && !self.login_busy {
            let email = self.login_email.trim().to_string();
            let password = self.login_password.clone();
            if email.is_empty() || password.is_empty() {
                self.login_error = Some(i18n::err_email_password_required(lang).to_string());
            } else {
                self.login_busy = true;
                self.login_error = None;
                self.firebase.sign_in_async(email, password);
            }
        }

        if !keep_open {
            self.show_editor_login = false;
            self.login_error = None;
            self.login_password.clear();
        }
    }
}

fn matches_filter(item: &HistoryItem, filter: HistoryFilter) -> bool {
    match (filter, item) {
        (HistoryFilter::All, _) => true,
        (HistoryFilter::Milling, HistoryItem::Milling { .. }) => true,
        (HistoryFilter::Paddy, HistoryItem::Ledger(e)) => e.commodity == Commodity::Paddy,
        (HistoryFilter::Rice, HistoryItem::Ledger(e)) => e.commodity == Commodity::Rice,
        (HistoryFilter::Broken, HistoryItem::Ledger(e)) => e.commodity == Commodity::Broken,
        (HistoryFilter::Husk, HistoryItem::Ledger(e)) => e.commodity == Commodity::Husk,
        _ => false,
    }
}

fn matches_search(item: &HistoryItem, q: &str) -> bool {
    match item {
        HistoryItem::Milling { milling, .. } => milling.date.to_lowercase().contains(q),
        HistoryItem::Ledger(e) => {
            e.date.to_lowercase().contains(q)
                || e.variety.as_deref().unwrap_or("").to_lowercase().contains(q)
                || e.destination.as_deref().unwrap_or("").to_lowercase().contains(q)
                || e.donor_name.as_deref().unwrap_or("").to_lowercase().contains(q)
                || e.note.as_deref().unwrap_or("").to_lowercase().contains(q)
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn kpi_card(
    ui: &mut egui::Ui,
    p: &Palette,
    accent: Color32,
    title: &str,
    value: &str,
    subtitle: &str,
    correct_label: &str,
    action_label: &str,
) -> (bool, bool) {
    let mut correct_clicked = false;
    let mut open_clicked = false;
    card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.set_min_height(132.0);

        let (strip, _) = ui.allocate_exact_size(Vec2::new(32.0, 3.5), Sense::hover());
        ui.painter().rect_filled(strip, Rounding::same(2.0), accent);
        ui.add_space(4.0);

        ui.horizontal(|ui| {
            txt(ui, title, 14.0, true, accent);
            if !correct_label.is_empty() {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if small_pill_btn(ui, correct_label, p).clicked() {
                        correct_clicked = true;
                    }
                });
            }
        });
        ui.add_space(8.0);
        txt(ui, value, 24.0, true, p.text_primary);
        txt(ui, subtitle, 12.5, false, p.text_secondary);
        if !action_label.is_empty() {
            ui.add_space(6.0);
            if text_link_btn(ui, action_label, accent).clicked() {
                open_clicked = true;
            }
        }
    });
    (correct_clicked, open_clicked)
}

fn mini_stat(ui: &mut egui::Ui, label: &str, val: &str, color: Color32, p: &Palette) {
    Frame::none()
        .fill(p.card_alt_bg)
        .rounding(Rounding::same(10.0))
        .inner_margin(Margin::symmetric(10.0, 8.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            txt_trunc(ui, label, 11.5, false, p.text_muted);
            txt(ui, val, 15.0, true, color);
        });
}

fn summary_group_card(
    ui: &mut egui::Ui,
    title: &str,
    accent: Color32,
    rows: &[(&str, String)],
    p: &Palette,
) {
    card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.set_min_height(190.0);
        txt(ui, title, 16.0, true, accent);
        ui.add_space(8.0);
        for (idx, (k, v)) in rows.iter().enumerate() {
            if idx > 0 {
                ui.separator();
            }
            detail_kv(ui, k, v, p);
        }
    });
}

fn sidebar_nav_btn(ui: &mut egui::Ui, label: &str, active: bool, p: &Palette) -> egui::Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 34.0), Sense::click());
    let fill = if active {
        p.sidebar_active_bg
    } else if resp.hovered() {
        Color32::from_rgba_unmultiplied(255, 255, 255, 20)
    } else {
        Color32::TRANSPARENT
    };
    let fg = if active {
        p.sidebar_active_fg
    } else {
        p.sidebar_text
    };
    ui.painter().rect_filled(rect, Rounding::same(10.0), fill);
    sinhala_render::paint_text_left(
        ui,
        Pos2::new(rect.min.x + 14.0, rect.center().y),
        label,
        13.5,
        active,
        fg,
        (w - 24.0).max(40.0),
    );
    resp
}

fn header_quick_btn(
    ui: &mut egui::Ui,
    text: &str,
    primary: bool,
    p: &Palette,
) -> egui::Response {
    let fill = if primary { p.accent_primary } else { p.pill_bg };
    let hover = if primary { p.accent_primary.gamma_multiply(0.88) } else { p.card_alt_bg };
    let fg = if primary {
        p.accent_primary_text
    } else {
        p.text_primary
    };
    styled_btn(
        ui,
        text,
        122.0,
        34.0,
        16.0,
        fill,
        hover,
        Stroke::new(1.0_f32, p.card_stroke),
        12.5,
        true,
        fg,
    )
}

fn card_frame(p: &Palette) -> Frame {
    Frame::none()
        .fill(p.card_bg)
        .stroke(Stroke::new(1.0_f32, p.card_stroke))
        .rounding(Rounding::same(14.0))
        .inner_margin(Margin::same(16.0))
}

fn stock_banner(ui: &mut egui::Ui, p: &Palette, title: &str, value: &str) {
    Frame::none()
        .fill(p.card_alt_bg)
        .stroke(Stroke::new(1.0_f32, p.card_stroke))
        .rounding(Rounding::same(14.0))
        .inner_margin(Margin::symmetric(16.0, 14.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            txt(ui, title, 12.5, false, p.text_secondary);
            ui.add_space(4.0);
            txt(ui, value, 22.0, true, p.accent_gold);
        });
}

fn field_row(ui: &mut egui::Ui, label: &str, value: &mut String, p: &Palette) {
    ui.add_space(4.0);
    txt(ui, label, 12.5, false, p.text_secondary);
    ui.add_space(3.0);
    Frame::none()
        .fill(p.input_bg)
        .stroke(Stroke::new(1.2_f32, p.card_stroke))
        .rounding(Rounding::same(8.0))
        .inner_margin(Margin::symmetric(10.0, 7.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(
                egui::TextEdit::singleline(value)
                    .frame(false)
                    .desired_width(f32::INFINITY),
            );
        });
}

fn suggestion_chips(
    ui: &mut egui::Ui,
    title: &str,
    items: &[String],
    target: &mut String,
    p: &Palette,
) {
    if items.is_empty() {
        return;
    }
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        txt(ui, title, 11.5, false, p.text_muted);
        for item in items.iter().take(6) {
            let w = (item.chars().count() as f32 * 7.5 + 22.0).clamp(52.0, 160.0);
            if styled_btn(
                ui,
                item,
                w,
                26.0,
                12.0,
                p.pill_bg,
                p.card_alt_bg,
                Stroke::new(1.0_f32, p.card_stroke),
                11.5,
                false,
                p.text_primary,
            )
            .clicked()
            {
                *target = item.clone();
            }
        }
    });
}

fn detail_kv(ui: &mut egui::Ui, key: &str, val: &str, p: &Palette) {
    ui.horizontal(|ui| {
        let w = ui.available_width();
        ui.allocate_ui_with_layout(
            Vec2::new((w * 0.64).max(120.0), 20.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                txt_trunc(ui, key, 13.0, false, p.text_muted);
            },
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            txt_trunc(ui, val, 13.5, true, p.text_primary);
        });
    });
    ui.add_space(4.0);
}

fn primary_btn(ui: &mut egui::Ui, text: &str, width: f32, p: &Palette) -> egui::Response {
    let w = if width <= 0.0 {
        ui.available_width()
    } else {
        width
    };
    styled_btn(
        ui,
        text,
        w,
        40.0,
        12.0,
        p.accent_primary,
        p.accent_primary.gamma_multiply(0.88),
        Stroke::NONE,
        14.0,
        true,
        p.accent_primary_text,
    )
}

fn secondary_btn(ui: &mut egui::Ui, text: &str, width: f32, p: &Palette) -> egui::Response {
    let w = if width <= 0.0 {
        ui.available_width()
    } else {
        width
    };
    styled_btn(
        ui,
        text,
        w,
        40.0,
        12.0,
        p.pill_bg,
        p.card_alt_bg,
        Stroke::new(1.0_f32, p.card_stroke),
        14.0,
        true,
        p.text_primary,
    )
}

fn danger_btn(ui: &mut egui::Ui, text: &str, width: f32, p: &Palette) -> egui::Response {
    let w = if width <= 0.0 {
        ui.available_width()
    } else {
        width
    };
    styled_btn(
        ui,
        text,
        w,
        40.0,
        12.0,
        p.accent_crimson,
        p.accent_crimson.gamma_multiply(0.88),
        Stroke::NONE,
        14.0,
        true,
        Color32::WHITE,
    )
}

fn small_pill_btn(ui: &mut egui::Ui, text: &str, p: &Palette) -> egui::Response {
    styled_btn(
        ui,
        text,
        56.0,
        24.0,
        10.0,
        p.pill_bg,
        p.card_alt_bg,
        Stroke::new(1.0_f32, p.card_stroke),
        11.5,
        true,
        p.text_primary,
    )
}

fn option_chip(
    ui: &mut egui::Ui,
    text: &str,
    active: bool,
    width: f32,
    p: &Palette,
) -> egui::Response {
    let w = if width <= 0.0 {
        ui.available_width()
    } else {
        width
    };
    let fill = if active { p.accent_gold } else { p.pill_bg };
    let hover = if active { p.accent_gold } else { p.card_alt_bg };
    let fg = if active {
        p.sidebar_active_fg
    } else {
        p.text_primary
    };
    let stroke = if active {
        Stroke::NONE
    } else {
        Stroke::new(1.0_f32, p.card_stroke)
    };
    styled_btn(ui, text, w, 36.0, 10.0, fill, hover, stroke, 13.0, true, fg)
}

fn txt(ui: &mut egui::Ui, text: &str, size: f32, bold: bool, color: Color32) {
    sinhala_render::show_label(ui, text, size, bold, color);
}

fn txt_trunc(ui: &mut egui::Ui, text: &str, size: f32, bold: bool, color: Color32) {
    sinhala_render::show_label_truncated(ui, text, size, bold, color);
}

fn text_link_btn(ui: &mut egui::Ui, text: &str, color: Color32) -> egui::Response {
    let approx_w = (text.chars().count() as f32 * 10.0 + 14.0).clamp(56.0, 220.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(approx_w, 22.0), Sense::click());
    let draw_c = if resp.hovered() {
        color.gamma_multiply(0.8)
    } else {
        color
    };
    sinhala_render::paint_text_centered(ui, rect, text, 12.5, true, draw_c);
    resp
}

#[allow(clippy::too_many_arguments)]
fn styled_btn(
    ui: &mut egui::Ui,
    text: &str,
    width: f32,
    height: f32,
    rounding: f32,
    fill: Color32,
    hover_fill: Color32,
    stroke: Stroke,
    text_size: f32,
    bold: bool,
    fg: Color32,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width.max(24.0), height), Sense::click());
    let bg = if resp.hovered() || resp.has_focus() {
        hover_fill
    } else {
        fill
    };
    ui.painter()
        .rect(rect, Rounding::same(rounding), bg, stroke);
    sinhala_render::paint_text_centered(ui, rect, text, text_size, bold, fg);
    resp
}

fn draw_lotus_emblem(painter: &egui::Painter, rect: Rect, p: &Palette) {
    let center = rect.center();
    let r = rect.width().min(rect.height()) * 0.48;
    painter.circle_filled(center, r, p.accent_gold.gamma_multiply(0.18));
    painter.circle_stroke(center, r, Stroke::new(1.2_f32, p.accent_gold));

    let petal = p.accent_gold;
    painter.add(PathShape::convex_polygon(
        vec![
            Pos2::new(center.x, center.y + r * 0.36),
            Pos2::new(center.x - r * 0.56, center.y + r * 0.04),
            Pos2::new(center.x - r * 0.32, center.y - r * 0.36),
            Pos2::new(center.x, center.y - r * 0.04),
        ],
        petal.gamma_multiply(0.85),
        Stroke::NONE,
    ));
    painter.add(PathShape::convex_polygon(
        vec![
            Pos2::new(center.x, center.y + r * 0.36),
            Pos2::new(center.x + r * 0.56, center.y + r * 0.04),
            Pos2::new(center.x + r * 0.32, center.y - r * 0.36),
            Pos2::new(center.x, center.y - r * 0.04),
        ],
        petal.gamma_multiply(0.85),
        Stroke::NONE,
    ));
    painter.add(PathShape::convex_polygon(
        vec![
            Pos2::new(center.x, center.y + r * 0.38),
            Pos2::new(center.x - r * 0.24, center.y - r * 0.04),
            Pos2::new(center.x, center.y - r * 0.56),
            Pos2::new(center.x + r * 0.24, center.y - r * 0.04),
        ],
        petal,
        Stroke::NONE,
    ));
}

fn parse_cli_arg(flag: &str) -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    args.iter()
        .position(|a| a == flag)
        .and_then(|pos| args.get(pos + 1).cloned())
}

fn load_prefs(dir: &PathBuf) -> AppPrefs {
    let path = dir.join("prefs.json");
    if let Ok(raw) = std::fs::read_to_string(path) {
        if let Ok(p) = serde_json::from_str::<AppPrefs>(&raw) {
            return p;
        }
    }
    AppPrefs::default()
}

fn save_prefs(dir: &PathBuf, prefs: &AppPrefs) {
    let _ = std::fs::create_dir_all(dir);
    let path = dir.join("prefs.json");
    if let Ok(json) = serde_json::to_string_pretty(prefs) {
        let _ = std::fs::write(path, json);
    }
}
