use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::{Datelike, Duration as ChronoDuration, Local, NaiveDate};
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
    AppPrefs, AramayaNeedStatus, AramayaRiceMeterState, AramayaRiceNeed, Commodity,
    DailyUpdateItem, HistoryItem, KwhDisplayReading, Lang, LedgerEntry, MeterReading,
    MillingDetail, NoticePriority, NoticeStatus, PeriodSummary, Section, StockBalances,
    StoreNotice, ThemeMode,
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
    Today,
    Week,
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

struct EditMillingState {
    id: i64,
    start_date: String,
    end_date: String,
    variety: String,
    paddy_kg: String,
    paddy_bags: String,
    rice_kg: String,
    broken_kg: String,
    husk_bags: String,
    meter_start: String,
    meter_end: String,
    service_done: bool,
    error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DropdownTarget {
    PaddyVariety,
    RiceVariety,
    RiceDestination,
    MillingVariety,
    EditMillingVariety,
}

struct DropdownModalState {
    target: DropdownTarget,
    old_value: Option<String>,
    input: String,
    error: Option<String>,
}

struct EditNoticeState {
    existing: Option<StoreNotice>,
    title: String,
    note: String,
    priority: NoticePriority,
    error: Option<String>,
}

struct FulfillNoticeState {
    notice: StoreNotice,
    message: String,
    error: Option<String>,
}

struct EditMeterReadingState {
    existing: Option<MeterReading>,
    start_date: String,
    end_date: String,
    kwh: String,
    meter_start: String,
    meter_end: String,
    rice_kg: String,
    note: String,
    error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RiceNeedsFilterTab {
    Pending,
    Fulfilled,
    All,
}

struct EditAramayaNeedState {
    existing: Option<AramayaRiceNeed>,
    kg: String,
    date: String,
    due_date: String,
    priority: NoticePriority,
    variety: String,
    note: String,
    fulfilled_kg: String,
    fulfilled_date: String,
    fulfilled_note: String,
    error: Option<String>,
}

struct FulfillRiceNeedState {
    need: AramayaRiceNeed,
    delivered_now: String,
    fulfilled_date: String,
    fulfilled_note: String,
    auto_deduct: bool,
    error: Option<String>,
}

enum DropdownAction {
    Select(String),
    Add,
    Edit(String),
    Remove(String),
}

enum DetailModal {
    Ledger(LedgerEntry),
    Milling(MillingDetail),
}

pub struct PaddyStoreApp {
    db: StoreDb,
    translator: crate::auto_translate::AutoTranslator,
    data_dir: PathBuf,
    prefs: AppPrefs,
    section: Section,

    balances: StockBalances,
    service_progress_kg: f64,
    meter_readings: Vec<KwhDisplayReading>,
    aramaya_state: AramayaRiceMeterState,
    recent_history: Vec<HistoryItem>,
    full_history: Vec<HistoryItem>,
    current_month_summary: PeriodSummary,
    varieties: Vec<String>,
    rice_varieties: Vec<String>,
    destinations: Vec<String>,
    rice_destinations: Vec<String>,
    donor_names: Vec<String>,
    notices: Vec<StoreNotice>,
    urgent_flash_key: Option<String>,
    urgent_flash_start: Option<Instant>,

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
    edit_milling: Option<EditMillingState>,
    dropdown_modal: Option<DropdownModalState>,
    show_notices_modal: bool,
    notices_show_open: bool,
    edit_notice: Option<EditNoticeState>,
    fulfill_notice: Option<FulfillNoticeState>,
    edit_meter_reading: Option<EditMeterReadingState>,
    rn_tab: RiceNeedsFilterTab,
    edit_aramaya_need: Option<EditAramayaNeedState>,
    fulfill_rice_need: Option<FulfillRiceNeedState>,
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
    rice_variety: String,
    rice_bags: String,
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
    mill_end_date: String,
    mill_variety: String,
    mill_paddy_kg: String,
    mill_paddy_bags: String,
    mill_rice_kg: String,
    mill_broken_kg: String,
    mill_husk_bags: String,
    mill_meter_start: String,
    mill_meter_end: String,
    mill_service_done: bool,
    mill_note: String,

    // History Filter
    history_filter: HistoryFilter,
    history_search: String,

    // Summary & Report
    summary_mode: SummaryMode,
    summary_date: NaiveDate,
    summary_year: i32,
    summary_month: u32,
    summary_data: PeriodSummary,
    cached_report_text: String,

    // Daily Updates state
    daily_date: String,
    daily_commodity: Commodity,
    daily_is_add: bool,
    daily_kg: String,
    daily_bags: String,
    daily_variety: String,
    daily_dest: String,
    daily_note: String,
    daily_queue: Vec<crate::models::DailyUpdateItem>,
    daily_pending_save: Option<(Vec<crate::models::DailyUpdateItem>, Vec<String>)>,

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
        let translator = crate::auto_translate::AutoTranslator::new(&db);

        let now = Local::now();
        let today = formatters::today_iso();

        let mut app = Self {
            db,
            translator,
            data_dir,
            prefs,
            section: Section::Dashboard,
            balances: StockBalances::default(),
            service_progress_kg: 0.0,
            meter_readings: Vec::new(),
            aramaya_state: AramayaRiceMeterState::default(),
            recent_history: Vec::new(),
            full_history: Vec::new(),
            current_month_summary: PeriodSummary::default(),
            varieties: Vec::new(),
            rice_varieties: Vec::new(),
            destinations: Vec::new(),
            rice_destinations: Vec::new(),
            donor_names: Vec::new(),
            notices: Vec::new(),
            urgent_flash_key: None,
            urgent_flash_start: None,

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
            edit_milling: None,
            dropdown_modal: None,
            show_notices_modal: false,
            notices_show_open: true,
            edit_notice: None,
            fulfill_notice: None,
            edit_meter_reading: None,
            rn_tab: RiceNeedsFilterTab::Pending,
            edit_aramaya_need: None,
            fulfill_rice_need: None,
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
            rice_variety: String::new(),
            rice_bags: String::new(),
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

            mill_date: today.clone(),
            mill_end_date: String::new(),
            mill_variety: String::new(),
            mill_paddy_kg: String::new(),
            mill_paddy_bags: String::new(),
            mill_rice_kg: String::new(),
            mill_broken_kg: String::new(),
            mill_husk_bags: String::new(),
            mill_meter_start: String::new(),
            mill_meter_end: String::new(),
            mill_service_done: false,
            mill_note: String::new(),

            history_filter: HistoryFilter::All,
            history_search: String::new(),

            summary_mode: SummaryMode::Monthly,
            summary_date: now.date_naive(),
            summary_year: now.year(),
            summary_month: now.month(),
            summary_data: PeriodSummary::default(),
            cached_report_text: String::new(),
            daily_date: today.clone(),
            daily_commodity: Commodity::Paddy,
            daily_is_add: true,
            daily_kg: String::new(),
            daily_bags: String::new(),
            daily_variety: String::new(),
            daily_dest: String::new(),
            daily_note: String::new(),
            daily_queue: Vec::new(),
            daily_pending_save: None,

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
        if let Ok(mr) = self.db.get_all_kwh_meter_readings() {
            self.meter_readings = mr;
        }
        if let Ok(ar) = self.db.get_aramaya_rice_meter_state() {
            self.aramaya_state = ar;
        }
        if let Ok(h) = self.db.get_history(10) {
            self.recent_history = h;
        }
        if let Ok(all) = self.db.get_history(400) {
            self.full_history = all;
        }
        self.refresh_dropdown_lists();
        if let Ok(d) = self.db.get_distinct_destinations() {
            self.destinations = d;
        }
        if let Ok(dn) = self.db.get_distinct_donor_names() {
            self.donor_names = dn;
        }
        self.reload_notices();
        self.refresh_summary_and_report();
    }

    fn reload_notices(&mut self) {
        if let Ok(list) = self.db.get_notices(50) {
            self.notices = list;
        }
    }

    fn open_notices_modal(&mut self) {
        self.reload_notices();
        let max_open = self
            .notices
            .iter()
            .filter(|n| n.status == NoticeStatus::Open)
            .map(|n| n.updated_at)
            .max()
            .unwrap_or(0);
        let now_ms = Local::now().timestamp_millis();
        self.prefs.last_seen_notices_at = now_ms.max(max_open);
        save_prefs(&self.data_dir, &self.prefs);
        self.show_notices_modal = true;
    }

    fn upsert_notice_and_sync(&mut self, notice: StoreNotice) {
        let _ = self.db.upsert_notice(&notice);
        self.reload_notices();
        let open_count = self
            .notices
            .iter()
            .filter(|n| n.status == NoticeStatus::Open)
            .count();
        self.write_auto_backup();
        if self.is_editor {
            self.firebase.upsert_notice_async(notice, open_count);
        }
    }

    fn delete_notice_and_sync(&mut self, id: &str) {
        let _ = self.db.delete_notice(id);
        self.reload_notices();
        let open_count = self
            .notices
            .iter()
            .filter(|n| n.status == NoticeStatus::Open)
            .count();
        self.write_auto_backup();
        if self.is_editor {
            self.firebase.delete_notice_async(id.to_string(), open_count);
        }
    }

    fn refresh_dropdown_lists(&mut self) {
        if let Ok(db_paddy) = self.db.get_distinct_varieties_for(Commodity::Paddy) {
            let mut v = Vec::new();
            for item in db_paddy
                .into_iter()
                .chain(self.prefs.custom_paddy_varieties.iter().cloned())
            {
                let clean = item.trim();
                if clean.is_empty() {
                    continue;
                }
                if self
                    .prefs
                    .hidden_paddy_varieties
                    .iter()
                    .any(|h| h.eq_ignore_ascii_case(clean))
                {
                    continue;
                }
                if !v.iter().any(|x: &String| x.eq_ignore_ascii_case(clean)) {
                    v.push(clean.to_string());
                }
            }
            v.sort_by_key(|a| a.to_lowercase());
            self.varieties = v;
        }
        if let Ok(db_rice) = self.db.get_distinct_varieties_for(Commodity::Rice) {
            let mut rv = Vec::new();
            for item in db_rice
                .into_iter()
                .chain(self.prefs.custom_rice_varieties.iter().cloned())
            {
                let clean = item.trim();
                if clean.is_empty() {
                    continue;
                }
                if self
                    .prefs
                    .hidden_rice_varieties
                    .iter()
                    .any(|h| h.eq_ignore_ascii_case(clean))
                {
                    continue;
                }
                if !rv.iter().any(|x: &String| x.eq_ignore_ascii_case(clean)) {
                    rv.push(clean.to_string());
                }
            }
            rv.sort_by_key(|a| a.to_lowercase());
            self.rice_varieties = rv;
        }
        self.rice_destinations = match &self.prefs.rice_destinations {
            Some(list) => list.clone(),
            None => vec!["Aramaya".to_string(), "Kitchen".to_string()],
        };
    }

    fn apply_dropdown_action(&mut self, target: DropdownTarget, action: DropdownAction) {
        let lang = self.lang();
        match action {
            DropdownAction::Select(val) => match target {
                DropdownTarget::PaddyVariety => self.paddy_variety = val,
                DropdownTarget::RiceVariety => self.rice_variety = val,
                DropdownTarget::RiceDestination => self.rice_label = val,
                DropdownTarget::MillingVariety => self.mill_variety = val,
                DropdownTarget::EditMillingVariety => {
                    if let Some(d) = self.edit_milling.as_mut() {
                        d.variety = val;
                    }
                }
            },
            DropdownAction::Add => {
                if !self.is_editor {
                    return;
                }
                self.dropdown_modal = Some(DropdownModalState {
                    target,
                    old_value: None,
                    input: String::new(),
                    error: None,
                });
            }
            DropdownAction::Edit(old_val) => {
                if !self.is_editor {
                    return;
                }
                let shown = if target == DropdownTarget::RiceDestination {
                    i18n::display_destination(lang, &old_val)
                } else {
                    old_val.clone()
                };
                self.dropdown_modal = Some(DropdownModalState {
                    target,
                    old_value: Some(old_val),
                    input: shown,
                    error: None,
                });
            }
            DropdownAction::Remove(old_val) => {
                if !self.is_editor {
                    return;
                }
                self.remove_dropdown_option(target, &old_val);
            }
        }
    }

    fn remove_dropdown_option(&mut self, target: DropdownTarget, old_val: &str) {
        let clean = old_val.trim();
        if clean.is_empty() {
            return;
        }
        match target {
            DropdownTarget::PaddyVariety
            | DropdownTarget::MillingVariety
            | DropdownTarget::EditMillingVariety => {
                self.prefs
                    .custom_paddy_varieties
                    .retain(|x| !x.eq_ignore_ascii_case(clean));
                if !self
                    .prefs
                    .hidden_paddy_varieties
                    .iter()
                    .any(|h| h.eq_ignore_ascii_case(clean))
                {
                    self.prefs.hidden_paddy_varieties.push(clean.to_string());
                }
                if self.paddy_variety.eq_ignore_ascii_case(clean) {
                    self.paddy_variety.clear();
                }
                if self.mill_variety.eq_ignore_ascii_case(clean) {
                    self.mill_variety.clear();
                }
                if let Some(d) = self.edit_milling.as_mut() {
                    if d.variety.eq_ignore_ascii_case(clean) {
                        d.variety.clear();
                    }
                }
            }
            DropdownTarget::RiceVariety => {
                self.prefs
                    .custom_rice_varieties
                    .retain(|x| !x.eq_ignore_ascii_case(clean));
                if !self
                    .prefs
                    .hidden_rice_varieties
                    .iter()
                    .any(|h| h.eq_ignore_ascii_case(clean))
                {
                    self.prefs.hidden_rice_varieties.push(clean.to_string());
                }
                if self.rice_variety.eq_ignore_ascii_case(clean) {
                    self.rice_variety.clear();
                }
            }
            DropdownTarget::RiceDestination => {
                let mut list = self.rice_destinations.clone();
                list.retain(|x| !x.eq_ignore_ascii_case(clean));
                self.prefs.rice_destinations = Some(list);
                if self.rice_label.eq_ignore_ascii_case(clean) {
                    self.rice_label.clear();
                }
            }
        }
        save_prefs(&self.data_dir, &self.prefs);
        self.refresh_dropdown_lists();
    }

    fn save_dropdown_modal_value(
        &mut self,
        target: DropdownTarget,
        old_value: Option<&str>,
        raw_new: &str,
    ) {
        let trimmed = raw_new.trim();
        if trimmed.is_empty() {
            return;
        }
        match target {
            DropdownTarget::PaddyVariety
            | DropdownTarget::MillingVariety
            | DropdownTarget::EditMillingVariety => {
                if let Some(old) = old_value {
                    if !old.eq_ignore_ascii_case(trimmed) {
                        self.prefs
                            .custom_paddy_varieties
                            .retain(|x| !x.eq_ignore_ascii_case(old));
                        if !self
                            .prefs
                            .hidden_paddy_varieties
                            .iter()
                            .any(|h| h.eq_ignore_ascii_case(old))
                        {
                            self.prefs.hidden_paddy_varieties.push(old.to_string());
                        }
                    }
                }
                self.prefs
                    .hidden_paddy_varieties
                    .retain(|h| !h.eq_ignore_ascii_case(trimmed));
                if !self
                    .prefs
                    .custom_paddy_varieties
                    .iter()
                    .any(|x| x.eq_ignore_ascii_case(trimmed))
                {
                    self.prefs.custom_paddy_varieties.push(trimmed.to_string());
                }
                if let Some(old) = old_value {
                    if self.paddy_variety.eq_ignore_ascii_case(old) {
                        self.paddy_variety = trimmed.to_string();
                    }
                    if self.mill_variety.eq_ignore_ascii_case(old) {
                        self.mill_variety = trimmed.to_string();
                    }
                    if let Some(d) = self.edit_milling.as_mut() {
                        if d.variety.eq_ignore_ascii_case(old) {
                            d.variety = trimmed.to_string();
                        }
                    }
                } else {
                    match target {
                        DropdownTarget::PaddyVariety => self.paddy_variety = trimmed.to_string(),
                        DropdownTarget::MillingVariety => self.mill_variety = trimmed.to_string(),
                        DropdownTarget::EditMillingVariety => {
                            if let Some(d) = self.edit_milling.as_mut() {
                                d.variety = trimmed.to_string();
                            }
                        }
                        _ => {}
                    }
                }
            }
            DropdownTarget::RiceVariety => {
                if let Some(old) = old_value {
                    if !old.eq_ignore_ascii_case(trimmed) {
                        self.prefs
                            .custom_rice_varieties
                            .retain(|x| !x.eq_ignore_ascii_case(old));
                        if !self
                            .prefs
                            .hidden_rice_varieties
                            .iter()
                            .any(|h| h.eq_ignore_ascii_case(old))
                        {
                            self.prefs.hidden_rice_varieties.push(old.to_string());
                        }
                    }
                }
                self.prefs
                    .hidden_rice_varieties
                    .retain(|h| !h.eq_ignore_ascii_case(trimmed));
                if !self
                    .prefs
                    .custom_rice_varieties
                    .iter()
                    .any(|x| x.eq_ignore_ascii_case(trimmed))
                {
                    self.prefs.custom_rice_varieties.push(trimmed.to_string());
                }
                if let Some(old) = old_value {
                    if self.rice_variety.eq_ignore_ascii_case(old) {
                        self.rice_variety = trimmed.to_string();
                    }
                } else {
                    self.rice_variety = trimmed.to_string();
                }
            }
            DropdownTarget::RiceDestination => {
                let canonical = i18n::canonical_destination(trimmed);
                let mut list = self.rice_destinations.clone();
                if let Some(old) = old_value {
                    let mut replaced = false;
                    for item in &mut list {
                        if item.eq_ignore_ascii_case(old) {
                            *item = canonical.clone();
                            replaced = true;
                        }
                    }
                    if !replaced && !list.iter().any(|x| x.eq_ignore_ascii_case(&canonical)) {
                        list.push(canonical.clone());
                    }
                    // deduplicate while preserving order
                    let mut dedup = Vec::new();
                    for item in list {
                        if !dedup.iter().any(|x: &String| x.eq_ignore_ascii_case(&item)) {
                            dedup.push(item);
                        }
                    }
                    list = dedup;
                    if self.rice_label.eq_ignore_ascii_case(old) {
                        self.rice_label = canonical;
                    }
                } else {
                    if !list.iter().any(|x| x.eq_ignore_ascii_case(&canonical)) {
                        list.push(canonical.clone());
                    }
                    self.rice_label = canonical;
                }
                self.prefs.rice_destinations = Some(list);
            }
        }
        save_prefs(&self.data_dir, &self.prefs);
        self.refresh_dropdown_lists();
    }

    fn refresh_summary_and_report(&mut self) {
        let (sel_start, sel_end) = match self.summary_mode {
            SummaryMode::Today => {
                let d = self.summary_date.format("%Y-%m-%d").to_string();
                (d.clone(), d)
            }
            SummaryMode::Week => {
                let days_from_mon = self.summary_date.weekday().num_days_from_monday() as i64;
                let mon = self.summary_date - ChronoDuration::days(days_from_mon);
                let sun = mon + ChronoDuration::days(6);
                (
                    mon.format("%Y-%m-%d").to_string(),
                    sun.format("%Y-%m-%d").to_string(),
                )
            }
            SummaryMode::Monthly => (
                format!("{:04}-{:02}-01", self.summary_year, self.summary_month),
                format!("{:04}-{:02}-31", self.summary_year, self.summary_month),
            ),
            SummaryMode::Yearly => (
                format!("{:04}-01-01", self.summary_year),
                format!("{:04}-12-31", self.summary_year),
            ),
        };
        if let Ok(s) = self.db.get_period_summary_range(&sel_start, &sel_end) {
            self.summary_data = s;
        }

        let now = Local::now();
        let today_d = now.date_naive();
        let today_iso = formatters::today_iso();
        let days_from_mon = today_d.weekday().num_days_from_monday() as i64;
        let wk_start = (today_d - ChronoDuration::days(days_from_mon)).format("%Y-%m-%d").to_string();
        let wk_end = (today_d - ChronoDuration::days(days_from_mon) + ChronoDuration::days(6))
            .format("%Y-%m-%d")
            .to_string();
        let week_label = formatters::format_date_range(Some(&wk_start), Some(&wk_end));

        let cur_month_prefix = format!("{:04}-{:02}", now.year(), now.month());
        let cur_year_prefix = format!("{:04}", now.year());
        let today_sum = self.db.get_period_summary_range(&today_iso, &today_iso).unwrap_or_default();
        let weekly = self.db.get_period_summary_range(&wk_start, &wk_end).unwrap_or_default();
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
            &today_iso,
            &week_label,
            &month_label,
            &cur_year_prefix,
            &today_sum,
            &weekly,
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
                SyncEvent::RemoteNotices(remote_notices) => {
                    if let Ok(true) = self.db.replace_notices_from_cloud(&remote_notices) {
                        self.reload_notices();
                        self.write_auto_backup();
                    }
                }
                SyncEvent::NoticeOpResult { ok, error } => {
                    if !ok {
                        if let Some(err) = error {
                            self.set_toast(err, true);
                        }
                    }
                }
                SyncEvent::RemoteMeterReadings(remote_list) => {
                    if let Ok(true) = self.db.replace_meter_readings_from_cloud(&remote_list) {
                        if let Ok(mr) = self.db.get_all_kwh_meter_readings() {
                            self.meter_readings = mr;
                        }
                        self.write_auto_backup();
                    }
                }
                SyncEvent::MeterReadingOpResult { ok, error } => {
                    if !ok {
                        if let Some(err) = error {
                            self.set_toast(err, true);
                        }
                    }
                }
                SyncEvent::RemoteAramayaNeeds(remote_list) => {
                    if let Ok(true) = self.db.replace_aramaya_needs_from_cloud(&remote_list) {
                        if let Ok(ar) = self.db.get_aramaya_rice_meter_state() {
                            self.aramaya_state = ar;
                        }
                        self.write_auto_backup();
                    }
                }
                SyncEvent::AramayaNeedOpResult { ok, error } => {
                    if !ok {
                        if let Some(err) = error {
                            self.set_toast(err, true);
                        }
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
        if self.translator.poll_results(&mut self.db) {
            ctx.request_repaint();
        }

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
            .exact_width(264.0)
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
                            Section::DailyUpdates => self.draw_daily_updates(ui, &p),
                            Section::Paddy => self.draw_paddy_in(ui, &p),
                            Section::Rice => self.draw_rice(ui, &p),
                            Section::Broken => self.draw_broken_out(ui, &p),
                            Section::Husk => self.draw_husk_out(ui, &p),
                            Section::Milling => self.draw_milling(ui, &p),
                            Section::Summary => self.draw_summary(ui, &p),
                            Section::History => self.draw_history(ui, &p),
                            Section::Report => self.draw_report(ui, &p),
                            Section::MeterReading => self.draw_meter_reading(ui, &p),
                            Section::RiceNeeds => self.draw_rice_needs_dashboard(ui, &p),
                            Section::Backup => self.draw_backup(ui, &p),
                            Section::Settings => self.draw_settings(ui, &p),
                        }
                        ui.add_space(12.0);
                    });
            });

        self.draw_correct_modal(ctx, &p);
        self.draw_detail_modal(ctx, &p);
        self.draw_edit_milling_modal(ctx, &p);
        self.draw_dropdown_modal(ctx, &p);
        self.draw_notices_modal(ctx, &p);
        self.draw_edit_notice_modal(ctx, &p);
        self.draw_fulfill_notice_modal(ctx, &p);
        self.draw_edit_meter_reading_modal(ctx, &p);
        self.draw_edit_aramaya_need_modal(ctx, &p);
        self.draw_fulfill_rice_need_modal(ctx, &p);
        self.draw_daily_shortfall_modal(ctx, &p);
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

        // Brand Identity (Shadvarna Rice Stalk Emblem + App Name)
        ui.vertical_centered(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(76.0, 76.0), Sense::hover());
            draw_lotus_emblem(ui.painter(), rect, p);
            ui.add_space(4.0);
            txt(ui, i18n::app_name(lang), 16.5, true, p.sidebar_text);
            txt(ui, i18n::sidebar_subtitle(lang), 11.0, false, p.sidebar_muted);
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
                        Section::RiceNeeds,
                        Section::DailyUpdates,
                        Section::Paddy,
                        Section::Rice,
                        Section::Broken,
                        Section::Husk,
                        Section::Milling,
                    ]
                } else {
                    &[Section::Dashboard, Section::RiceNeeds, Section::DailyUpdates]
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
                    Section::MeterReading,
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
                let lang_lbl = i18n::switch_lang_button(lang);
                let lang_w = (sinhala_render::measure_text_width(ui.ctx(), lang_lbl, 13.0, true) + 30.0).max(88.0);
                if styled_btn(
                    ui,
                    lang_lbl,
                    lang_w,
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

                // Bell icon button + red unread count badge for Store Needs notices
                let open_notices: Vec<&StoreNotice> = self
                    .notices
                    .iter()
                    .filter(|n| n.status == NoticeStatus::Open)
                    .collect();
                let unread_count = open_notices
                    .iter()
                    .filter(|n| n.updated_at > self.prefs.last_seen_notices_at)
                    .count();
                let has_urgent = open_notices
                    .iter()
                    .any(|n| n.priority == NoticePriority::Urgent);
                let (bell_rect, bell_resp) =
                    ui.allocate_exact_size(Vec2::new(34.0, 34.0), Sense::click());
                let bell_bg = if bell_resp.hovered() {
                    p.card_alt_bg
                } else {
                    p.pill_bg
                };
                ui.painter()
                    .rect(bell_rect, Rounding::same(17.0), bell_bg, Stroke::new(1.0_f32, p.card_stroke));
                let bell_col = if has_urgent {
                    p.accent_crimson
                } else if !open_notices.is_empty() {
                    p.accent_gold
                } else {
                    p.text_secondary
                };
                let bc = bell_rect.center();
                let bs = Stroke::new(1.6_f32, bell_col);
                // Crisp vector bell silhouette
                ui.painter().line_segment(
                    [Pos2::new(bc.x - 5.5, bc.y + 3.0), Pos2::new(bc.x + 5.5, bc.y + 3.0)],
                    bs,
                );
                ui.painter().line_segment(
                    [Pos2::new(bc.x - 4.5, bc.y + 2.5), Pos2::new(bc.x - 4.0, bc.y - 2.0)],
                    bs,
                );
                ui.painter().line_segment(
                    [Pos2::new(bc.x + 4.5, bc.y + 2.5), Pos2::new(bc.x + 4.0, bc.y - 2.0)],
                    bs,
                );
                ui.painter().line_segment(
                    [Pos2::new(bc.x - 4.0, bc.y - 2.0), Pos2::new(bc.x - 2.0, bc.y - 5.0)],
                    bs,
                );
                ui.painter().line_segment(
                    [Pos2::new(bc.x + 4.0, bc.y - 2.0), Pos2::new(bc.x + 2.0, bc.y - 5.0)],
                    bs,
                );
                ui.painter().line_segment(
                    [Pos2::new(bc.x - 2.0, bc.y - 5.0), Pos2::new(bc.x + 2.0, bc.y - 5.0)],
                    bs,
                );
                ui.painter().circle_filled(Pos2::new(bc.x, bc.y + 5.2), 1.4, bell_col);
                if unread_count > 0 {
                    let badge_txt = if unread_count > 9 {
                        "9+".to_string()
                    } else {
                        unread_count.to_string()
                    };
                    let badge_center = Pos2::new(bell_rect.max.x - 3.0, bell_rect.min.y + 5.0);
                    ui.painter()
                        .circle_filled(badge_center, 7.5, p.accent_crimson);
                    ui.painter().text(
                        badge_center,
                        egui::Align2::CENTER_CENTER,
                        badge_txt,
                        egui::FontId::proportional(9.5),
                        Color32::WHITE,
                    );
                }
                if bell_resp.on_hover_text(i18n::notices_title(lang)).clicked() {
                    self.open_notices_modal();
                }

                ui.add_space(6.0);

                if self.is_editor {
                    let sign_out_lbl = i18n::editor_sign_out_btn(lang);
                    let sign_out_w = (sinhala_render::measure_text_width(ui.ctx(), sign_out_lbl, 12.5, true) + 28.0).max(86.0);
                    if styled_btn(
                        ui,
                        sign_out_lbl,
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
                    let login_lbl = i18n::editor_login_btn(lang);
                    let login_w = (sinhala_render::measure_text_width(ui.ctx(), login_lbl, 12.5, true) + 28.0).max(96.0);
                    if styled_btn(
                        ui,
                        login_lbl,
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

        // Active Store Needs Banner (stays visible until an editor marks it Fulfilled)
        let open_notices: Vec<StoreNotice> = self
            .notices
            .iter()
            .filter(|n| n.status == NoticeStatus::Open)
            .cloned()
            .collect();
        if let Some(top) = open_notices.first() {
            let is_urgent = top.priority == NoticePriority::Urgent;
            let accent = if is_urgent {
                p.accent_crimson
            } else {
                p.accent_gold
            };

            let flash_alpha = if is_urgent {
                let key = format!("{}:{}", top.id, top.updated_at);
                if self.urgent_flash_key.as_deref() != Some(key.as_str()) {
                    self.urgent_flash_key = Some(key);
                    self.urgent_flash_start = Some(Instant::now());
                }
                if let Some(started) = self.urgent_flash_start {
                    let elapsed = started.elapsed().as_secs_f32();
                    let phase_len = 0.22_f32;
                    let total_dur = phase_len * 10.0; // 5 full bright->dim->bright flashes
                    if elapsed < total_dur {
                        ui.ctx().request_repaint();
                        let phase = (elapsed / phase_len).floor() as i32;
                        let frac = (elapsed / phase_len) - phase as f32;
                        let t = if phase % 2 == 0 { frac } else { 1.0 - frac };
                        1.0 - 0.72 * t
                    } else {
                        1.0
                    }
                } else {
                    1.0
                }
            } else {
                self.urgent_flash_key = None;
                self.urgent_flash_start = None;
                1.0
            };

            let banner_resp = Frame::none()
                .fill(accent.gamma_multiply(0.11 * flash_alpha))
                .stroke(Stroke::new(1.4_f32, accent.gamma_multiply(0.75 * flash_alpha)))
                .rounding(Rounding::same(12.0))
                .inner_margin(Margin::symmetric(14.0, 11.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let pill_bg = if is_urgent {
                            p.accent_crimson.gamma_multiply(flash_alpha)
                        } else {
                            p.pill_bg
                        };
                        let pill_fg = if is_urgent {
                            Color32::WHITE.gamma_multiply(flash_alpha)
                        } else {
                            p.text_primary
                        };
                        Frame::none()
                            .fill(pill_bg)
                            .rounding(Rounding::same(999.0))
                            .inner_margin(Margin::symmetric(12.0, 5.0))
                            .show(ui, |ui| {
                                txt(
                                    ui,
                                    if is_urgent {
                                        i18n::notices_priority_urgent(lang)
                                    } else {
                                        i18n::notices_priority_normal(lang)
                                    },
                                    13.0,
                                    true,
                                    pill_fg,
                                );
                            });
                        ui.add_space(10.0);
                        let banner_title = self.translator.display(lang, &top.title);
                        txt(ui, &banner_title, 15.5, true, p.text_primary.gamma_multiply(flash_alpha));
                        if open_notices.len() > 1 {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                txt(
                                    ui,
                                    &i18n::notices_banner_more(lang, open_notices.len() - 1),
                                    13.0,
                                    true,
                                    p.text_secondary.gamma_multiply(flash_alpha),
                                );
                            });
                        }
                    });
                })
                .response
                .interact(Sense::click());
            if banner_resp.clicked() {
                self.open_notices_modal();
            }
            ui.add_space(8.0);
        } else {
            self.urgent_flash_key = None;
            self.urgent_flash_start = None;
        }

        // Aramaya Rice Needs Meter
        self.draw_dashboard_aramaya_meter_card(ui, p, lang);
        ui.add_space(10.0);

        // Side-by-side kWh Meter & Service Meter bento cards (matching Paddy/Rice/Rice Dust style)
        self.draw_dashboard_meter_cards(ui, p, lang);
        ui.add_space(10.0);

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

        ui.add_space(12.0);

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

    fn draw_dashboard_aramaya_meter_card(&mut self, ui: &mut egui::Ui, p: &Palette, lang: Lang) {
        let green = Color32::from_rgb(0x16, 0xA3, 0x4A);
        let state = &self.aramaya_state;

        let (accent, fill_ratio, badge_text, status_text, status_color) = if state.pending_count == 0 {
            if state.fulfilled_count > 0 {
                (
                    green,
                    1.0_f32,
                    i18n::aramaya_goal_met_short(lang).to_string(),
                    i18n::rn_home_all_fulfilled(lang).to_string(),
                    green,
                )
            } else {
                (
                    p.accent_gold,
                    0.0_f32,
                    "—".to_string(),
                    i18n::aramaya_no_target(lang).to_string(),
                    p.text_muted,
                )
            }
        } else {
            let rem_fmt = formatters::format_kg_unit(state.pending_remaining_kg);
            let total_open_kg: f64 = state
                .needs
                .iter()
                .filter(|n| n.status == AramayaNeedStatus::Open)
                .map(|n| n.kg)
                .sum();
            let ratio = if total_open_kg > 0.0 {
                ((total_open_kg - state.pending_remaining_kg) / total_open_kg).clamp(0.0, 1.0) as f32
            } else {
                0.0
            };
            let short_store = state.store_rice_kg + validation::EPSILON < state.pending_remaining_kg;
            let acc = if state.has_urgent_open || state.overdue_count > 0 {
                p.accent_crimson
            } else if short_store {
                p.accent_orange
            } else {
                p.accent_blue
            };
            let badge = if state.has_urgent_open {
                i18n::notices_priority_urgent(lang).to_string()
            } else {
                i18n::rn_home_pending_short(lang, state.pending_count, &rem_fmt)
            };
            let mut st = i18n::rn_home_pending(lang, state.pending_count, &rem_fmt);
            if state.overdue_count > 0 {
                st.push_str(&i18n::rn_home_overdue_suffix(lang, state.overdue_count));
            } else if short_store {
                let sf = formatters::format_kg_unit(validation::round_kg(
                    state.pending_remaining_kg - state.store_rice_kg,
                ));
                st.push_str(" · ");
                st.push_str(&i18n::rn_short_by(lang, &sf));
            }
            let scol = if state.has_urgent_open || state.overdue_count > 0 {
                p.accent_crimson
            } else {
                p.text_secondary
            };
            (acc, ratio, badge, st, scol)
        };

        let resp = card_frame(p)
            .inner_margin(Margin::symmetric(14.0, 9.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    txt(
                        ui,
                        i18n::aramaya_meter_title(lang),
                        14.0,
                        true,
                        if state.pending_count == 0 && state.fulfilled_count == 0 {
                            p.text_primary
                        } else {
                            accent
                        },
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let badge_bg = if state.has_urgent_open && state.pending_count > 0 {
                            p.accent_crimson
                        } else {
                            accent.gamma_multiply(0.15)
                        };
                        let badge_fg = if state.has_urgent_open && state.pending_count > 0 {
                            Color32::WHITE
                        } else {
                            accent
                        };
                        Frame::none()
                            .fill(badge_bg)
                            .rounding(Rounding::same(999.0))
                            .inner_margin(Margin::symmetric(9.0, 2.0))
                            .show(ui, |ui| {
                                txt(ui, &badge_text, 11.5, true, badge_fg);
                            });
                    });
                });
                ui.add_space(5.0);
                let (bar_rect, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 9.0), Sense::hover());
                ui.painter()
                    .rect_filled(bar_rect, Rounding::same(4.5), p.pill_bg);
                if fill_ratio > 0.0 {
                    let fill_rect = Rect::from_min_size(
                        bar_rect.min,
                        Vec2::new((bar_rect.width() * fill_ratio).max(8.0), bar_rect.height()),
                    );
                    ui.painter()
                        .rect_filled(fill_rect, Rounding::same(4.5), accent);
                }
                ui.add_space(4.0);
                txt(ui, &status_text, 11.5, false, status_color);
            })
            .response
            .interact(Sense::click());

        if resp.clicked() {
            if let Ok(ar) = self.db.get_aramaya_rice_meter_state() {
                self.aramaya_state = ar;
            }
            self.navigate_to(Section::RiceNeeds);
        }
    }

    fn draw_rice_needs_dashboard(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let lang = self.lang();
        let green = Color32::from_rgb(0x16, 0xA3, 0x4A);
        let state = self.aramaya_state.clone();

        let mut open_add = false;
        let mut edit_target: Option<AramayaRiceNeed> = None;
        let mut fulfill_target: Option<AramayaRiceNeed> = None;
        let mut reopen_target: Option<AramayaRiceNeed> = None;
        let mut delete_target: Option<String> = None;

        // Header + KPI strip + Readiness banner + Add Request button
        card_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    txt(ui, i18n::rn_title(lang), 18.0, true, p.text_primary);
                    ui.add_space(2.0);
                    txt(ui, i18n::rn_desc(lang), 12.5, false, p.text_secondary);
                });
                if self.is_editor {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if auto_colored_btn(
                            ui,
                            i18n::rn_btn_add(lang),
                            p.accent_gold,
                            p.accent_gold.gamma_multiply(0.85),
                            Stroke::NONE,
                            13.0,
                            true,
                            Color32::WHITE,
                        )
                        .clicked()
                        {
                            open_add = true;
                        }
                    });
                }
            });

            ui.add_space(12.0);
            let diff = validation::round_kg(state.store_rice_kg - state.pending_remaining_kg);
            let is_short = state.pending_remaining_kg > validation::EPSILON && diff < -validation::EPSILON;
            ui.columns(3, |cols| {
                mini_stat(
                    &mut cols[0],
                    i18n::rn_kpi_pending(lang),
                    &format!(
                        "{}  ({})",
                        formatters::format_kg_unit(state.pending_remaining_kg),
                        i18n::rn_kpi_count(lang, state.pending_count)
                    ),
                    p.accent_orange,
                    p,
                );
                mini_stat(
                    &mut cols[1],
                    i18n::rn_kpi_month(lang),
                    &format!(
                        "{} {}",
                        formatters::format_kg_unit(state.fulfilled_this_month_kg),
                        i18n::rn_kpi_fulfilled_label(lang)
                    ),
                    p.accent_blue,
                    p,
                );
                let store_sub = if is_short {
                    i18n::rn_short_by(lang, &formatters::format_kg_unit(-diff))
                } else if state.pending_remaining_kg > validation::EPSILON {
                    i18n::rn_enough_short(lang).to_string()
                } else {
                    i18n::rn_no_open_short(lang).to_string()
                };
                mini_stat(
                    &mut cols[2],
                    i18n::rn_kpi_store(lang),
                    &format!(
                        "{}  ·  {}",
                        formatters::format_kg_unit(state.store_rice_kg),
                        store_sub
                    ),
                    if is_short { p.accent_crimson } else { green },
                    p,
                );
            });

            if state.pending_remaining_kg > validation::EPSILON {
                ui.add_space(10.0);
                let (b_col, b_text) = if is_short {
                    (
                        p.accent_crimson,
                        i18n::rn_readiness_short(
                            lang,
                            &formatters::format_kg_unit(state.store_rice_kg),
                            &formatters::format_kg_unit(state.pending_remaining_kg),
                            &formatters::format_kg_unit(-diff),
                        ),
                    )
                } else {
                    (
                        green,
                        i18n::rn_readiness_ok(
                            lang,
                            &formatters::format_kg_unit(state.store_rice_kg),
                            &formatters::format_kg_unit(state.pending_remaining_kg),
                        ),
                    )
                };
                Frame::none()
                    .fill(b_col.gamma_multiply(0.11))
                    .stroke(Stroke::new(1.0_f32, b_col.gamma_multiply(0.45)))
                    .rounding(Rounding::same(9.0))
                    .inner_margin(Margin::symmetric(12.0, 7.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        txt(ui, &b_text, 12.5, true, b_col);
                    });
            }
        });

        ui.add_space(10.0);

        // Filter tabs: Pending | Fulfilled | All
        ui.horizontal(|ui| {
            let tabs = [
                (
                    RiceNeedsFilterTab::Pending,
                    format!("{} ({})", i18n::rn_tab_pending(lang), state.pending_count),
                ),
                (
                    RiceNeedsFilterTab::Fulfilled,
                    format!("{} ({})", i18n::rn_tab_fulfilled(lang), state.fulfilled_count),
                ),
                (RiceNeedsFilterTab::All, i18n::rn_tab_all(lang).to_string()),
            ];
            for (tab, label) in tabs {
                let selected = self.rn_tab == tab;
                let bg = if selected { p.accent_gold } else { p.pill_bg };
                let hover = if selected {
                    p.accent_gold.gamma_multiply(0.88)
                } else {
                    p.card_alt_bg
                };
                let stroke = if selected {
                    Stroke::NONE
                } else {
                    Stroke::new(1.0_f32, p.card_stroke)
                };
                let fg = if selected { Color32::WHITE } else { p.text_primary };
                if auto_colored_btn(ui, &label, bg, hover, stroke, 12.5, true, fg).clicked() {
                    self.rn_tab = tab;
                }
                ui.add_space(6.0);
            }
        });

        ui.add_space(10.0);

        let filtered: Vec<&AramayaRiceNeed> = match self.rn_tab {
            RiceNeedsFilterTab::Pending => state
                .needs
                .iter()
                .filter(|n| n.status == AramayaNeedStatus::Open)
                .collect(),
            RiceNeedsFilterTab::Fulfilled => state
                .needs
                .iter()
                .filter(|n| n.status == AramayaNeedStatus::Fulfilled)
                .collect(),
            RiceNeedsFilterTab::All => state.needs.iter().collect(),
        };

        if filtered.is_empty() {
            card_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.vertical_centered(|ui| {
                    ui.add_space(12.0);
                    let empty_msg = match self.rn_tab {
                        RiceNeedsFilterTab::Pending => i18n::rn_empty_pending(lang),
                        RiceNeedsFilterTab::Fulfilled => i18n::rn_empty_fulfilled(lang),
                        RiceNeedsFilterTab::All => i18n::aramaya_empty_list(lang),
                    };
                    txt(ui, empty_msg, 13.5, false, p.text_muted);
                    ui.add_space(12.0);
                });
            });
        } else {
            let today = Local::now().date_naive();
            for item in filtered {
                let is_fulfilled = item.status == AramayaNeedStatus::Fulfilled;
                let is_urgent = !is_fulfilled && item.priority == NoticePriority::Urgent;
                let delivered = item.fulfilled_kg.unwrap_or(0.0).max(0.0);
                let is_partial = !is_fulfilled && delivered > validation::EPSILON;
                let due_days = item
                    .due_date
                    .as_deref()
                    .and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok())
                    .map(|dd| (dd - today).num_days());
                let is_overdue = !is_fulfilled && due_days.map_or(false, |d| d < 0);

                let border_col = if is_fulfilled {
                    green
                } else if is_urgent || is_overdue {
                    p.accent_crimson
                } else if is_partial {
                    p.accent_blue
                } else {
                    p.card_stroke
                };
                let fill_col = if is_urgent {
                    p.accent_crimson.gamma_multiply(0.07)
                } else {
                    p.card_bg
                };

                Frame::none()
                    .fill(fill_col)
                    .stroke(Stroke::new(
                        if is_urgent || is_overdue || is_fulfilled { 1.4_f32 } else { 1.0_f32 },
                        border_col,
                    ))
                    .rounding(Rounding::same(12.0))
                    .inner_margin(Margin::symmetric(14.0, 11.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());

                        // Row 1: Badge + Note/Title + kg
                        ui.horizontal(|ui| {
                            let (badge_txt, badge_bg, badge_fg) = if is_fulfilled {
                                (i18n::rn_status_fulfilled(lang), green.gamma_multiply(0.16), green)
                            } else if is_urgent {
                                (i18n::notices_priority_urgent(lang), p.accent_crimson, Color32::WHITE)
                            } else if is_partial {
                                (i18n::rn_status_partial(lang), p.accent_blue.gamma_multiply(0.16), p.accent_blue)
                            } else {
                                (i18n::rn_status_pending(lang), p.accent_orange.gamma_multiply(0.16), p.accent_orange)
                            };
                            Frame::none()
                                .fill(badge_bg)
                                .rounding(Rounding::same(999.0))
                                .inner_margin(Margin::symmetric(8.0, 2.0))
                                .show(ui, |ui| {
                                    txt(ui, badge_txt, 11.0, true, badge_fg);
                                });
                            ui.add_space(6.0);
                            let title = item
                                .note
                                .as_deref()
                                .filter(|s| !s.trim().is_empty())
                                .map(|s| self.translator.display(lang, s))
                                .unwrap_or_else(|| i18n::aramaya_default_entry(lang).to_string());
                            txt(ui, &title, 14.5, true, p.text_primary);
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                txt(
                                    ui,
                                    &formatters::format_kg_unit(item.kg),
                                    15.0,
                                    true,
                                    if is_fulfilled { green } else { p.accent_gold },
                                );
                            });
                        });

                        if let Some(ref var) = item.variety {
                            if !var.trim().is_empty() {
                                ui.add_space(2.0);
                                let disp_var = self.translator.display(lang, var);
                                txt(
                                    ui,
                                    &format!("{}: {}", i18n::label_rice_variety(lang), disp_var),
                                    12.0,
                                    false,
                                    p.text_secondary,
                                );
                            }
                        }

                        if is_partial {
                            ui.add_space(5.0);
                            let pct = if item.kg > 0.0 {
                                (delivered / item.kg).clamp(0.0, 1.0) as f32
                            } else {
                                0.0
                            };
                            txt(
                                ui,
                                &i18n::rn_partial_fmt(
                                    lang,
                                    &formatters::format_kg_unit(delivered),
                                    &formatters::format_kg_unit(item.kg),
                                    &formatters::format_kg_unit(item.remaining_kg()),
                                ),
                                12.0,
                                true,
                                p.accent_blue,
                            );
                            ui.add_space(3.0);
                            let (bar_rect, _) =
                                ui.allocate_exact_size(Vec2::new(ui.available_width(), 7.0), Sense::hover());
                            ui.painter().rect_filled(bar_rect, Rounding::same(3.5), p.pill_bg);
                            if pct > 0.0 {
                                let fr = Rect::from_min_size(
                                    bar_rect.min,
                                    Vec2::new((bar_rect.width() * pct).max(6.0), bar_rect.height()),
                                );
                                ui.painter().rect_filled(fr, Rounding::same(3.5), p.accent_blue);
                            }
                        }

                        // Dates line
                        let mut dparts = vec![i18n::rn_date_requested(
                            lang,
                            item.date.as_deref().unwrap_or("—"),
                        )];
                        if let Some(ref dd) = item.due_date {
                            if !dd.trim().is_empty() {
                                let suffix = if is_fulfilled {
                                    String::new()
                                } else if let Some(days) = due_days {
                                    if days < 0 {
                                        format!(" ({})", i18n::rn_overdue_days(lang, -days))
                                    } else if days == 0 {
                                        format!(" ({})", i18n::daily_btn_today(lang))
                                    } else {
                                        format!(" ({})", i18n::rn_due_in_days(lang, days))
                                    }
                                } else {
                                    String::new()
                                };
                                dparts.push(format!("{}{}", i18n::rn_date_due(lang, dd), suffix));
                            }
                        }
                        if is_fulfilled || item.fulfilled_date.is_some() {
                            dparts.push(i18n::rn_date_fulfilled(
                                lang,
                                item.fulfilled_date.as_deref().unwrap_or("—"),
                            ));
                        }
                        ui.add_space(4.0);
                        txt(
                            ui,
                            &dparts.join("  ·  "),
                            11.5,
                            false,
                            if is_overdue { p.accent_crimson } else { p.text_secondary },
                        );

                        // Metadata line (who requested / fulfilled)
                        let mut mparts = Vec::new();
                        if let Some(ref rb) = item.requested_by {
                            if !rb.trim().is_empty() {
                                mparts.push(i18n::rn_by_req(lang, rb));
                            }
                        }
                        if (is_fulfilled || is_partial) && item.fulfilled_by.is_some() {
                            if let Some(ref fb) = item.fulfilled_by {
                                if !fb.trim().is_empty() {
                                    mparts.push(i18n::rn_by_ful(lang, fb));
                                }
                            }
                        }
                        if !mparts.is_empty() {
                            ui.add_space(2.0);
                            txt(ui, &mparts.join("  ·  "), 11.0, false, p.text_muted);
                        }

                        // Fulfillment note callout
                        if let Some(ref fnote) = item.fulfilled_note {
                            if !fnote.trim().is_empty() {
                                ui.add_space(6.0);
                                let disp = self.translator.display(lang, fnote);
                                Frame::none()
                                    .fill(green.gamma_multiply(0.11))
                                    .stroke(Stroke::new(1.0_f32, green.gamma_multiply(0.42)))
                                    .rounding(Rounding::same(8.0))
                                    .inner_margin(Margin::symmetric(10.0, 5.0))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        txt(
                                            ui,
                                            &i18n::notices_label_fulfill_note(lang, &disp),
                                            12.0,
                                            false,
                                            p.text_primary,
                                        );
                                    });
                            }
                        }

                        // Editor actions row
                        if self.is_editor {
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                if is_fulfilled {
                                    if auto_colored_btn(
                                        ui,
                                        i18n::notices_btn_reopen(lang),
                                        p.pill_bg,
                                        p.card_alt_bg,
                                        Stroke::new(1.0_f32, p.card_stroke),
                                        12.0,
                                        true,
                                        p.text_primary,
                                    )
                                    .clicked()
                                    {
                                        reopen_target = Some(item.clone());
                                    }
                                } else if auto_colored_btn(
                                    ui,
                                    i18n::notices_btn_mark_fulfilled(lang),
                                    p.accent_gold,
                                    p.accent_gold.gamma_multiply(0.85),
                                    Stroke::NONE,
                                    12.0,
                                    true,
                                    Color32::WHITE,
                                )
                                .clicked()
                                {
                                    fulfill_target = Some(item.clone());
                                }
                                ui.add_space(6.0);
                                if auto_colored_btn(
                                    ui,
                                    i18n::meter_btn_edit(lang),
                                    p.pill_bg,
                                    p.card_alt_bg,
                                    Stroke::new(1.0_f32, p.card_stroke),
                                    12.0,
                                    true,
                                    p.text_primary,
                                )
                                .clicked()
                                {
                                    edit_target = Some(item.clone());
                                }
                                ui.add_space(6.0);
                                if auto_colored_btn(
                                    ui,
                                    i18n::delete_btn(lang),
                                    p.accent_crimson.gamma_multiply(0.12),
                                    p.accent_crimson.gamma_multiply(0.22),
                                    Stroke::new(1.0_f32, p.accent_crimson.gamma_multiply(0.5)),
                                    12.0,
                                    true,
                                    p.accent_crimson,
                                )
                                .clicked()
                                {
                                    delete_target = Some(item.id.clone());
                                }
                            });
                        }
                    });
                ui.add_space(8.0);
            }
        }

        if open_add {
            self.edit_aramaya_need = Some(EditAramayaNeedState {
                existing: None,
                kg: String::new(),
                date: formatters::today_iso(),
                due_date: String::new(),
                priority: NoticePriority::Normal,
                variety: String::new(),
                note: String::new(),
                fulfilled_kg: String::new(),
                fulfilled_date: String::new(),
                fulfilled_note: String::new(),
                error: None,
            });
        }
        if let Some(item) = edit_target {
            self.edit_aramaya_need = Some(EditAramayaNeedState {
                kg: formatters::format_plain_kg_input(item.kg),
                date: item.date.clone().unwrap_or_default(),
                due_date: item.due_date.clone().unwrap_or_default(),
                priority: item.priority,
                variety: item.variety.clone().unwrap_or_default(),
                note: item.note.clone().unwrap_or_default(),
                fulfilled_kg: item
                    .fulfilled_kg
                    .map(formatters::format_plain_kg_input)
                    .unwrap_or_default(),
                fulfilled_date: item.fulfilled_date.clone().unwrap_or_default(),
                fulfilled_note: item.fulfilled_note.clone().unwrap_or_default(),
                existing: Some(item),
                error: None,
            });
        }
        if let Some(item) = fulfill_target {
            self.fulfill_rice_need = Some(FulfillRiceNeedState {
                delivered_now: formatters::format_plain_kg_input(item.remaining_kg()),
                fulfilled_date: formatters::today_iso(),
                fulfilled_note: item.fulfilled_note.clone().unwrap_or_default(),
                auto_deduct: true,
                need: item,
                error: None,
            });
        }
        if let Some(mut item) = reopen_target {
            item.status = AramayaNeedStatus::Open;
            item.fulfilled_kg = None;
            item.fulfilled_date = None;
            item.fulfilled_by = None;
            item.fulfilled_at = None;
            item.fulfilled_note = None;
            item.updated_at = Local::now().timestamp_millis();
            if self.db.upsert_aramaya_need(&item).is_ok() {
                if let Ok(ar) = self.db.get_aramaya_rice_meter_state() {
                    self.aramaya_state = ar;
                }
                let cnt = self.aramaya_state.needs.len();
                self.firebase.upsert_aramaya_need_async(item, cnt);
                self.write_auto_backup();
                self.set_toast(i18n::rn_toast_reopened(lang), false);
            }
        }
        if let Some(id) = delete_target {
            if self.db.delete_aramaya_need(&id).is_ok() {
                if let Ok(ar) = self.db.get_aramaya_rice_meter_state() {
                    self.aramaya_state = ar;
                }
                let cnt = self.aramaya_state.needs.len();
                self.firebase.delete_aramaya_need_async(id, cnt);
                self.write_auto_backup();
                self.set_toast(i18n::aramaya_toast_deleted(lang), false);
            }
        }
    }

    fn draw_edit_aramaya_need_modal(&mut self, ctx: &egui::Context, p: &Palette) {
        if self.edit_aramaya_need.is_none() {
            return;
        }
        let lang = self.lang();
        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("aramaya_edit_scrim"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                ui.allocate_response(screen.size(), Sense::click());
                ui.painter()
                    .rect_filled(screen, Rounding::ZERO, Color32::from_black_alpha(130));
            });

        let mut close_modal = false;
        let mut save_item: Option<AramayaRiceNeed> = None;
        let editor_email = self.editor_email.clone();
        let rice_varieties = self.rice_varieties.clone();

        egui::Window::new(egui::RichText::new("aramaya_edit_win").size(1.0))
            .title_bar(false)
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .default_width(460.0)
            .frame(
                Frame::none()
                    .fill(p.card_bg)
                    .stroke(Stroke::new(1.4_f32, p.accent_gold))
                    .rounding(Rounding::same(14.0))
                    .inner_margin(Margin::same(18.0)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("aramaya_edit_scroll")
                    .max_height(screen.height() * 0.82)
                    .show(ui, |ui| {
                        if let Some(st) = self.edit_aramaya_need.as_mut() {
                            let heading = if st.existing.is_none() {
                                i18n::rn_btn_add(lang)
                            } else {
                                i18n::aramaya_edit_title(lang)
                            };
                            txt(ui, heading, 16.5, true, p.text_primary);
                            ui.add_space(10.0);

                            // Quantity + Quick picks
                            txt(ui, i18n::aramaya_label_qty(lang), 12.0, true, p.text_secondary);
                            ui.add_space(3.0);
                            ui.horizontal(|ui| {
                                for q in [500, 1000, 3000, 5000] {
                                    let lbl = format!("{} kg", q);
                                    if auto_colored_btn(
                                        ui,
                                        &lbl,
                                        p.pill_bg,
                                        p.card_alt_bg,
                                        Stroke::new(1.0_f32, p.card_stroke),
                                        11.5,
                                        true,
                                        p.text_primary,
                                    )
                                    .clicked()
                                    {
                                        st.kg = q.to_string();
                                    }
                                    ui.add_space(4.0);
                                }
                            });
                            ui.add_space(4.0);
                            ui.add(
                                egui::TextEdit::singleline(&mut st.kg)
                                    .desired_width(f32::INFINITY)
                                    .hint_text("e.g. 250"),
                            );
                            ui.add_space(8.0);

                            // Priority toggle
                            txt(ui, i18n::notices_field_priority(lang), 12.0, true, p.text_secondary);
                            ui.add_space(3.0);
                            ui.horizontal(|ui| {
                                let norm_sel = st.priority == NoticePriority::Normal;
                                if auto_colored_btn(
                                    ui,
                                    i18n::notices_priority_normal(lang),
                                    if norm_sel { p.accent_gold } else { p.pill_bg },
                                    if norm_sel { p.accent_gold.gamma_multiply(0.85) } else { p.card_alt_bg },
                                    if norm_sel { Stroke::NONE } else { Stroke::new(1.0_f32, p.card_stroke) },
                                    12.0,
                                    true,
                                    if norm_sel { Color32::WHITE } else { p.text_primary },
                                )
                                .clicked()
                                {
                                    st.priority = NoticePriority::Normal;
                                }
                                ui.add_space(6.0);
                                let urg_sel = st.priority == NoticePriority::Urgent;
                                if auto_colored_btn(
                                    ui,
                                    i18n::notices_priority_urgent(lang),
                                    if urg_sel { p.accent_crimson } else { p.pill_bg },
                                    if urg_sel { p.accent_crimson.gamma_multiply(0.85) } else { p.card_alt_bg },
                                    if urg_sel { Stroke::NONE } else { Stroke::new(1.0_f32, p.card_stroke) },
                                    12.0,
                                    true,
                                    if urg_sel { Color32::WHITE } else { p.text_primary },
                                )
                                .clicked()
                                {
                                    st.priority = NoticePriority::Urgent;
                                }
                            });
                            ui.add_space(8.0);

                            // Requested & Due Dates
                            ui.columns(2, |cols| {
                                txt(&mut cols[0], i18n::rn_label_req_date(lang), 11.5, true, p.text_secondary);
                                cols[0].add(
                                    egui::TextEdit::singleline(&mut st.date)
                                        .desired_width(f32::INFINITY)
                                        .hint_text("yyyy-MM-dd"),
                                );
                                txt(&mut cols[1], i18n::rn_label_due_date(lang), 11.5, true, p.text_secondary);
                                cols[1].add(
                                    egui::TextEdit::singleline(&mut st.due_date)
                                        .desired_width(f32::INFINITY)
                                        .hint_text("yyyy-MM-dd"),
                                );
                            });
                            ui.add_space(8.0);

                            // Variety preference (optional dropdown + editable input)
                            txt(ui, i18n::label_rice_variety(lang), 12.0, true, p.text_secondary);
                            ui.add_space(3.0);
                            egui::ComboBox::from_id_salt("rn_variety_combo")
                                .selected_text(if st.variety.trim().is_empty() {
                                    "—"
                                } else {
                                    st.variety.as_str()
                                })
                                .width(ui.available_width())
                                .show_ui(ui, |ui| {
                                    if ui.selectable_label(st.variety.is_empty(), "—").clicked() {
                                        st.variety.clear();
                                    }
                                    for v in &rice_varieties {
                                        if ui.selectable_label(st.variety == *v, v).clicked() {
                                            st.variety = v.clone();
                                        }
                                    }
                                });
                            ui.add_space(8.0);

                            // Reason presets + note
                            txt(ui, i18n::field_note_optional(lang), 12.0, true, p.text_secondary);
                            ui.add_space(3.0);
                            ui.horizontal_wrapped(|ui| {
                                for preset in i18n::rn_presets(lang) {
                                    if auto_colored_btn(
                                        ui,
                                        preset,
                                        p.pill_bg,
                                        p.card_alt_bg,
                                        Stroke::new(1.0_f32, p.card_stroke),
                                        11.0,
                                        true,
                                        p.text_primary,
                                    )
                                    .clicked()
                                    {
                                        st.note = preset.to_string();
                                    }
                                }
                            });
                            ui.add_space(4.0);
                            ui.add(
                                egui::TextEdit::singleline(&mut st.note)
                                    .desired_width(f32::INFINITY)
                                    .hint_text(i18n::aramaya_hint_note(lang)),
                            );

                            // Editing fulfillment fields when existing request is fulfilled or partially delivered
                            let show_fulfill_edit = st.existing.as_ref().map_or(false, |e| {
                                e.status == AramayaNeedStatus::Fulfilled
                                    || e.fulfilled_kg.unwrap_or(0.0) > 0.0
                            });
                            if show_fulfill_edit {
                                ui.add_space(10.0);
                                ui.separator();
                                ui.add_space(6.0);
                                ui.columns(2, |cols| {
                                    txt(&mut cols[0], i18n::rn_label_fulfilled_date(lang), 11.5, true, p.text_secondary);
                                    cols[0].add(
                                        egui::TextEdit::singleline(&mut st.fulfilled_date)
                                            .desired_width(f32::INFINITY)
                                            .hint_text("yyyy-MM-dd"),
                                    );
                                    txt(&mut cols[1], i18n::rn_label_fulfilled_kg(lang), 11.5, true, p.text_secondary);
                                    cols[1].add(
                                        egui::TextEdit::singleline(&mut st.fulfilled_kg)
                                            .desired_width(f32::INFINITY)
                                            .hint_text("kg"),
                                    );
                                });
                                ui.add_space(6.0);
                                txt(ui, i18n::notices_field_fulfill_note(lang), 11.5, true, p.text_secondary);
                                ui.add(
                                    egui::TextEdit::multiline(&mut st.fulfilled_note)
                                        .desired_rows(2)
                                        .desired_width(f32::INFINITY)
                                        .hint_text(i18n::notices_hint_fulfill_note(lang)),
                                );
                            }

                            if let Some(ref err) = st.error {
                                ui.add_space(8.0);
                                txt(ui, err, 12.0, true, p.accent_crimson);
                            }

                            ui.add_space(14.0);
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if auto_colored_btn(
                                    ui,
                                    i18n::meter_btn_save(lang),
                                    p.accent_gold,
                                    p.accent_gold.gamma_multiply(0.85),
                                    Stroke::NONE,
                                    13.0,
                                    true,
                                    Color32::WHITE,
                                )
                                .clicked()
                                {
                                    let kg_val = st.kg.trim().parse::<f64>().ok();
                                    let r_raw = st.date.trim().to_string();
                                    let d_raw = st.due_date.trim().to_string();
                                    let f_date_raw = st.fulfilled_date.trim().to_string();
                                    let f_kg_raw = st.fulfilled_kg.trim().to_string();
                                    let mut ok = true;
                                    let k = match kg_val {
                                        Some(v) if v.is_finite() && v > 0.0 && v <= validation::MAX_KG => v,
                                        _ => {
                                            st.error = Some(i18n::aramaya_err_qty(lang).to_string());
                                            ok = false;
                                            0.0
                                        }
                                    };
                                    if ok && !r_raw.is_empty() && !validation::is_valid_iso_date(&r_raw) {
                                        st.error = Some(i18n::meter_err_date(lang).to_string());
                                        ok = false;
                                    }
                                    if ok && !d_raw.is_empty() && !validation::is_valid_iso_date(&d_raw) {
                                        st.error = Some(i18n::meter_err_date(lang).to_string());
                                        ok = false;
                                    }
                                    if ok && show_fulfill_edit && !f_date_raw.is_empty() && !validation::is_valid_iso_date(&f_date_raw) {
                                        st.error = Some(i18n::meter_err_date(lang).to_string());
                                        ok = false;
                                    }
                                    let f_kg_val = if ok && show_fulfill_edit && !f_kg_raw.is_empty() {
                                        match f_kg_raw.parse::<f64>().ok() {
                                            Some(v) if v.is_finite() && v >= 0.0 && v <= validation::MAX_KG => Some(validation::round_kg(v)),
                                            _ => {
                                                st.error = Some(i18n::aramaya_err_qty(lang).to_string());
                                                ok = false;
                                                None
                                            }
                                        }
                                    } else if show_fulfill_edit {
                                        None
                                    } else {
                                        st.existing.as_ref().and_then(|e| e.fulfilled_kg)
                                    };
                                    if ok {
                                        let ex = st.existing.as_ref();
                                        let id = ex.map(|e| e.id.clone()).unwrap_or_else(|| {
                                            format!("ar_{}", Local::now().timestamp_millis())
                                        });
                                        let nt = st.note.trim();
                                        let var = st.variety.trim();
                                        let fn_t = st.fulfilled_note.trim();
                                        save_item = Some(AramayaRiceNeed {
                                            id,
                                            kg: validation::round_kg(k),
                                            date: if r_raw.is_empty() { None } else { Some(r_raw) },
                                            note: if nt.is_empty() { None } else { Some(nt.chars().take(300).collect()) },
                                            updated_at: Local::now().timestamp_millis(),
                                            status: ex.map(|e| e.status).unwrap_or(AramayaNeedStatus::Open),
                                            priority: st.priority,
                                            due_date: if d_raw.is_empty() { None } else { Some(d_raw) },
                                            variety: if var.is_empty() { None } else { Some(var.to_string()) },
                                            requested_by: ex.and_then(|e| e.requested_by.clone()).or(editor_email.clone()),
                                            fulfilled_kg: f_kg_val,
                                            fulfilled_date: if show_fulfill_edit {
                                                if f_date_raw.is_empty() { None } else { Some(f_date_raw) }
                                            } else {
                                                ex.and_then(|e| e.fulfilled_date.clone())
                                            },
                                            fulfilled_by: ex.and_then(|e| e.fulfilled_by.clone()),
                                            fulfilled_at: ex.and_then(|e| e.fulfilled_at),
                                            fulfilled_note: if show_fulfill_edit {
                                                if fn_t.is_empty() { None } else { Some(fn_t.chars().take(500).collect()) }
                                            } else {
                                                ex.and_then(|e| e.fulfilled_note.clone())
                                            },
                                        });
                                        close_modal = true;
                                    }
                                }
                                ui.add_space(8.0);
                                if auto_colored_btn(
                                    ui,
                                    i18n::cancel_btn(lang),
                                    p.pill_bg,
                                    p.card_alt_bg,
                                    Stroke::new(1.0_f32, p.card_stroke),
                                    13.0,
                                    true,
                                    p.text_primary,
                                )
                                .clicked()
                                {
                                    close_modal = true;
                                }
                            });
                        }
                    });
            });

        if let Some(rec) = save_item {
            if self.db.upsert_aramaya_need(&rec).is_ok() {
                if let Ok(ar) = self.db.get_aramaya_rice_meter_state() {
                    self.aramaya_state = ar;
                }
                let cnt = self.aramaya_state.needs.len();
                self.firebase.upsert_aramaya_need_async(rec, cnt);
                self.write_auto_backup();
                self.set_toast(i18n::aramaya_toast_saved(lang), false);
            }
        }
        if close_modal {
            self.edit_aramaya_need = None;
        }
    }

    fn draw_fulfill_rice_need_modal(&mut self, ctx: &egui::Context, p: &Palette) {
        if self.fulfill_rice_need.is_none() {
            return;
        }
        let lang = self.lang();
        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("aramaya_fulfill_scrim"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                ui.allocate_response(screen.size(), Sense::click());
                ui.painter()
                    .rect_filled(screen, Rounding::ZERO, Color32::from_black_alpha(130));
            });

        let mut close_modal = false;
        let mut commit: Option<(AramayaRiceNeed, f64, String, bool, bool)> = None;
        let editor_email = self.editor_email.clone();

        egui::Window::new(egui::RichText::new("aramaya_fulfill_win").size(1.0))
            .title_bar(false)
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .default_width(430.0)
            .frame(
                Frame::none()
                    .fill(p.card_bg)
                    .stroke(Stroke::new(1.4_f32, p.accent_gold))
                    .rounding(Rounding::same(14.0))
                    .inner_margin(Margin::same(18.0)),
            )
            .show(ctx, |ui| {
                if let Some(st) = self.fulfill_rice_need.as_mut() {
                    txt(ui, i18n::notices_dialog_fulfill_title(lang), 16.5, true, p.text_primary);
                    ui.add_space(4.0);
                    let note_disp = st
                        .need
                        .note
                        .as_deref()
                        .filter(|s| !s.trim().is_empty())
                        .map(|s| self.translator.display(lang, s))
                        .unwrap_or_else(|| i18n::aramaya_default_entry(lang).to_string());
                    txt(
                        ui,
                        &format!("{} · {}", formatters::format_kg_unit(st.need.kg), note_disp),
                        13.5,
                        true,
                        p.accent_gold,
                    );
                    ui.add_space(10.0);

                    txt(ui, i18n::rn_label_delivered_now(lang), 12.0, true, p.text_secondary);
                    ui.add_space(3.0);
                    ui.add(egui::TextEdit::singleline(&mut st.delivered_now).desired_width(f32::INFINITY));
                    ui.add_space(8.0);

                    txt(ui, i18n::rn_label_fulfilled_date(lang), 12.0, true, p.text_secondary);
                    ui.add_space(3.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut st.fulfilled_date)
                            .desired_width(f32::INFINITY)
                            .hint_text("yyyy-MM-dd"),
                    );
                    ui.add_space(8.0);

                    txt(ui, i18n::notices_field_fulfill_note(lang), 12.0, true, p.text_secondary);
                    ui.add_space(3.0);
                    ui.add(
                        egui::TextEdit::multiline(&mut st.fulfilled_note)
                            .desired_rows(2)
                            .desired_width(f32::INFINITY)
                            .hint_text(i18n::notices_hint_fulfill_note(lang)),
                    );
                    ui.add_space(8.0);
                    ui.checkbox(&mut st.auto_deduct, i18n::rn_chk_auto_deduct(lang));

                    if let Some(ref err) = st.error {
                        ui.add_space(6.0);
                        txt(ui, err, 12.0, true, p.accent_crimson);
                    }

                    ui.add_space(14.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if auto_colored_btn(
                            ui,
                            i18n::notices_btn_mark_fulfilled(lang),
                            p.accent_gold,
                            p.accent_gold.gamma_multiply(0.85),
                            Stroke::NONE,
                            13.0,
                            true,
                            Color32::WHITE,
                        )
                        .clicked()
                        {
                            let d_now = st.delivered_now.trim().parse::<f64>().ok();
                            let f_date = st.fulfilled_date.trim().to_string();
                            match d_now {
                                Some(dn) if dn.is_finite() && dn > 0.0 && dn <= validation::MAX_KG => {
                                    if !validation::is_valid_iso_date(&f_date) {
                                        st.error = Some(i18n::meter_err_date(lang).to_string());
                                    } else {
                                        let new_total = validation::round_kg(
                                            st.need.fulfilled_kg.unwrap_or(0.0) + dn,
                                        );
                                        let now_ful = new_total + validation::EPSILON >= st.need.kg;
                                        let fn_t = st.fulfilled_note.trim();
                                        let mut updated = st.need.clone();
                                        updated.status = if now_ful {
                                            AramayaNeedStatus::Fulfilled
                                        } else {
                                            AramayaNeedStatus::Open
                                        };
                                        updated.fulfilled_kg = Some(new_total);
                                        updated.fulfilled_date = Some(f_date.clone());
                                        updated.fulfilled_by = editor_email.clone();
                                        updated.fulfilled_at = Some(Local::now().timestamp_millis());
                                        updated.fulfilled_note = if fn_t.is_empty() {
                                            None
                                        } else {
                                            Some(fn_t.chars().take(500).collect())
                                        };
                                        updated.updated_at = Local::now().timestamp_millis();
                                        commit = Some((
                                            updated,
                                            validation::round_kg(dn),
                                            f_date,
                                            now_ful,
                                            st.auto_deduct,
                                        ));
                                        close_modal = true;
                                    }
                                }
                                _ => st.error = Some(i18n::aramaya_err_qty(lang).to_string()),
                            }
                        }
                        ui.add_space(8.0);
                        if auto_colored_btn(
                            ui,
                            i18n::cancel_btn(lang),
                            p.pill_bg,
                            p.card_alt_bg,
                            Stroke::new(1.0_f32, p.card_stroke),
                            13.0,
                            true,
                            p.text_primary,
                        )
                        .clicked()
                        {
                            close_modal = true;
                        }
                    });
                }
            });

        if let Some((updated, deliv_now, f_date, now_ful, auto_deduct)) = commit {
            if self.db.upsert_aramaya_need(&updated).is_ok() {
                if auto_deduct {
                    let mut parts = Vec::new();
                    if let Some(ref nt) = updated.note {
                        if !nt.trim().is_empty() {
                            parts.push(format!("Aramaya: {}", nt.trim()));
                        }
                    }
                    if parts.is_empty() {
                        parts.push("Aramaya rice request".to_string());
                    }
                    if let Some(ref fn_s) = updated.fulfilled_note {
                        if !fn_s.trim().is_empty() {
                            parts.push(fn_s.trim().to_string());
                        }
                    }
                    let ledger_note: String = parts.join(" · ").chars().take(300).collect();
                    let _ = self.db.add_daily_updates(
                        Some(&f_date),
                        &[DailyUpdateItem {
                            commodity: Commodity::Rice,
                            is_add: false,
                            weight_kg: Some(deliv_now),
                            bags: None,
                            variety: updated.variety.clone(),
                            destination: Some("Aramaya".to_string()),
                            note: Some(ledger_note),
                        }],
                    );
                }
                let toast = if now_ful {
                    i18n::notices_toast_fulfilled(lang)
                } else {
                    i18n::rn_toast_partial_saved(lang)
                };
                if let Ok(ar) = self.db.get_aramaya_rice_meter_state() {
                    self.aramaya_state = ar;
                }
                let cnt = self.aramaya_state.needs.len();
                self.firebase.upsert_aramaya_need_async(updated, cnt);
                if auto_deduct {
                    self.after_mutation(toast);
                } else {
                    self.write_auto_backup();
                    self.set_toast(toast, false);
                }
            }
        }
        if close_modal {
            self.fulfill_rice_need = None;
        }
    }

    fn kwh_segment_color(index: usize) -> Color32 {
        const PALETTE: [Color32; 8] = [
            Color32::from_rgb(0xD4, 0xA0, 0x17), // Amber Gold
            Color32::from_rgb(0x25, 0x63, 0xEB), // Royal Blue
            Color32::from_rgb(0xEA, 0x58, 0x0C), // Burnt Orange
            Color32::from_rgb(0x16, 0xA3, 0x4A), // Emerald Green
            Color32::from_rgb(0xDC, 0x26, 0x26), // Crimson
            Color32::from_rgb(0x7C, 0x3A, 0xED), // Violet
            Color32::from_rgb(0x0D, 0x94, 0x88), // Teal
            Color32::from_rgb(0xDB, 0x27, 0x77), // Rose
        ];
        PALETTE[index % PALETTE.len()]
    }

    fn format_kwh_date_range(r: &KwhDisplayReading) -> Option<String> {
        let s = r.start_date.as_deref().filter(|v| !v.trim().is_empty());
        let e = r.end_date.as_deref().filter(|v| !v.trim().is_empty());
        match (s, e) {
            (Some(a), Some(b)) if a != b => Some(format!("{} → {}", a, b)),
            (Some(a), _) => Some(a.to_string()),
            (None, Some(b)) => Some(b.to_string()),
            (None, None) => None,
        }
    }

    fn draw_kwh_bar(&self, ui: &mut egui::Ui, p: &Palette, bar_h: f32, readings: &[KwhDisplayReading], total_kwh: f64) {
        let (bar_rect, bar_resp) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), bar_h), Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(bar_rect, Rounding::same(bar_h / 2.0), p.pill_bg);

        if !readings.is_empty() && total_kwh > 0.0 {
            let gap = if readings.len() > 1 { 2.5_f32 } else { 0.0 };
            let total_gap = gap * (readings.len() as f32 - 1.0);
            let usable_w = (bar_rect.width() - total_gap).max(1.0);
            let min_seg = if readings.len() as f32 * 8.0 <= usable_w {
                8.0_f32
            } else {
                2.0_f32
            };
            let raw_widths: Vec<f32> = readings
                .iter()
                .map(|r| (((r.kwh / total_kwh) as f32) * usable_w).max(min_seg))
                .collect();
            let raw_sum: f32 = raw_widths.iter().sum();
            let scale = if raw_sum > usable_w && raw_sum > 0.0 {
                usable_w / raw_sum
            } else {
                1.0
            };

            let mut x = bar_rect.min.x;
            let mut hovered_tip: Option<String> = None;
            let pointer_pos = bar_resp.hover_pos();

            for (i, r) in readings.iter().enumerate() {
                let seg_w = if i == readings.len() - 1 {
                    (bar_rect.max.x - x).max(1.0)
                } else {
                    raw_widths[i] * scale
                };
                let seg_rect = Rect::from_min_size(
                    egui::pos2(x, bar_rect.min.y),
                    Vec2::new(seg_w, bar_h),
                );
                let color = Self::kwh_segment_color(i);
                let rounding = if readings.len() == 1 {
                    Rounding::same(bar_h / 2.0)
                } else if i == 0 {
                    Rounding {
                        nw: bar_h / 2.0,
                        sw: bar_h / 2.0,
                        ne: 2.0,
                        se: 2.0,
                    }
                } else if i == readings.len() - 1 {
                    Rounding {
                        nw: 2.0,
                        sw: 2.0,
                        ne: bar_h / 2.0,
                        se: bar_h / 2.0,
                    }
                } else {
                    Rounding::same(2.0)
                };
                painter.rect_filled(seg_rect, rounding, color);

                if let Some(pos) = pointer_pos {
                    if seg_rect.contains(pos) {
                        let meter_part = if let (Some(ms), Some(me)) = (r.meter_start, r.meter_end) {
                            format!(
                                " ({})",
                                i18n::dash_kwh_reading_range(
                                    &formatters::format_kg(ms),
                                    &formatters::format_kg(me),
                                )
                            )
                        } else {
                            String::new()
                        };
                        let date_part = Self::format_kwh_date_range(r)
                            .map(|d| format!(" · {}", d))
                            .unwrap_or_default();
                        hovered_tip = Some(format!(
                            "{} kWh{}{}",
                            formatters::format_kg(r.kwh),
                            meter_part,
                            date_part
                        ));
                    }
                }
                x += seg_w + gap;
            }

            if let Some(tip) = hovered_tip {
                egui::show_tooltip_text(
                    ui.ctx(),
                    ui.layer_id(),
                    egui::Id::new("kwh_seg_tip"),
                    tip,
                );
            }
        }
    }

    fn draw_dashboard_meter_cards(&mut self, ui: &mut egui::Ui, p: &Palette, lang: Lang) {
        let gap = ui.spacing().item_spacing.x;
        let card_w = (ui.available_width() - gap) * 0.5;
        let readings = self.meter_readings.clone();
        let total_kwh: f64 = readings.iter().map(|r| r.kwh).sum();

        let mut open_meter_reading = false;
        let mut open_milling = false;

        ui.horizontal_top(|ui| {
            // Left: kWh Meter Bento Card (matching kpi_card style)
            ui.allocate_ui_with_layout(
                Vec2::new(card_w, 0.0),
                Layout::top_down(Align::LEFT),
                |ui| {
                    let resp = card_frame(p)
                        .inner_margin(Margin::symmetric(14.0, 10.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.set_min_height(96.0);

                            let (strip, _) =
                                ui.allocate_exact_size(Vec2::new(30.0, 3.0), Sense::hover());
                            ui.painter()
                                .rect_filled(strip, Rounding::same(2.0), p.accent_blue);
                            ui.add_space(3.0);

                            ui.horizontal(|ui| {
                                txt(ui, i18n::dash_kwh_title(lang), 13.5, true, p.accent_blue);
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let count_lbl =
                                        i18n::dash_kwh_readings_count(lang, readings.len());
                                    Frame::none()
                                        .fill(p.pill_bg)
                                        .stroke(Stroke::new(1.0_f32, p.card_stroke))
                                        .rounding(Rounding::same(10.0))
                                        .inner_margin(Margin::symmetric(8.0, 2.0))
                                        .show(ui, |ui| {
                                            txt(ui, &count_lbl, 11.0, true, p.text_primary);
                                        });
                                });
                            });
                            ui.add_space(4.0);
                            txt(
                                ui,
                                &format!("{} kWh", formatters::format_kg(total_kwh)),
                                21.0,
                                true,
                                if readings.is_empty() {
                                    p.text_muted
                                } else {
                                    p.text_primary
                                },
                            );
                            ui.add_space(5.0);
                            self.draw_kwh_bar(ui, p, 9.0, &readings, total_kwh);
                            ui.add_space(5.0);
                            if let Some((latest_idx, latest)) = readings.iter().enumerate().last() {
                                let lc = Self::kwh_segment_color(latest_idx);
                                ui.horizontal(|ui| {
                                    let (d_rect, _) = ui.allocate_exact_size(
                                        Vec2::new(8.0, 8.0),
                                        Sense::hover(),
                                    );
                                    ui.painter().circle_filled(d_rect.center(), 3.6, lc);
                                    txt(
                                        ui,
                                        &format!("+{} kWh", formatters::format_kg(latest.kwh)),
                                        11.5,
                                        true,
                                        lc,
                                    );
                                });
                            } else {
                                txt(
                                    ui,
                                    i18n::dash_kwh_empty_short(lang),
                                    11.5,
                                    false,
                                    p.text_muted,
                                );
                            }
                        })
                        .response
                        .interact(Sense::click());
                    if resp.clicked() {
                        open_meter_reading = true;
                    }
                },
            );

            // Right: Machine Service Meter Bento Card (matching kpi_card style)
            ui.allocate_ui_with_layout(
                Vec2::new(card_w, 0.0),
                Layout::top_down(Align::LEFT),
                |ui| {
                    let pct_raw =
                        (self.service_progress_kg / MACHINE_SERVICE_INTERVAL_KG) * 100.0;
                    let pct = pct_raw.round().max(0.0) as i64;
                    let is_due = self.service_progress_kg >= MACHINE_SERVICE_INTERVAL_KG;
                    let is_soon = !is_due && pct_raw >= 85.0;
                    let meter_color = if is_due {
                        p.accent_crimson
                    } else if is_soon {
                        p.accent_orange
                    } else {
                        p.accent_gold
                    };
                    let svc_status = if is_due {
                        let over = formatters::format_kg(
                            (self.service_progress_kg - MACHINE_SERVICE_INTERVAL_KG).max(0.0),
                        );
                        i18n::dash_service_due_short(lang, &over)
                    } else if is_soon {
                        let rem = formatters::format_kg(
                            (MACHINE_SERVICE_INTERVAL_KG - self.service_progress_kg).max(0.0),
                        );
                        i18n::dash_service_soon_short(lang, &rem)
                    } else {
                        let rem = formatters::format_kg(
                            (MACHINE_SERVICE_INTERVAL_KG - self.service_progress_kg).max(0.0),
                        );
                        i18n::dash_service_left_short(lang, &rem)
                    };

                    let resp = card_frame(p)
                        .inner_margin(Margin::symmetric(14.0, 10.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.set_min_height(96.0);

                            let (strip, _) =
                                ui.allocate_exact_size(Vec2::new(30.0, 3.0), Sense::hover());
                            ui.painter()
                                .rect_filled(strip, Rounding::same(2.0), meter_color);
                            ui.add_space(3.0);

                            ui.horizontal(|ui| {
                                txt(
                                    ui,
                                    i18n::dash_service_title(lang),
                                    13.5,
                                    true,
                                    meter_color,
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    Frame::none()
                                        .fill(meter_color.gamma_multiply(0.16))
                                        .stroke(Stroke::new(
                                            1.0_f32,
                                            meter_color.gamma_multiply(0.5),
                                        ))
                                        .rounding(Rounding::same(10.0))
                                        .inner_margin(Margin::symmetric(8.0, 2.0))
                                        .show(ui, |ui| {
                                            txt(ui, &format!("{}%", pct), 11.0, true, meter_color);
                                        });
                                });
                            });
                            ui.add_space(4.0);
                            txt(
                                ui,
                                &format!(
                                    "{} / 15,000 kg",
                                    formatters::format_kg(self.service_progress_kg)
                                ),
                                19.0,
                                true,
                                p.text_primary,
                            );
                            ui.add_space(6.0);

                            let ratio = (self.service_progress_kg / MACHINE_SERVICE_INTERVAL_KG)
                                .clamp(0.0, 1.0) as f32;
                            let (bar_rect, _) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 9.0),
                                Sense::hover(),
                            );
                            ui.painter()
                                .rect_filled(bar_rect, Rounding::same(4.5), p.pill_bg);
                            if ratio > 0.0 {
                                let fill_rect = Rect::from_min_size(
                                    bar_rect.min,
                                    Vec2::new(
                                        (bar_rect.width() * ratio).max(8.0),
                                        bar_rect.height(),
                                    ),
                                );
                                ui.painter()
                                    .rect_filled(fill_rect, Rounding::same(4.5), meter_color);
                            }
                            ui.add_space(5.0);
                            txt(ui, &svc_status, 11.5, true, meter_color);
                        })
                        .response
                        .interact(Sense::click());
                    if self.is_editor && resp.clicked() {
                        open_milling = true;
                    }
                },
            );
        });

        if open_meter_reading {
            self.navigate_to(Section::MeterReading);
        } else if open_milling {
            self.navigate_to(Section::Milling);
        }
    }

    fn draw_meter_reading(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let lang = self.lang();
        let readings = self.meter_readings.clone();
        let total_kwh: f64 = readings.iter().map(|r| r.kwh).sum();

        card_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                txt(ui, i18n::dash_kwh_title(lang), 16.5, true, p.text_primary);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    txt(
                        ui,
                        &i18n::dash_kwh_total(lang, &formatters::format_kg(total_kwh)),
                        14.5,
                        true,
                        if readings.is_empty() { p.text_muted } else { p.accent_blue },
                    );
                });
            });
            ui.add_space(4.0);
            txt(ui, i18n::meter_screen_desc(lang), 12.5, false, p.text_secondary);
            ui.add_space(10.0);
            self.draw_kwh_bar(ui, p, 16.0, &readings, total_kwh);

            if self.is_editor {
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if auto_colored_btn(
                        ui,
                        i18n::meter_btn_add(lang),
                        p.accent_gold,
                        p.accent_gold.gamma_multiply(0.85),
                        Stroke::NONE,
                        13.0,
                        true,
                        Color32::WHITE,
                    )
                    .clicked()
                    {
                        self.edit_meter_reading = Some(EditMeterReadingState {
                            existing: None,
                            start_date: formatters::today_iso(),
                            end_date: String::new(),
                            kwh: String::new(),
                            meter_start: String::new(),
                            meter_end: String::new(),
                            rice_kg: String::new(),
                            note: String::new(),
                            error: None,
                        });
                    }
                    ui.add_space(8.0);
                    if auto_colored_btn(
                        ui,
                        i18n::meter_btn_open_milling(lang),
                        p.pill_bg,
                        p.card_alt_bg,
                        Stroke::new(1.0_f32, p.card_stroke),
                        13.0,
                        true,
                        p.text_primary,
                    )
                    .clicked()
                    {
                        self.navigate_to(Section::Milling);
                    }
                });
            }
        });

        ui.add_space(14.0);

        let mut edit_target: Option<MeterReading> = None;
        let mut delete_target: Option<String> = None;

        card_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            if readings.is_empty() {
                ui.add_space(14.0);
                ui.vertical_centered(|ui| {
                    txt(ui, i18n::dash_kwh_empty(lang), 13.5, false, p.text_muted);
                });
                ui.add_space(14.0);
            } else {
                for i in (0..readings.len()).rev() {
                    let r = &readings[i];
                    let color = Self::kwh_segment_color(i);
                    let date_label = Self::format_kwh_date_range(r).unwrap_or_else(|| "—".to_string());
                    Frame::none()
                        .fill(color.gamma_multiply(0.09))
                        .stroke(Stroke::new(1.1_f32, color.gamma_multiply(0.45)))
                        .rounding(Rounding::same(10.0))
                        .inner_margin(Margin::symmetric(12.0, 9.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                let (dot_rect, _) =
                                    ui.allocate_exact_size(Vec2::new(10.0, 10.0), Sense::hover());
                                ui.painter().circle_filled(dot_rect.center(), 4.5, color);
                                ui.add_space(6.0);
                                ui.vertical(|ui| {
                                    ui.horizontal(|ui| {
                                        txt(ui, &date_label, 13.5, true, p.text_primary);
                                        ui.add_space(6.0);
                                        let badge_bg = if r.is_from_milling { color } else { p.pill_bg };
                                        let badge_fg = if r.is_from_milling { Color32::WHITE } else { p.text_primary };
                                        Frame::none()
                                            .fill(badge_bg)
                                            .rounding(Rounding::same(999.0))
                                            .inner_margin(Margin::symmetric(7.0, 2.0))
                                            .show(ui, |ui| {
                                                txt(
                                                    ui,
                                                    if r.is_from_milling {
                                                        i18n::meter_badge_milling(lang)
                                                    } else {
                                                        i18n::meter_badge_manual(lang)
                                                    },
                                                    10.5,
                                                    true,
                                                    badge_fg,
                                                );
                                            });
                                    });
                                    if let (Some(ms), Some(me)) = (r.meter_start, r.meter_end) {
                                        txt(
                                            ui,
                                            &i18n::dash_kwh_reading_range(
                                                &formatters::format_kg(ms),
                                                &formatters::format_kg(me),
                                            ),
                                            11.5,
                                            false,
                                            p.text_secondary,
                                        );
                                    }
                                    if let Some(kg) = r.rice_kg {
                                        txt(
                                            ui,
                                            &i18n::meter_rice_kg_fmt(
                                                lang,
                                                &formatters::format_kg(kg),
                                            ),
                                            11.5,
                                            false,
                                            p.text_secondary,
                                        );
                                    }
                                    if let Some(ref nt) = r.note {
                                        if !nt.trim().is_empty() {
                                            let tr_nt = self.translator.display(lang, nt);
                                            txt(ui, &tr_nt, 11.5, false, p.text_secondary);
                                        }
                                    }
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if self.is_editor && !r.is_from_milling {
                                        if let Some(ref sid) = r.standalone_id {
                                            if auto_colored_btn(
                                                ui,
                                                i18n::delete_btn(lang),
                                                p.accent_crimson.gamma_multiply(0.12),
                                                p.accent_crimson.gamma_multiply(0.22),
                                                Stroke::new(1.0_f32, p.accent_crimson.gamma_multiply(0.5)),
                                                11.5,
                                                true,
                                                p.accent_crimson,
                                            )
                                            .clicked()
                                            {
                                                delete_target = Some(sid.clone());
                                            }
                                            ui.add_space(6.0);
                                            if auto_colored_btn(
                                                ui,
                                                i18n::meter_btn_edit(lang),
                                                p.pill_bg,
                                                p.card_alt_bg,
                                                Stroke::new(1.0_f32, p.card_stroke),
                                                11.5,
                                                true,
                                                p.text_primary,
                                            )
                                            .clicked()
                                            {
                                                edit_target = Some(MeterReading {
                                                    id: sid.clone(),
                                                    start_date: r.start_date.clone().unwrap_or_else(formatters::today_iso),
                                                    end_date: r.end_date.clone(),
                                                    meter_start: r.meter_start,
                                                    meter_end: r.meter_end,
                                                    kwh: r.kwh,
                                                    rice_kg: r.rice_kg,
                                                    note: r.note.clone(),
                                                    updated_at: r.updated_at,
                                                });
                                            }
                                            ui.add_space(10.0);
                                        }
                                    }
                                    txt(
                                        ui,
                                        &format!("{} kWh", formatters::format_kg(r.kwh)),
                                        14.5,
                                        true,
                                        color,
                                    );
                                });
                            });
                        });
                    if i > 0 {
                        ui.add_space(8.0);
                    }
                }
            }
        });

        if let Some(mr) = edit_target {
            self.edit_meter_reading = Some(EditMeterReadingState {
                start_date: mr.start_date.clone(),
                end_date: mr.end_date.clone().unwrap_or_default(),
                kwh: formatters::format_plain_kg_input(mr.kwh),
                meter_start: mr.meter_start.map(formatters::format_plain_kg_input).unwrap_or_default(),
                meter_end: mr.meter_end.map(formatters::format_plain_kg_input).unwrap_or_default(),
                rice_kg: mr.rice_kg.map(formatters::format_plain_kg_input).unwrap_or_default(),
                note: mr.note.clone().unwrap_or_default(),
                existing: Some(mr),
                error: None,
            });
        }
        if let Some(id) = delete_target {
            if self.db.delete_meter_reading(&id).is_ok() {
                if let Ok(mr) = self.db.get_all_kwh_meter_readings() {
                    self.meter_readings = mr;
                }
                let count = self.db.get_standalone_meter_readings().map(|v| v.len()).unwrap_or(0);
                self.firebase.delete_meter_reading_async(id, count);
                self.write_auto_backup();
                self.set_toast(i18n::meter_toast_deleted(lang), false);
            }
        }
    }

    fn draw_edit_meter_reading_modal(&mut self, ctx: &egui::Context, p: &Palette) {
        if self.edit_meter_reading.is_none() {
            return;
        }
        let lang = self.lang();
        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("meter_reading_modal_scrim"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                ui.allocate_response(screen.size(), Sense::click());
                ui.painter()
                    .rect_filled(screen, Rounding::ZERO, Color32::from_black_alpha(130));
            });

        let mut close_modal = false;
        let mut save_record: Option<MeterReading> = None;

        egui::Window::new(egui::RichText::new("meter_edit_win").size(1.0))
            .title_bar(false)
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .default_width(440.0)
            .frame(
                Frame::none()
                    .fill(p.card_bg)
                    .stroke(Stroke::new(1.2_f32, p.card_stroke))
                    .rounding(Rounding::same(14.0))
                    .inner_margin(Margin::same(18.0)),
            )
            .show(ctx, |ui| {
                if let Some(st) = self.edit_meter_reading.as_mut() {
                    let heading = if st.existing.is_none() {
                        i18n::meter_add_title(lang)
                    } else {
                        i18n::meter_edit_title(lang)
                    };
                    txt(ui, heading, 16.5, true, p.text_primary);
                    ui.add_space(10.0);

                    txt(ui, i18n::meter_label_start_date(lang), 12.0, true, p.text_secondary);
                    ui.add_space(3.0);
                    ui.add(egui::TextEdit::singleline(&mut st.start_date).desired_width(f32::INFINITY).hint_text("yyyy-MM-dd"));
                    ui.add_space(8.0);

                    txt(ui, i18n::meter_label_end_date(lang), 12.0, true, p.text_secondary);
                    ui.add_space(3.0);
                    ui.add(egui::TextEdit::singleline(&mut st.end_date).desired_width(f32::INFINITY).hint_text("yyyy-MM-dd"));
                    ui.add_space(8.0);

                    let prev_ms = st.meter_start.clone();
                    let prev_me = st.meter_end.clone();
                    ui.columns(2, |cols| {
                        txt(&mut cols[0], i18n::meter_label_start_reading(lang), 12.0, true, p.text_secondary);
                        cols[0].add_space(3.0);
                        cols[0].add(egui::TextEdit::singleline(&mut st.meter_start).desired_width(f32::INFINITY));

                        txt(&mut cols[1], i18n::meter_label_end_reading(lang), 12.0, true, p.text_secondary);
                        cols[1].add_space(3.0);
                        cols[1].add(egui::TextEdit::singleline(&mut st.meter_end).desired_width(f32::INFINITY));
                    });
                    if st.meter_start != prev_ms || st.meter_end != prev_me {
                        if let (Ok(ms), Ok(me)) = (st.meter_start.trim().parse::<f64>(), st.meter_end.trim().parse::<f64>()) {
                            if me > ms {
                                st.kwh = formatters::format_plain_kg_input(validation::round_kg(me - ms));
                            }
                        }
                    }
                    ui.add_space(8.0);

                    txt(ui, i18n::meter_label_kwh(lang), 12.0, true, p.text_secondary);
                    ui.add_space(3.0);
                    ui.add(egui::TextEdit::singleline(&mut st.kwh).desired_width(f32::INFINITY).hint_text("e.g. 145.5"));
                    ui.add_space(8.0);

                    txt(ui, i18n::meter_label_rice_kg(lang), 12.0, true, p.text_secondary);
                    ui.add_space(3.0);
                    ui.add(egui::TextEdit::singleline(&mut st.rice_kg).desired_width(f32::INFINITY).hint_text(i18n::meter_hint_rice_kg(lang)));
                    ui.add_space(8.0);

                    txt(ui, i18n::field_note_optional(lang), 12.0, true, p.text_secondary);
                    ui.add_space(3.0);
                    ui.add(egui::TextEdit::singleline(&mut st.note).desired_width(f32::INFINITY));

                    if let Some(ref err) = st.error {
                        ui.add_space(8.0);
                        txt(ui, err, 12.0, true, p.accent_crimson);
                    }

                    ui.add_space(14.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if auto_colored_btn(
                            ui,
                            i18n::meter_btn_save(lang),
                            p.accent_gold,
                            p.accent_gold.gamma_multiply(0.85),
                            Stroke::NONE,
                            13.0,
                            true,
                            Color32::WHITE,
                        )
                        .clicked()
                        {
                            let s_date = st.start_date.trim().to_string();
                            let e_raw = st.end_date.trim().to_string();
                            let ms_raw = st.meter_start.trim();
                            let me_raw = st.meter_end.trim();
                            let kwh_raw = st.kwh.trim();
                            let rice_raw = st.rice_kg.trim();
                            let ms = if ms_raw.is_empty() { None } else { ms_raw.parse::<f64>().ok() };
                            let me = if me_raw.is_empty() { None } else { me_raw.parse::<f64>().ok() };
                            let rice_kg = if rice_raw.is_empty() { None } else { rice_raw.parse::<f64>().ok() };

                            if !validation::is_valid_iso_date(&s_date) {
                                st.error = Some(i18n::meter_err_date(lang).to_string());
                            } else if !e_raw.is_empty() && !validation::is_valid_iso_date(&e_raw) {
                                st.error = Some(i18n::meter_err_date(lang).to_string());
                            } else if !e_raw.is_empty() && e_raw < s_date {
                                st.error = Some(i18n::meter_err_end_before_start(lang).to_string());
                            } else if !ms_raw.is_empty() && ms.map_or(true, |v| !v.is_finite() || v < 0.0 || v > validation::MAX_KWH) {
                                st.error = Some(i18n::meter_err_kwh(lang).to_string());
                            } else if !me_raw.is_empty() && me.map_or(true, |v| !v.is_finite() || v < 0.0 || v > validation::MAX_KWH) {
                                st.error = Some(i18n::meter_err_kwh(lang).to_string());
                            } else if ms.is_some() && me.is_some() && me.unwrap() <= ms.unwrap() {
                                st.error = Some(i18n::meter_err_end_reading(lang).to_string());
                            } else if !rice_raw.is_empty() && rice_kg.map_or(true, |v| !v.is_finite() || v < 0.0 || v > validation::MAX_KG) {
                                st.error = Some(i18n::meter_err_rice_kg(lang).to_string());
                            } else {
                                let kwh_val = if !kwh_raw.is_empty() {
                                    kwh_raw.parse::<f64>().ok()
                                } else if let (Some(a), Some(b)) = (ms, me) {
                                    Some(validation::round_kg(b - a))
                                } else {
                                    None
                                };
                                match kwh_val {
                                    Some(k) if k.is_finite() && k > 0.0 && k <= validation::MAX_KWH => {
                                        let id = st
                                            .existing
                                            .as_ref()
                                            .map(|e| e.id.clone())
                                            .unwrap_or_else(|| {
                                                format!("mr_{}", Local::now().timestamp_millis())
                                            });
                                        let note_trim = st.note.trim();
                                        let note = if note_trim.is_empty() {
                                            None
                                        } else {
                                            Some(note_trim.chars().take(300).collect())
                                        };
                                        save_record = Some(MeterReading {
                                            id,
                                            start_date: s_date,
                                            end_date: if e_raw.is_empty() { None } else { Some(e_raw) },
                                            meter_start: ms.map(validation::round_kg),
                                            meter_end: me.map(validation::round_kg),
                                            kwh: validation::round_kg(k),
                                            rice_kg: rice_kg.map(validation::round_kg),
                                            note,
                                            updated_at: Local::now().timestamp_millis(),
                                        });
                                        close_modal = true;
                                    }
                                    _ => st.error = Some(i18n::meter_err_kwh(lang).to_string()),
                                }
                            }
                        }
                        ui.add_space(8.0);
                        if auto_colored_btn(
                            ui,
                            i18n::cancel_btn(lang),
                            p.pill_bg,
                            p.card_alt_bg,
                            Stroke::new(1.0_f32, p.card_stroke),
                            13.0,
                            true,
                            p.text_primary,
                        )
                        .clicked()
                        {
                            close_modal = true;
                        }
                    });
                }
            });

        if let Some(rec) = save_record {
            if self.db.upsert_meter_reading(&rec).is_ok() {
                if let Ok(mr) = self.db.get_all_kwh_meter_readings() {
                    self.meter_readings = mr;
                }
                let count = self.db.get_standalone_meter_readings().map(|v| v.len()).unwrap_or(0);
                self.firebase.upsert_meter_reading_async(rec, count);
                self.write_auto_backup();
                self.set_toast(i18n::meter_toast_saved(lang), false);
            }
        }
        if close_modal {
            self.edit_meter_reading = None;
        }
    }

    fn draw_dashboard_left_col(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let lang = self.lang();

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
            let nc = i18n::label_not_counted(lang);
            let fmt_opt = |v: Option<f64>| -> String {
                match v {
                    Some(x) => formatters::format_kg_unit(x),
                    None => nc.to_string(),
                }
            };
            ui.columns(2, |cols| {
                mini_stat(
                    &mut cols[0],
                    i18n::summary_paddy_in(lang),
                    &fmt_opt(m.paddy_in_kg),
                    p.accent_gold,
                    p,
                );
                mini_stat(
                    &mut cols[1],
                    i18n::summary_paddy_milled(lang),
                    &fmt_opt(m.milling_paddy_kg),
                    p.accent_orange,
                    p,
                );
            });
            ui.add_space(8.0);
            ui.columns(2, |cols| {
                mini_stat(
                    &mut cols[0],
                    i18n::summary_rice_milled(lang),
                    &fmt_opt(m.milling_rice_kg),
                    p.accent_green,
                    p,
                );
                mini_stat(
                    &mut cols[1],
                    i18n::summary_rice_out(lang),
                    &fmt_opt(m.rice_out_kg),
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
            ui.set_min_height(312.0);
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
        let nc = i18n::label_not_counted(lang);
        let fmt_kg_opt = |v: Option<f64>| v.map(formatters::format_kg_unit).unwrap_or_else(|| nc.to_string());
        let fmt_bags_opt = |v: Option<i64>| {
            v.map(|b| i18n::bags_fmt(lang, &formatters::format_bags(b)))
                .unwrap_or_else(|| nc.to_string())
        };
        let (title, sub_note, amount_text, amount_color, date_str) = match item {
            HistoryItem::Milling { milling, .. } => {
                let range = formatters::format_date_range(milling.date.as_deref(), milling.end_date.as_deref());
                let mut t = match lang {
                    Lang::En => format!("Milled {} paddy", fmt_kg_opt(milling.paddy_kg)),
                    Lang::Si => format!("වී {} කෙටුවා", fmt_kg_opt(milling.paddy_kg)),
                };
                if let Some(v) = milling.variety.as_deref().filter(|s| !s.is_empty()) {
                    let tr_v = self.translator.display(lang, v);
                    t.push_str(&format!(" ({})", tr_v));
                }
                let mut sub = match lang {
                    Lang::En => format!(
                        "Rice {} · Dust {} · Husk {}",
                        fmt_kg_opt(milling.rice_kg),
                        fmt_kg_opt(milling.broken_kg),
                        fmt_bags_opt(milling.husk_bags)
                    ),
                    Lang::Si => format!(
                        "සහල් {} · කුඩු {} · දහයියා {}",
                        fmt_kg_opt(milling.rice_kg),
                        fmt_kg_opt(milling.broken_kg),
                        fmt_bags_opt(milling.husk_bags)
                    ),
                };
                if let Some(u) = milling.units_used() {
                    sub.push_str(&format!(" · {}", formatters::format_kwh(u)));
                }
                let amt = format!("{} → {}", fmt_kg_opt(milling.paddy_kg), fmt_kg_opt(milling.rice_kg));
                (t, sub, amt, p.accent_gold, range)
            }
            HistoryItem::Ledger(entry) => {
                let d_str = entry.date.clone().unwrap_or_else(|| "—".to_string());
                let dest = entry
                    .destination
                    .as_deref()
                    .map(|s| {
                        let d = i18n::display_destination(lang, s);
                        self.translator.display(lang, &d)
                    })
                    .unwrap_or_else(|| "—".to_string());
                let entry_var = entry
                    .variety
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .map(|v| format!(" ({})", self.translator.display(lang, v)))
                    .unwrap_or_default();
                let t = match entry.kind {
                    crate::models::LedgerKind::PaddyIn => match lang {
                        Lang::En => format!(
                            "Brought in {} paddy{}",
                            fmt_kg_opt(entry.delta_kg),
                            entry_var
                        ),
                        Lang::Si => format!(
                            "වී {} ගෙන ආවා{}",
                            fmt_kg_opt(entry.delta_kg),
                            entry_var
                        ),
                    },
                    crate::models::LedgerKind::RiceIn => match lang {
                        Lang::En => format!("Received {} rice offering", fmt_kg_opt(entry.delta_kg)),
                        Lang::Si => format!("දාන සහල් {} ලැබුණා", fmt_kg_opt(entry.delta_kg)),
                    },
                    crate::models::LedgerKind::RiceOut => match lang {
                        Lang::En => format!("Sent {} rice to {}", fmt_kg_opt(entry.delta_kg.map(f64::abs)), dest),
                        Lang::Si => format!("සහල් {} {} වෙත යැව්වා", fmt_kg_opt(entry.delta_kg.map(f64::abs)), dest),
                    },
                    crate::models::LedgerKind::BrokenOut => match lang {
                        Lang::En => format!("Sent {} rice dust to {}", fmt_kg_opt(entry.delta_kg.map(f64::abs)), dest),
                        Lang::Si => format!("සහල් කුඩු {} {} වෙත යැව්වා", fmt_kg_opt(entry.delta_kg.map(f64::abs)), dest),
                    },
                    crate::models::LedgerKind::HuskOut => match lang {
                        Lang::En => format!("Sent {} husk to {}", fmt_bags_opt(entry.delta_bags.map(i64::abs)), dest),
                        Lang::Si => format!("දහයියා {} {} වෙත යැව්වා", fmt_bags_opt(entry.delta_bags.map(i64::abs)), dest),
                    },
                    _ => format!("{} ({})", i18n::kind_label(lang, entry.kind), i18n::commodity_label(lang, entry.commodity)),
                };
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
                        extra.push_str(&self.translator.display(lang, nt));
                    }
                }
                let qty = if entry.commodity == Commodity::Husk {
                    entry.delta_bags.map(|b| i18n::bags_fmt(lang, &formatters::format_signed_bags(b))).unwrap_or_else(|| nc.to_string())
                } else if entry.commodity == Commodity::Paddy {
                    let kg_s = entry.delta_kg.map(formatters::format_signed_kg_unit).unwrap_or_else(|| nc.to_string());
                    let b_s = entry.delta_bags.map(|b| i18n::bags_fmt(lang, &formatters::format_signed_bags(b))).unwrap_or_else(|| nc.to_string());
                    format!("{} / {}", kg_s, b_s)
                } else {
                    entry.delta_kg.map(formatters::format_signed_kg_unit).unwrap_or_else(|| nc.to_string())
                };
                let color = if entry.delta_kg.unwrap_or(0.0) > validation::EPSILON || entry.delta_bags.unwrap_or(0) > 0 {
                    p.accent_green
                } else if entry.delta_kg.unwrap_or(0.0) < -validation::EPSILON || entry.delta_bags.unwrap_or(0) < 0 {
                    p.accent_orange
                } else {
                    p.text_secondary
                };
                (t, extra, qty, color, d_str)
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
                let qty_w = (sinhala_render::measure_text_width(ui.ctx(), &amount_text, 13.0, true) + 12.0)
                    .clamp(120.0, row_w * 0.44);
                let date_w = 88.0_f32;
                let mid_w = (row_w - qty_w - date_w - 18.0).max(100.0);

                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(
                        Vec2::new(date_w, 0.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            txt(ui, &date_str, 12.0, false, p.text_muted);
                        },
                    );
                    ui.allocate_ui_with_layout(
                        Vec2::new(mid_w, 0.0),
                        Layout::top_down(Align::LEFT),
                        |ui| {
                            txt(ui, &title, 13.0, false, p.text_primary);
                            if !sub_note.is_empty() {
                                txt(ui, &sub_note, 11.5, false, p.text_muted);
                            }
                        },
                    );
                    ui.allocate_ui_with_layout(
                        Vec2::new(qty_w, 0.0),
                        Layout::right_to_left(Align::Center),
                        |ui| {
                            txt(ui, &amount_text, 13.0, true, amount_color);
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
                txt(ui, i18n::desc_section_paddy(lang), 12.5, false, p.text_secondary);
                ui.add_space(8.0);
                ui.columns(2, |cols| {
                    field_row(&mut cols[0], i18n::field_date(lang), &mut app.paddy_date, p);
                    cols[1].vertical(|ui| {
                        txt(ui, i18n::field_paddy_variety(lang), 12.0, true, p.text_secondary);
                        ui.add_space(3.0);
                        let opts: Vec<(String, String)> = app
                            .varieties
                            .iter()
                            .map(|v| (v.clone(), v.clone()))
                            .collect();
                        let sel_display = if app.paddy_variety.is_empty() {
                            "—"
                        } else {
                            &app.paddy_variety
                        };
                        if let Some(action) = dropdown_field(
                            ui,
                            "paddy_variety_dd",
                            sel_display,
                            &app.paddy_variety,
                            i18n::option_clear_dropdown(lang),
                            i18n::label_add_new_item(lang),
                            app.is_editor,
                            &opts,
                            p,
                        ) {
                            app.apply_dropdown_action(DropdownTarget::PaddyVariety, action);
                        }
                    });
                });
                ui.add_space(6.0);
                ui.columns(2, |cols| {
                    field_row(&mut cols[0], i18n::field_bags(lang), &mut app.paddy_bags, p);
                    field_row(&mut cols[1], i18n::field_weight_kg(lang), &mut app.paddy_kg, p);
                });
                if app.paddy_bags.trim().is_empty() {
                    if let Ok(kg) = app.paddy_kg.trim().parse::<f64>() {
                        if kg.is_finite() && kg > 0.0 {
                            let approx = formatters::format_approx_bags(kg);
                            txt(ui, &i18n::label_approx_bags(lang, &formatters::format_bags(approx)), 12.0, false, p.text_secondary);
                        }
                    }
                }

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
                    let res = (|| -> Result<(), String> {
                        let bags = validation::parse_optional_non_negative_bags(&app.paddy_bags, i18n::field_bags(lang), lang)?;
                        let kg = validation::parse_optional_non_negative_kg(&app.paddy_kg, i18n::field_weight_kg(lang), lang)?;
                        let d_opt = if app.paddy_date.trim().is_empty() { None } else { Some(app.paddy_date.as_str()) };
                        let v_opt = if app.paddy_variety.trim().is_empty() { None } else { Some(app.paddy_variety.as_str()) };
                        app.db.add_paddy_in(
                            d_opt,
                            v_opt,
                            bags,
                            kg,
                            &app.paddy_donor_name,
                            &app.paddy_donor_phone,
                            &app.paddy_donor_address,
                            &app.paddy_note,
                            lang,
                        )?;
                        Ok(())
                    })();
                    match res {
                        Ok(()) => {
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
                ui.add_space(8.0);
                let desc = match app.rice_mode {
                    RiceFormMode::OfferingIn => i18n::desc_section_rice_in(lang),
                    RiceFormMode::IssueOut => i18n::desc_section_rice_out(lang),
                };
                txt(ui, desc, 12.5, false, p.text_secondary);
                ui.add_space(8.0);

                ui.columns(2, |cols| {
                    field_row(&mut cols[0], i18n::field_date(lang), &mut app.rice_date, p);
                    match app.rice_mode {
                        RiceFormMode::OfferingIn => {
                            cols[1].vertical(|ui| {
                                txt(ui, i18n::label_rice_variety(lang), 12.0, true, p.text_secondary);
                                ui.add_space(3.0);
                                let opts: Vec<(String, String)> = app
                                    .rice_varieties
                                    .iter()
                                    .map(|v| (v.clone(), v.clone()))
                                    .collect();
                                let sel_display = if app.rice_variety.is_empty() {
                                    "—"
                                } else {
                                    &app.rice_variety
                                };
                                if let Some(action) = dropdown_field(
                                    ui,
                                    "rice_variety_dd",
                                    sel_display,
                                    &app.rice_variety,
                                    i18n::option_clear_dropdown(lang),
                                    i18n::label_add_new_item(lang),
                                    app.is_editor,
                                    &opts,
                                    p,
                                ) {
                                    app.apply_dropdown_action(DropdownTarget::RiceVariety, action);
                                }
                            });
                        }
                        RiceFormMode::IssueOut => {
                            cols[1].vertical(|ui| {
                                txt(ui, i18n::field_destination(lang), 12.0, true, p.text_secondary);
                                ui.add_space(3.0);
                                let opts: Vec<(String, String)> = app
                                    .rice_destinations
                                    .iter()
                                    .map(|d| (d.clone(), i18n::display_destination(lang, d)))
                                    .collect();
                                let sel_display = i18n::display_destination(lang, &app.rice_label);
                                if let Some(action) = dropdown_field(
                                    ui,
                                    "rice_dest_dd",
                                    &sel_display,
                                    &app.rice_label,
                                    i18n::option_clear_dropdown(lang),
                                    i18n::label_add_new_item(lang),
                                    app.is_editor,
                                    &opts,
                                    p,
                                ) {
                                    app.apply_dropdown_action(
                                        DropdownTarget::RiceDestination,
                                        action,
                                    );
                                }
                            });
                        }
                    }
                });
                ui.add_space(6.0);
                if app.rice_mode == RiceFormMode::OfferingIn {
                    ui.columns(2, |cols| {
                        field_row(&mut cols[0], i18n::field_weight_kg(lang), &mut app.rice_kg, p);
                        field_row(&mut cols[1], i18n::field_bags(lang), &mut app.rice_bags, p);
                    });
                    if app.rice_bags.trim().is_empty() {
                        if let Ok(kg) = app.rice_kg.trim().parse::<f64>() {
                            if kg.is_finite() && kg > 0.0 {
                                let approx = formatters::format_approx_bags(kg);
                                txt(ui, &i18n::label_approx_bags(lang, &formatters::format_bags(approx)), 12.0, false, p.text_secondary);
                            }
                        }
                    }
                    ui.add_space(6.0);
                    field_row(ui, i18n::field_note_optional(lang), &mut app.rice_note, p);
                } else {
                    ui.columns(2, |cols| {
                        field_row(&mut cols[0], i18n::field_weight_kg(lang), &mut app.rice_kg, p);
                        field_row(
                            &mut cols[1],
                            i18n::field_note_optional(lang),
                            &mut app.rice_note,
                            p,
                        );
                    });
                }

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
                    let res = (|| -> Result<(), String> {
                        let kg = validation::parse_optional_non_negative_kg(&app.rice_kg, i18n::field_weight_kg(lang), lang)?;
                        let d_opt = if app.rice_date.trim().is_empty() { None } else { Some(app.rice_date.as_str()) };
                        match app.rice_mode {
                            RiceFormMode::OfferingIn => {
                                let bags = validation::parse_optional_non_negative_bags(&app.rice_bags, i18n::field_bags(lang), lang)?;
                                let v_opt = if app.rice_variety.trim().is_empty() { None } else { Some(app.rice_variety.as_str()) };
                                app.db.add_rice_in(d_opt, None, v_opt, kg, bags, &app.rice_note, lang)?;
                            }
                            RiceFormMode::IssueOut => {
                                let dest_opt = if app.rice_label.trim().is_empty() { None } else { Some(app.rice_label.as_str()) };
                                app.db.add_rice_out(d_opt, dest_opt, kg, &app.rice_note, lang)?;
                            }
                        }
                        Ok(())
                    })();
                    match res {
                        Ok(()) => {
                            app.rice_kg.clear();
                            app.rice_bags.clear();
                            app.rice_variety.clear();
                            app.rice_label.clear();
                            app.rice_note.clear();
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
                txt(ui, i18n::desc_section_broken(lang), 12.5, false, p.text_secondary);
                ui.add_space(8.0);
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
                    let res = (|| -> Result<(), String> {
                        let kg = validation::parse_optional_non_negative_kg(&app.broken_kg, i18n::field_weight_kg(lang), lang)?;
                        let d_opt = if app.broken_date.trim().is_empty() { None } else { Some(app.broken_date.as_str()) };
                        let dest_opt = if app.broken_dest.trim().is_empty() { None } else { Some(app.broken_dest.as_str()) };
                        app.db.add_broken_out(d_opt, dest_opt, kg, &app.broken_note, lang)?;
                        Ok(())
                    })();
                    match res {
                        Ok(()) => {
                            app.broken_dest.clear();
                            app.broken_kg.clear();
                            app.broken_note.clear();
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
                txt(ui, i18n::desc_section_husk(lang), 12.5, false, p.text_secondary);
                ui.add_space(8.0);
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
                    let res = (|| -> Result<(), String> {
                        let bags = validation::parse_optional_non_negative_bags(&app.husk_bags, i18n::field_bags(lang), lang)?;
                        let d_opt = if app.husk_date.trim().is_empty() { None } else { Some(app.husk_date.as_str()) };
                        let dest_opt = if app.husk_dest.trim().is_empty() { None } else { Some(app.husk_dest.as_str()) };
                        app.db.add_husk_out(d_opt, dest_opt, bags, &app.husk_note, lang)?;
                        Ok(())
                    })();
                    match res {
                        Ok(()) => {
                            app.husk_dest.clear();
                            app.husk_bags.clear();
                            app.husk_note.clear();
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
                txt(ui, i18n::desc_section_milling(lang), 12.5, false, p.text_secondary);
                ui.add_space(8.0);
                ui.columns(2, |cols| {
                    field_row(&mut cols[0], i18n::label_start_date(lang), &mut app.mill_date, p);
                    field_row(&mut cols[1], i18n::label_end_date(lang), &mut app.mill_end_date, p);
                });
                ui.add_space(6.0);
                ui.columns(2, |cols| {
                    cols[0].vertical(|ui| {
                        txt(ui, i18n::field_paddy_variety(lang), 12.0, true, p.text_secondary);
                        ui.add_space(3.0);
                        let opts: Vec<(String, String)> = app
                            .varieties
                            .iter()
                            .map(|v| (v.clone(), v.clone()))
                            .collect();
                        let sel_display = if app.mill_variety.is_empty() {
                            "—"
                        } else {
                            &app.mill_variety
                        };
                        if let Some(action) = dropdown_field(
                            ui,
                            "mill_variety_dd",
                            sel_display,
                            &app.mill_variety,
                            i18n::option_clear_dropdown(lang),
                            i18n::label_add_new_item(lang),
                            app.is_editor,
                            &opts,
                            p,
                        ) {
                            app.apply_dropdown_action(DropdownTarget::MillingVariety, action);
                        }
                    });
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
                if app.mill_paddy_bags.trim().is_empty() {
                    if let Ok(kg) = app.mill_paddy_kg.trim().parse::<f64>() {
                        if kg.is_finite() && kg > 0.0 {
                            let approx = formatters::format_approx_bags(kg);
                            txt(
                                ui,
                                &i18n::label_approx_bags(lang, &formatters::format_bags(approx)),
                                12.0,
                                false,
                                p.text_secondary,
                            );
                        }
                    }
                }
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
                ui.add_space(6.0);
                ui.columns(2, |cols| {
                    field_row(
                        &mut cols[0],
                        i18n::label_meter_start(lang),
                        &mut app.mill_meter_start,
                        p,
                    );
                    field_row(
                        &mut cols[1],
                        i18n::label_meter_end(lang),
                        &mut app.mill_meter_end,
                        p,
                    );
                });
                if let (Ok(ms), Ok(me)) = (
                    app.mill_meter_start.trim().parse::<f64>(),
                    app.mill_meter_end.trim().parse::<f64>(),
                ) {
                    if ms.is_finite() && me.is_finite() && ms >= 0.0 && me >= 0.0 {
                        if me >= ms {
                            let used = validation::round_kg(me - ms);
                            txt(
                                ui,
                                &format!(
                                    "{}: {}",
                                    i18n::summary_meter_units(lang),
                                    formatters::format_kwh(used)
                                ),
                                12.5,
                                true,
                                p.accent_green,
                            );
                        } else {
                            txt(
                                ui,
                                i18n::err_meter_end_before_start(lang),
                                12.0,
                                false,
                                p.accent_crimson,
                            );
                        }
                    }
                }

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.checkbox(&mut app.mill_service_done, "");
                    txt(ui, i18n::field_service_done(lang), 13.5, false, p.text_primary);
                });
                txt(ui, i18n::desc_service_done(lang), 11.5, false, p.text_muted);
                ui.add_space(12.0);

                if primary_btn(ui, i18n::save_milling_btn(lang), ui.available_width(), p).clicked()
                {
                    let res = (|| -> Result<(), String> {
                        let start_date = validation::parse_optional_date(
                            &app.mill_date,
                            i18n::label_start_date(lang),
                            lang,
                        )?;
                        let end_date = validation::parse_optional_date(
                            &app.mill_end_date,
                            i18n::label_end_date(lang),
                            lang,
                        )?;
                        if let (Some(s), Some(e)) = (start_date.as_deref(), end_date.as_deref()) {
                            if e < s {
                                return Err(i18n::err_end_before_start(lang).to_string());
                            }
                        }
                        let variety = if app.mill_variety.trim().is_empty() {
                            None
                        } else {
                            Some(app.mill_variety.trim())
                        };
                        let p_kg = validation::parse_optional_non_negative_kg(
                            &app.mill_paddy_kg,
                            i18n::field_paddy_taken_kg(lang),
                            lang,
                        )?;
                        let p_bags = validation::parse_optional_non_negative_bags(
                            &app.mill_paddy_bags,
                            i18n::field_paddy_taken_bags(lang),
                            lang,
                        )?;
                        let r_kg = validation::parse_optional_non_negative_kg(
                            &app.mill_rice_kg,
                            i18n::field_rice_produced_kg(lang),
                            lang,
                        )?;
                        let b_kg = validation::parse_optional_non_negative_kg(
                            &app.mill_broken_kg,
                            i18n::field_broken_produced_kg(lang),
                            lang,
                        )?;
                        let h_bags = validation::parse_optional_non_negative_bags(
                            &app.mill_husk_bags,
                            i18n::field_husk_produced_bags(lang),
                            lang,
                        )?;
                        let m_start = validation::parse_optional_meter_reading(
                            &app.mill_meter_start,
                            i18n::label_meter_start(lang),
                            lang,
                        )?;
                        let m_end = validation::parse_optional_meter_reading(
                            &app.mill_meter_end,
                            i18n::label_meter_end(lang),
                            lang,
                        )?;
                        if let (Some(s), Some(e)) = (m_start, m_end) {
                            if e < s {
                                return Err(i18n::err_meter_end_before_start(lang).to_string());
                            }
                        }
                        app.db.add_milling(
                            start_date.as_deref(),
                            end_date.as_deref(),
                            variety,
                            p_kg,
                            p_bags,
                            r_kg,
                            b_kg,
                            h_bags,
                            m_start,
                            m_end,
                            app.mill_service_done,
                            &app.mill_note,
                            lang,
                        )?;
                        Ok(())
                    })();

                    match res {
                        Ok(()) => {
                            app.mill_end_date.clear();
                            app.mill_variety.clear();
                            app.mill_paddy_kg.clear();
                            app.mill_paddy_bags.clear();
                            app.mill_rice_kg.clear();
                            app.mill_broken_kg.clear();
                            app.mill_husk_bags.clear();
                            app.mill_meter_start.clear();
                            app.mill_meter_end.clear();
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
            if let Ok(pk) = app.mill_paddy_kg.trim().parse::<f64>() {
                if pk > 0.0 {
                    card_frame(p).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        if let Ok(rk) = app.mill_rice_kg.trim().parse::<f64>() {
                            if rk >= 0.0 {
                                let rec = (rk / pk) * 100.0;
                                detail_kv(
                                    ui,
                                    i18n::detail_recovery(lang),
                                    &format!("{:.1}%", rec),
                                    p,
                                );
                            }
                        }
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
        let nc = i18n::label_not_counted(lang);
        let fmt_opt_kg_unit = |v: Option<f64>| -> String {
            match v {
                Some(x) => formatters::format_kg_unit(x),
                None => nc.to_string(),
            }
        };
        let fmt_opt_bags = |v: Option<i64>| -> String {
            match v {
                Some(x) => i18n::bags_fmt(lang, &formatters::format_bags(x)),
                None => nc.to_string(),
            }
        };
        let fmt_opt_kg_bags = |kg: Option<f64>, bags: Option<i64>| -> String {
            let k = match kg {
                Some(x) => format!("{} kg", formatters::format_kg(x)),
                None => nc.to_string(),
            };
            let b = match bags {
                Some(x) => i18n::bags_fmt(lang, &formatters::format_bags(x)),
                None => nc.to_string(),
            };
            format!("{} ({})", k, b)
        };
        let fmt_opt_kwh = |v: Option<f64>| -> String {
            match v {
                Some(x) => formatters::format_kwh(x),
                None => nc.to_string(),
            }
        };

        card_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let mut changed = false;
            ui.horizontal_wrapped(|ui| {
                if option_chip(
                    ui,
                    i18n::period_today(lang),
                    self.summary_mode == SummaryMode::Today,
                    90.0,
                    p,
                )
                .clicked()
                {
                    self.summary_mode = SummaryMode::Today;
                    changed = true;
                }
                if option_chip(
                    ui,
                    i18n::period_week(lang),
                    self.summary_mode == SummaryMode::Week,
                    110.0,
                    p,
                )
                .clicked()
                {
                    self.summary_mode = SummaryMode::Week;
                    changed = true;
                }
                if option_chip(
                    ui,
                    i18n::period_monthly(lang),
                    self.summary_mode == SummaryMode::Monthly,
                    100.0,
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
                    100.0,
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
                            SummaryMode::Today => {
                                self.summary_date += ChronoDuration::days(1);
                            }
                            SummaryMode::Week => {
                                self.summary_date += ChronoDuration::days(7);
                            }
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
                        SummaryMode::Today => self.summary_date.format("%Y-%m-%d").to_string(),
                        SummaryMode::Week => {
                            let days_from_mon =
                                self.summary_date.weekday().num_days_from_monday() as i64;
                            let mon = (self.summary_date - ChronoDuration::days(days_from_mon))
                                .format("%Y-%m-%d")
                                .to_string();
                            let sun = (self.summary_date - ChronoDuration::days(days_from_mon)
                                + ChronoDuration::days(6))
                            .format("%Y-%m-%d")
                            .to_string();
                            formatters::format_date_range(Some(&mon), Some(&sun))
                        }
                        SummaryMode::Monthly => format!(
                            "{} {}",
                            formatters::month_full(lang, self.summary_month),
                            self.summary_year
                        ),
                        SummaryMode::Yearly => format!("{}", self.summary_year),
                    };
                    txt(ui, &label, 15.0, true, p.text_primary);
                    if small_pill_btn(ui, "<", p).clicked() {
                        match self.summary_mode {
                            SummaryMode::Today => {
                                self.summary_date -= ChronoDuration::days(1);
                            }
                            SummaryMode::Week => {
                                self.summary_date -= ChronoDuration::days(7);
                            }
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
                        fmt_opt_kg_bags(s.paddy_in_kg, s.paddy_in_bags),
                    ),
                    (
                        i18n::summary_paddy_milled(lang),
                        fmt_opt_kg_bags(s.milling_paddy_kg, s.milling_paddy_bags),
                    ),
                    (i18n::summary_milling_count(lang), s.milling_count.to_string()),
                    (
                        i18n::summary_meter_units(lang),
                        fmt_opt_kwh(s.milling_units_used),
                    ),
                    (i18n::summary_service_count(lang), s.service_count.to_string()),
                ],
            ),
            (
                i18n::commodity_label(lang, Commodity::Rice),
                p.accent_green,
                vec![
                    (
                        i18n::summary_rice_milled(lang),
                        fmt_opt_kg_unit(s.milling_rice_kg),
                    ),
                    (
                        i18n::summary_rice_offering(lang),
                        fmt_opt_kg_unit(s.rice_in_kg),
                    ),
                    (
                        i18n::summary_rice_out(lang),
                        fmt_opt_kg_unit(s.rice_out_kg),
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
                        fmt_opt_kg_unit(s.milling_broken_kg),
                    ),
                    (
                        i18n::summary_broken_out(lang),
                        fmt_opt_kg_unit(s.broken_out_kg),
                    ),
                    (
                        i18n::summary_husk_in(lang),
                        fmt_opt_bags(s.milling_husk_bags),
                    ),
                    (
                        i18n::summary_husk_out(lang),
                        fmt_opt_bags(s.husk_out_bags),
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

        if !s.milling_sessions.is_empty() {
            ui.add_space(14.0);
            card_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                txt(ui, i18n::section_title(lang, Section::Milling), 14.5, true, p.accent_gold);
                ui.add_space(6.0);
                for m in &s.milling_sessions {
                    let range = formatters::format_date_range(m.date.as_deref(), m.end_date.as_deref());
                    let var = m.variety.as_deref().filter(|v| !v.is_empty()).unwrap_or("");
                    let title = if var.is_empty() {
                        range
                    } else {
                        format!("{} · {}", range, self.translator.display(lang, var))
                    };
                    let units = m
                        .units_used()
                        .map(formatters::format_kwh)
                        .unwrap_or_else(|| nc.to_string());
                    let val = format!(
                        "{} → {} ({})",
                        fmt_opt_kg_unit(m.paddy_kg),
                        fmt_opt_kg_unit(m.rice_kg),
                        units
                    );
                    detail_kv(ui, &title, &val, p);
                }
            });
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
                                validation::parse_optional_non_negative_kg(
                                    &dlg.kg_input,
                                    i18n::field_counted_kg(lang),
                                    lang,
                                )?
                            } else {
                                None
                            };
                            let new_bags =
                                if matches!(dlg.commodity, Commodity::Paddy | Commodity::Husk) {
                                    validation::parse_optional_non_negative_bags(
                                        &dlg.bags_input,
                                        i18n::field_counted_bags(lang),
                                        lang,
                                    )?
                                } else {
                                    None
                                };
                            let date_opt = if dlg.date.trim().is_empty() {
                                None
                            } else {
                                Some(dlg.date.as_str())
                            };
                            self.db.correct_stock(
                                dlg.commodity,
                                date_opt,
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
        let nc = i18n::label_not_counted(lang);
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
                        detail_kv(
                            ui,
                            i18n::detail_date(lang),
                            entry.date.as_deref().unwrap_or("—"),
                            p,
                        );
                        detail_kv(ui, i18n::detail_type(lang), i18n::kind_label(lang, entry.kind), p);
                        detail_kv(
                            ui,
                            i18n::detail_commodity(lang),
                            i18n::commodity_label(lang, entry.commodity),
                            p,
                        );
                        if let Some(kg) = entry.delta_kg {
                            if kg.abs() > validation::EPSILON {
                                detail_kv(
                                    ui,
                                    i18n::detail_weight(lang),
                                    &formatters::format_signed_kg_unit(kg),
                                    p,
                                );
                            }
                        }
                        if let Some(bags) = entry.delta_bags {
                            if bags != 0 {
                                detail_kv(
                                    ui,
                                    i18n::detail_bags_label(lang),
                                    &i18n::bags_fmt(lang, &formatters::format_signed_bags(bags)),
                                    p,
                                );
                            }
                        }
                        if let Some(v) = entry.variety.as_deref().filter(|s| !s.is_empty()) {
                            let tr_v = self.translator.display(lang, v);
                            detail_kv(ui, i18n::detail_label(lang), &tr_v, p);
                        } else if let Some(d) =
                            entry.destination.as_deref().filter(|s| !s.is_empty())
                        {
                            let dd = i18n::display_destination(lang, d);
                            let tr_d = self.translator.display(lang, &dd);
                            detail_kv(
                                ui,
                                i18n::field_destination(lang),
                                &tr_d,
                                p,
                            );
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
                                let tr_note = self.translator.display(lang, note);
                                detail_kv(ui, i18n::field_note_optional(lang), &tr_note, p);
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
                let range = formatters::format_date_range(m.date.as_deref(), m.end_date.as_deref());
                let paddy_str = format!(
                    "{} ({})",
                    m.paddy_kg
                        .map(formatters::format_kg_unit)
                        .unwrap_or_else(|| nc.to_string()),
                    m.paddy_bags
                        .map(|b| i18n::bags_fmt(lang, &formatters::format_bags(b)))
                        .unwrap_or_else(|| nc.to_string()),
                );
                egui::Window::new(i18n::detail_milling_title(lang))
                    .collapsible(false)
                    .resizable(false)
                    .title_bar(false)
                    .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                    .fixed_size(Vec2::new(470.0, 420.0))
                    .show(ctx, |ui| {
                        txt(ui, i18n::detail_milling_title(lang), 16.0, true, p.text_primary);
                        ui.add_space(6.0);
                        detail_kv(ui, i18n::detail_date(lang), &range, p);
                        if let Some(v) = m.variety.as_deref() {
                            if !v.is_empty() {
                                let tr_v = self.translator.display(lang, v);
                                detail_kv(ui, i18n::field_paddy_variety(lang), &tr_v, p);
                            }
                        }
                        detail_kv(ui, i18n::field_paddy_taken_kg(lang), &paddy_str, p);
                        detail_kv(
                            ui,
                            i18n::field_rice_produced_kg(lang),
                            &m.rice_kg
                                .map(formatters::format_kg_unit)
                                .unwrap_or_else(|| nc.to_string()),
                            p,
                        );
                        detail_kv(
                            ui,
                            i18n::field_broken_produced_kg(lang),
                            &m.broken_kg
                                .map(formatters::format_kg_unit)
                                .unwrap_or_else(|| nc.to_string()),
                            p,
                        );
                        detail_kv(
                            ui,
                            i18n::field_husk_produced_bags(lang),
                            &m.husk_bags
                                .map(|b| i18n::bags_fmt(lang, &formatters::format_bags(b)))
                                .unwrap_or_else(|| nc.to_string()),
                            p,
                        );
                        if m.meter_start.is_some() || m.meter_end.is_some() {
                            let ms = m
                                .meter_start
                                .map(formatters::format_kwh)
                                .unwrap_or_else(|| "—".to_string());
                            let me = m
                                .meter_end
                                .map(formatters::format_kwh)
                                .unwrap_or_else(|| "—".to_string());
                            detail_kv(
                                ui,
                                i18n::summary_meter_units(lang),
                                &match m.units_used() {
                                    Some(u) => format!(
                                        "{} ({} → {})",
                                        formatters::format_kwh(u),
                                        ms,
                                        me
                                    ),
                                    None => format!("{} → {}", ms, me),
                                },
                                p,
                            );
                        }
                        if let (Some(pk), Some(rk)) = (m.paddy_kg, m.rice_kg) {
                            if pk > 0.0 {
                                detail_kv(
                                    ui,
                                    i18n::detail_recovery(lang),
                                    &format!("{:.1}%", (rk / pk) * 100.0),
                                    p,
                                );
                            }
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
                            ui.columns(3, |cols| {
                                if secondary_btn(&mut cols[0], i18n::close_label(lang), 0.0, p)
                                    .clicked()
                                {
                                    keep_open = false;
                                }
                                if primary_btn(&mut cols[1], i18n::btn_edit_milling(lang), 0.0, p)
                                    .clicked()
                                {
                                    self.edit_milling = Some(EditMillingState {
                                        id: m.id,
                                        start_date: m.date.clone().unwrap_or_default(),
                                        end_date: m.end_date.clone().unwrap_or_default(),
                                        variety: m.variety.clone().unwrap_or_default(),
                                        paddy_kg: m
                                            .paddy_kg
                                            .map(formatters::format_plain_kg_input)
                                            .unwrap_or_default(),
                                        paddy_bags: m
                                            .paddy_bags
                                            .map(|b| b.to_string())
                                            .unwrap_or_default(),
                                        rice_kg: m
                                            .rice_kg
                                            .map(formatters::format_plain_kg_input)
                                            .unwrap_or_default(),
                                        broken_kg: m
                                            .broken_kg
                                            .map(formatters::format_plain_kg_input)
                                            .unwrap_or_default(),
                                        husk_bags: m
                                            .husk_bags
                                            .map(|b| b.to_string())
                                            .unwrap_or_default(),
                                        meter_start: m
                                            .meter_start
                                            .map(formatters::format_plain_kg_input)
                                            .unwrap_or_default(),
                                        meter_end: m
                                            .meter_end
                                            .map(formatters::format_plain_kg_input)
                                            .unwrap_or_default(),
                                        service_done: m.service_done,
                                        error: None,
                                    });
                                    keep_open = false;
                                }
                                if danger_btn(&mut cols[2], i18n::delete_btn(lang), 0.0, p)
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

    fn draw_edit_milling_modal(&mut self, ctx: &egui::Context, p: &Palette) {
        let Some(mut dlg) = self.edit_milling.take() else {
            return;
        };
        let lang = self.lang();
        let mut keep_open = true;
        let mut pending_dd_action: Option<DropdownAction> = None;

        egui::Window::new(i18n::btn_edit_milling(lang))
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(Vec2::new(500.0, 500.0))
            .show(ctx, |ui| {
                txt(ui, i18n::btn_edit_milling(lang), 16.0, true, p.text_primary);
                txt(ui, i18n::desc_section_milling(lang), 11.5, false, p.text_secondary);
                ui.add_space(6.0);
                ui.columns(2, |cols| {
                    field_row(&mut cols[0], i18n::label_start_date(lang), &mut dlg.start_date, p);
                    field_row(&mut cols[1], i18n::label_end_date(lang), &mut dlg.end_date, p);
                });
                ui.add_space(4.0);
                txt(ui, i18n::field_paddy_variety(lang), 12.0, true, p.text_secondary);
                ui.add_space(2.0);
                let opts: Vec<(String, String)> = self
                    .varieties
                    .iter()
                    .map(|v| (v.clone(), v.clone()))
                    .collect();
                let sel_display = if dlg.variety.is_empty() {
                    "—"
                } else {
                    &dlg.variety
                };
                if let Some(action) = dropdown_field(
                    ui,
                    "edit_mill_variety_dd",
                    sel_display,
                    &dlg.variety,
                    i18n::option_clear_dropdown(lang),
                    i18n::label_add_new_item(lang),
                    self.is_editor,
                    &opts,
                    p,
                ) {
                    pending_dd_action = Some(action);
                }
                ui.add_space(6.0);
                ui.columns(2, |cols| {
                    field_row(
                        &mut cols[0],
                        i18n::field_paddy_taken_kg(lang),
                        &mut dlg.paddy_kg,
                        p,
                    );
                    field_row(
                        &mut cols[1],
                        i18n::field_paddy_taken_bags(lang),
                        &mut dlg.paddy_bags,
                        p,
                    );
                });
                if dlg.paddy_bags.trim().is_empty() {
                    if let Ok(kg) = dlg.paddy_kg.trim().parse::<f64>() {
                        if kg.is_finite() && kg > 0.0 {
                            let approx = formatters::format_approx_bags(kg);
                            txt(
                                ui,
                                &i18n::label_approx_bags(lang, &formatters::format_bags(approx)),
                                11.5,
                                false,
                                p.text_secondary,
                            );
                        }
                    }
                }
                ui.add_space(4.0);
                ui.columns(3, |cols| {
                    field_row(
                        &mut cols[0],
                        i18n::field_rice_produced_kg(lang),
                        &mut dlg.rice_kg,
                        p,
                    );
                    field_row(
                        &mut cols[1],
                        i18n::field_broken_produced_kg(lang),
                        &mut dlg.broken_kg,
                        p,
                    );
                    field_row(
                        &mut cols[2],
                        i18n::field_husk_produced_bags(lang),
                        &mut dlg.husk_bags,
                        p,
                    );
                });
                ui.add_space(4.0);
                ui.columns(2, |cols| {
                    field_row(
                        &mut cols[0],
                        i18n::label_meter_start(lang),
                        &mut dlg.meter_start,
                        p,
                    );
                    field_row(
                        &mut cols[1],
                        i18n::label_meter_end(lang),
                        &mut dlg.meter_end,
                        p,
                    );
                });
                if let (Ok(ms), Ok(me)) = (
                    dlg.meter_start.trim().parse::<f64>(),
                    dlg.meter_end.trim().parse::<f64>(),
                ) {
                    if ms.is_finite() && me.is_finite() && ms >= 0.0 && me >= 0.0 {
                        if me >= ms {
                            txt(
                                ui,
                                &format!(
                                    "{}: {}",
                                    i18n::summary_meter_units(lang),
                                    formatters::format_kwh(validation::round_kg(me - ms))
                                ),
                                12.0,
                                true,
                                p.accent_green,
                            );
                        } else {
                            txt(
                                ui,
                                i18n::err_meter_end_before_start(lang),
                                12.0,
                                false,
                                p.accent_crimson,
                            );
                        }
                    }
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.checkbox(&mut dlg.service_done, "");
                    txt(ui, i18n::field_service_done(lang), 13.0, false, p.text_primary);
                });
                txt(ui, i18n::desc_service_done(lang), 11.0, false, p.text_muted);

                if let Some(err) = &dlg.error {
                    ui.add_space(4.0);
                    txt(ui, err, 12.0, false, p.accent_crimson);
                }
                ui.add_space(10.0);
                ui.columns(2, |cols| {
                    if secondary_btn(&mut cols[0], i18n::cancel_btn(lang), 0.0, p).clicked() {
                        keep_open = false;
                    }
                    if primary_btn(&mut cols[1], i18n::btn_save_changes(lang), 0.0, p).clicked() {
                        let res = (|| -> Result<(), String> {
                            let start_date = validation::parse_optional_date(
                                &dlg.start_date,
                                i18n::label_start_date(lang),
                                lang,
                            )?;
                            let end_date = validation::parse_optional_date(
                                &dlg.end_date,
                                i18n::label_end_date(lang),
                                lang,
                            )?;
                            if let (Some(s), Some(e)) =
                                (start_date.as_deref(), end_date.as_deref())
                            {
                                if e < s {
                                    return Err(i18n::err_end_before_start(lang).to_string());
                                }
                            }
                            let variety = if dlg.variety.trim().is_empty() {
                                None
                            } else {
                                Some(dlg.variety.trim())
                            };
                            let p_kg = validation::parse_optional_non_negative_kg(
                                &dlg.paddy_kg,
                                i18n::field_paddy_taken_kg(lang),
                                lang,
                            )?;
                            let p_bags = validation::parse_optional_non_negative_bags(
                                &dlg.paddy_bags,
                                i18n::field_paddy_taken_bags(lang),
                                lang,
                            )?;
                            let r_kg = validation::parse_optional_non_negative_kg(
                                &dlg.rice_kg,
                                i18n::field_rice_produced_kg(lang),
                                lang,
                            )?;
                            let b_kg = validation::parse_optional_non_negative_kg(
                                &dlg.broken_kg,
                                i18n::field_broken_produced_kg(lang),
                                lang,
                            )?;
                            let h_bags = validation::parse_optional_non_negative_bags(
                                &dlg.husk_bags,
                                i18n::field_husk_produced_bags(lang),
                                lang,
                            )?;
                            let m_start = validation::parse_optional_meter_reading(
                                &dlg.meter_start,
                                i18n::label_meter_start(lang),
                                lang,
                            )?;
                            let m_end = validation::parse_optional_meter_reading(
                                &dlg.meter_end,
                                i18n::label_meter_end(lang),
                                lang,
                            )?;
                            if let (Some(s), Some(e)) = (m_start, m_end) {
                                if e < s {
                                    return Err(i18n::err_meter_end_before_start(lang).to_string());
                                }
                            }
                            self.db.update_milling(
                                dlg.id,
                                start_date.as_deref(),
                                end_date.as_deref(),
                                variety,
                                p_kg,
                                p_bags,
                                r_kg,
                                b_kg,
                                h_bags,
                                m_start,
                                m_end,
                                dlg.service_done,
                                lang,
                            )?;
                            Ok(())
                        })();
                        match res {
                            Ok(()) => {
                                keep_open = false;
                                self.after_mutation(i18n::toast_milling_updated(lang));
                            }
                            Err(e) => dlg.error = Some(e),
                        }
                    }
                });
            });

        if keep_open {
            self.edit_milling = Some(dlg);
            if let Some(action) = pending_dd_action {
                self.apply_dropdown_action(DropdownTarget::EditMillingVariety, action);
            }
        }
    }

    fn draw_dropdown_modal(&mut self, ctx: &egui::Context, p: &Palette) {
        let Some(mut dlg) = self.dropdown_modal.take() else {
            return;
        };
        let lang = self.lang();
        let is_edit = dlg.old_value.is_some();
        let title = if is_edit {
            i18n::dialog_edit_item_title(lang)
        } else {
            i18n::dialog_add_item_title(lang)
        };
        let mut keep_open = true;
        let mut commit_val: Option<String> = None;

        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(Vec2::new(360.0, 170.0))
            .show(ctx, |ui| {
                txt(ui, title, 15.5, true, p.text_primary);
                ui.add_space(8.0);
                field_row(ui, i18n::field_item_name(lang), &mut dlg.input, p);
                let enter_pressed = ui.input(|i| i.key_pressed(Key::Enter));
                if let Some(err) = &dlg.error {
                    ui.add_space(4.0);
                    txt(ui, err, 12.0, false, p.accent_crimson);
                }
                ui.add_space(10.0);
                ui.columns(2, |cols| {
                    if secondary_btn(&mut cols[0], i18n::cancel_btn(lang), 0.0, p).clicked() {
                        keep_open = false;
                    }
                    let btn_label = if is_edit {
                        i18n::btn_save_changes(lang)
                    } else {
                        i18n::btn_add_item(lang)
                    };
                    if primary_btn(&mut cols[1], btn_label, 0.0, p).clicked() || enter_pressed {
                        let cleaned = dlg.input.trim().to_string();
                        if cleaned.is_empty() {
                            dlg.error = Some(i18n::err_required(lang, i18n::field_item_name(lang)));
                        } else {
                            commit_val = Some(cleaned);
                            keep_open = false;
                        }
                    }
                });
            });

        if let Some(new_val) = commit_val {
            self.save_dropdown_modal_value(dlg.target, dlg.old_value.as_deref(), &new_val);
        } else if keep_open {
            self.dropdown_modal = Some(dlg);
        }
    }

    fn draw_notices_modal(&mut self, ctx: &egui::Context, p: &Palette) {
        if !self.show_notices_modal {
            return;
        }
        let lang = self.lang();
        let is_editor = self.is_editor;
        let mut keep_open = true;
        let mut to_toggle: Option<StoreNotice> = None;
        let mut to_edit: Option<StoreNotice> = None;
        let mut to_delete: Option<String> = None;
        let mut open_add = false;
        let filtered: Vec<StoreNotice> = self
            .notices
            .iter()
            .filter(|n| {
                if self.notices_show_open {
                    n.status == NoticeStatus::Open
                } else {
                    n.status == NoticeStatus::Fulfilled
                }
            })
            .cloned()
            .collect();
        let filtered_empty = filtered.is_empty();
        let scroll_h: f32 = match filtered.len() {
            0 => 84.0,
            1 => 130.0,
            2 => 248.0,
            _ => 300.0,
        };
        let modal_h = if filtered_empty {
            280.0
        } else {
            (204.0 + scroll_h).min(510.0)
        };

        // Subtle backdrop scrim behind the modal
        egui::Area::new(egui::Id::new("notices_modal_scrim"))
            .order(egui::Order::Middle)
            .fixed_pos(Pos2::ZERO)
            .show(ctx, |ui| {
                let rect = ctx.screen_rect();
                ui.painter()
                    .rect_filled(rect, Rounding::ZERO, Color32::from_black_alpha(105));
                ui.allocate_rect(rect, Sense::click());
            });

        egui::Window::new(i18n::notices_title(lang))
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(Vec2::new(560.0, modal_h))
            .frame(
                Frame::none()
                    .fill(p.card_bg)
                    .stroke(Stroke::new(1.2_f32, p.card_stroke))
                    .rounding(Rounding::same(14.0))
                    .inner_margin(Margin::same(20.0)),
            )
            .show(ctx, |ui| {
                let inner_w = ui.available_width();
                ui.horizontal(|ui| {
                    let post_w = if is_editor {
                        (sinhala_render::measure_text_width(
                            ui.ctx(),
                            i18n::notices_btn_post(lang),
                            14.0,
                            true,
                        ) + 32.0)
                            .max(132.0)
                    } else {
                        0.0
                    };
                    let title_w = (inner_w - post_w - 12.0).max(160.0);
                    let (t_rect, _) = ui.allocate_exact_size(Vec2::new(title_w, 40.0), Sense::hover());
                    sinhala_render::paint_text_left(
                        ui,
                        Pos2::new(t_rect.min.x, t_rect.center().y),
                        i18n::notices_title(lang),
                        17.5,
                        true,
                        p.text_primary,
                        title_w,
                    );
                    if is_editor {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if primary_btn(ui, i18n::notices_btn_post(lang), post_w, p).clicked() {
                                open_add = true;
                            }
                        });
                    }
                });
                ui.add_space(2.0);
                txt(ui, i18n::notices_desc(lang), 12.0, false, p.text_secondary);
                ui.add_space(12.0);

                let tab_gap = 8.0_f32;
                let tab_w = (inner_w - tab_gap) / 2.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = tab_gap;
                    if option_chip(
                        ui,
                        i18n::notices_tab_open(lang),
                        self.notices_show_open,
                        tab_w,
                        p,
                    )
                    .clicked()
                    {
                        self.notices_show_open = true;
                    }
                    if option_chip(
                        ui,
                        i18n::notices_tab_fulfilled(lang),
                        !self.notices_show_open,
                        tab_w,
                        p,
                    )
                    .clicked()
                    {
                        self.notices_show_open = false;
                    }
                });
                ui.add_space(12.0);

                if filtered.is_empty() {
                    let (er, _) = ui.allocate_exact_size(Vec2::new(inner_w, 84.0), Sense::hover());
                    ui.painter().rect(
                        er,
                        Rounding::same(10.0),
                        p.card_alt_bg,
                        Stroke::new(1.0_f32, p.card_stroke),
                    );
                    let empty_lbl = if self.notices_show_open {
                        i18n::notices_empty_open(lang)
                    } else {
                        i18n::notices_empty_fulfilled(lang)
                    };
                    sinhala_render::paint_text_centered(
                        ui,
                        er,
                        empty_lbl,
                        13.0,
                        false,
                        p.text_muted,
                    );
                } else {
                    egui::ScrollArea::vertical()
                        .id_salt("notices_modal_scroll")
                        .max_height(scroll_h)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            for n in &filtered {
                                let is_urgent = n.priority == NoticePriority::Urgent
                                    && n.status == NoticeStatus::Open;
                                let border = if is_urgent {
                                    p.accent_crimson.gamma_multiply(0.65)
                                } else {
                                    p.card_stroke
                                };
                                let frame_w = ui.available_width();
                                Frame::none()
                                    .fill(if is_urgent {
                                        p.accent_crimson.gamma_multiply(0.08)
                                    } else {
                                        p.card_alt_bg
                                    })
                                    .stroke(Stroke::new(1.0_f32, border))
                                    .rounding(Rounding::same(10.0))
                                    .inner_margin(Margin::same(12.0))
                                    .show(ui, |ui| {
                                        ui.set_width((frame_w - 26.0).max(160.0));
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 8.0;
                                            let badge_bg = if is_urgent {
                                                p.accent_crimson
                                            } else {
                                                p.pill_bg
                                            };
                                            let badge_fg = if is_urgent {
                                                Color32::WHITE
                                            } else {
                                                p.text_secondary
                                            };
                                            let badge_lbl = if n.status == NoticeStatus::Fulfilled {
                                                i18n::notices_tab_fulfilled(lang)
                                            } else if is_urgent {
                                                i18n::notices_priority_urgent(lang)
                                            } else {
                                                i18n::notices_priority_normal(lang)
                                            };
                                            let badge_w = (sinhala_render::measure_text_width(
                                                ui.ctx(),
                                                badge_lbl,
                                                10.5,
                                                true,
                                            ) + 18.0)
                                                .max(54.0);
                                            let (br, _) = ui.allocate_exact_size(
                                                Vec2::new(badge_w, 22.0),
                                                Sense::hover(),
                                            );
                                            ui.painter().rect_filled(br, Rounding::same(999.0), badge_bg);
                                            sinhala_render::paint_text_centered(
                                                ui,
                                                br,
                                                badge_lbl,
                                                10.5,
                                                true,
                                                badge_fg,
                                            );
                                            let tr_title = self.translator.display(lang, &n.title);
                                            txt(ui, &tr_title, 14.0, true, p.text_primary);
                                        });
                                        if let Some(note) = &n.note {
                                            if !note.trim().is_empty() {
                                                ui.add_space(4.0);
                                                let tr_note = self.translator.display(lang, note);
                                                txt(ui, &tr_note, 12.5, false, p.text_secondary);
                                            }
                                        }
                                        if n.status == NoticeStatus::Fulfilled {
                                            if let Some(ref rnote) = n.resolved_note {
                                                let trimmed = rnote.trim();
                                                if !trimmed.is_empty() {
                                                    ui.add_space(5.0);
                                                    let rn_w = ui.available_width();
                                                    let tr_rnote = self.translator.display(lang, trimmed);
                                                    Frame::none()
                                                        .fill(p.accent_green.gamma_multiply(0.11))
                                                        .stroke(Stroke::new(1.0_f32, p.accent_green.gamma_multiply(0.38)))
                                                        .rounding(Rounding::same(8.0))
                                                        .inner_margin(Margin::symmetric(9.0, 5.0))
                                                        .show(ui, |ui| {
                                                            ui.set_width((rn_w - 20.0).max(120.0));
                                                            let lbl = i18n::notices_label_fulfill_note(lang, &tr_rnote);
                                                            txt(ui, &lbl, 12.0, false, p.text_primary);
                                                        });
                                                }
                                            }
                                        }
                                        let ts = if n.status == NoticeStatus::Fulfilled {
                                            n.resolved_at.unwrap_or(n.updated_at)
                                        } else {
                                            n.updated_at
                                        };
                                        let date_s = chrono::DateTime::from_timestamp_millis(ts)
                                            .map(|d| {
                                                d.with_timezone(&Local)
                                                    .format("%Y-%m-%d %H:%M")
                                                    .to_string()
                                            })
                                            .unwrap_or_else(|| "—".to_string());
                                        let who = if n.status == NoticeStatus::Fulfilled {
                                            n.resolved_by
                                                .as_deref()
                                                .or(n.created_by.as_deref())
                                                .unwrap_or("")
                                        } else {
                                            n.created_by.as_deref().unwrap_or("")
                                        };
                                        let meta = if who.is_empty() {
                                            date_s
                                        } else {
                                            format!("{} · {}", date_s, who)
                                        };
                                        ui.add_space(5.0);
                                        txt(ui, &meta, 11.0, false, p.text_muted);

                                        if is_editor {
                                            ui.add_space(8.0);
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 6.0;
                                                let tgl_lbl = if n.status == NoticeStatus::Open {
                                                    i18n::notices_btn_mark_fulfilled(lang)
                                                } else {
                                                    i18n::notices_btn_reopen(lang)
                                                };
                                                if auto_pill_btn(ui, tgl_lbl, p).clicked() {
                                                    to_toggle = Some(n.clone());
                                                }
                                                if auto_pill_btn(ui, i18n::notices_btn_edit(lang), p)
                                                    .clicked()
                                                {
                                                    to_edit = Some(n.clone());
                                                }
                                                let del_w = (sinhala_render::measure_text_width(
                                                    ui.ctx(),
                                                    i18n::delete_btn(lang),
                                                    11.5,
                                                    true,
                                                ) + 26.0)
                                                    .max(68.0);
                                                if styled_btn(
                                                    ui,
                                                    i18n::delete_btn(lang),
                                                    del_w,
                                                    28.0,
                                                    14.0,
                                                    p.accent_crimson.gamma_multiply(0.14),
                                                    p.accent_crimson.gamma_multiply(0.24),
                                                    Stroke::NONE,
                                                    11.5,
                                                    true,
                                                    p.accent_crimson,
                                                )
                                                .clicked()
                                                {
                                                    to_delete = Some(n.id.clone());
                                                }
                                            });
                                        }
                                    });
                                ui.add_space(8.0);
                            }
                        });
                }

                ui.add_space(12.0);
                if secondary_btn(ui, i18n::close_label(lang), inner_w, p).clicked() {
                    keep_open = false;
                }
            });

        if open_add {
            self.edit_notice = Some(EditNoticeState {
                existing: None,
                title: String::new(),
                note: String::new(),
                priority: NoticePriority::Normal,
                error: None,
            });
        }
        if let Some(n) = to_edit {
            self.edit_notice = Some(EditNoticeState {
                title: n.title.clone(),
                note: n.note.clone().unwrap_or_default(),
                priority: n.priority,
                existing: Some(n),
                error: None,
            });
        }
        if let Some(n) = to_toggle {
            if n.status == NoticeStatus::Open {
                self.fulfill_notice = Some(FulfillNoticeState {
                    notice: n,
                    message: String::new(),
                    error: None,
                });
            } else {
                let now_ms = Local::now().timestamp_millis();
                let updated = StoreNotice {
                    status: NoticeStatus::Open,
                    updated_at: now_ms,
                    resolved_by: None,
                    resolved_at: None,
                    resolved_note: None,
                    ..n
                };
                self.upsert_notice_and_sync(updated);
            }
        }
        if let Some(id) = to_delete {
            self.delete_notice_and_sync(&id);
        }
        self.show_notices_modal = keep_open;
    }

    fn draw_edit_notice_modal(&mut self, ctx: &egui::Context, p: &Palette) {
        let Some(mut dlg) = self.edit_notice.take() else {
            return;
        };
        let lang = self.lang();
        let is_edit = dlg.existing.is_some();
        let title = if is_edit {
            i18n::notices_dialog_edit_title(lang)
        } else {
            i18n::notices_dialog_post_title(lang)
        };
        let mut keep_open = true;
        let mut commit: Option<StoreNotice> = None;

        egui::Area::new(egui::Id::new("edit_notice_scrim"))
            .order(egui::Order::Foreground)
            .fixed_pos(Pos2::ZERO)
            .show(ctx, |ui| {
                let rect = ctx.screen_rect();
                ui.painter()
                    .rect_filled(rect, Rounding::ZERO, Color32::from_black_alpha(115));
                ui.allocate_rect(rect, Sense::click());
            });

        egui::Window::new(title)
            .order(egui::Order::Tooltip)
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(Vec2::new(500.0, 400.0))
            .frame(
                Frame::none()
                    .fill(p.card_bg)
                    .stroke(Stroke::new(1.2_f32, p.card_stroke))
                    .rounding(Rounding::same(14.0))
                    .inner_margin(Margin::same(20.0)),
            )
            .show(ctx, |ui| {
                let inner_w = ui.available_width();
                txt(ui, title, 16.5, true, p.text_primary);
                ui.add_space(8.0);
                txt(ui, i18n::notices_presets_label(lang), 11.5, true, p.text_secondary);
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                    for preset in i18n::notices_presets(lang) {
                        if auto_pill_btn(ui, preset, p).clicked() {
                            dlg.title = preset.to_string();
                        }
                    }
                });
                ui.add_space(10.0);
                field_row(ui, i18n::notices_field_title(lang), &mut dlg.title, p);
                ui.add_space(6.0);
                field_row(ui, i18n::notices_field_note(lang), &mut dlg.note, p);
                ui.add_space(8.0);
                txt(ui, i18n::notices_field_priority(lang), 12.0, true, p.text_secondary);
                ui.add_space(4.0);
                let gap = 8.0_f32;
                let half_w = (inner_w - gap) / 2.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    if option_chip(
                        ui,
                        i18n::notices_priority_normal(lang),
                        dlg.priority == NoticePriority::Normal,
                        half_w,
                        p,
                    )
                    .clicked()
                    {
                        dlg.priority = NoticePriority::Normal;
                    }
                    if option_chip(
                        ui,
                        i18n::notices_priority_urgent(lang),
                        dlg.priority == NoticePriority::Urgent,
                        half_w,
                        p,
                    )
                    .clicked()
                    {
                        dlg.priority = NoticePriority::Urgent;
                    }
                });
                if let Some(err) = &dlg.error {
                    ui.add_space(4.0);
                    txt(ui, err, 12.0, false, p.accent_crimson);
                }
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    if secondary_btn(ui, i18n::cancel_btn(lang), half_w, p).clicked() {
                        keep_open = false;
                    }
                    let save_lbl = if is_edit {
                        i18n::btn_save_changes(lang)
                    } else {
                        i18n::notices_btn_post(lang)
                    };
                    if primary_btn(ui, save_lbl, half_w, p).clicked() {
                        let clean_title = dlg.title.trim().to_string();
                        if clean_title.is_empty() {
                            dlg.error = Some(i18n::notices_err_title_required(lang).to_string());
                        } else if clean_title.chars().count() > 120 {
                            dlg.error = Some(i18n::notices_err_title_len(lang).to_string());
                        } else {
                            let clean_note = {
                                let t = dlg.note.trim();
                                if t.is_empty() {
                                    None
                                } else {
                                    Some(t.chars().take(500).collect::<String>())
                                }
                            };
                            let now_ms = Local::now().timestamp_millis();
                            let built = if let Some(ref ex) = dlg.existing {
                                StoreNotice {
                                    title: clean_title,
                                    note: clean_note,
                                    priority: dlg.priority,
                                    updated_at: now_ms,
                                    ..ex.clone()
                                }
                            } else {
                                let seq = now_ms as u64 ^ (self.notices.len() as u64).wrapping_mul(31);
                                StoreNotice {
                                    id: format!("n_{}_{:x}", now_ms, seq & 0xffff),
                                    title: clean_title,
                                    note: clean_note,
                                    priority: dlg.priority,
                                    status: NoticeStatus::Open,
                                    created_by: self.editor_email.clone(),
                                    created_at: now_ms,
                                    updated_at: now_ms,
                                    resolved_by: None,
                                    resolved_at: None,
                                    resolved_note: None,
                                }
                            };
                            commit = Some(built);
                            keep_open = false;
                        }
                    }
                });
            });

        if let Some(n) = commit {
            self.upsert_notice_and_sync(n);
            self.set_toast(
                if is_edit {
                    i18n::notices_toast_updated(lang)
                } else {
                    i18n::notices_toast_posted(lang)
                },
                false,
            );
        } else if keep_open {
            self.edit_notice = Some(dlg);
        }
    }

    fn draw_fulfill_notice_modal(&mut self, ctx: &egui::Context, p: &Palette) {
        let Some(mut dlg) = self.fulfill_notice.take() else {
            return;
        };
        let lang = self.lang();
        let mut keep_open = true;
        let mut commit: Option<StoreNotice> = None;

        egui::Area::new(egui::Id::new("fulfill_notice_scrim"))
            .order(egui::Order::Foreground)
            .fixed_pos(Pos2::ZERO)
            .show(ctx, |ui| {
                let rect = ctx.screen_rect();
                ui.painter()
                    .rect_filled(rect, Rounding::ZERO, Color32::from_black_alpha(115));
                ui.allocate_rect(rect, Sense::click());
            });

        egui::Window::new(i18n::notices_dialog_fulfill_title(lang))
            .order(egui::Order::Tooltip)
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(Vec2::new(460.0, 286.0))
            .frame(
                Frame::none()
                    .fill(p.card_bg)
                    .stroke(Stroke::new(1.2_f32, p.card_stroke))
                    .rounding(Rounding::same(14.0))
                    .inner_margin(Margin::same(20.0)),
            )
            .show(ctx, |ui| {
                let inner_w = ui.available_width();
                txt(ui, i18n::notices_dialog_fulfill_title(lang), 16.5, true, p.text_primary);
                ui.add_space(6.0);
                let tr_ntitle = self.translator.display(lang, &dlg.notice.title);
                txt(ui, &tr_ntitle, 13.5, true, p.text_secondary);
                ui.add_space(12.0);
                txt(ui, i18n::notices_field_fulfill_note(lang), 12.0, true, p.text_secondary);
                ui.add_space(4.0);
                ui.add(
                    egui::TextEdit::multiline(&mut dlg.message)
                        .desired_rows(3)
                        .desired_width(f32::INFINITY)
                        .hint_text(i18n::notices_hint_fulfill_note(lang)),
                );
                if let Some(ref err) = dlg.error {
                    ui.add_space(6.0);
                    txt(ui, err, 12.0, false, p.accent_crimson);
                }
                ui.add_space(14.0);
                let gap = 8.0_f32;
                let half_w = (inner_w - gap) / 2.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    if secondary_btn(ui, i18n::cancel_btn(lang), half_w, p).clicked() {
                        keep_open = false;
                    }
                    if primary_btn(ui, i18n::notices_btn_mark_fulfilled(lang), half_w, p).clicked() {
                        let trimmed = dlg.message.trim();
                        if trimmed.chars().count() > 500 {
                            dlg.error = Some(i18n::notices_err_fulfill_note_len(lang).to_string());
                        } else {
                            let now_ms = Local::now().timestamp_millis();
                            let resolved_note = if trimmed.is_empty() {
                                None
                            } else {
                                Some(trimmed.to_string())
                            };
                            commit = Some(StoreNotice {
                                status: NoticeStatus::Fulfilled,
                                updated_at: now_ms,
                                resolved_by: self.editor_email.clone(),
                                resolved_at: Some(now_ms),
                                resolved_note,
                                ..dlg.notice.clone()
                            });
                            keep_open = false;
                        }
                    }
                });
            });

        if let Some(n) = commit {
            self.upsert_notice_and_sync(n);
            self.set_toast(i18n::notices_toast_fulfilled(lang), false);
        } else if keep_open {
            self.fulfill_notice = Some(dlg);
        }
    }

    fn draw_daily_updates(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let lang = self.lang();
        let date_str = self.daily_date.trim().to_string();

        // Date header card
        card_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                if auto_colored_btn(
                    ui,
                    "‹",
                    p.pill_bg,
                    p.card_alt_bg,
                    Stroke::new(1.0_f32, p.card_stroke),
                    16.0,
                    true,
                    p.text_primary,
                )
                .clicked()
                {
                    if let Ok(d) = chrono::NaiveDate::parse_from_str(&date_str, "%Y-%m-%d") {
                        self.daily_date = (d - chrono::Duration::days(1)).format("%Y-%m-%d").to_string();
                    }
                }
                ui.add_space(6.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.daily_date)
                        .desired_width(120.0)
                        .hint_text("yyyy-MM-dd"),
                );
                ui.add_space(6.0);
                if auto_colored_btn(
                    ui,
                    i18n::daily_btn_today(lang),
                    p.pill_bg,
                    p.card_alt_bg,
                    Stroke::new(1.0_f32, p.card_stroke),
                    12.5,
                    true,
                    p.text_primary,
                )
                .clicked()
                {
                    self.daily_date = formatters::today_iso();
                }
                ui.add_space(6.0);
                if auto_colored_btn(
                    ui,
                    "›",
                    p.pill_bg,
                    p.card_alt_bg,
                    Stroke::new(1.0_f32, p.card_stroke),
                    16.0,
                    true,
                    p.text_primary,
                )
                .clicked()
                {
                    if let Ok(d) = chrono::NaiveDate::parse_from_str(&date_str, "%Y-%m-%d") {
                        self.daily_date = (d + chrono::Duration::days(1)).format("%Y-%m-%d").to_string();
                    }
                }
            });
        });

        let active_date = self.daily_date.trim().to_string();
        let deltas = self
            .db
            .get_daily_net_deltas(&active_date)
            .unwrap_or_default();
        let fmt_skg = |v: f64| -> String {
            if v.abs() < validation::EPSILON {
                "0 kg".to_string()
            } else {
                formatters::format_signed_kg_unit(v)
            }
        };
        let fmt_sb = |v: i64| -> String {
            if v == 0 {
                "0".to_string()
            } else {
                formatters::format_signed_bags(v)
            }
        };

        ui.add_space(10.0);
        ui.columns(4, |cols| {
            let cards = [
                (i18n::commodity_label(lang, Commodity::Paddy), fmt_skg(deltas.paddy_kg), p.accent_gold),
                (i18n::commodity_label(lang, Commodity::Rice), fmt_skg(deltas.rice_kg), p.accent_blue),
                (i18n::commodity_label(lang, Commodity::Broken), fmt_skg(deltas.broken_kg), p.accent_orange),
                (i18n::commodity_label(lang, Commodity::Husk), fmt_sb(deltas.husk_bags), p.accent_amber),
            ];
            for (idx, (lbl, val, col)) in cards.into_iter().enumerate() {
                Frame::none()
                    .fill(p.card_bg)
                    .stroke(Stroke::new(1.0_f32, col.gamma_multiply(0.45)))
                    .rounding(Rounding::same(10.0))
                    .inner_margin(Margin::symmetric(12.0, 9.0))
                    .show(&mut cols[idx], |ui| {
                        ui.set_width(ui.available_width());
                        txt(ui, lbl, 11.5, true, col);
                        ui.add_space(2.0);
                        txt(ui, &val, 15.0, true, p.text_primary);
                    });
            }
        });

        ui.add_space(12.0);

        let show_editor = self.is_editor;
        if show_editor {
            ui.columns(2, |cols| {
                self.draw_daily_editor_card(&mut cols[0], p, lang, &active_date);
                self.draw_daily_activity_card(&mut cols[1], p, lang, &active_date);
            });
        } else {
            self.draw_daily_activity_card(ui, p, lang, &active_date);
        }
    }

    fn parse_daily_draft(&self, lang: Lang) -> Result<crate::models::DailyUpdateItem, String> {
        let kg_raw = if self.daily_commodity != Commodity::Husk {
            self.daily_kg.trim()
        } else {
            ""
        };
        let bags_raw = if matches!(self.daily_commodity, Commodity::Paddy | Commodity::Husk)
            || (self.daily_commodity == Commodity::Rice && self.daily_is_add)
        {
            self.daily_bags.trim()
        } else {
            ""
        };
        let weight_kg = if kg_raw.is_empty() {
            None
        } else {
            let v: f64 = kg_raw
                .parse()
                .map_err(|_| i18n::daily_err_invalid_number(lang).to_string())?;
            if !v.is_finite() || v < 0.0 || v > validation::MAX_KG {
                return Err(i18n::daily_err_invalid_number(lang).to_string());
            }
            Some(validation::round_kg(v))
        };
        let bags = if bags_raw.is_empty() {
            None
        } else {
            let v: i64 = bags_raw
                .parse()
                .map_err(|_| i18n::daily_err_invalid_number(lang).to_string())?;
            if v < 0 || v > validation::MAX_BAGS {
                return Err(i18n::daily_err_invalid_number(lang).to_string());
            }
            Some(v)
        };
        let variety = if matches!(self.daily_commodity, Commodity::Paddy | Commodity::Rice) {
            validation::parse_optional_text(&self.daily_variety, 120)
        } else {
            None
        };
        let destination = if !self.daily_is_add {
            let d = i18n::canonical_destination(&self.daily_dest);
            if d.is_empty() { None } else { Some(d) }
        } else {
            None
        };
        let note = validation::parse_optional_text(&self.daily_note, 300);
        Ok(crate::models::DailyUpdateItem {
            commodity: self.daily_commodity,
            is_add: self.daily_is_add,
            weight_kg,
            bags,
            variety,
            destination,
            note,
        })
    }

    fn clear_daily_draft(&mut self) {
        self.daily_kg.clear();
        self.daily_bags.clear();
        self.daily_variety.clear();
        self.daily_dest.clear();
        self.daily_note.clear();
    }

    fn commit_daily_items(&mut self, date: &str, items: &[crate::models::DailyUpdateItem], lang: Lang) {
        match self.db.add_daily_updates(Some(date), items) {
            Ok(_) => {
                self.daily_queue.clear();
                self.clear_daily_draft();
                self.after_mutation(i18n::daily_toast_saved(lang).to_string());
            }
            Err(e) => self.set_toast(e, true),
        }
    }

    fn draw_daily_editor_card(&mut self, ui: &mut egui::Ui, p: &Palette, lang: Lang, active_date: &str) {
        let mut commit_now: Option<Vec<crate::models::DailyUpdateItem>> = None;
        let mut remove_idx: Option<usize> = None;

        card_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            txt(ui, i18n::daily_form_title(lang), 15.5, true, p.text_primary);
            ui.add_space(2.0);
            txt(ui, i18n::desc_section_daily(lang), 12.0, false, p.text_secondary);
            ui.add_space(10.0);

            let inner_w = ui.available_width();
            let gap = 6.0_f32;
            let cw = ((inner_w - gap * 3.0) / 4.0).max(58.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for comm in [Commodity::Paddy, Commodity::Rice, Commodity::Broken, Commodity::Husk] {
                    if option_chip(ui, i18n::commodity_label(lang, comm), self.daily_commodity == comm, cw, p).clicked() {
                        self.daily_commodity = comm;
                    }
                }
            });

            ui.add_space(8.0);
            let aw = ((inner_w - gap) / 2.0).max(90.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                let add_bg = if self.daily_is_add { p.accent_green } else { p.pill_bg };
                let add_fg = if self.daily_is_add { Color32::WHITE } else { p.text_primary };
                if styled_btn(
                    ui,
                    i18n::daily_action_add(lang),
                    aw,
                    36.0,
                    10.0,
                    add_bg,
                    add_bg.gamma_multiply(0.88),
                    Stroke::new(1.0_f32, if self.daily_is_add { p.accent_green } else { p.card_stroke }),
                    12.5,
                    true,
                    add_fg,
                )
                .clicked()
                {
                    self.daily_is_add = true;
                }
                let rem_bg = if !self.daily_is_add { p.accent_crimson } else { p.pill_bg };
                let rem_fg = if !self.daily_is_add { Color32::WHITE } else { p.text_primary };
                if styled_btn(
                    ui,
                    i18n::daily_action_remove(lang),
                    aw,
                    36.0,
                    10.0,
                    rem_bg,
                    rem_bg.gamma_multiply(0.88),
                    Stroke::new(1.0_f32, if !self.daily_is_add { p.accent_crimson } else { p.card_stroke }),
                    12.5,
                    true,
                    rem_fg,
                )
                .clicked()
                {
                    self.daily_is_add = false;
                }
            });

            ui.add_space(8.0);
            let show_kg = self.daily_commodity != Commodity::Husk;
            let show_bags = matches!(self.daily_commodity, Commodity::Paddy | Commodity::Husk)
                || (self.daily_commodity == Commodity::Rice && self.daily_is_add);
            if show_kg && show_bags {
                ui.columns(2, |c| {
                    field_row(&mut c[0], i18n::field_weight_kg(lang), &mut self.daily_kg, p);
                    field_row(&mut c[1], i18n::field_bags(lang), &mut self.daily_bags, p);
                });
            } else if show_kg {
                field_row(ui, i18n::field_weight_kg(lang), &mut self.daily_kg, p);
            } else if show_bags {
                field_row(ui, i18n::field_bags(lang), &mut self.daily_bags, p);
            }

            if matches!(self.daily_commodity, Commodity::Paddy | Commodity::Rice) {
                ui.add_space(6.0);
                let v_lbl = if self.daily_commodity == Commodity::Rice {
                    i18n::label_rice_variety(lang)
                } else {
                    i18n::field_paddy_variety(lang)
                };
                field_row(ui, v_lbl, &mut self.daily_variety, p);
            }
            if !self.daily_is_add {
                ui.add_space(6.0);
                field_row(ui, i18n::field_destination(lang), &mut self.daily_dest, p);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                    for opt in ["Aramaya", "Kitchen"] {
                        let lbl = i18n::display_destination(lang, opt);
                        if auto_pill_btn(ui, &lbl, p).clicked() {
                            self.daily_dest = opt.to_string();
                        }
                    }
                });
            }

            ui.add_space(8.0);
            txt(ui, i18n::daily_label_note(lang), 12.0, true, p.text_secondary);
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                for preset in i18n::daily_presets(lang) {
                    if auto_pill_btn(ui, preset, p).clicked() {
                        self.daily_note = preset.to_string();
                    }
                }
            });
            ui.add_space(4.0);
            ui.add(egui::TextEdit::singleline(&mut self.daily_note).desired_width(f32::INFINITY));

            if !self.daily_queue.is_empty() {
                ui.add_space(10.0);
                txt(ui, i18n::daily_queue_title(lang), 12.0, true, p.accent_gold);
                ui.add_space(4.0);
                for (idx, it) in self.daily_queue.iter().enumerate() {
                    let sign = if it.is_add { "+" } else { "−" };
                    let mut parts: Vec<String> = Vec::new();
                    if let Some(kg) = it.weight_kg {
                        parts.push(formatters::format_kg_unit(kg));
                    }
                    if let Some(b) = it.bags {
                        parts.push(i18n::bags_fmt(lang, &formatters::format_bags(b)));
                    }
                    let qty = if parts.is_empty() {
                        i18n::label_not_counted(lang).to_string()
                    } else {
                        parts.join(", ")
                    };
                    let col = if it.is_add { p.accent_green } else { p.accent_crimson };
                    Frame::none()
                        .fill(col.gamma_multiply(0.10))
                        .rounding(Rounding::same(8.0))
                        .inner_margin(Margin::symmetric(8.0, 5.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                txt(
                                    ui,
                                    &format!("{} {} · {}", sign, i18n::commodity_label(lang, it.commodity), qty),
                                    12.0,
                                    true,
                                    p.text_primary,
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if auto_colored_btn(
                                        ui,
                                        "×",
                                        p.accent_crimson.gamma_multiply(0.15),
                                        p.accent_crimson.gamma_multiply(0.28),
                                        Stroke::NONE,
                                        12.0,
                                        true,
                                        p.accent_crimson,
                                    )
                                    .clicked()
                                    {
                                        remove_idx = Some(idx);
                                    }
                                });
                            });
                        });
                    ui.add_space(3.0);
                }
            }

            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if secondary_btn(ui, i18n::daily_btn_add_another(lang), aw, p).clicked() {
                    match self.parse_daily_draft(lang) {
                        Ok(item) => {
                            self.daily_queue.push(item);
                            self.clear_daily_draft();
                            self.set_toast(i18n::daily_toast_queued(lang), false);
                        }
                        Err(e) => self.set_toast(e, true),
                    }
                }
                if primary_btn(ui, i18n::daily_btn_save(lang), aw, p).clicked() {
                    let mut to_save = self.daily_queue.clone();
                    let draft_any = !self.daily_kg.trim().is_empty()
                        || !self.daily_bags.trim().is_empty()
                        || !self.daily_variety.trim().is_empty()
                        || !self.daily_dest.trim().is_empty()
                        || !self.daily_note.trim().is_empty();
                    if draft_any || to_save.is_empty() {
                        match self.parse_daily_draft(lang) {
                            Ok(item) => to_save.push(item),
                            Err(e) => {
                                self.set_toast(e, true);
                                return;
                            }
                        }
                    }
                    let warnings = self
                        .db
                        .check_daily_updates_shortfall(&to_save, lang)
                        .unwrap_or_default();
                    if !warnings.is_empty() {
                        self.daily_pending_save = Some((to_save, warnings));
                    } else {
                        commit_now = Some(to_save);
                    }
                }
            });
        });

        if let Some(i) = remove_idx {
            self.daily_queue.remove(i);
        }
        if let Some(items) = commit_now {
            self.commit_daily_items(active_date, &items, lang);
        }
    }

    fn draw_daily_activity_card(&mut self, ui: &mut egui::Ui, p: &Palette, lang: Lang, active_date: &str) {
        let items = self.db.get_daily_activity(active_date).unwrap_or_default();
        card_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            txt(ui, i18n::daily_activity_title(lang), 15.5, true, p.text_primary);
            ui.add_space(8.0);
            if items.is_empty() {
                ui.add_space(16.0);
                ui.vertical_centered(|ui| {
                    txt(ui, i18n::daily_empty_day(lang), 13.0, false, p.text_muted);
                });
                ui.add_space(16.0);
            } else {
                for item in &items {
                    self.draw_history_row(ui, item, p);
                    ui.add_space(6.0);
                }
            }
        });
    }

    fn draw_daily_shortfall_modal(&mut self, ctx: &egui::Context, p: &Palette) {
        let Some((items, warnings)) = self.daily_pending_save.take() else {
            return;
        };
        let lang = self.lang();
        let mut keep = true;
        let mut proceed = false;

        egui::Area::new(egui::Id::new("daily_shortfall_scrim"))
            .order(egui::Order::Foreground)
            .fixed_pos(Pos2::ZERO)
            .show(ctx, |ui| {
                let rect = ctx.screen_rect();
                ui.painter().rect_filled(rect, Rounding::ZERO, Color32::from_black_alpha(120));
                ui.allocate_rect(rect, Sense::click());
            });

        egui::Window::new(i18n::daily_warn_short_title(lang))
            .order(egui::Order::Tooltip)
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(Vec2::new(430.0, 220.0))
            .frame(
                Frame::none()
                    .fill(p.card_bg)
                    .stroke(Stroke::new(1.2_f32, p.accent_orange))
                    .rounding(Rounding::same(14.0))
                    .inner_margin(Margin::same(20.0)),
            )
            .show(ctx, |ui| {
                let w = ui.available_width();
                txt(ui, i18n::daily_warn_short_title(lang), 16.0, true, p.accent_orange);
                ui.add_space(8.0);
                let msg = i18n::daily_warn_short_msg(lang, &format!("• {}", warnings.join("\n• ")));
                txt(ui, &msg, 12.5, false, p.text_primary);
                ui.add_space(16.0);
                let hw = (w - 8.0) / 2.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if secondary_btn(ui, i18n::cancel_btn(lang), hw, p).clicked() {
                        keep = false;
                    }
                    if primary_btn(ui, i18n::daily_btn_save_anyway(lang), hw, p).clicked() {
                        proceed = true;
                        keep = false;
                    }
                });
            });

        if proceed {
            let d = self.daily_date.trim().to_string();
            self.commit_daily_items(&d, &items, lang);
        } else if keep {
            self.daily_pending_save = Some((items, warnings));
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
        HistoryItem::Milling { milling, .. } => {
            milling.date.as_deref().unwrap_or("").to_lowercase().contains(q)
                || milling.end_date.as_deref().unwrap_or("").to_lowercase().contains(q)
                || milling.variety.as_deref().unwrap_or("").to_lowercase().contains(q)
        }
        HistoryItem::Ledger(e) => {
            e.date.as_deref().unwrap_or("").to_lowercase().contains(q)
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
    card_frame(p)
        .inner_margin(Margin::symmetric(14.0, 10.0))
        .show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.set_min_height(96.0);

        let (strip, _) = ui.allocate_exact_size(Vec2::new(30.0, 3.0), Sense::hover());
        ui.painter().rect_filled(strip, Rounding::same(2.0), accent);
        ui.add_space(3.0);

        ui.horizontal(|ui| {
            let total_w = ui.available_width();
            if !correct_label.is_empty() {
                let btn_w = (sinhala_render::measure_text_width(ui.ctx(), correct_label, 11.5, true) + 22.0).max(32.0);
                let title_w = (total_w - btn_w - 8.0).max(56.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(title_w, 0.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        txt(ui, title, 13.5, true, accent);
                    },
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if small_pill_btn(ui, correct_label, p).clicked() {
                        correct_clicked = true;
                    }
                });
            } else {
                txt(ui, title, 13.5, true, accent);
            }
        });
        ui.add_space(4.0);
        txt(ui, value, 21.0, true, p.text_primary);
        txt(ui, subtitle, 11.5, false, p.text_secondary);
        if !action_label.is_empty() {
            ui.add_space(3.0);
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
            txt(ui, label, 11.5, false, p.text_muted);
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
    let w = (sinhala_render::measure_text_width(ui.ctx(), text, 12.5, true) + 30.0).max(112.0);
    styled_btn(
        ui,
        text,
        w,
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
            let w = (sinhala_render::measure_text_width(ui.ctx(), item, 11.5, false) + 26.0).max(52.0);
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
        let val_w = (sinhala_render::measure_text_width(ui.ctx(), val, 13.5, true) + 12.0)
            .clamp(72.0, (w * 0.48).max(96.0));
        let key_w = (w - val_w - 10.0).max(100.0);
        ui.allocate_ui_with_layout(
            Vec2::new(key_w, 0.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                txt(ui, key, 13.0, false, p.text_muted);
            },
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            txt(ui, val, 13.5, true, p.text_primary);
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

#[allow(clippy::too_many_arguments)]
fn auto_colored_btn(
    ui: &mut egui::Ui,
    text: &str,
    fill: Color32,
    hover_fill: Color32,
    stroke: Stroke,
    font_size: f32,
    bold: bool,
    fg: Color32,
) -> egui::Response {
    let text_w = sinhala_render::measure_text_width(ui.ctx(), text, font_size, bold);
    let max_w = ui.available_width().max(360.0);
    let w = (text_w + 32.0).clamp(68.0, max_w);
    styled_btn(
        ui,
        text,
        w,
        30.0,
        15.0,
        fill,
        hover_fill,
        stroke,
        font_size,
        bold,
        fg,
    )
}

fn auto_pill_btn(ui: &mut egui::Ui, text: &str, p: &Palette) -> egui::Response {
    let text_w = sinhala_render::measure_text_width(ui.ctx(), text, 11.5, true);
    let max_w = ui.available_width().max(340.0);
    let w = (text_w + 28.0).clamp(64.0, max_w);
    styled_btn(
        ui,
        text,
        w,
        28.0,
        14.0,
        p.pill_bg,
        p.card_alt_bg,
        Stroke::new(1.0_f32, p.card_stroke),
        11.5,
        true,
        p.text_primary,
    )
}

fn small_pill_btn(ui: &mut egui::Ui, text: &str, p: &Palette) -> egui::Response {
    let text_w = sinhala_render::measure_text_width(ui.ctx(), text, 11.5, true);
    let w = (text_w + 22.0).max(32.0);
    styled_btn(
        ui,
        text,
        w,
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

#[allow(clippy::too_many_arguments)]
fn dropdown_field(
    ui: &mut egui::Ui,
    id_salt: &str,
    selected_display: &str,
    selected_value: &str,
    clear_label: &str,
    add_label: &str,
    is_editor: bool,
    options: &[(String, String)],
    p: &Palette,
) -> Option<DropdownAction> {
    let popup_id = ui.make_persistent_id(id_salt);
    let width = ui.available_width().max(80.0);
    let height = 32.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    if resp.clicked() {
        ui.memory_mut(|mem| mem.toggle_popup(popup_id));
    }
    let is_open = ui.memory(|mem| mem.is_popup_open(popup_id));
    let stroke = if is_open || resp.hovered() {
        Stroke::new(1.2_f32, p.accent_gold)
    } else {
        Stroke::new(1.0_f32, p.card_stroke)
    };
    ui.painter()
        .rect(rect, Rounding::same(8.0), p.input_bg, stroke);

    sinhala_render::paint_text_left(
        ui,
        Pos2::new(rect.min.x + 10.0, rect.center().y),
        selected_display,
        13.0,
        false,
        p.text_primary,
        (width - 36.0).max(40.0),
    );

    // Draw small dropdown chevron on the right
    let cx = rect.max.x - 14.0;
    let cy = rect.center().y;
    let tri = vec![
        Pos2::new(cx - 4.5, cy - 2.0),
        Pos2::new(cx + 4.5, cy - 2.0),
        Pos2::new(cx, cy + 3.0),
    ];
    ui.painter().add(PathShape::convex_polygon(
        tri,
        p.text_secondary,
        Stroke::NONE,
    ));

    let mut action: Option<DropdownAction> = None;
    let mut close_popup = false;
    let popup_w = if is_editor { width.max(220.0) } else { width.max(150.0) };

    egui::popup_below_widget(
        ui,
        popup_id,
        &resp,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            ui.set_min_width(popup_w);
            Frame::none()
                .fill(p.card_bg)
                .stroke(Stroke::new(1.0_f32, p.card_stroke))
                .rounding(Rounding::same(8.0))
                .inner_margin(Margin::same(4.0))
                .show(ui, |ui| {
                    let row_w = (popup_w - 8.0).max(140.0);
                    // Clear / optional row
                    let (cr, crs) = ui.allocate_exact_size(Vec2::new(row_w, 28.0), Sense::click());
                    let cbg = if selected_value.is_empty() {
                        p.pill_bg
                    } else if crs.hovered() {
                        p.card_alt_bg
                    } else {
                        Color32::TRANSPARENT
                    };
                    ui.painter().rect_filled(cr, Rounding::same(6.0), cbg);
                    sinhala_render::paint_text_left(
                        ui,
                        Pos2::new(cr.min.x + 8.0, cr.center().y),
                        clear_label,
                        13.0,
                        selected_value.is_empty(),
                        p.text_secondary,
                        (row_w - 16.0).max(40.0),
                    );
                    if crs.clicked() {
                        action = Some(DropdownAction::Select(String::new()));
                        close_popup = true;
                    }

                    egui::ScrollArea::vertical()
                        .id_salt(format!("{}_scroll", id_salt))
                        .max_height(220.0)
                        .show(ui, |ui| {
                            for (val, label) in options {
                                let active = selected_value.eq_ignore_ascii_case(val);
                                let (r, _) =
                                    ui.allocate_exact_size(Vec2::new(row_w, 28.0), Sense::hover());
                                let icon_area_w = if is_editor { 52.0 } else { 0.0 };
                                let label_rect = Rect::from_min_max(
                                    r.min,
                                    Pos2::new(r.max.x - icon_area_w, r.max.y),
                                );
                                let lrs = ui.interact(
                                    label_rect,
                                    ui.make_persistent_id((id_salt, "opt", val)),
                                    Sense::click(),
                                );
                                let bg = if active {
                                    p.pill_bg
                                } else if lrs.hovered() {
                                    p.card_alt_bg
                                } else {
                                    Color32::TRANSPARENT
                                };
                                ui.painter().rect_filled(r, Rounding::same(6.0), bg);
                                sinhala_render::paint_text_left(
                                    ui,
                                    Pos2::new(label_rect.min.x + 8.0, label_rect.center().y),
                                    label,
                                    13.0,
                                    active,
                                    p.text_primary,
                                    (label_rect.width() - 12.0).max(40.0),
                                );
                                if lrs.clicked() {
                                    action = Some(DropdownAction::Select(val.clone()));
                                    close_popup = true;
                                }

                                if is_editor {
                                    // Crisp vector Edit (pencil) button
                                    let edit_rect = Rect::from_center_size(
                                        Pos2::new(r.max.x - 38.0, r.center().y),
                                        Vec2::new(22.0, 22.0),
                                    );
                                    let ers = ui.interact(
                                        edit_rect,
                                        ui.make_persistent_id((id_salt, "edit", val)),
                                        Sense::click(),
                                    );
                                    if ers.hovered() {
                                        ui.painter().rect_filled(
                                            edit_rect,
                                            Rounding::same(4.0),
                                            p.accent_gold.gamma_multiply(0.22),
                                        );
                                    }
                                    let ec = edit_rect.center();
                                    let pen_col = if ers.hovered() {
                                        p.accent_gold
                                    } else {
                                        p.text_secondary
                                    };
                                    let ps = Stroke::new(1.5_f32, pen_col);
                                    ui.painter().line_segment(
                                        [Pos2::new(ec.x - 4.0, ec.y + 4.0), Pos2::new(ec.x + 3.5, ec.y - 3.5)],
                                        ps,
                                    );
                                    ui.painter().line_segment(
                                        [Pos2::new(ec.x - 4.5, ec.y + 4.5), Pos2::new(ec.x - 2.0, ec.y + 4.0)],
                                        ps,
                                    );
                                    ui.painter().line_segment(
                                        [Pos2::new(ec.x - 4.5, ec.y + 4.5), Pos2::new(ec.x - 4.0, ec.y + 2.0)],
                                        ps,
                                    );
                                    ui.painter().line_segment(
                                        [Pos2::new(ec.x + 2.0, ec.y - 5.0), Pos2::new(ec.x + 5.0, ec.y - 2.0)],
                                        ps,
                                    );
                                    if ers.clicked() {
                                        action = Some(DropdownAction::Edit(val.clone()));
                                        close_popup = true;
                                    }

                                    // Crisp vector Remove (X) button
                                    let del_rect = Rect::from_center_size(
                                        Pos2::new(r.max.x - 14.0, r.center().y),
                                        Vec2::new(22.0, 22.0),
                                    );
                                    let drs = ui.interact(
                                        del_rect,
                                        ui.make_persistent_id((id_salt, "del", val)),
                                        Sense::click(),
                                    );
                                    if drs.hovered() {
                                        ui.painter().rect_filled(
                                            del_rect,
                                            Rounding::same(4.0),
                                            p.accent_crimson.gamma_multiply(0.20),
                                        );
                                    }
                                    let dc = del_rect.center();
                                    let ds = Stroke::new(
                                        1.6_f32,
                                        if drs.hovered() {
                                            p.accent_crimson
                                        } else {
                                            p.text_muted
                                        },
                                    );
                                    ui.painter().line_segment(
                                        [Pos2::new(dc.x - 3.8, dc.y - 3.8), Pos2::new(dc.x + 3.8, dc.y + 3.8)],
                                        ds,
                                    );
                                    ui.painter().line_segment(
                                        [Pos2::new(dc.x + 3.8, dc.y - 3.8), Pos2::new(dc.x - 3.8, dc.y + 3.8)],
                                        ds,
                                    );
                                    if drs.clicked() {
                                        action = Some(DropdownAction::Remove(val.clone()));
                                    }
                                }
                            }
                        });

                    if is_editor {
                        ui.add_space(2.0);
                        ui.separator();
                        let (ar, ars) =
                            ui.allocate_exact_size(Vec2::new(row_w, 28.0), Sense::click());
                        let abg = if ars.hovered() {
                            p.accent_gold.gamma_multiply(0.16)
                        } else {
                            Color32::TRANSPARENT
                        };
                        ui.painter().rect_filled(ar, Rounding::same(6.0), abg);
                        sinhala_render::paint_text_left(
                            ui,
                            Pos2::new(ar.min.x + 8.0, ar.center().y),
                            add_label,
                            13.0,
                            true,
                            p.accent_gold,
                            (row_w - 16.0).max(40.0),
                        );
                        if ars.clicked() {
                            action = Some(DropdownAction::Add);
                            close_popup = true;
                        }
                    }
                });
        },
    );

    if close_popup {
        ui.memory_mut(|mem| mem.close_popup());
    }
    action
}

#[allow(dead_code)]
fn txt_trunc(ui: &mut egui::Ui, text: &str, size: f32, bold: bool, color: Color32) {
    sinhala_render::show_label(ui, text, size, bold, color);
}

fn text_link_btn(ui: &mut egui::Ui, text: &str, color: Color32) -> egui::Response {
    let w = (sinhala_render::measure_text_width(ui.ctx(), text, 12.5, true) + 16.0).max(56.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 24.0), Sense::click());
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
    painter.circle_filled(center, r, p.accent_gold.gamma_multiply(0.16));
    painter.circle_stroke(center, r, Stroke::new(1.2_f32, p.accent_gold));

    let s = r / 10.5_f32;
    let pt = |dx: f32, dy: f32| Pos2::new(center.x + dx * s, center.y + dy * s);

    // Helper for a rotated grain diamond/ellipse polygon
    let draw_grain = |cx: f32, cy: f32, rx: f32, ry: f32, deg: f32, color: Color32| {
        let rad = deg.to_radians();
        let (sin_a, cos_a) = rad.sin_cos();
        let mut pts = Vec::with_capacity(12);
        for i in 0..12 {
            let t = (i as f32) * std::f32::consts::TAU / 12.0;
            let lx = rx * t.cos();
            let ly = ry * t.sin();
            pts.push(pt(cx + lx * cos_a - ly * sin_a, cy + lx * sin_a + ly * cos_a));
        }
        painter.add(PathShape::convex_polygon(pts, color, Stroke::NONE));
    };

    // Upright golden stem
    painter.line_segment([pt(0.0, 7.6), pt(0.0, -6.2)], Stroke::new(1.6_f32 * s.max(0.8), p.accent_gold));

    let blue = Color32::from_rgb(0x2C, 0x4C, 0x9B).gamma_multiply(0.88);
    let crimson = Color32::from_rgb(0xB8, 0x3B, 0x2B).gamma_multiply(0.88);
    let gold = p.accent_gold;

    // Lower pair (Shadvarna blue & crimson)
    draw_grain(-3.2, 3.0, 1.9, 3.2, -38.0, blue);
    draw_grain(3.2, 3.0, 1.9, 3.2, 38.0, crimson);
    // Upper pair (Gold)
    draw_grain(-2.9, -1.6, 1.8, 3.0, -35.0, gold);
    draw_grain(2.9, -1.6, 1.8, 3.0, 35.0, gold);
    // Top tip grain (Gold)
    draw_grain(0.0, -6.2, 1.7, 2.7, 0.0, gold);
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
