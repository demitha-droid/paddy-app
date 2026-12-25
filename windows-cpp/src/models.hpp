#pragma once

#include <cstdint>
#include <optional>
#include <string>
#include <vector>

namespace ps {

enum class Lang { En, Si };

enum class ThemeMode { Default, Light, Amoled };

enum class Section {
    Dashboard,
    RiceNeeds,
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
    Backup,
    Settings
};

enum class Commodity { Paddy, Rice, Broken, Husk };

inline const char* commodity_db_value(Commodity c) {
    switch (c) {
        case Commodity::Paddy:  return "PADDY";
        case Commodity::Rice:   return "RICE";
        case Commodity::Broken: return "BROKEN";
        case Commodity::Husk:   return "HUSK";
    }
    return "PADDY";
}

inline std::optional<Commodity> commodity_from_db(const std::string& s) {
    if (s == "PADDY")  return Commodity::Paddy;
    if (s == "RICE")   return Commodity::Rice;
    if (s == "BROKEN") return Commodity::Broken;
    if (s == "HUSK")   return Commodity::Husk;
    return std::nullopt;
}

enum class LedgerKind {
    PaddyIn,
    RiceIn,
    RiceOut,
    BrokenOut,
    HuskOut,
    MillingPaddyOut,
    MillingRiceIn,
    MillingBrokenIn,
    MillingHuskIn,
    Correction
};

inline const char* ledger_kind_db_value(LedgerKind k) {
    switch (k) {
        case LedgerKind::PaddyIn:         return "PADDY_IN";
        case LedgerKind::RiceIn:          return "RICE_IN";
        case LedgerKind::RiceOut:         return "RICE_OUT";
        case LedgerKind::BrokenOut:       return "BROKEN_OUT";
        case LedgerKind::HuskOut:         return "HUSK_OUT";
        case LedgerKind::MillingPaddyOut: return "MILLING_PADDY_OUT";
        case LedgerKind::MillingRiceIn:   return "MILLING_RICE_IN";
        case LedgerKind::MillingBrokenIn: return "MILLING_BROKEN_IN";
        case LedgerKind::MillingHuskIn:   return "MILLING_HUSK_IN";
        case LedgerKind::Correction:      return "CORRECTION";
    }
    return "CORRECTION";
}

inline std::optional<LedgerKind> ledger_kind_from_db(const std::string& s) {
    if (s == "PADDY_IN")          return LedgerKind::PaddyIn;
    if (s == "RICE_IN")           return LedgerKind::RiceIn;
    if (s == "RICE_OUT")          return LedgerKind::RiceOut;
    if (s == "BROKEN_OUT")        return LedgerKind::BrokenOut;
    if (s == "HUSK_OUT")          return LedgerKind::HuskOut;
    if (s == "MILLING_PADDY_OUT") return LedgerKind::MillingPaddyOut;
    if (s == "MILLING_RICE_IN")   return LedgerKind::MillingRiceIn;
    if (s == "MILLING_BROKEN_IN") return LedgerKind::MillingBrokenIn;
    if (s == "MILLING_HUSK_IN")   return LedgerKind::MillingHuskIn;
    if (s == "CORRECTION")        return LedgerKind::Correction;
    return std::nullopt;
}

struct StockBalances {
    double paddy_kg = 0.0;
    int64_t paddy_bags = 0;
    double rice_kg = 0.0;
    double broken_kg = 0.0;
    int64_t husk_bags = 0;
};

struct LedgerEntry {
    int64_t id = 0;
    std::optional<std::string> date;
    Commodity commodity = Commodity::Paddy;
    std::optional<double> delta_kg;
    std::optional<int64_t> delta_bags;
    LedgerKind kind = LedgerKind::Correction;
    std::optional<std::string> variety;
    std::optional<std::string> harvest_date;
    std::optional<std::string> destination;
    std::optional<std::string> note;
    std::optional<int64_t> milling_id;
    std::optional<std::string> donor_name;
    std::optional<std::string> donor_phone;
    std::optional<std::string> donor_address;
    bool operator==(const LedgerEntry&) const = default;
};

struct MillingRecord {
    int64_t id = 0;
    std::optional<std::string> date;
    std::optional<std::string> end_date;
    std::optional<std::string> variety;
    std::optional<double> paddy_kg;
    std::optional<int64_t> paddy_bags;
    std::optional<double> rice_kg;
    std::optional<double> broken_kg;
    std::optional<int64_t> husk_bags;
    std::optional<double> meter_start;
    std::optional<double> meter_end;
    bool service_done = false;
    std::optional<double> units_used() const;
    bool operator==(const MillingRecord&) const = default;
};

struct MillingDetail {
    MillingRecord milling;
    double milled_in_cycle_up_to_this_kg = 0.0;
    double milled_since_last_service_now_kg = 0.0;
};

struct HistoryItem {
    bool is_milling = false;
    LedgerEntry ledger;
    MillingRecord milling;
    int64_t max_ledger_id = 0;
};

struct PeriodSummary {
    std::string start_date;
    std::string end_date;
    std::optional<double> paddy_in_kg;
    std::optional<int64_t> paddy_in_bags;
    std::optional<double> rice_in_kg;
    std::optional<int64_t> rice_in_bags;
    std::optional<double> rice_out_kg;
    std::optional<double> broken_produced_kg;
    std::optional<double> broken_out_kg;
    std::optional<int64_t> husk_out_bags;
    int64_t milling_count = 0;
    std::optional<double> milling_paddy_kg;
    std::optional<int64_t> milling_paddy_bags;
    std::optional<double> milling_rice_kg;
    std::optional<double> milling_broken_kg;
    std::optional<int64_t> milling_husk_bags;
    std::optional<double> milling_units_used;
    int64_t service_count = 0;
    StockBalances balances;
    double milled_since_last_service_kg = 0.0;
    std::vector<MillingRecord> milling_sessions;
};

enum class NoticePriority { Normal, Urgent };

inline const char* notice_priority_db_value(NoticePriority p) {
    return p == NoticePriority::Urgent ? "URGENT" : "NORMAL";
}
inline NoticePriority notice_priority_from_db(const std::string& s) {
    return s == "URGENT" ? NoticePriority::Urgent : NoticePriority::Normal;
}

enum class NoticeStatus { Open, Fulfilled };

inline const char* notice_status_db_value(NoticeStatus st) {
    return st == NoticeStatus::Fulfilled ? "FULFILLED" : "OPEN";
}
inline NoticeStatus notice_status_from_db(const std::string& s) {
    return s == "FULFILLED" ? NoticeStatus::Fulfilled : NoticeStatus::Open;
}

struct StoreNotice {
    std::string id;
    std::string title;
    std::optional<std::string> note;
    NoticePriority priority = NoticePriority::Normal;
    NoticeStatus status = NoticeStatus::Open;
    std::optional<std::string> created_by;
    int64_t created_at = 0;
    int64_t updated_at = 0;
    std::optional<std::string> resolved_by;
    std::optional<int64_t> resolved_at;
    std::optional<std::string> resolved_note;
    bool operator==(const StoreNotice&) const = default;
};

struct MeterReading {
    std::string id;
    std::string start_date;
    std::optional<std::string> end_date;
    std::optional<double> meter_start;
    std::optional<double> meter_end;
    double kwh = 0.0;
    std::optional<double> rice_kg;
    std::optional<std::string> note;
    int64_t updated_at = 0;
    bool operator==(const MeterReading&) const = default;
};

struct KwhDisplayReading {
    std::string key;
    bool is_from_milling = false;
    std::optional<int64_t> milling_id;
    std::optional<std::string> standalone_id;
    std::optional<std::string> start_date;
    std::optional<std::string> end_date;
    std::optional<double> meter_start;
    std::optional<double> meter_end;
    double kwh = 0.0;
    std::optional<double> rice_kg;
    std::optional<std::string> note;
    int64_t updated_at = 0;
};

enum class AramayaNeedStatus { Open, Fulfilled };

inline const char* aramaya_status_db_value(AramayaNeedStatus st) {
    return st == AramayaNeedStatus::Fulfilled ? "FULFILLED" : "OPEN";
}
inline AramayaNeedStatus aramaya_status_from_db(const std::string& s) {
    return s == "FULFILLED" ? AramayaNeedStatus::Fulfilled : AramayaNeedStatus::Open;
}

struct AramayaRiceNeed {
    std::string id;
    double kg = 0.0;
    std::optional<std::string> date;
    std::optional<std::string> note;
    int64_t updated_at = 0;
    AramayaNeedStatus status = AramayaNeedStatus::Open;
    NoticePriority priority = NoticePriority::Normal;
    std::optional<std::string> due_date;
    std::optional<std::string> variety;
    std::optional<std::string> requested_by;
    std::optional<double> fulfilled_kg;
    std::optional<std::string> fulfilled_date;
    std::optional<std::string> fulfilled_by;
    std::optional<int64_t> fulfilled_at;
    std::optional<std::string> fulfilled_note;

    double remaining_kg() const {
        if (status == AramayaNeedStatus::Fulfilled) return 0.0;
        double rem = kg - fulfilled_kg.value_or(0.0);
        return rem > 0.0 ? rem : 0.0;
    }
    bool operator==(const AramayaRiceNeed&) const = default;
};

struct AramayaRiceMeterState {
    std::vector<AramayaRiceNeed> needs;
    double total_needed_kg = 0.0;
    double total_sent_kg = 0.0;
    size_t pending_count = 0;
    double pending_remaining_kg = 0.0;
    size_t fulfilled_count = 0;
    double fulfilled_this_month_kg = 0.0;
    double store_rice_kg = 0.0;
    bool has_urgent_open = false;
    size_t overdue_count = 0;

    double balance_kg() const { return total_sent_kg - total_needed_kg; }
};

struct DailyUpdateItem {
    Commodity commodity = Commodity::Paddy;
    bool is_add = true;
    std::optional<double> weight_kg;
    std::optional<int64_t> bags;
    std::optional<std::string> variety;
    std::optional<std::string> destination;
    std::optional<std::string> note;
};

struct BackupSnapshot {
    std::vector<MillingRecord> millings;
    std::vector<LedgerEntry> ledger_entries;
    std::vector<StoreNotice> notices;
    bool includes_notices = true;
    std::vector<MeterReading> meter_readings;
    bool includes_meter_readings = true;
    std::vector<AramayaRiceNeed> aramaya_needs;
    bool includes_aramaya_needs = true;
};

struct AppPrefs {
    Lang lang = Lang::En;
    ThemeMode theme = ThemeMode::Default;
    std::vector<std::string> custom_paddy_varieties;
    std::vector<std::string> custom_rice_varieties;
    std::vector<std::string> hidden_paddy_varieties;
    std::vector<std::string> hidden_rice_varieties;
    std::optional<std::vector<std::string>> rice_destinations;
    int64_t last_seen_notices_at = 0;
};

} // namespace ps
