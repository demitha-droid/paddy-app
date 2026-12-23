use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lang {
    En,
    Si,
}

impl Default for Lang {
    fn default() -> Self {
        Self::En
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    Default,
    Light,
    Amoled,
}

impl Default for ThemeMode {
    fn default() -> Self {
        Self::Default
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Section {
    Dashboard,
    DailyUpdates,
    Paddy,
    Rice,
    Broken,
    Husk,
    Milling,
    Summary,
    History,
    Report,
    MeterReading,
    RiceNeeds,
    Backup,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Commodity {
    Paddy,
    Rice,
    Broken,
    Husk,
}

impl Commodity {
    pub fn db_value(self) -> &'static str {
        match self {
            Self::Paddy => "PADDY",
            Self::Rice => "RICE",
            Self::Broken => "BROKEN",
            Self::Husk => "HUSK",
        }
    }

    pub fn from_db(s: &str) -> Option<Self> {
        match s {
            "PADDY" => Some(Self::Paddy),
            "RICE" => Some(Self::Rice),
            "BROKEN" => Some(Self::Broken),
            "HUSK" => Some(Self::Husk),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LedgerKind {
    PaddyIn,
    RiceIn,
    RiceOut,
    BrokenOut,
    HuskOut,
    MillingPaddyOut,
    MillingRiceIn,
    MillingBrokenIn,
    MillingHuskIn,
    Correction,
}

impl LedgerKind {
    pub fn db_value(self) -> &'static str {
        match self {
            Self::PaddyIn => "PADDY_IN",
            Self::RiceIn => "RICE_IN",
            Self::RiceOut => "RICE_OUT",
            Self::BrokenOut => "BROKEN_OUT",
            Self::HuskOut => "HUSK_OUT",
            Self::MillingPaddyOut => "MILLING_PADDY_OUT",
            Self::MillingRiceIn => "MILLING_RICE_IN",
            Self::MillingBrokenIn => "MILLING_BROKEN_IN",
            Self::MillingHuskIn => "MILLING_HUSK_IN",
            Self::Correction => "CORRECTION",
        }
    }

    pub fn from_db(s: &str) -> Option<Self> {
        match s {
            "PADDY_IN" => Some(Self::PaddyIn),
            "RICE_IN" => Some(Self::RiceIn),
            "RICE_OUT" => Some(Self::RiceOut),
            "BROKEN_OUT" => Some(Self::BrokenOut),
            "HUSK_OUT" => Some(Self::HuskOut),
            "MILLING_PADDY_OUT" => Some(Self::MillingPaddyOut),
            "MILLING_RICE_IN" => Some(Self::MillingRiceIn),
            "MILLING_BROKEN_IN" => Some(Self::MillingBrokenIn),
            "MILLING_HUSK_IN" => Some(Self::MillingHuskIn),
            "CORRECTION" => Some(Self::Correction),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct StockBalances {
    pub paddy_kg: f64,
    pub paddy_bags: i64,
    pub rice_kg: f64,
    pub broken_kg: f64,
    pub husk_bags: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LedgerEntry {
    pub id: i64,
    pub date: Option<String>,
    pub commodity: Commodity,
    pub delta_kg: Option<f64>,
    pub delta_bags: Option<i64>,
    pub kind: LedgerKind,
    pub variety: Option<String>,
    pub harvest_date: Option<String>,
    pub destination: Option<String>,
    pub note: Option<String>,
    pub milling_id: Option<i64>,
    pub donor_name: Option<String>,
    pub donor_phone: Option<String>,
    pub donor_address: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MillingRecord {
    pub id: i64,
    pub date: Option<String>,
    pub end_date: Option<String>,
    pub variety: Option<String>,
    pub paddy_kg: Option<f64>,
    pub paddy_bags: Option<i64>,
    pub rice_kg: Option<f64>,
    pub broken_kg: Option<f64>,
    pub husk_bags: Option<i64>,
    pub meter_start: Option<f64>,
    pub meter_end: Option<f64>,
    pub service_done: bool,
}

impl MillingRecord {
    pub fn units_used(&self) -> Option<f64> {
        let s = self.meter_start?;
        let e = self.meter_end?;
        if e >= s {
            Some(((e - s) * 1000.0).round() / 1000.0)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MillingDetail {
    pub milling: MillingRecord,
    pub milled_in_cycle_up_to_this_kg: f64,
    pub milled_since_last_service_now_kg: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum HistoryItem {
    Ledger(LedgerEntry),
    Milling {
        milling: MillingRecord,
        max_ledger_id: i64,
    },
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PeriodSummary {
    pub start_date: String,
    pub end_date: String,
    pub paddy_in_kg: Option<f64>,
    pub paddy_in_bags: Option<i64>,
    pub rice_in_kg: Option<f64>,
    pub rice_in_bags: Option<i64>,
    pub rice_out_kg: Option<f64>,
    pub broken_produced_kg: Option<f64>,
    pub broken_out_kg: Option<f64>,
    pub husk_out_bags: Option<i64>,
    pub milling_count: i64,
    pub milling_paddy_kg: Option<f64>,
    pub milling_paddy_bags: Option<i64>,
    pub milling_rice_kg: Option<f64>,
    pub milling_broken_kg: Option<f64>,
    pub milling_husk_bags: Option<i64>,
    pub milling_units_used: Option<f64>,
    pub service_count: i64,
    pub balances: StockBalances,
    pub milled_since_last_service_kg: f64,
    pub milling_sessions: Vec<MillingRecord>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NoticePriority {
    Normal,
    Urgent,
}

impl NoticePriority {
    pub fn db_value(self) -> &'static str {
        match self {
            Self::Normal => "NORMAL",
            Self::Urgent => "URGENT",
        }
    }

    pub fn from_db(s: &str) -> Self {
        if s == "URGENT" {
            Self::Urgent
        } else {
            Self::Normal
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NoticeStatus {
    Open,
    Fulfilled,
}

impl NoticeStatus {
    pub fn db_value(self) -> &'static str {
        match self {
            Self::Open => "OPEN",
            Self::Fulfilled => "FULFILLED",
        }
    }

    pub fn from_db(s: &str) -> Self {
        if s == "FULFILLED" {
            Self::Fulfilled
        } else {
            Self::Open
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoreNotice {
    pub id: String,
    pub title: String,
    pub note: Option<String>,
    pub priority: NoticePriority,
    pub status: NoticeStatus,
    pub created_by: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
    pub resolved_by: Option<String>,
    pub resolved_at: Option<i64>,
    pub resolved_note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MeterReading {
    pub id: String,
    pub start_date: String,
    pub end_date: Option<String>,
    pub meter_start: Option<f64>,
    pub meter_end: Option<f64>,
    pub kwh: f64,
    pub rice_kg: Option<f64>,
    pub note: Option<String>,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KwhDisplayReading {
    pub key: String,
    pub is_from_milling: bool,
    pub milling_id: Option<i64>,
    pub standalone_id: Option<String>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub meter_start: Option<f64>,
    pub meter_end: Option<f64>,
    pub kwh: f64,
    pub rice_kg: Option<f64>,
    pub note: Option<String>,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AramayaNeedStatus {
    Open,
    Fulfilled,
}

impl Default for AramayaNeedStatus {
    fn default() -> Self {
        Self::Open
    }
}

impl AramayaNeedStatus {
    pub fn db_value(self) -> &'static str {
        match self {
            Self::Open => "OPEN",
            Self::Fulfilled => "FULFILLED",
        }
    }

    pub fn from_db(s: &str) -> Self {
        if s == "FULFILLED" {
            Self::Fulfilled
        } else {
            Self::Open
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AramayaRiceNeed {
    pub id: String,
    pub kg: f64,
    pub date: Option<String>,
    pub note: Option<String>,
    pub updated_at: i64,
    #[serde(default)]
    pub status: AramayaNeedStatus,
    #[serde(default = "default_notice_priority")]
    pub priority: NoticePriority,
    #[serde(default)]
    pub due_date: Option<String>,
    #[serde(default)]
    pub variety: Option<String>,
    #[serde(default)]
    pub requested_by: Option<String>,
    #[serde(default)]
    pub fulfilled_kg: Option<f64>,
    #[serde(default)]
    pub fulfilled_date: Option<String>,
    #[serde(default)]
    pub fulfilled_by: Option<String>,
    #[serde(default)]
    pub fulfilled_at: Option<i64>,
    #[serde(default)]
    pub fulfilled_note: Option<String>,
}

fn default_notice_priority() -> NoticePriority {
    NoticePriority::Normal
}

impl AramayaRiceNeed {
    pub fn remaining_kg(&self) -> f64 {
        if self.status == AramayaNeedStatus::Fulfilled {
            0.0
        } else {
            (self.kg - self.fulfilled_kg.unwrap_or(0.0)).max(0.0)
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AramayaRiceMeterState {
    pub needs: Vec<AramayaRiceNeed>,
    pub total_needed_kg: f64,
    pub total_sent_kg: f64,
    pub pending_count: usize,
    pub pending_remaining_kg: f64,
    pub fulfilled_count: usize,
    pub fulfilled_this_month_kg: f64,
    pub store_rice_kg: f64,
    pub has_urgent_open: bool,
    pub overdue_count: usize,
}

impl Default for AramayaRiceMeterState {
    fn default() -> Self {
        Self {
            needs: Vec::new(),
            total_needed_kg: 0.0,
            total_sent_kg: 0.0,
            pending_count: 0,
            pending_remaining_kg: 0.0,
            fulfilled_count: 0,
            fulfilled_this_month_kg: 0.0,
            store_rice_kg: 0.0,
            has_urgent_open: false,
            overdue_count: 0,
        }
    }
}

impl AramayaRiceMeterState {
    /// Positive = surplus shipped beyond target; negative = still needed.
    #[allow(dead_code)]
    pub fn balance_kg(&self) -> f64 {
        self.total_sent_kg - self.total_needed_kg
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DailyUpdateItem {
    pub commodity: Commodity,
    pub is_add: bool,
    pub weight_kg: Option<f64>,
    pub bags: Option<i64>,
    pub variety: Option<String>,
    pub destination: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BackupSnapshot {
    pub millings: Vec<MillingRecord>,
    pub ledger_entries: Vec<LedgerEntry>,
    pub notices: Vec<StoreNotice>,
    pub includes_notices: bool,
    pub meter_readings: Vec<MeterReading>,
    pub includes_meter_readings: bool,
    pub aramaya_needs: Vec<AramayaRiceNeed>,
    pub includes_aramaya_needs: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AppPrefs {
    pub lang: Lang,
    pub theme: ThemeMode,
    #[serde(default)]
    pub custom_paddy_varieties: Vec<String>,
    #[serde(default)]
    pub custom_rice_varieties: Vec<String>,
    #[serde(default)]
    pub hidden_paddy_varieties: Vec<String>,
    #[serde(default)]
    pub hidden_rice_varieties: Vec<String>,
    #[serde(default)]
    pub rice_destinations: Option<Vec<String>>,
    #[serde(default)]
    pub last_seen_notices_at: i64,
}
