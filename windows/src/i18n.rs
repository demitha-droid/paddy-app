use crate::models::{Commodity, Lang, LedgerKind, Section, ThemeMode};

pub fn app_name(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Paddy Store",
        Lang::Si => "වී ගබඩාව",
    }
}

#[allow(dead_code)]
pub fn header_overview(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Store Overview",
        Lang::Si => "ගබඩා පුවරුව",
    }
}

pub fn switch_lang_button(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "සිංහල",
        Lang::Si => "English",
    }
}

pub fn section_title(lang: Lang, section: Section) -> &'static str {
    match (lang, section) {
        (Lang::En, Section::Dashboard) => "Store Overview",
        (Lang::Si, Section::Dashboard) => "ගබඩා පුවරුව",
        (Lang::En, Section::DailyUpdates) => "Daily Updates",
        (Lang::Si, Section::DailyUpdates) => "දෛනික යාවත්කාලීන",
        (Lang::En, Section::Paddy) => "Paddy",
        (Lang::Si, Section::Paddy) => "වී",
        (Lang::En, Section::Rice) => "Rice",
        (Lang::Si, Section::Rice) => "සහල්",
        (Lang::En, Section::Broken) => "Rice Dust",
        (Lang::Si, Section::Broken) => "සහල් කුඩු",
        (Lang::En, Section::Husk) => "Husk",
        (Lang::Si, Section::Husk) => "දහයියා",
        (Lang::En, Section::Milling) => "Milling",
        (Lang::Si, Section::Milling) => "කෙටීම",
        (Lang::En, Section::Summary) => "Summary",
        (Lang::Si, Section::Summary) => "සාරාංශය",
        (Lang::En, Section::History) => "History",
        (Lang::Si, Section::History) => "ඉතිහාසය",
        (Lang::En, Section::Report) => "Report",
        (Lang::Si, Section::Report) => "වාර්තාව",
        (Lang::En, Section::MeterReading) => "Meter Reading",
        (Lang::Si, Section::MeterReading) => "මීටර් කියවීම",
        (Lang::En, Section::RiceNeeds) => "Rice Needs",
        (Lang::Si, Section::RiceNeeds) => "සහල් අවශ්‍යතා",
        (Lang::En, Section::Backup) => "Backup",
        (Lang::Si, Section::Backup) => "බැකප්",
        (Lang::En, Section::Settings) => "Settings",
        (Lang::Si, Section::Settings) => "සැකසුම්",
    }
}

#[allow(dead_code)]
pub fn tab_home(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Home",
        Lang::Si => "මුල්",
    }
}

#[allow(dead_code)]
pub fn tab_milling(lang: Lang) -> &'static str {
    section_title(lang, Section::Milling)
}

#[allow(dead_code)]
pub fn tab_more(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "More",
        Lang::Si => "තවත්",
    }
}

#[allow(dead_code)]
pub fn more_menu_title(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "All Sections",
        Lang::Si => "සියලුම අංශ",
    }
}

pub fn close_label(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Close",
        Lang::Si => "වසන්න",
    }
}

pub fn commodity_label(lang: Lang, c: Commodity) -> &'static str {
    match (lang, c) {
        (Lang::En, Commodity::Paddy) => "Paddy",
        (Lang::Si, Commodity::Paddy) => "වී",
        (Lang::En, Commodity::Rice) => "Rice",
        (Lang::Si, Commodity::Rice) => "සහල්",
        (Lang::En, Commodity::Broken) => "Rice Dust",
        (Lang::Si, Commodity::Broken) => "සහල් කුඩු",
        (Lang::En, Commodity::Husk) => "Husk",
        (Lang::Si, Commodity::Husk) => "දහයියා",
    }
}

pub fn kind_label(lang: Lang, k: LedgerKind) -> &'static str {
    match (lang, k) {
        (Lang::En, LedgerKind::PaddyIn) => "Paddy In",
        (Lang::Si, LedgerKind::PaddyIn) => "වී ලැබීම්",
        (Lang::En, LedgerKind::RiceIn) => "Rice In (Offering)",
        (Lang::Si, LedgerKind::RiceIn) => "සහල් ලැබීම් (දාන/පූජා)",
        (Lang::En, LedgerKind::RiceOut) => "Rice Out",
        (Lang::Si, LedgerKind::RiceOut) => "සහල් නිකුත්",
        (Lang::En, LedgerKind::BrokenOut) => "Rice Dust Out",
        (Lang::Si, LedgerKind::BrokenOut) => "සහල් කුඩු නිකුත්",
        (Lang::En, LedgerKind::HuskOut) => "Husk Out",
        (Lang::Si, LedgerKind::HuskOut) => "දහයියා නිකුත්",
        (Lang::En, LedgerKind::MillingPaddyOut) => "Milling (Paddy Out)",
        (Lang::Si, LedgerKind::MillingPaddyOut) => "කෙටීම (වී ගැනීම)",
        (Lang::En, LedgerKind::MillingRiceIn) => "Milling (Rice In)",
        (Lang::Si, LedgerKind::MillingRiceIn) => "කෙටීම (සහල් ලැබීම)",
        (Lang::En, LedgerKind::MillingBrokenIn) => "Milling (Rice Dust In)",
        (Lang::Si, LedgerKind::MillingBrokenIn) => "කෙටීම (සහල් කුඩු)",
        (Lang::En, LedgerKind::MillingHuskIn) => "Milling (Husk In)",
        (Lang::Si, LedgerKind::MillingHuskIn) => "කෙටීම (දහයියා)",
        (Lang::En, LedgerKind::Correction) => "Stock Correction",
        (Lang::Si, LedgerKind::Correction) => "තොග නිවැරදි කිරීම",
    }
}

#[allow(dead_code)]
pub fn bags_word(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "bags",
        Lang::Si => "මලු",
    }
}

pub fn bags_fmt(lang: Lang, bags_formatted: &str) -> String {
    match lang {
        Lang::En => format!("{} bags", bags_formatted),
        Lang::Si => format!("මලු {}", bags_formatted),
    }
}

pub fn stock_kg_bags_fmt(lang: Lang, kg_str: &str, bags_str: &str) -> String {
    match lang {
        Lang::En => format!("{} kg · {} bags", kg_str, bags_str),
        Lang::Si => format!("{} kg · මලු {}", kg_str, bags_str),
    }
}

pub fn correct_short(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Correct",
        Lang::Si => "සංශෝධනය",
    }
}

pub fn correct_stock_btn(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Correct Stock",
        Lang::Si => "නිවැරදි කරන්න",
    }
}

#[allow(dead_code)]
pub fn ok_btn(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "OK",
        Lang::Si => "හරි",
    }
}

pub fn cancel_btn(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Cancel",
        Lang::Si => "අවලංගු",
    }
}

pub fn apply_btn(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Apply",
        Lang::Si => "යොදන්න",
    }
}

pub fn delete_btn(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Delete",
        Lang::Si => "මකන්න",
    }
}

pub fn dash_open_rice(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Add / Issue →",
        Lang::Si => "ඇතුළත් / නිකුත් →",
    }
}

pub fn dash_open_out(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Issue →",
        Lang::Si => "නිකුත් කරන්න →",
    }
}

pub fn dash_service_title(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Service Meter",
        Lang::Si => "සේවා මීටරය",
    }
}

pub fn dash_service_left_short(lang: Lang, rem: &str) -> String {
    match lang {
        Lang::En => format!("{} kg left", rem),
        Lang::Si => format!("තව {} kg", rem),
    }
}

pub fn dash_service_soon_short(lang: Lang, rem: &str) -> String {
    match lang {
        Lang::En => format!("Soon! {} kg left", rem),
        Lang::Si => format!("ළඟයි! {} kg", rem),
    }
}

pub fn dash_service_due_short(lang: Lang, over: &str) -> String {
    match lang {
        Lang::En => format!("Due! +{} kg", over),
        Lang::Si => format!("සේවාව! +{} kg", over),
    }
}

pub fn dash_kwh_empty_short(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "No readings",
        Lang::Si => "කියවීම් නැත",
    }
}

pub fn dash_kwh_readings_count(lang: Lang, count: usize) -> String {
    match (lang, count) {
        (Lang::En, 1) => "1 reading".to_string(),
        (Lang::En, n) => format!("{} readings", n),
        (Lang::Si, n) => format!("කියවීම් {}", n),
    }
}

pub fn dash_kwh_title(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "kWh Meter",
        Lang::Si => "විදුලි මීටරය (kWh)",
    }
}

pub fn dash_kwh_total(lang: Lang, val: &str) -> String {
    match lang {
        Lang::En => format!("Total: {} kWh", val),
        Lang::Si => format!("මුළු: {} kWh", val),
    }
}

pub fn dash_kwh_latest(lang: Lang, val: &str, range: Option<&str>) -> String {
    match (lang, range) {
        (Lang::En, Some(r)) => format!("Latest: {} kWh · {}", val, r),
        (Lang::En, None) => format!("Latest: {} kWh", val),
        (Lang::Si, Some(r)) => format!("අවසන්: {} kWh · {}", val, r),
        (Lang::Si, None) => format!("අවසන්: {} kWh", val),
    }
}

pub fn dash_kwh_empty(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "No meter readings yet",
        Lang::Si => "තවම මීටර් කියවීම් නැත",
    }
}

pub fn dash_kwh_reading_range(start: &str, end: &str) -> String {
    format!("{} → {} kWh", start, end)
}

pub fn meter_screen_desc(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Record kWh electricity readings for a single date or date range. Readings from Milling sessions also appear here.",
        Lang::Si => "තනි දිනයක් හෝ දින පරාසයක් සඳහා kWh විදුලි කියවීම් සටහන් කරන්න. කෙටීමේ සැසි වල කියවීම් ද මෙහි පෙන්වයි.",
    }
}

pub fn meter_btn_add(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "+ Add Meter Reading",
        Lang::Si => "+ මීටර් කියවීමක් එක් කරන්න",
    }
}

pub fn meter_btn_open_milling(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Open Milling",
        Lang::Si => "කෙටීමට යන්න",
    }
}

pub fn meter_add_title(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Add Meter Reading",
        Lang::Si => "මීටර් කියවීමක් එක් කරන්න",
    }
}

pub fn meter_edit_title(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Edit Meter Reading",
        Lang::Si => "මීටර් කියවීම සංස්කරණය",
    }
}

pub fn meter_label_start_date(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Date / Start Date (yyyy-MM-dd)",
        Lang::Si => "දිනය / ආරම්භක දිනය (yyyy-MM-dd)",
    }
}

pub fn meter_label_end_date(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "End Date (optional, blank = single date)",
        Lang::Si => "අවසන් දිනය (විකල්ප, හිස්ව = තනි දිනය)",
    }
}

pub fn meter_label_kwh(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "kWh Used (or enter start/end below)",
        Lang::Si => "භාවිතා කළ kWh (හෝ පහත ආරම්භ/අවසන්)",
    }
}

pub fn meter_label_start_reading(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Meter Start (optional)",
        Lang::Si => "මීටර් ආරම්භය (විකල්ප)",
    }
}

pub fn meter_label_end_reading(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Meter End (optional)",
        Lang::Si => "මීටර් අවසානය (විකල්ප)",
    }
}

pub fn meter_label_rice_kg(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Rice Milled (kg, optional)",
        Lang::Si => "කෙටූ සහල් (kg, විකල්ප)",
    }
}

pub fn meter_hint_rice_kg(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "e.g. 250 (optional)",
        Lang::Si => "උදා: 250 (විකල්ප)",
    }
}

pub fn meter_rice_kg_fmt(lang: Lang, kg: &str) -> String {
    match lang {
        Lang::En => format!("Rice milled: {} kg", kg),
        Lang::Si => format!("කෙටූ සහල්: {} kg", kg),
    }
}

pub fn meter_err_rice_kg(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Enter a valid rice quantity (0–1,000,000 kg).",
        Lang::Si => "නිවැරදි සහල් ප්‍රමාණයක් ඇතුළත් කරන්න (0–1,000,000 kg).",
    }
}

pub fn meter_badge_milling(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Milling",
        Lang::Si => "කෙටීම",
    }
}

pub fn meter_badge_manual(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Manual",
        Lang::Si => "අතින්",
    }
}

pub fn meter_btn_edit(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Edit",
        Lang::Si => "සංස්කරණය",
    }
}

pub fn meter_btn_save(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Save",
        Lang::Si => "සුරකින්න",
    }
}

pub fn meter_err_date(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Enter a valid date (yyyy-MM-dd).",
        Lang::Si => "නිවැරදි දිනයක් ඇතුළත් කරන්න (yyyy-MM-dd).",
    }
}

pub fn meter_err_end_before_start(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "End date cannot be before start date.",
        Lang::Si => "අවසන් දිනය ආරම්භක දිනයට පෙර විය නොහැක.",
    }
}

pub fn meter_err_end_reading(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Meter end must be greater than meter start.",
        Lang::Si => "අවසන් කියවීම ආරම්භක කියවීමට වඩා වැඩි විය යුතුය.",
    }
}

pub fn meter_err_kwh(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Enter a valid positive kWh reading.",
        Lang::Si => "නිවැරදි ධන kWh අගයක් ඇතුළත් කරන්න.",
    }
}

pub fn meter_toast_saved(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Meter reading saved.",
        Lang::Si => "මීටර් කියවීම සුරකින ලදී.",
    }
}

pub fn meter_toast_deleted(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Meter reading deleted.",
        Lang::Si => "මීටර් කියවීම මකන ලදී.",
    }
}

pub fn aramaya_meter_title(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Aramaya Rice Needs",
        Lang::Si => "ආරාමයට අවශ්‍ය සහල්",
    }
}

pub fn aramaya_no_target(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "No target set · Click to add rice needed",
        Lang::Si => "ඉලක්කයක් නැත · එක් කරන්න",
    }
}

pub fn aramaya_badge_left(lang: Lang, rem: &str) -> String {
    match lang {
        Lang::En => format!("{} left", rem),
        Lang::Si => format!("තව {}", rem),
    }
}

pub fn aramaya_badge_surplus(lang: Lang, surplus: &str) -> String {
    match lang {
        Lang::En => format!("+{} surplus", surplus),
        Lang::Si => format!("අතිරික්ත +{}", surplus),
    }
}

pub fn aramaya_goal_met_short(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Goal met!",
        Lang::Si => "සම්පූර්ණයි!",
    }
}

pub fn aramaya_status_needed(lang: Lang, rem: &str, sent: &str, needed: &str, pct: i64) -> String {
    match lang {
        Lang::En => format!("{} left · Sent {} / {} ({}%)", rem, sent, needed, pct),
        Lang::Si => format!("තව {} · යැවූ {} / {} ({}%)", rem, sent, needed, pct),
    }
}

pub fn aramaya_status_met(lang: Lang, sent: &str, needed: &str) -> String {
    match lang {
        Lang::En => format!("Goal met! Sent {} / {} (100%)", sent, needed),
        Lang::Si => format!("සම්පූර්ණයි! යැවූ {} / {} (100%)", sent, needed),
    }
}

pub fn aramaya_status_surplus(lang: Lang, surplus: &str, sent: &str, needed: &str) -> String {
    match lang {
        Lang::En => format!("Surplus +{} · Sent {} / {}", surplus, sent, needed),
        Lang::Si => format!("අතිරික්ත +{} · යැවූ {} / {}", surplus, sent, needed),
    }
}

pub fn aramaya_surplus_notarget(lang: Lang, sent: &str) -> String {
    match lang {
        Lang::En => format!("Surplus +{} sent (no target set)", sent),
        Lang::Si => format!("අතිරික්ත +{} යවා ඇත (ඉලක්කයක් නැත)", sent),
    }
}

pub fn aramaya_dialog_desc(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Add, edit, or remove rice needed for the Aramaya. All-time Rice Out shipments tagged Aramaya count automatically.",
        Lang::Si => "ආරාමයට අවශ්‍ය සහල් ප්‍රමාණයන් එක් කරන්න, සංස්කරණය කරන්න හෝ ඉවත් කරන්න. ආරාමය ලෙස යවන සහල් ස්වයංක්‍රීයව අඩු වේ.",
    }
}

pub fn aramaya_stat_needed(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Needed",
        Lang::Si => "අවශ්‍ය",
    }
}

pub fn aramaya_stat_sent(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Sent",
        Lang::Si => "යැවූ",
    }
}

pub fn aramaya_stat_left(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Left",
        Lang::Si => "ඉතිරි",
    }
}

pub fn aramaya_stat_surplus(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Surplus",
        Lang::Si => "අතිරික්තය",
    }
}

pub fn aramaya_btn_add(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "+ Add Rice Quantity",
        Lang::Si => "+ සහල් ප්‍රමාණයක් එක් කරන්න",
    }
}

pub fn aramaya_add_title(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Add Rice Needed",
        Lang::Si => "අවශ්‍ය සහල් එක් කරන්න",
    }
}

pub fn aramaya_edit_title(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Edit Rice Needed",
        Lang::Si => "අවශ්‍ය සහල් සංස්කරණය",
    }
}

pub fn aramaya_label_qty(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Rice Quantity (kg)",
        Lang::Si => "සහල් ප්‍රමාණය (kg)",
    }
}

pub fn aramaya_label_date_optional(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Date (optional, yyyy-MM-dd)",
        Lang::Si => "දිනය (විකල්ප, yyyy-MM-dd)",
    }
}

pub fn aramaya_hint_note(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "e.g. Monthly alms, Katina",
        Lang::Si => "උදා: මාසික දානය, කඨිනය",
    }
}

pub fn aramaya_default_entry(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Aramaya Rice Needs",
        Lang::Si => "ආරාමයට අවශ්‍ය සහල්",
    }
}

pub fn aramaya_empty_list(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "No rice-needed entries yet.",
        Lang::Si => "තවම අවශ්‍ය සහල් සටහන් නැත.",
    }
}

pub fn aramaya_err_qty(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Enter a valid positive rice quantity.",
        Lang::Si => "නිවැරදි ධන සහල් ප්‍රමාණයක් ඇතුළත් කරන්න.",
    }
}

pub fn aramaya_toast_saved(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Aramaya rice need saved.",
        Lang::Si => "සහල් ප්‍රමාණය සුරකින ලදී.",
    }
}

pub fn aramaya_toast_deleted(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Aramaya rice need removed.",
        Lang::Si => "සහල් ප්‍රමාණය ඉවත් කරන ලදී.",
    }
}

pub fn dash_service_remaining(lang: Lang, rem_kg: &str, pct: i64) -> String {
    match lang {
        Lang::En => format!("{} kg left until service ({}%)", rem_kg, pct),
        Lang::Si => format!("සේවාවට තව {} kg ඉතිරිය ({}%)", rem_kg, pct),
    }
}

pub fn dash_service_soon(lang: Lang, rem_kg: &str, pct: i64) -> String {
    match lang {
        Lang::En => format!("Service soon! {} kg left ({}%)", rem_kg, pct),
        Lang::Si => format!("සේවාව ළඟයි! තව {} kg පමණි ({}%)", rem_kg, pct),
    }
}

pub fn dash_service_due(lang: Lang, over_kg: &str) -> String {
    match lang {
        Lang::En => format!("Service due! 15,000 kg reached (+{} kg over)", over_kg),
        Lang::Si => format!("සේවාව අවශ්‍යයි! 15,000 kg සම්පූර්ණයි (+{} kg)", over_kg),
    }
}

pub fn dash_add_paddy(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "+ Paddy In",
        Lang::Si => "+ වී ඇතුළත්",
    }
}

pub fn dash_new_milling(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "+ New Milling",
        Lang::Si => "+ නව කෙටීම",
    }
}

pub fn dash_history_title(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Recent History",
        Lang::Si => "මෑත ඉතිහාසය",
    }
}

pub fn dash_history_view_all(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "View All →",
        Lang::Si => "සියල්ල →",
    }
}

pub fn dash_history_empty(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "No history entries yet.",
        Lang::Si => "තවමත් සටහන් නොමැත.",
    }
}

pub fn theme_label(lang: Lang, mode: ThemeMode) -> &'static str {
    match (lang, mode) {
        (Lang::En, ThemeMode::Default) => "Default",
        (Lang::Si, ThemeMode::Default) => "පෙරනිමි",
        (Lang::En, ThemeMode::Light) => "Light",
        (Lang::Si, ThemeMode::Light) => "ආලෝක",
        (Lang::En, ThemeMode::Amoled) => "Dark AMOLED",
        (Lang::Si, ThemeMode::Amoled) => "AMOLED කළු",
    }
}

pub fn settings_language_title(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Language",
        Lang::Si => "භාෂාව",
    }
}

pub fn settings_language_desc(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Switch between English and Sinhala (සිංහල) across all screens and reports.",
        Lang::Si => "සියලුම තිර සහ වාර්තා සඳහා English හෝ සිංහල භාෂාව තෝරන්න.",
    }
}

pub fn settings_theme_title(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Theme",
        Lang::Si => "තේමාව",
    }
}

pub fn settings_theme_desc(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Choose Default warm Shadvarna, crisp Light, or pitch-black Dark AMOLED.",
        Lang::Si => "පෙරනිමි ෂඩ්වර්ණ, ආලෝකමත් (Light), හෝ තද කළු Dark AMOLED තේමාවක් තෝරන්න.",
    }
}

pub fn settings_reset_title(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Reset App Data",
        Lang::Si => "ගබඩා දත්ත මකන්න (Reset)",
    }
}

pub fn settings_reset_desc(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Delete all Paddy, Rice, Rice Dust, Husk, Milling, and History records. Export a backup first if you need to keep your data.",
        Lang::Si => "සියලුම වී, සහල්, සහල් කුඩු, දහයියා, කෙටීම් සහ ඉතිහාස සටහන් ස්ථිරවම මකා දමයි. දත්ත තබා ගැනීමට අවශ්‍ය නම් පළමුව බැකප් ගොනුවක් සුරකින්න.",
    }
}

pub fn btn_settings_reset(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Clear All Data (Reset)",
        Lang::Si => "සියලු දත්ත මකන්න (Reset)",
    }
}

pub fn dialog_reset_1_title(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Clear All Data?",
        Lang::Si => "සියලු දත්ත මකන්නද?",
    }
}

pub fn dialog_reset_1_msg(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Warning: This will permanently delete ALL records (Paddy, Rice, Rice Dust, Husk, Millings, and History).\n\nAll stock balances and the machine service meter will reset to zero. This cannot be undone.",
        Lang::Si => "අවවාදයයි: මෙමගින් සියලුම සටහන් (වී, සහල්, සහල් කුඩු, දහයියා, කෙටීම් සහ ඉතිහාසය) ස්ථිරවම මකා දමනු ඇත.\n\nසියලුම තොග සහ යන්ත්‍ර සේවා ගණකය බිංදුවට නැවත සැකසේ. මෙය ආපසු හැරවිය නොහැක.",
    }
}

pub fn continue_btn(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Continue",
        Lang::Si => "ඉදිරියට",
    }
}

pub fn dialog_reset_2_title(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Final Confirmation",
        Lang::Si => "අවසන් තහවුරු කිරීම",
    }
}

pub fn dialog_reset_2_msg(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Warning: Are you sure you want to delete ALL records permanently? Data cannot be recovered without a saved backup.",
        Lang::Si => "අවවාදයයි: සියලුම සටහන් ස්ථිරවම මකා දැමීමට ඔබට විශ්වාසද? බැකප් ගොනුවක් නොමැති නම් කිසිදු දත්තයක් නැවත ලබා ගත නොහැක.",
    }
}

pub fn btn_reset_confirm(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Delete All Records",
        Lang::Si => "සියලු සටහන් මකන්න",
    }
}

pub fn toast_all_data_cleared(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "All records cleared.",
        Lang::Si => "සියලුම දත්ත මකා දමන ලදී.",
    }
}

pub fn err_required(lang: Lang, field: &str) -> String {
    match lang {
        Lang::En => format!("{} is required.", field),
        Lang::Si => format!("{} අත්‍යවශ්‍ය වේ.", field),
    }
}

pub fn err_date_format(lang: Lang, field: &str) -> String {
    match lang {
        Lang::En => format!("{} must be a valid date in yyyy-MM-dd format.", field),
        Lang::Si => format!("{} yyyy-MM-dd ආකෘතියෙන් නිවැරදි දිනයක් විය යුතුය.", field),
    }
}

pub fn err_valid_number(lang: Lang, field: &str) -> String {
    match lang {
        Lang::En => format!("{} must be a valid number.", field),
        Lang::Si => format!("{} නිවැරදි අංකයක් විය යුතුය.", field),
    }
}

pub fn err_negative(lang: Lang, field: &str) -> String {
    match lang {
        Lang::En => format!("{} cannot be negative.", field),
        Lang::Si => format!("{} සෘණ අගයක් විය නොහැක.", field),
    }
}

pub fn err_gt_zero(lang: Lang, field: &str) -> String {
    match lang {
        Lang::En => format!("{} must be greater than 0.", field),
        Lang::Si => format!("{} 0 ට වඩා වැඩි විය යුතුය.", field),
    }
}

pub fn err_decimal_places(lang: Lang, field: &str) -> String {
    match lang {
        Lang::En => format!("{} can have at most 3 decimal places.", field),
        Lang::Si => format!("{} සඳහා දශම ස්ථාන 3 ක් දක්වා පමණක් යෙදිය හැක.", field),
    }
}

pub fn err_max_kg(lang: Lang, field: &str, max_s: &str) -> String {
    match lang {
        Lang::En => format!("{} cannot exceed {} kg.", field, max_s),
        Lang::Si => format!("{} {} kg නොඉක්මවිය යුතුය.", field, max_s),
    }
}

pub fn err_whole_number(lang: Lang, field: &str) -> String {
    match lang {
        Lang::En => format!("{} must be a whole number.", field),
        Lang::Si => format!("{} පූර්ණ සංඛ්‍යාවක් විය යුතුය.", field),
    }
}

pub fn err_max_bags(lang: Lang, field: &str, max_s: &str) -> String {
    match lang {
        Lang::En => format!("{} cannot exceed {} bags.", field, max_s),
        Lang::Si => format!("{} මලු {} නොඉක්මවිය යුතුය.", field, max_s),
    }
}

pub fn err_max_len(lang: Lang, field: &str, max_len: usize) -> String {
    match lang {
        Lang::En => format!("{} cannot exceed {} characters.", field, max_len),
        Lang::Si => format!("{} අක්ෂර {} නොඉක්මවිය යුතුය.", field, max_len),
    }
}

pub fn err_insufficient_rice(lang: Lang, avail: &str, req: &str) -> String {
    match lang {
        Lang::En => format!("Insufficient Rice stock. Available: {}, requested: {}.", avail, req),
        Lang::Si => format!("සහල් තොගය ප්‍රමාණවත් නැත. ඇති ප්‍රමාණය: {}, ඉල්ලූ ප්‍රමාණය: {}.", avail, req),
    }
}

pub fn err_insufficient_broken(lang: Lang, avail: &str, req: &str) -> String {
    match lang {
        Lang::En => format!("Insufficient Rice Dust stock. Available: {}, requested: {}.", avail, req),
        Lang::Si => format!("සහල් කුඩු තොගය ප්‍රමාණවත් නැත. ඇති ප්‍රමාණය: {}, ඉල්ලූ ප්‍රමාණය: {}.", avail, req),
    }
}

pub fn err_insufficient_husk(lang: Lang, avail: &str, req: &str) -> String {
    match lang {
        Lang::En => format!("Insufficient Husk stock. Available: {} bags, requested: {} bags.", avail, req),
        Lang::Si => format!("දහයියා තොගය ප්‍රමාණවත් නැත. ඇති ප්‍රමාණය: මලු {}, ඉල්ලූ ප්‍රමාණය: මලු {}.", avail, req),
    }
}

pub fn err_correction_matches(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Counted stock already matches current stock.",
        Lang::Si => "ගණන් කළ ප්‍රමාණය දැනට ඇති තොගයට සමාන වේ.",
    }
}

pub fn err_cannot_mill(lang: Lang, issues: &str) -> String {
    match lang {
        Lang::En => format!("Cannot mill: {}.", issues),
        Lang::Si => format!("කෙටීම සුරැකිය නොහැක: {}.", issues),
    }
}

pub fn err_milling_kg_exceeds(lang: Lang, avail: &str) -> String {
    match lang {
        Lang::En => format!("paddy weight exceeds stock ({} available)", avail),
        Lang::Si => format!("ගත් වී බර පවතින තොගය ({}) ඉක්මවයි", avail),
    }
}

pub fn err_milling_bags_exceeds(lang: Lang, avail_bags: &str) -> String {
    match lang {
        Lang::En => format!("paddy bags exceed stock ({} bags available)", avail_bags),
        Lang::Si => format!("ගත් වී මලු ගණන පවතින තොගය (මලු {}) ඉක්මවයි", avail_bags),
    }
}

pub fn toast_saved(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Saved successfully.",
        Lang::Si => "සාර්ථකව සුරකින ලදී.",
    }
}

pub fn toast_deleted(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Deleted successfully.",
        Lang::Si => "සාර්ථකව මකා දමන ලදී.",
    }
}

pub fn toast_copied(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Report copied to clipboard.",
        Lang::Si => "වාර්තාව පිටපත් කරන ලදී.",
    }
}

pub fn field_date(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Date (yyyy-MM-dd)",
        Lang::Si => "දිනය (yyyy-MM-dd)",
    }
}

pub fn field_paddy_variety(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Paddy Variety / Name",
        Lang::Si => "වී වර්ගය / නම",
    }
}

pub fn field_bags(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Bags",
        Lang::Si => "මලු ගණන",
    }
}

pub fn field_weight_kg(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Weight (kg)",
        Lang::Si => "බර (kg)",
    }
}

pub fn field_donor_name(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Donor Name (Optional)",
        Lang::Si => "දායකයාගේ නම (අත්‍යවශ්‍ය නොවේ)",
    }
}

pub fn field_donor_phone(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Phone Number (Optional)",
        Lang::Si => "දුරකථන අංකය (අත්‍යවශ්‍ය නොවේ)",
    }
}

pub fn field_donor_address(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Address (Optional)",
        Lang::Si => "ලිපිනය (අත්‍යවශ්‍ය නොවේ)",
    }
}

pub fn field_note_optional(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Note (Optional)",
        Lang::Si => "සටහන (අත්‍යවශ්‍ය නොවේ)",
    }
}

pub fn field_rice_source(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Source / Offering Name",
        Lang::Si => "ලැබුණු ආකාරය / දාන නම",
    }
}

pub fn field_destination(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Issued To / Destination",
        Lang::Si => "නිකුත් කළ ස්ථානය / පුද්ගලයා",
    }
}

pub fn field_reason_dest(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Issued To / Reason",
        Lang::Si => "නිකුත් කළ හේතුව / ස්ථානය",
    }
}

pub fn field_counted_kg(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Actual Stock Weight (kg)",
        Lang::Si => "සත්‍ය තොග බර (kg)",
    }
}

pub fn field_counted_bags(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Actual Bags Count",
        Lang::Si => "සත්‍ය මලු ගණන",
    }
}

pub fn field_paddy_taken_kg(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Paddy Weight Milled (kg)",
        Lang::Si => "කෙටීමට ගත් වී බර (kg)",
    }
}

pub fn field_paddy_taken_bags(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Paddy Bags Milled",
        Lang::Si => "කෙටීමට ගත් වී මලු",
    }
}

pub fn field_rice_produced_kg(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Rice Produced (kg)",
        Lang::Si => "ලැබුණු සහල් (kg)",
    }
}

pub fn field_broken_produced_kg(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Rice Dust Produced (kg)",
        Lang::Si => "ලැබුණු සහල් කුඩු (kg)",
    }
}

pub fn field_husk_produced_bags(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Husk Produced (bags)",
        Lang::Si => "ලැබුණු දහයියා (මලු)",
    }
}

pub fn field_service_done(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Machine serviced after this milling (reset 15,000 kg meter)",
        Lang::Si => "මෙම කෙටීමෙන් පසු යන්ත්‍ර සේවාව සිදු කළා (15,000 kg මීටරය නැවත අරඹන්න)",
    }
}

pub fn quick_suggestions(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Quick pick:",
        Lang::Si => "ඉක්මන් තේරීම:",
    }
}

pub fn available_stock_label(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Available Stock",
        Lang::Si => "දැනට ඇති තොගය",
    }
}

pub fn rice_mode_offering(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Rice In (Offering)",
        Lang::Si => "සහල් ලැබීම් (දාන)",
    }
}

pub fn rice_mode_issue(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Rice Out (Issue)",
        Lang::Si => "සහල් නිකුත් කිරීම",
    }
}

pub fn preview_rice_after(lang: Lang, after_str: &str) -> String {
    match lang {
        Lang::En => format!("Rice left after this: {}", after_str),
        Lang::Si => format!("මෙයින් පසු ඉතිරි සහල්: {}", after_str),
    }
}

pub fn preview_rice_negative(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Insufficient Rice stock for this quantity.",
        Lang::Si => "මෙම ප්‍රමාණය සඳහා සහල් තොගය ප්‍රමාණවත් නැත.",
    }
}

pub fn save_paddy_in_btn(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Save Paddy In",
        Lang::Si => "වී ඇතුළත් කිරීම සුරකින්න",
    }
}

pub fn save_rice_in_btn(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Save Rice Offering",
        Lang::Si => "සහල් ලැබීම සුරකින්න",
    }
}

pub fn save_rice_out_btn(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Save Rice Issue",
        Lang::Si => "සහල් නිකුත් කිරීම සුරකින්න",
    }
}

pub fn save_broken_out_btn(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Save Rice Dust Issue",
        Lang::Si => "සහල් කුඩු නිකුත් කිරීම සුරකින්න",
    }
}

pub fn save_husk_out_btn(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Save Husk Issue",
        Lang::Si => "දහයියා නිකුත් කිරීම සුරකින්න",
    }
}

pub fn save_milling_btn(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Save Milling Record",
        Lang::Si => "කෙටීම් සටහන සුරකින්න",
    }
}

pub fn period_monthly(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Monthly",
        Lang::Si => "මාසික",
    }
}

pub fn period_yearly(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Yearly",
        Lang::Si => "වාර්ෂික",
    }
}

pub fn summary_paddy_in(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Paddy Received",
        Lang::Si => "ලැබුණු වී",
    }
}

pub fn summary_paddy_milled(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Paddy Milled",
        Lang::Si => "කෙටූ වී",
    }
}

pub fn summary_rice_milled(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Rice from Milling",
        Lang::Si => "කෙටීමෙන් ලැබුණු සහල්",
    }
}

pub fn summary_rice_offering(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Rice Offered / In",
        Lang::Si => "ලැබුණු සහල් (දාන)",
    }
}

pub fn summary_rice_out(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Rice Issued / Out",
        Lang::Si => "නිකුත් කළ සහල්",
    }
}

pub fn summary_broken_in(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Rice Dust Produced",
        Lang::Si => "ලැබුණු සහල් කුඩු",
    }
}

pub fn summary_broken_out(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Rice Dust Issued",
        Lang::Si => "නිකුත් කළ සහල් කුඩු",
    }
}

pub fn summary_husk_in(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Husk Produced",
        Lang::Si => "ලැබුණු දහයියා",
    }
}

pub fn summary_husk_out(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Husk Issued",
        Lang::Si => "නිකුත් කළ දහයියා",
    }
}

pub fn summary_milling_count(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Millings Completed",
        Lang::Si => "සිදු කළ කෙටීම් ගණන",
    }
}

pub fn summary_service_count(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Machine Services Done",
        Lang::Si => "සිදු කළ යන්ත්‍ර සේවා ගණන",
    }
}

pub fn detail_entry_title(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Entry Details",
        Lang::Si => "සටහන් විස්තර",
    }
}

pub fn detail_milling_title(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Milling Details",
        Lang::Si => "කෙටීම් විස්තර",
    }
}

pub fn detail_recovery(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Rice Recovery",
        Lang::Si => "සහල් ප්‍රතිශතය",
    }
}

pub fn detail_service_done_yes(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Yes (15,000 kg meter reset)",
        Lang::Si => "ඔව් (15,000 kg මීටරය නැවත අරඹන ලදී)",
    }
}

pub fn report_heading(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "PADDY STORE SUMMARY REPORT",
        Lang::Si => "වී ගබඩාව - සාරාංශ වාර්තාව",
    }
}

pub fn report_generated_label(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Generated",
        Lang::Si => "සැකසූ දිනය",
    }
}

pub fn report_current_stock(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Current Store Stock",
        Lang::Si => "දැනට ගබඩාවේ ඇති තොගය",
    }
}

pub fn btn_copy_report(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Copy Report",
        Lang::Si => "වාර්තාව පිටපත් කරන්න",
    }
}

pub fn btn_save_report(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Save Report (.txt)",
        Lang::Si => "වාර්තාව සුරකින්න (.txt)",
    }
}

pub fn backup_auto_title(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Automatic Local Backup",
        Lang::Si => "ස්වයංක්‍රීය දේශීය බැකප් ගොනුව",
    }
}

pub fn backup_auto_desc(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Every change is automatically saved to a verified JSON file on your computer so you can restore anytime.",
        Lang::Si => "සෑම වෙනස්කමක්ම ඔබේ පරිගණකයේ සත්‍යාපිත JSON ගොනුවකට ස්වයංක්‍රීයව සුරැකේ.",
    }
}

pub fn backup_manual_title(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Export & Restore Backup",
        Lang::Si => "බැකප් සුරැකීම සහ නැවත පිහිටුවීම",
    }
}

pub fn backup_manual_desc(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "100% compatible with Paddy Store Android backups (JSON v1 & v2 with SHA-256 verification).",
        Lang::Si => "Paddy Store Android බැකප් ගොනු සමඟ 100% ගැළපේ (SHA-256 සත්‍යාපනය සහිත JSON v1 සහ v2).",
    }
}

pub fn btn_export_backup(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Save Backup (.json)",
        Lang::Si => "බැකප් සුරකින්න (.json)",
    }
}

pub fn btn_restore_backup(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Restore from Backup (.json)",
        Lang::Si => "බැකප් ගොනුවකින් ලබාගන්න (.json)",
    }
}

pub fn toast_backup_saved(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Backup saved successfully.",
        Lang::Si => "බැකප් ගොනුව සාර්ථකව සුරකින ලදී.",
    }
}

pub fn toast_backup_restored(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Backup restored successfully.",
        Lang::Si => "බැකප් දත්ත සාර්ථකව ප්‍රතිසාධනය කරන ලදී.",
    }
}

pub fn err_delete_milling_linked(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Delete the milling record directly instead of removing individual milling ledger lines.",
        Lang::Si => "කෙටීමට සම්බන්ධ මෙම සටහන මැකීමට කෙටීම් විස්තර තුළින් කෙටීම මකන්න.",
    }
}

pub fn err_delete_negative_stock(lang: Lang, commodity_name: &str) -> String {
    match lang {
        Lang::En => format!("Cannot delete: {} stock would become negative.", commodity_name),
        Lang::Si => format!("මැකිය නොහැක: {} තොගය සෘණ වේ.", commodity_name),
    }
}

pub fn err_delete_milling_negative(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Cannot delete this milling because some produced Rice, Rice Dust, or Husk has already been issued.",
        Lang::Si => "මෙම කෙටීමෙන් ලැබුණු සහල්, සහල් කුඩු හෝ දහයියා දැනටමත් නිකුත් කර ඇති බැවින් එය මැකිය නොහැක.",
    }
}

pub fn err_not_found(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Record no longer exists.",
        Lang::Si => "අදාළ සටහන හමු නොවීය.",
    }
}

pub fn editor_login_btn(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Editor Login",
        Lang::Si => "පිවිසුම",
    }
}

pub fn editor_badge_active(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Editor",
        Lang::Si => "සංස්කාරක",
    }
}

pub fn editor_sign_out_btn(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Sign Out",
        Lang::Si => "ඉවත් වන්න",
    }
}

pub fn settings_editor_title(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Editor Access",
        Lang::Si => "සංස්කාරක ප්‍රවේශය",
    }
}

pub fn settings_editor_desc_locked(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "View-Only Mode is active. Sign in with an authorized editor Email and Password to unlock adding, editing, and deleting records.",
        Lang::Si => "දැනට නැරඹුම් මාදිලිය (View-Only) ක්‍රියාත්මකයි. සටහන් එක් කිරීමට, සැකසීමට හෝ මැකීමට අවසර ලත් විද්‍යුත් තැපෑලෙන් පිවිසෙන්න.",
    }
}

pub fn settings_editor_desc_unlocked(lang: Lang, email: &str) -> String {
    match lang {
        Lang::En => format!("Signed in as {}. All changes sync live to Cloud Firestore.", email),
        Lang::Si => format!("{} ලෙස පිවිසී ඇත. සියලු වෙනස්කම් Cloud Firestore වෙත සජීවීව සමමුහුර්ත වේ.", email),
    }
}

pub fn dialog_editor_login_title(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Editor Login",
        Lang::Si => "පිවිසුම",
    }
}

pub fn field_editor_email(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Email",
        Lang::Si => "විද්‍යුත් තැපෑල",
    }
}

pub fn field_editor_password(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Password",
        Lang::Si => "මුරපදය",
    }
}

pub fn btn_sign_in(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Sign In",
        Lang::Si => "පිවිසෙන්න",
    }
}

pub fn toast_editor_unlocked(lang: Lang, email: &str) -> String {
    match lang {
        Lang::En => format!("Editor mode unlocked ({}).", email),
        Lang::Si => format!("සංස්කාරක මාදිලිය විවෘත විය ({}).", email),
    }
}

pub fn toast_signed_out(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Signed out. Switched to View-Only mode.",
        Lang::Si => "පිටවීම සාර්ථකයි. නැරඹුම් මාදිලියට මාරු විය.",
    }
}

pub fn sidebar_subtitle(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Grain & Rice Ledger · v1.16",
        Lang::Si => "වී සහ සහල් ලෙජරය · v1.16",
    }
}

pub fn theme_short_label(lang: Lang, mode: ThemeMode) -> &'static str {
    match (lang, mode) {
        (Lang::En, ThemeMode::Default) => "Warm",
        (Lang::Si, ThemeMode::Default) => "පෙරනිමි",
        (Lang::En, ThemeMode::Light) => "Light",
        (Lang::Si, ThemeMode::Light) => "ආලෝක",
        (Lang::En, ThemeMode::Amoled) => "AMOLED",
        (Lang::Si, ThemeMode::Amoled) => "AMOLED",
    }
}

pub fn filter_all(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "All",
        Lang::Si => "සියල්ල",
    }
}

pub fn search_hint(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Search...",
        Lang::Si => "සොයන්න...",
    }
}

pub fn detail_date(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Date",
        Lang::Si => "දිනය",
    }
}

pub fn detail_type(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Type",
        Lang::Si => "වර්ගය",
    }
}

pub fn detail_commodity(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Commodity",
        Lang::Si => "ද්‍රව්‍යය",
    }
}

pub fn detail_weight(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Weight",
        Lang::Si => "බර",
    }
}

pub fn detail_bags_label(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Bags",
        Lang::Si => "මලු",
    }
}

pub fn detail_label(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Detail",
        Lang::Si => "විස්තරය",
    }
}

pub fn err_email_password_required(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Email and password are required.",
        Lang::Si => "විද්‍යුත් තැපෑල සහ මුරපදය අවශ්‍ය වේ.",
    }
}

pub fn err_firebase_unconfigured(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Firebase not yet configured: fill firebase-config.json with your Firebase project credentials.",
        Lang::Si => "Firebase සැකසුම් සම්පූර්ණ නැත: firebase-config.json ගොනුවට ඔබේ Firebase තොරතුරු ඇතුළත් කරන්න.",
    }
}

pub fn btn_forgot_password(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Forgot Password?",
        Lang::Si => "මුරපදය අමතකද?",
    }
}

pub fn err_enter_email_first(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Enter your email address first.",
        Lang::Si => "පළමුව ඔබගේ විද්‍යුත් තැපැල් ලිපිනය ඇතුළත් කරන්න.",
    }
}

pub fn msg_password_reset_sent(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Password reset email sent. Check your inbox.",
        Lang::Si => "මුරපදය යළි සැකසීමේ විද්‍යුත් තැපෑල යවන ලදී. ඔබගේ inbox පරීක්ෂා කරන්න.",
    }
}

pub fn label_not_counted(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "not counted",
        Lang::Si => "ගණන් නොගත්",
    }
}

pub fn label_approx_bags(lang: Lang, approx: &str) -> String {
    match lang {
        Lang::En => format!("approx. {} bags (at 50 kg/bag)", approx),
        Lang::Si => format!("ආසන්න වශයෙන් මලු {} (50 kg/මල්ලක්)", approx),
    }
}

pub fn desc_section_paddy(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Paddy brought into the store (variety and quantity brought). Every field is optional.",
        Lang::Si => "ගබඩාවට ගෙන එන ලද වී (වී වර්ගය සහ ප්‍රමාණය). සියලුම කොටු හිස්ව තබා සුරැකිය හැක.",
    }
}

pub fn desc_section_rice_in(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Rice received as offerings. Every field is optional.",
        Lang::Si => "දාන ලෙස ලැබුණු සහල්. සියලුම කොටු හිස්ව තබා සුරැකිය හැක.",
    }
}

pub fn desc_section_rice_out(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Rice sent to the Aramaya or the Kitchen. Every field is optional.",
        Lang::Si => "ආරාමයට හෝ මුළුතැන්ගෙයට යැවූ සහල්. සියලුම කොටු හිස්ව තබා සුරැකිය හැක.",
    }
}

pub fn desc_section_broken(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Rice dust / broken rice produced at milling, and dust sent out (destination, date, weight).",
        Lang::Si => "කෙටීමෙන් ලැබුණු සහල් කුඩු සහ පිටතට යැවූ සහල් කුඩු (ගමනාන්තය, දිනය, බර).",
    }
}

pub fn desc_section_husk(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Husk produced at milling, and husk sent out (destination, date, bags).",
        Lang::Si => "කෙටීමෙන් ලැබුණු දහයියා සහ පිටතට යැවූ දහයියා (ගමනාන්තය, දිනය, මලු).",
    }
}

pub fn desc_section_milling(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Paddy taken out for milling, and what came out of it (rice, rice dust, husk). You can save now and add outcomes later.",
        Lang::Si => "කෙටීමට ගත් වී සහ ඉන් ලැබුණු ප්‍රතිඵල (සහල්, සහල් කුඩු, දහයියා). දැන් සුරැක පසුව ප්‍රතිඵල එකතු කළ හැක.",
    }
}

pub fn desc_service_done(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Tick this if the machine was serviced during this milling so servicing is not forgotten and the milled-since-service counter restarts.",
        Lang::Si => "මෙම කෙටීමේදී යන්ත්‍රය සේවා කළේ නම් සලකුණු කරන්න. සේවා කිරීම අමතක නොවීමට සහ සේවා මීටරය නැවත 0 සිට ආරම්භ කිරීමට මෙය උපකාරී වේ.",
    }
}

pub fn label_start_date(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Start Date",
        Lang::Si => "ආරම්භක දිනය",
    }
}

pub fn label_end_date(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "End Date (optional)",
        Lang::Si => "අවසන් දිනය (අත්‍යවශ්‍ය නොවේ)",
    }
}

pub fn label_rice_variety(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Rice Variety (optional)",
        Lang::Si => "සහල් වර්ගය (අත්‍යවශ්‍ය නොවේ)",
    }
}

pub fn label_add_new_variety(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "+ Add new variety…",
        Lang::Si => "+ නව වර්ගයක් එකතු කරන්න…",
    }
}

pub fn label_meter_start(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "kWh Meter Start (optional)",
        Lang::Si => "kWh මීටර ආරම්භය",
    }
}

pub fn label_meter_end(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "kWh Meter End (optional)",
        Lang::Si => "kWh මීටර අවසානය",
    }
}

pub fn summary_meter_units(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "kWh Meter Units Used",
        Lang::Si => "භාවිතා කළ kWh ඒකක",
    }
}

pub fn period_today(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Today",
        Lang::Si => "අද",
    }
}

pub fn period_week(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "This Week",
        Lang::Si => "මෙම සතිය",
    }
}

pub fn btn_edit_milling(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Edit / Add Outcomes",
        Lang::Si => "සංස්කරණය / ප්‍රතිඵල එකතු කරන්න",
    }
}

pub fn btn_save_changes(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Save Changes",
        Lang::Si => "වෙනස්කම් සුරකින්න",
    }
}

pub fn toast_milling_updated(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Milling updated.",
        Lang::Si => "කෙටීම් වාර්තාව යාවත්කාලීන කරන ලදී.",
    }
}

pub fn err_max_kwh(lang: Lang, label: &str, max_str: &str) -> String {
    match lang {
        Lang::En => format!("{} cannot exceed {} kWh.", label, max_str),
        Lang::Si => format!("{} සඳහා උපරිමය {} kWh වේ.", label, max_str),
    }
}

pub fn err_update_milling_negative(lang: Lang, item: &str) -> String {
    match lang {
        Lang::En => format!("Cannot update milling: {} stock would become negative.", item),
        Lang::Si => format!("කෙටීම යාවත්කාලීන කළ නොහැක: {} තොගය සෘණ වේ.", item),
    }
}

pub fn err_end_before_start(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "End date cannot be earlier than start date.",
        Lang::Si => "අවසන් දිනය ආරම්භක දිනයට වඩා කලින් විය නොහැක.",
    }
}

pub fn err_meter_end_before_start(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Meter end reading cannot be lower than start reading.",
        Lang::Si => "අවසන් මීටර කියවීම ආරම්භක කියවීමට වඩා අඩු විය නොහැක.",
    }
}

pub fn dest_aramaya(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Aramaya",
        Lang::Si => "ආරාමය",
    }
}

pub fn dest_kitchen(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Kitchen",
        Lang::Si => "මුළුතැන්ගෙය",
    }
}

pub fn display_destination(lang: Lang, raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "—".to_string();
    }
    match trimmed.to_lowercase().as_str() {
        "aramaya" | "arama" | "ආරාමය" => dest_aramaya(lang).to_string(),
        "kitchen" | "මුළුතැන්ගෙය" => dest_kitchen(lang).to_string(),
        _ => trimmed.to_string(),
    }
}

pub fn option_clear_dropdown(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "— (Optional)",
        Lang::Si => "— (අත්‍යවශ්‍ය නොවේ)",
    }
}

pub fn btn_add_item(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Add",
        Lang::Si => "එකතු කරන්න",
    }
}

pub fn label_add_new_item(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "+ Add new…",
        Lang::Si => "+ නව එකක් එකතු කරන්න…",
    }
}

pub fn dialog_add_item_title(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Add Dropdown Item",
        Lang::Si => "නව අයිතමයක් එකතු කරන්න",
    }
}

pub fn dialog_edit_item_title(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Edit Dropdown Item",
        Lang::Si => "අයිතමය සංස්කරණය",
    }
}

pub fn field_item_name(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Name",
        Lang::Si => "නම",
    }
}

pub fn canonical_destination(raw: &str) -> String {
    let trimmed = raw.trim();
    match trimmed.to_lowercase().as_str() {
        "aramaya" | "arama" | "ආරාමය" => "Aramaya".to_string(),
        "kitchen" | "මුළුතැන්ගෙය" => "Kitchen".to_string(),
        _ => trimmed.to_string(),
    }
}

pub fn notices_title(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Store Needs",
        Lang::Si => "ගබඩාවේ අවශ්‍යතා",
    }
}

pub fn notices_desc(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Notices posted by editors about items the paddy store currently needs.",
        Lang::Si => "වී ගබඩාවට දැනට අවශ්‍ය දේවල් පිළිබඳව සංස්කාරකවරුන් පළ කළ දැනුම්දීම්.",
    }
}

pub fn notices_btn_post(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "+ Post Need",
        Lang::Si => "+ අවශ්‍යතාවක් දමන්න",
    }
}

pub fn notices_tab_open(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Needed",
        Lang::Si => "අවශ්‍යයි",
    }
}

pub fn notices_tab_fulfilled(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Fulfilled",
        Lang::Si => "ලැබුණි",
    }
}

pub fn notices_empty_open(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "No active store needs right now.",
        Lang::Si => "දැනට අවශ්‍යතා දැනුම්දීම් නැත.",
    }
}

pub fn notices_empty_fulfilled(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "No fulfilled notices yet.",
        Lang::Si => "තවම සම්පූර්ණ කළ දැනුම්දීම් නැත.",
    }
}

pub fn notices_priority_normal(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Normal",
        Lang::Si => "සාමාන්‍ය",
    }
}

pub fn notices_priority_urgent(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Urgent",
        Lang::Si => "හදිසි",
    }
}

pub fn notices_btn_mark_fulfilled(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Mark Fulfilled",
        Lang::Si => "ලැබුණි",
    }
}

pub fn notices_btn_reopen(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Reopen",
        Lang::Si => "නැවත විවෘත කරන්න",
    }
}

pub fn notices_btn_edit(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Edit",
        Lang::Si => "සංස්කරණය",
    }
}

pub fn notices_dialog_post_title(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Post Store Need",
        Lang::Si => "ගබඩා අවශ්‍යතාවක් දමන්න",
    }
}

pub fn notices_dialog_edit_title(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Edit Store Need",
        Lang::Si => "දැනුම්දීම සංස්කරණය",
    }
}

pub fn notices_presets_label(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Quick Picks",
        Lang::Si => "ඉක්මන් තේරීම්",
    }
}

pub fn notices_presets(lang: Lang) -> [&'static str; 5] {
    match lang {
        Lang::En => [
            "Store needs masks",
            "Need paddy bags",
            "Need bag stitching thread",
            "Need machine oil / grease",
            "Need cleaning supplies",
        ],
        Lang::Si => [
            "ගබඩාවට මුඛ ආවරණ (Masks) අවශ්‍යයි",
            "වී මලු අවශ්‍යයි",
            "මලු මහන නූල් අවශ්‍යයි",
            "යන්ත්‍ර තෙල් / ග්‍රීස් අවශ්‍යයි",
            "පිරිසිදු කිරීමේ ද්‍රව්‍ය අවශ්‍යයි",
        ],
    }
}

pub fn notices_field_title(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "What is needed",
        Lang::Si => "අවශ්‍ය දෙය",
    }
}

pub fn notices_field_note(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Details / Quantity (optional)",
        Lang::Si => "විස්තර / ප්‍රමාණය (අත්‍යවශ්‍ය නොවේ)",
    }
}

pub fn notices_field_priority(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Priority",
        Lang::Si => "ප්‍රමුඛතාව",
    }
}

pub fn notices_err_title_required(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Please enter what the store needs.",
        Lang::Si => "කරුණාකර ගබඩාවට අවශ්‍ය දෙය ඇතුළත් කරන්න.",
    }
}

pub fn notices_err_title_len(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Message must be 120 characters or fewer.",
        Lang::Si => "අක්ෂර 120ට අඩුවෙන් ඇතුළත් කරන්න.",
    }
}

pub fn notices_toast_posted(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Store need posted.",
        Lang::Si => "දැනුම්දීම පළ කරන ලදී.",
    }
}

pub fn notices_toast_updated(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Store need updated.",
        Lang::Si => "දැනුම්දීම යාවත්කාලීන කරන ලදී.",
    }
}

pub fn notices_dialog_fulfill_title(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Mark as Fulfilled",
        Lang::Si => "ලැබුණු ලෙස සලකුණු කරන්න",
    }
}

pub fn notices_field_fulfill_note(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Fulfillment message (optional)",
        Lang::Si => "ලැබුණු විස්තර / පණිවිඩය (විකල්ප)",
    }
}

pub fn notices_hint_fulfill_note(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "e.g. Bought 2 boxes, placed in cupboard",
        Lang::Si => "උදා: පෙට්ටි 2ක් ගෙනත් කබඩ් එකේ තැබුවා",
    }
}

pub fn notices_label_fulfill_note(lang: Lang, msg: &str) -> String {
    match lang {
        Lang::En => format!("Fulfilled note: {}", msg),
        Lang::Si => format!("ලැබුණු පණිවිඩය: {}", msg),
    }
}

pub fn notices_err_fulfill_note_len(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Message must be 500 characters or fewer.",
        Lang::Si => "පණිවිඩය අක්ෂර 500ට අඩුවෙන් ඇතුළත් කරන්න.",
    }
}

pub fn notices_toast_fulfilled(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Request marked as fulfilled.",
        Lang::Si => "ඉල්ලීම ලැබුණු ලෙස සලකුණු කරන ලදී.",
    }
}

pub fn notices_banner_more(lang: Lang, count: usize) -> String {
    match lang {
        Lang::En => format!("+{} more", count),
        Lang::Si => format!("තවත් +{}", count),
    }
}

pub fn desc_section_daily(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Log what happened at the store today and add or remove Paddy, Rice, Rice Dust, or Husk. Every field is optional.",
        Lang::Si => "අද ගබඩාවේ සිදු වූ දේ සටහන් කර වී, සහල්, සහල් කුඩු හෝ දහයියා එකතු හෝ අඩු කරන්න. සියලු කොටු විකල්ප වේ.",
    }
}

pub fn daily_form_title(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Record Daily Update",
        Lang::Si => "දෛනික යාවත්කාලීනයක් එක් කරන්න",
    }
}

pub fn daily_btn_today(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Today",
        Lang::Si => "අද",
    }
}

pub fn daily_action_add(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "+ Add (In)",
        Lang::Si => "+ එකතු (ලැබීම්)",
    }
}

pub fn daily_action_remove(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "− Remove (Out)",
        Lang::Si => "− අඩු (නිකුත්)",
    }
}

pub fn daily_label_note(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "What happened at the store? (optional)",
        Lang::Si => "ගබඩාවේ සිදු වූ දෙය (විකල්ප)",
    }
}

pub fn daily_presets(lang: Lang) -> [&'static str; 5] {
    match lang {
        Lang::En => [
            "Morning offering",
            "Sent to Aramaya",
            "Sent to Kitchen",
            "Spoiled / damaged",
            "Given away",
        ],
        Lang::Si => [
            "උදෑසන දානය",
            "ආරාමයට යැව්වා",
            "මුළුතැන්ගෙයට යැව්වා",
            "නරක් වූ / හානි",
            "ලබා දුන්නා",
        ],
    }
}

pub fn daily_queue_title(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Items ready to save:",
        Lang::Si => "සුරැකීමට සූදානම් අයිතම:",
    }
}

pub fn daily_btn_add_another(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "+ Add Another",
        Lang::Si => "+ තවත් එක් කරන්න",
    }
}

pub fn daily_btn_save(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Save Update",
        Lang::Si => "සුරකින්න",
    }
}

pub fn daily_btn_save_anyway(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Save Anyway",
        Lang::Si => "කෙසේ හෝ සුරකින්න",
    }
}

pub fn daily_activity_title(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Activity on This Day",
        Lang::Si => "මෙම දිනයේ සිදුවීම්",
    }
}

pub fn daily_empty_day(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "No entries recorded on this date yet.",
        Lang::Si => "මෙම දිනයේ තවම සටහන් නැත.",
    }
}

pub fn daily_warn_short_title(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Recorded Stock Is Lower",
        Lang::Si => "සටහන් තොගය අඩුයි",
    }
}

pub fn daily_warn_short_msg(lang: Lang, lines: &str) -> String {
    match lang {
        Lang::En => format!("Removing this would make recorded stock negative:\n\n{}\n\nSave anyway?", lines),
        Lang::Si => format!("මෙය අඩු කළහොත් සටහන් තොගය සෘණ වේ:\n\n{}\n\nකෙසේ හෝ සුරකින්නද?", lines),
    }
}

pub fn daily_err_invalid_number(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Enter a valid non-negative number.",
        Lang::Si => "නිවැරදි සෘණ නොවන අංකයක් ඇතුළත් කරන්න.",
    }
}

pub fn daily_toast_queued(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Added to update batch.",
        Lang::Si => "ලැයිස්තුවට එක් කරන ලදී.",
    }
}

pub fn daily_toast_saved(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Daily update saved.",
        Lang::Si => "දෛනික යාවත්කාලීනය සුරකින ලදී.",
    }
}

// ===== Aramaya Rice Needs Dashboard =====

pub fn rn_title(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Rice Needs",
        Lang::Si => "සහල් අවශ්‍යතා",
    }
}

pub fn rn_desc(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Track rice requested by the Aramaya, mark deliveries fulfilled with notes and dates, and optionally deduct shipped rice from store stock.",
        Lang::Si => "ආරාමයෙන් ඉල්ලූ සහල් ප්‍රමාණයන් නිරීක්ෂණය කරන්න, දිනය සහ සටහන් සමඟ ලැබුණු බව සලකුණු කරන්න, සහ අවශ්‍ය නම් ගබඩා තොගයෙන් ස්වයංක්‍රීයව අඩු කරන්න.",
    }
}

pub fn rn_kpi_pending(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Pending",
        Lang::Si => "ඉතිරි",
    }
}

pub fn rn_kpi_count(lang: Lang, count: usize) -> String {
    match lang {
        Lang::En => format!("{} requests", count),
        Lang::Si => format!("ඉල්ලීම් {}", count),
    }
}

pub fn rn_kpi_month(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "This Month",
        Lang::Si => "මෙම මාසය",
    }
}

pub fn rn_kpi_fulfilled_label(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "fulfilled",
        Lang::Si => "ලබා දුන්",
    }
}

pub fn rn_kpi_store(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Store Rice",
        Lang::Si => "ගබඩා සහල්",
    }
}

pub fn rn_short_by(lang: Lang, amt: &str) -> String {
    match lang {
        Lang::En => format!("Short by {}", amt),
        Lang::Si => format!("{} මදියි", amt),
    }
}

pub fn rn_enough_short(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Enough in store",
        Lang::Si => "තොගය ඇති",
    }
}

pub fn rn_no_open_short(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "All clear",
        Lang::Si => "සම්පූර්ණයි",
    }
}

pub fn rn_readiness_short(lang: Lang, store: &str, pending: &str, short: &str) -> String {
    match lang {
        Lang::En => format!("Store has {} · Pending {} (short by {} — mill more paddy soon)", store, pending, short),
        Lang::Si => format!("ගබඩාවේ {} ඇත · ඉතිරි ඉල්ලීම් {} ({} මදියි — වී කොටන්න)", store, pending, short),
    }
}

pub fn rn_readiness_ok(lang: Lang, store: &str, pending: &str) -> String {
    match lang {
        Lang::En => format!("Store has {} · Enough to cover {} pending", store, pending),
        Lang::Si => format!("ගබඩාවේ {} ඇත · ඉතිරි ඉල්ලීම් {} සඳහා ප්‍රමාණවත්", store, pending),
    }
}

pub fn rn_btn_add(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "+ Request Rice",
        Lang::Si => "+ සහල් ඉල්ලීමක් එක් කරන්න",
    }
}

pub fn rn_tab_pending(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Pending",
        Lang::Si => "ඉතිරි",
    }
}

pub fn rn_tab_fulfilled(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Fulfilled",
        Lang::Si => "ලබා දුන්",
    }
}

pub fn rn_tab_all(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "All",
        Lang::Si => "සියල්ල",
    }
}

pub fn rn_empty_pending(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "No pending rice requests right now.",
        Lang::Si => "දැනට ඉතිරි සහල් ඉල්ලීම් නැත.",
    }
}

pub fn rn_empty_fulfilled(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "No fulfilled rice requests yet.",
        Lang::Si => "තවම සම්පූර්ණ කළ සහල් ඉල්ලීම් නැත.",
    }
}

pub fn rn_status_pending(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Pending",
        Lang::Si => "ඉතිරි",
    }
}

pub fn rn_status_partial(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Partial",
        Lang::Si => "කොටසක්",
    }
}

pub fn rn_status_fulfilled(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Fulfilled",
        Lang::Si => "ලබා දුන්",
    }
}

pub fn rn_partial_fmt(lang: Lang, delivered: &str, total: &str, left: &str) -> String {
    match lang {
        Lang::En => format!("Delivered {} / {} · {} left", delivered, total, left),
        Lang::Si => format!("යැවූ {} / {} · තව {} ඉතිරි", delivered, total, left),
    }
}

pub fn rn_date_requested(lang: Lang, d: &str) -> String {
    match lang {
        Lang::En => format!("Requested: {}", d),
        Lang::Si => format!("ඉල්ලූ දිනය: {}", d),
    }
}

pub fn rn_date_due(lang: Lang, d: &str) -> String {
    match lang {
        Lang::En => format!("Due: {}", d),
        Lang::Si => format!("අවශ්‍ය දිනය: {}", d),
    }
}

pub fn rn_date_fulfilled(lang: Lang, d: &str) -> String {
    match lang {
        Lang::En => format!("Fulfilled: {}", d),
        Lang::Si => format!("ලබා දුන් දිනය: {}", d),
    }
}

pub fn rn_overdue_days(lang: Lang, days: i64) -> String {
    match lang {
        Lang::En => format!("{}d overdue", days),
        Lang::Si => format!("දින {} පමායි", days),
    }
}

pub fn rn_due_in_days(lang: Lang, days: i64) -> String {
    match lang {
        Lang::En => format!("in {}d", days),
        Lang::Si => format!("තව දින {}", days),
    }
}

pub fn rn_by_req(lang: Lang, who: &str) -> String {
    match lang {
        Lang::En => format!("By {}", who),
        Lang::Si => format!("ඉල්ලුවේ {}", who),
    }
}

pub fn rn_by_ful(lang: Lang, who: &str) -> String {
    match lang {
        Lang::En => format!("Fulfilled by {}", who),
        Lang::Si => format!("ලබා දුන්නේ {}", who),
    }
}

pub fn rn_toast_reopened(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Request reopened. Delete any auto-created Rice Out entry from History if needed.",
        Lang::Si => "ඉල්ලීම නැවත විවෘත කළා. ස්වයංක්‍රීයව සෑදූ සහල් නිකුත් සටහනක් ඇත්නම් ඉතිහාසයෙන් මකන්න.",
    }
}

pub fn rn_toast_partial_saved(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Partial delivery recorded.",
        Lang::Si => "කොටසක් ලබා දුන් බව සුරැකුණි.",
    }
}

pub fn rn_label_delivered_now(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Quantity Delivered Now (kg)",
        Lang::Si => "දැන් ලබා දුන් ප්‍රමාණය (kg)",
    }
}

pub fn rn_label_fulfilled_date(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Fulfilled Date (yyyy-MM-dd)",
        Lang::Si => "ලබා දුන් දිනය (yyyy-MM-dd)",
    }
}

pub fn rn_label_fulfilled_kg(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Fulfilled Quantity (kg, optional)",
        Lang::Si => "ලබා දුන් ප්‍රමාණය (kg, විකල්ප)",
    }
}

pub fn rn_chk_auto_deduct(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Also record as Rice Out → Aramaya in store ledger",
        Lang::Si => "ගබඩා ලෙජරයේ සහල් නිකුත් → ආරාමය ලෙසද සටහන් කරන්න",
    }
}

pub fn rn_label_req_date(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Requested Date (yyyy-MM-dd)",
        Lang::Si => "ඉල්ලූ දිනය (yyyy-MM-dd)",
    }
}

pub fn rn_label_due_date(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Needed By / Due Date (optional)",
        Lang::Si => "අවශ්‍ය දිනය (විකල්ප)",
    }
}

pub fn rn_presets(lang: Lang) -> [&'static str; 3] {
    match lang {
        Lang::En => ["Katina", "Poya day", "Dakkhineyyo"],
        Lang::Si => ["කඨින පින්කම", "පෝය දිනය", "දක්ඛිණෙය්‍යෝ"],
    }
}

pub fn rn_home_all_fulfilled(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "All requests fulfilled ✓ · Click to open dashboard",
        Lang::Si => "සියලු ඉල්ලීම් සම්පූර්ණයි ✓ · පුවරුවට ක්ලික් කරන්න",
    }
}

pub fn rn_home_pending(lang: Lang, count: usize, rem: &str) -> String {
    match lang {
        Lang::En => format!("{} pending · {} remaining", count, rem),
        Lang::Si => format!("ඉල්ලීම් {} ඉතිරි · {}", count, rem),
    }
}

pub fn rn_home_pending_short(lang: Lang, count: usize, rem: &str) -> String {
    match lang {
        Lang::En => format!("{} pending · {}", count, rem),
        Lang::Si => format!("ඉතිරි {} · {}", count, rem),
    }
}

pub fn rn_home_overdue_suffix(lang: Lang, overdue: usize) -> String {
    match lang {
        Lang::En => format!(" · {} overdue", overdue),
        Lang::Si => format!(" · {} පමායි", overdue),
    }
}
