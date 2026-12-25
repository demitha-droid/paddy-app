#include "db.hpp"
#include "formatters.hpp"
#include "validation.hpp"

#include <algorithm>
#include <filesystem>

namespace ps {

static std::optional<std::string> col_opt_str(sqlite3_stmt* st, int idx) {
    if (sqlite3_column_type(st, idx) == SQLITE_NULL) return std::nullopt;
    const unsigned char* txt = sqlite3_column_text(st, idx);
    if (!txt) return std::nullopt;
    return std::string(reinterpret_cast<const char*>(txt));
}
static std::string col_str(sqlite3_stmt* st, int idx) {
    return col_opt_str(st, idx).value_or("");
}
static std::optional<double> col_opt_dbl(sqlite3_stmt* st, int idx) {
    if (sqlite3_column_type(st, idx) == SQLITE_NULL) return std::nullopt;
    return validation::round_kg(sqlite3_column_double(st, idx));
}
static std::optional<int64_t> col_opt_i64(sqlite3_stmt* st, int idx) {
    if (sqlite3_column_type(st, idx) == SQLITE_NULL) return std::nullopt;
    return sqlite3_column_int64(st, idx);
}
static void bind_opt_str(sqlite3_stmt* st, int idx, const std::optional<std::string>& v) {
    if (!v || v->empty()) sqlite3_bind_null(st, idx);
    else sqlite3_bind_text(st, idx, v->c_str(), static_cast<int>(v->size()), SQLITE_TRANSIENT);
}
static void bind_opt_dbl(sqlite3_stmt* st, int idx, const std::optional<double>& v) {
    if (!v) sqlite3_bind_null(st, idx);
    else sqlite3_bind_double(st, idx, validation::round_kg(*v));
}
static void bind_opt_i64(sqlite3_stmt* st, int idx, const std::optional<int64_t>& v) {
    if (!v) sqlite3_bind_null(st, idx);
    else sqlite3_bind_int64(st, idx, *v);
}

StoreDb::~StoreDb() { close(); }
StoreDb::StoreDb(StoreDb&& other) noexcept : db_(other.db_) { other.db_ = nullptr; }
StoreDb& StoreDb::operator=(StoreDb&& other) noexcept {
    if (this != &other) { close(); db_ = other.db_; other.db_ = nullptr; }
    return *this;
}
void StoreDb::close() {
    if (db_) { sqlite3_close(db_); db_ = nullptr; }
}

bool StoreDb::exec(const char* sql, std::string& err) const {
    char* msg = nullptr;
    int rc = sqlite3_exec(db_, sql, nullptr, nullptr, &msg);
    if (rc != SQLITE_OK) {
        err = msg ? msg : sqlite3_errmsg(db_);
        if (msg) sqlite3_free(msg);
        return false;
    }
    return true;
}

bool StoreDb::open(const std::string& path, std::string& err) {
    close();
    std::filesystem::path p(path);
    if (p.has_parent_path()) {
        std::error_code ec;
        std::filesystem::create_directories(p.parent_path(), ec);
    }
    if (sqlite3_open(path.c_str(), &db_) != SQLITE_OK) {
        err = db_ ? sqlite3_errmsg(db_) : "Failed to open SQLite DB";
        close();
        return false;
    }
    return init_schema(err);
}

bool StoreDb::open_in_memory(std::string& err) {
    close();
    if (sqlite3_open(":memory:", &db_) != SQLITE_OK) {
        err = "Failed to open in-memory SQLite DB";
        close();
        return false;
    }
    return init_schema(err);
}

bool StoreDb::has_column(const char* table, const char* col) const {
    std::string sql = std::string("PRAGMA table_info(") + table + ")";
    sqlite3_stmt* st = nullptr;
    if (sqlite3_prepare_v2(db_, sql.c_str(), -1, &st, nullptr) != SQLITE_OK) return false;
    bool found = false;
    while (sqlite3_step(st) == SQLITE_ROW) {
        if (col_str(st, 1) == col) { found = true; break; }
    }
    sqlite3_finalize(st);
    return found;
}

bool StoreDb::init_schema(std::string& err) {
    exec("PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON;", err);
    int user_version = 0;
    {
        sqlite3_stmt* st = nullptr;
        if (sqlite3_prepare_v2(db_, "PRAGMA user_version", -1, &st, nullptr) == SQLITE_OK) {
            if (sqlite3_step(st) == SQLITE_ROW) user_version = sqlite3_column_int(st, 0);
            sqlite3_finalize(st);
        }
    }
    bool has_milling = false;
    {
        sqlite3_stmt* st = nullptr;
        if (sqlite3_prepare_v2(db_, "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='milling')", -1, &st, nullptr) == SQLITE_OK) {
            if (sqlite3_step(st) == SQLITE_ROW) has_milling = sqlite3_column_int(st, 0) != 0;
            sqlite3_finalize(st);
        }
    }
    if (!has_milling) {
        const char* ddl = R"SQL(
            CREATE TABLE milling (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                date TEXT, end_date TEXT, variety TEXT,
                paddy_kg REAL, paddy_bags INTEGER,
                rice_kg REAL, broken_kg REAL, husk_bags INTEGER,
                meter_start REAL, meter_end REAL,
                service_done INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE ledger (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                date TEXT, commodity TEXT NOT NULL,
                delta_kg REAL, delta_bags INTEGER,
                kind TEXT NOT NULL, variety TEXT, harvest_date TEXT,
                destination TEXT, note TEXT, milling_id INTEGER,
                donor_name TEXT, donor_phone TEXT, donor_address TEXT
            );
            CREATE INDEX IF NOT EXISTS idx_ledger_date ON ledger(date);
            CREATE INDEX IF NOT EXISTS idx_ledger_commodity ON ledger(commodity);
            CREATE INDEX IF NOT EXISTS idx_ledger_milling_id ON ledger(milling_id);
            CREATE INDEX IF NOT EXISTS idx_milling_date ON milling(date);
            CREATE TABLE IF NOT EXISTS notices (
                id TEXT PRIMARY KEY, title TEXT NOT NULL, note TEXT,
                priority TEXT NOT NULL DEFAULT 'NORMAL', status TEXT NOT NULL DEFAULT 'OPEN',
                created_by TEXT, created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL,
                resolved_by TEXT, resolved_at INTEGER, resolved_note TEXT
            );
            CREATE INDEX IF NOT EXISTS idx_notices_status_time ON notices(status, updated_at DESC);
            CREATE TABLE IF NOT EXISTS meter_readings (
                id TEXT PRIMARY KEY, start_date TEXT NOT NULL, end_date TEXT,
                meter_start REAL, meter_end REAL, kwh REAL NOT NULL, rice_kg REAL,
                note TEXT, updated_at INTEGER NOT NULL DEFAULT 0
            );
            CREATE INDEX IF NOT EXISTS idx_meter_readings_date ON meter_readings(start_date ASC, updated_at ASC);
            CREATE TABLE IF NOT EXISTS aramaya_rice_needs (
                id TEXT PRIMARY KEY, kg REAL NOT NULL, date TEXT, note TEXT,
                updated_at INTEGER NOT NULL DEFAULT 0,
                status TEXT NOT NULL DEFAULT 'OPEN',
                priority TEXT NOT NULL DEFAULT 'NORMAL',
                due_date TEXT, variety TEXT, requested_by TEXT,
                fulfilled_kg REAL, fulfilled_date TEXT, fulfilled_by TEXT,
                fulfilled_at INTEGER, fulfilled_note TEXT
            );
            CREATE INDEX IF NOT EXISTS idx_aramaya_needs_time ON aramaya_rice_needs(updated_at DESC);
            PRAGMA user_version = 9;
        )SQL";
        return exec(ddl, err) && ensure_translation_cache_table(err);
    }

    // Additive migrations for existing v1-v8 databases
    if (user_version < 2) {
        for (const char* c : {"donor_name", "donor_phone", "donor_address"}) {
            if (!has_column("ledger", c)) {
                std::string sql = std::string("ALTER TABLE ledger ADD COLUMN ") + c + " TEXT";
                if (!exec(sql.c_str(), err)) return false;
            }
        }
    }
    if (user_version < 4) {
        if (!exec("CREATE TABLE IF NOT EXISTS notices (id TEXT PRIMARY KEY, title TEXT NOT NULL, note TEXT, priority TEXT NOT NULL DEFAULT 'NORMAL', status TEXT NOT NULL DEFAULT 'OPEN', created_by TEXT, created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL, resolved_by TEXT, resolved_at INTEGER, resolved_note TEXT);", err)) return false;
    }
    if (user_version < 5) {
        if (!exec("CREATE TABLE IF NOT EXISTS meter_readings (id TEXT PRIMARY KEY, start_date TEXT NOT NULL, end_date TEXT, meter_start REAL, meter_end REAL, kwh REAL NOT NULL, rice_kg REAL, note TEXT, updated_at INTEGER NOT NULL DEFAULT 0);", err)) return false;
    }
    if (user_version < 6) {
        if (!exec("CREATE TABLE IF NOT EXISTS aramaya_rice_needs (id TEXT PRIMARY KEY, kg REAL NOT NULL, date TEXT, note TEXT, updated_at INTEGER NOT NULL DEFAULT 0);", err)) return false;
    }
    if (user_version < 7 && !has_column("meter_readings", "rice_kg")) {
        if (!exec("ALTER TABLE meter_readings ADD COLUMN rice_kg REAL;", err)) return false;
    }
    if (user_version < 8 && !has_column("notices", "resolved_note")) {
        if (!exec("ALTER TABLE notices ADD COLUMN resolved_note TEXT;", err)) return false;
    }
    if (user_version < 9) {
        const std::pair<const char*, const char*> cols[] = {
            {"status", "TEXT NOT NULL DEFAULT 'OPEN'"}, {"priority", "TEXT NOT NULL DEFAULT 'NORMAL'"},
            {"due_date", "TEXT"}, {"variety", "TEXT"}, {"requested_by", "TEXT"},
            {"fulfilled_kg", "REAL"}, {"fulfilled_date", "TEXT"}, {"fulfilled_by", "TEXT"},
            {"fulfilled_at", "INTEGER"}, {"fulfilled_note", "TEXT"}
        };
        for (const auto& [col, decl] : cols) {
            if (!has_column("aramaya_rice_needs", col)) {
                std::string sql = std::string("ALTER TABLE aramaya_rice_needs ADD COLUMN ") + col + " " + decl;
                if (!exec(sql.c_str(), err)) return false;
            }
        }
        if (!exec("PRAGMA user_version = 9;", err)) return false;
    }
    return ensure_translation_cache_table(err);
}

LedgerEntry StoreDb::read_ledger(sqlite3_stmt* st) {
    LedgerEntry e;
    e.id = sqlite3_column_int64(st, 0);
    e.date = col_opt_str(st, 1);
    e.commodity = commodity_from_db(col_str(st, 2)).value_or(Commodity::Paddy);
    e.delta_kg = col_opt_dbl(st, 3);
    e.delta_bags = col_opt_i64(st, 4);
    e.kind = ledger_kind_from_db(col_str(st, 5)).value_or(LedgerKind::Correction);
    e.variety = col_opt_str(st, 6);
    e.harvest_date = col_opt_str(st, 7);
    e.destination = col_opt_str(st, 8);
    e.note = col_opt_str(st, 9);
    e.milling_id = col_opt_i64(st, 10);
    e.donor_name = col_opt_str(st, 11);
    e.donor_phone = col_opt_str(st, 12);
    e.donor_address = col_opt_str(st, 13);
    return e;
}

MillingRecord StoreDb::read_milling(sqlite3_stmt* st) {
    MillingRecord m;
    m.id = sqlite3_column_int64(st, 0);
    m.date = col_opt_str(st, 1);
    m.end_date = col_opt_str(st, 2);
    m.variety = col_opt_str(st, 3);
    m.paddy_kg = col_opt_dbl(st, 4);
    m.paddy_bags = col_opt_i64(st, 5);
    m.rice_kg = col_opt_dbl(st, 6);
    m.broken_kg = col_opt_dbl(st, 7);
    m.husk_bags = col_opt_i64(st, 8);
    m.meter_start = col_opt_dbl(st, 9);
    m.meter_end = col_opt_dbl(st, 10);
    m.service_done = sqlite3_column_int(st, 11) != 0;
    return m;
}

std::optional<double> MillingRecord::units_used() const {
    if (!meter_start || !meter_end) return std::nullopt;
    if (*meter_end < *meter_start) return std::nullopt;
    return validation::round_kg(*meter_end - *meter_start);
}

StoreNotice StoreDb::read_notice(sqlite3_stmt* st) {
    StoreNotice n;
    n.id = col_str(st, 0);
    n.title = col_str(st, 1);
    n.note = col_opt_str(st, 2);
    n.priority = notice_priority_from_db(col_str(st, 3));
    n.status = notice_status_from_db(col_str(st, 4));
    n.created_by = col_opt_str(st, 5);
    n.created_at = sqlite3_column_int64(st, 6);
    n.updated_at = sqlite3_column_int64(st, 7);
    n.resolved_by = col_opt_str(st, 8);
    n.resolved_at = col_opt_i64(st, 9);
    n.resolved_note = col_opt_str(st, 10);
    return n;
}

MeterReading StoreDb::read_meter(sqlite3_stmt* st) {
    MeterReading mr;
    mr.id = col_str(st, 0);
    mr.start_date = col_str(st, 1);
    mr.end_date = col_opt_str(st, 2);
    mr.meter_start = col_opt_dbl(st, 3);
    mr.meter_end = col_opt_dbl(st, 4);
    mr.kwh = validation::round_kg(sqlite3_column_double(st, 5));
    mr.rice_kg = col_opt_dbl(st, 6);
    mr.note = col_opt_str(st, 7);
    mr.updated_at = sqlite3_column_int64(st, 8);
    return mr;
}

AramayaRiceNeed StoreDb::read_aramaya(sqlite3_stmt* st) {
    AramayaRiceNeed an;
    an.id = col_str(st, 0);
    an.kg = validation::round_kg(sqlite3_column_double(st, 1));
    an.date = col_opt_str(st, 2);
    an.note = col_opt_str(st, 3);
    an.updated_at = sqlite3_column_int64(st, 4);
    an.status = aramaya_status_from_db(col_opt_str(st, 5).value_or("OPEN"));
    an.priority = notice_priority_from_db(col_opt_str(st, 6).value_or("NORMAL"));
    an.due_date = col_opt_str(st, 7);
    an.variety = col_opt_str(st, 8);
    an.requested_by = col_opt_str(st, 9);
    an.fulfilled_kg = col_opt_dbl(st, 10);
    an.fulfilled_date = col_opt_str(st, 11);
    an.fulfilled_by = col_opt_str(st, 12);
    an.fulfilled_at = col_opt_i64(st, 13);
    an.fulfilled_note = col_opt_str(st, 14);
    return an;
}

StockBalances StoreDb::get_balances() const {
    StockBalances b;
    sqlite3_stmt* st = nullptr;
    if (sqlite3_prepare_v2(db_, "SELECT commodity, COALESCE(SUM(delta_kg),0.0), COALESCE(SUM(delta_bags),0) FROM ledger GROUP BY commodity", -1, &st, nullptr) == SQLITE_OK) {
        while (sqlite3_step(st) == SQLITE_ROW) {
            auto c = commodity_from_db(col_str(st, 0));
            if (!c) continue;
            switch (*c) {
                case Commodity::Paddy:  b.paddy_kg = validation::round_kg(sqlite3_column_double(st, 1)); b.paddy_bags = sqlite3_column_int64(st, 2); break;
                case Commodity::Rice:   b.rice_kg = validation::round_kg(sqlite3_column_double(st, 1)); break;
                case Commodity::Broken: b.broken_kg = validation::round_kg(sqlite3_column_double(st, 1)); break;
                case Commodity::Husk:   b.husk_bags = sqlite3_column_int64(st, 2); break;
            }
        }
        sqlite3_finalize(st);
    }
    return b;
}

double StoreDb::get_machine_service_progress_kg() const {
    const char* sql = R"SQL(
        SELECT COALESCE(SUM(paddy_kg), 0.0) FROM milling
        WHERE (SELECT COUNT(*) FROM milling WHERE service_done = 1) = 0
           OR COALESCE(date, '') > (SELECT COALESCE(date, '') FROM milling WHERE service_done = 1 ORDER BY COALESCE(date, '') DESC, id DESC LIMIT 1)
           OR (COALESCE(date, '') = (SELECT COALESCE(date, '') FROM milling WHERE service_done = 1 ORDER BY COALESCE(date, '') DESC, id DESC LIMIT 1)
               AND id > (SELECT id FROM milling WHERE service_done = 1 ORDER BY COALESCE(date, '') DESC, id DESC LIMIT 1))
    )SQL";
    sqlite3_stmt* st = nullptr;
    double val = 0.0;
    if (sqlite3_prepare_v2(db_, sql, -1, &st, nullptr) == SQLITE_OK) {
        if (sqlite3_step(st) == SQLITE_ROW) val = validation::round_kg(sqlite3_column_double(st, 0));
        sqlite3_finalize(st);
    }
    return val;
}

bool StoreDb::insert_ledger_row(
    const std::optional<std::string>& date, Commodity c,
    std::optional<double> dkg, std::optional<int64_t> dbags,
    LedgerKind kind, const std::optional<std::string>& variety,
    const std::optional<std::string>& harvest_date,
    const std::optional<std::string>& destination,
    const std::optional<std::string>& note,
    std::optional<int64_t> milling_id,
    const std::optional<std::string>& donor_name,
    const std::optional<std::string>& donor_phone,
    const std::optional<std::string>& donor_address,
    int64_t& out_id, std::string& err
) {
    const char* sql = "INSERT INTO ledger (date, commodity, delta_kg, delta_bags, kind, variety, harvest_date, destination, note, milling_id, donor_name, donor_phone, donor_address) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)";
    sqlite3_stmt* st = nullptr;
    if (sqlite3_prepare_v2(db_, sql, -1, &st, nullptr) != SQLITE_OK) { err = sqlite3_errmsg(db_); return false; }
    bind_opt_str(st, 1, date);
    sqlite3_bind_text(st, 2, commodity_db_value(c), -1, SQLITE_STATIC);
    bind_opt_dbl(st, 3, dkg);
    bind_opt_i64(st, 4, dbags);
    sqlite3_bind_text(st, 5, ledger_kind_db_value(kind), -1, SQLITE_STATIC);
    bind_opt_str(st, 6, variety);
    bind_opt_str(st, 7, harvest_date);
    bind_opt_str(st, 8, destination);
    bind_opt_str(st, 9, note);
    bind_opt_i64(st, 10, milling_id);
    bind_opt_str(st, 11, donor_name);
    bind_opt_str(st, 12, donor_phone);
    bind_opt_str(st, 13, donor_address);
    bool ok = sqlite3_step(st) == SQLITE_DONE;
    if (!ok) err = sqlite3_errmsg(db_);
    else out_id = sqlite3_last_insert_rowid(db_);
    sqlite3_finalize(st);
    return ok;
}

bool StoreDb::add_paddy_in(const std::optional<std::string>& date, const std::optional<std::string>& harvest_date,
                           const std::optional<std::string>& variety, std::optional<double> kg,
                           std::optional<int64_t> bags, const std::optional<std::string>& donor_name,
                           const std::optional<std::string>& donor_phone, const std::optional<std::string>& donor_address,
                           const std::optional<std::string>& note, int64_t& out_id, std::string& err) {
    return insert_ledger_row(date, Commodity::Paddy, kg, bags, LedgerKind::PaddyIn, variety, harvest_date, std::nullopt, note, std::nullopt, donor_name, donor_phone, donor_address, out_id, err);
}

bool StoreDb::add_rice_in(const std::optional<std::string>& date, const std::optional<std::string>& variety,
                          std::optional<double> kg, std::optional<int64_t> bags,
                          const std::optional<std::string>& note, int64_t& out_id, std::string& err) {
    return insert_ledger_row(date, Commodity::Rice, kg, bags, LedgerKind::RiceIn, variety, std::nullopt, std::nullopt, note, std::nullopt, std::nullopt, std::nullopt, std::nullopt, out_id, err);
}

bool StoreDb::add_rice_out(const std::optional<std::string>& date, const std::optional<std::string>& destination,
                           std::optional<double> kg, const std::optional<std::string>& variety,
                           const std::optional<std::string>& note, int64_t& out_id, std::string& err) {
    std::optional<double> neg = kg ? std::optional<double>(-validation::round_kg(*kg)) : std::nullopt;
    return insert_ledger_row(date, Commodity::Rice, neg, std::nullopt, LedgerKind::RiceOut, variety, std::nullopt, destination, note, std::nullopt, std::nullopt, std::nullopt, std::nullopt, out_id, err);
}

bool StoreDb::add_broken_out(const std::optional<std::string>& date, const std::optional<std::string>& destination,
                             std::optional<double> kg, const std::optional<std::string>& note,
                             int64_t& out_id, std::string& err) {
    std::optional<double> neg = kg ? std::optional<double>(-validation::round_kg(*kg)) : std::nullopt;
    return insert_ledger_row(date, Commodity::Broken, neg, std::nullopt, LedgerKind::BrokenOut, std::nullopt, std::nullopt, destination, note, std::nullopt, std::nullopt, std::nullopt, std::nullopt, out_id, err);
}

bool StoreDb::add_husk_out(const std::optional<std::string>& date, const std::optional<std::string>& destination,
                           std::optional<int64_t> bags, const std::optional<std::string>& note,
                           int64_t& out_id, std::string& err) {
    std::optional<int64_t> neg = bags ? std::optional<int64_t>(-*bags) : std::nullopt;
    return insert_ledger_row(date, Commodity::Husk, std::nullopt, neg, LedgerKind::HuskOut, std::nullopt, std::nullopt, destination, note, std::nullopt, std::nullopt, std::nullopt, std::nullopt, out_id, err);
}

bool StoreDb::correct_stock(Commodity c, std::optional<double> counted_kg, std::optional<int64_t> counted_bags,
                            const std::optional<std::string>& note, std::string& err) {
    auto b = get_balances();
    std::optional<double> dkg;
    std::optional<int64_t> dbags;
    if (counted_kg) {
        double cur = (c == Commodity::Paddy) ? b.paddy_kg : (c == Commodity::Rice ? b.rice_kg : b.broken_kg);
        dkg = validation::round_kg(*counted_kg - cur);
    }
    if (counted_bags) {
        int64_t cur = (c == Commodity::Paddy) ? b.paddy_bags : b.husk_bags;
        dbags = *counted_bags - cur;
    }
    int64_t id = 0;
    return insert_ledger_row(fmt::today_iso(), c, dkg, dbags, LedgerKind::Correction, std::nullopt, std::nullopt, std::nullopt, note, std::nullopt, std::nullopt, std::nullopt, std::nullopt, id, err);
}

bool StoreDb::delete_ledger_entry(int64_t id, std::string& err) {
    auto entry = get_ledger_entry(id);
    if (!entry) { err = "Entry not found."; return false; }
    if (entry->milling_id) return delete_milling(*entry->milling_id, err);
    sqlite3_stmt* st = nullptr;
    if (sqlite3_prepare_v2(db_, "DELETE FROM ledger WHERE id = ?1", -1, &st, nullptr) != SQLITE_OK) { err = sqlite3_errmsg(db_); return false; }
    sqlite3_bind_int64(st, 1, id);
    bool ok = sqlite3_step(st) == SQLITE_DONE;
    if (!ok) err = sqlite3_errmsg(db_);
    sqlite3_finalize(st);
    return ok;
}

std::vector<std::string> StoreDb::check_daily_updates_shortfall(const std::vector<DailyUpdateItem>& items) const {
    auto bal = get_balances();
    double pk = 0, rk = 0, bk = 0;
    int64_t pb = 0, hb = 0;
    for (const auto& it : items) {
        double s = it.is_add ? 1.0 : -1.0;
        int64_t bs = it.is_add ? 1 : -1;
        switch (it.commodity) {
            case Commodity::Paddy:  pk += s * it.weight_kg.value_or(0.0); pb += bs * it.bags.value_or(0); break;
            case Commodity::Rice:   rk += s * it.weight_kg.value_or(0.0); break;
            case Commodity::Broken: bk += s * it.weight_kg.value_or(0.0); break;
            case Commodity::Husk:   hb += bs * it.bags.value_or(0); break;
        }
    }
    std::vector<std::string> out;
    if (bal.paddy_kg + pk < -validation::EPSILON) out.push_back("Paddy: " + fmt::format_kg_unit(bal.paddy_kg) + " -> " + fmt::format_kg_unit(bal.paddy_kg + pk));
    if (bal.paddy_bags + pb < 0) out.push_back("Paddy bags: " + std::to_string(bal.paddy_bags) + " -> " + std::to_string(bal.paddy_bags + pb));
    if (bal.rice_kg + rk < -validation::EPSILON) out.push_back("Rice: " + fmt::format_kg_unit(bal.rice_kg) + " -> " + fmt::format_kg_unit(bal.rice_kg + rk));
    if (bal.broken_kg + bk < -validation::EPSILON) out.push_back("Rice Dust: " + fmt::format_kg_unit(bal.broken_kg) + " -> " + fmt::format_kg_unit(bal.broken_kg + bk));
    if (bal.husk_bags + hb < 0) out.push_back("Husk bags: " + std::to_string(bal.husk_bags) + " -> " + std::to_string(bal.husk_bags + hb));
    return out;
}

bool StoreDb::add_daily_updates(const std::optional<std::string>& date, const std::vector<DailyUpdateItem>& items,
                                std::vector<int64_t>& out_ids, std::string& err) {
    if (items.empty()) { err = "Add at least one item."; return false; }
    if (!exec("BEGIN TRANSACTION;", err)) return false;
    out_ids.clear();
    for (const auto& it : items) {
        double s = it.is_add ? 1.0 : -1.0;
        int64_t bs = it.is_add ? 1 : -1;
        LedgerKind kind = LedgerKind::Correction;
        if (it.commodity == Commodity::Paddy && it.is_add) kind = LedgerKind::PaddyIn;
        else if (it.commodity == Commodity::Rice && it.is_add) kind = LedgerKind::RiceIn;
        else if (it.commodity == Commodity::Rice && !it.is_add) kind = LedgerKind::RiceOut;
        else if (it.commodity == Commodity::Broken && !it.is_add) kind = LedgerKind::BrokenOut;
        else if (it.commodity == Commodity::Husk && !it.is_add) kind = LedgerKind::HuskOut;

        std::optional<double> dkg = it.weight_kg ? std::optional<double>(s * validation::round_kg(*it.weight_kg)) : std::nullopt;
        std::optional<int64_t> dbags = it.bags ? std::optional<int64_t>(bs * *it.bags) : std::nullopt;
        int64_t id = 0;
        if (!insert_ledger_row(date, it.commodity, dkg, dbags, kind, it.variety, std::nullopt, it.destination, it.note, std::nullopt, std::nullopt, std::nullopt, std::nullopt, id, err)) {
            std::string ignore; exec("ROLLBACK;", ignore); return false;
        }
        out_ids.push_back(id);
    }
    return exec("COMMIT;", err);
}

StockBalances StoreDb::get_daily_net_deltas(const std::string& date) const {
    StockBalances b;
    sqlite3_stmt* st = nullptr;
    if (sqlite3_prepare_v2(db_, "SELECT commodity, COALESCE(SUM(delta_kg),0.0), COALESCE(SUM(delta_bags),0) FROM ledger WHERE date = ?1 GROUP BY commodity", -1, &st, nullptr) == SQLITE_OK) {
        sqlite3_bind_text(st, 1, date.c_str(), -1, SQLITE_TRANSIENT);
        while (sqlite3_step(st) == SQLITE_ROW) {
            auto c = commodity_from_db(col_str(st, 0));
            if (!c) continue;
            switch (*c) {
                case Commodity::Paddy:  b.paddy_kg = validation::round_kg(sqlite3_column_double(st, 1)); b.paddy_bags = sqlite3_column_int64(st, 2); break;
                case Commodity::Rice:   b.rice_kg = validation::round_kg(sqlite3_column_double(st, 1)); break;
                case Commodity::Broken: b.broken_kg = validation::round_kg(sqlite3_column_double(st, 1)); break;
                case Commodity::Husk:   b.husk_bags = sqlite3_column_int64(st, 2); break;
            }
        }
        sqlite3_finalize(st);
    }
    return b;
}

std::vector<LedgerEntry> StoreDb::get_daily_activity(const std::string& date) const {
    std::vector<LedgerEntry> out;
    sqlite3_stmt* st = nullptr;
    if (sqlite3_prepare_v2(db_, "SELECT id, date, commodity, delta_kg, delta_bags, kind, variety, harvest_date, destination, note, milling_id, donor_name, donor_phone, donor_address FROM ledger WHERE date = ?1 ORDER BY id DESC", -1, &st, nullptr) == SQLITE_OK) {
        sqlite3_bind_text(st, 1, date.c_str(), -1, SQLITE_TRANSIENT);
        while (sqlite3_step(st) == SQLITE_ROW) out.push_back(read_ledger(st));
        sqlite3_finalize(st);
    }
    return out;
}

void StoreDb::insert_milling_ledger_rows(int64_t mid, const MillingRecord& m, std::string& err) {
    int64_t dummy = 0;
    std::optional<double> neg_pk = m.paddy_kg ? std::optional<double>(-validation::round_kg(*m.paddy_kg)) : std::nullopt;
    std::optional<int64_t> neg_pb = m.paddy_bags ? std::optional<int64_t>(-*m.paddy_bags) : std::nullopt;
    insert_ledger_row(m.date, Commodity::Paddy, neg_pk, neg_pb, LedgerKind::MillingPaddyOut, m.variety, std::nullopt, std::nullopt, std::nullopt, mid, std::nullopt, std::nullopt, std::nullopt, dummy, err);
    insert_ledger_row(m.date, Commodity::Rice, m.rice_kg, std::nullopt, LedgerKind::MillingRiceIn, m.variety, std::nullopt, std::nullopt, std::nullopt, mid, std::nullopt, std::nullopt, std::nullopt, dummy, err);
    insert_ledger_row(m.date, Commodity::Broken, m.broken_kg, std::nullopt, LedgerKind::MillingBrokenIn, std::nullopt, std::nullopt, std::nullopt, std::nullopt, mid, std::nullopt, std::nullopt, std::nullopt, dummy, err);
    insert_ledger_row(m.date, Commodity::Husk, std::nullopt, m.husk_bags, LedgerKind::MillingHuskIn, std::nullopt, std::nullopt, std::nullopt, std::nullopt, mid, std::nullopt, std::nullopt, std::nullopt, dummy, err);
}

bool StoreDb::add_milling(const MillingRecord& m, int64_t& out_id, std::string& err) {
    if (!exec("BEGIN TRANSACTION;", err)) return false;
    const char* sql = "INSERT INTO milling (date, end_date, variety, paddy_kg, paddy_bags, rice_kg, broken_kg, husk_bags, meter_start, meter_end, service_done) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)";
    sqlite3_stmt* st = nullptr;
    if (sqlite3_prepare_v2(db_, sql, -1, &st, nullptr) != SQLITE_OK) { err = sqlite3_errmsg(db_); std::string i; exec("ROLLBACK;", i); return false; }
    bind_opt_str(st, 1, m.date); bind_opt_str(st, 2, m.end_date); bind_opt_str(st, 3, m.variety);
    bind_opt_dbl(st, 4, m.paddy_kg); bind_opt_i64(st, 5, m.paddy_bags);
    bind_opt_dbl(st, 6, m.rice_kg); bind_opt_dbl(st, 7, m.broken_kg); bind_opt_i64(st, 8, m.husk_bags);
    bind_opt_dbl(st, 9, m.meter_start); bind_opt_dbl(st, 10, m.meter_end);
    sqlite3_bind_int(st, 11, m.service_done ? 1 : 0);
    bool ok = sqlite3_step(st) == SQLITE_DONE;
    if (!ok) { err = sqlite3_errmsg(db_); sqlite3_finalize(st); std::string i; exec("ROLLBACK;", i); return false; }
    out_id = sqlite3_last_insert_rowid(db_);
    sqlite3_finalize(st);
    insert_milling_ledger_rows(out_id, m, err);
    return exec("COMMIT;", err);
}

bool StoreDb::update_milling(const MillingRecord& m, std::string& err) {
    if (!exec("BEGIN TRANSACTION;", err)) return false;
    const char* sql = "UPDATE milling SET date=?1, end_date=?2, variety=?3, paddy_kg=?4, paddy_bags=?5, rice_kg=?6, broken_kg=?7, husk_bags=?8, meter_start=?9, meter_end=?10, service_done=?11 WHERE id=?12";
    sqlite3_stmt* st = nullptr;
    if (sqlite3_prepare_v2(db_, sql, -1, &st, nullptr) != SQLITE_OK) { err = sqlite3_errmsg(db_); std::string i; exec("ROLLBACK;", i); return false; }
    bind_opt_str(st, 1, m.date); bind_opt_str(st, 2, m.end_date); bind_opt_str(st, 3, m.variety);
    bind_opt_dbl(st, 4, m.paddy_kg); bind_opt_i64(st, 5, m.paddy_bags);
    bind_opt_dbl(st, 6, m.rice_kg); bind_opt_dbl(st, 7, m.broken_kg); bind_opt_i64(st, 8, m.husk_bags);
    bind_opt_dbl(st, 9, m.meter_start); bind_opt_dbl(st, 10, m.meter_end);
    sqlite3_bind_int(st, 11, m.service_done ? 1 : 0);
    sqlite3_bind_int64(st, 12, m.id);
    sqlite3_step(st);
    sqlite3_finalize(st);
    sqlite3_stmt* del = nullptr;
    if (sqlite3_prepare_v2(db_, "DELETE FROM ledger WHERE milling_id = ?1", -1, &del, nullptr) == SQLITE_OK) {
        sqlite3_bind_int64(del, 1, m.id);
        sqlite3_step(del);
        sqlite3_finalize(del);
    }
    insert_milling_ledger_rows(m.id, m, err);
    return exec("COMMIT;", err);
}

bool StoreDb::delete_milling(int64_t id, std::string& err) {
    if (!exec("BEGIN TRANSACTION;", err)) return false;
    sqlite3_stmt* st = nullptr;
    if (sqlite3_prepare_v2(db_, "DELETE FROM ledger WHERE milling_id = ?1", -1, &st, nullptr) == SQLITE_OK) {
        sqlite3_bind_int64(st, 1, id); sqlite3_step(st); sqlite3_finalize(st);
    }
    if (sqlite3_prepare_v2(db_, "DELETE FROM milling WHERE id = ?1", -1, &st, nullptr) == SQLITE_OK) {
        sqlite3_bind_int64(st, 1, id); sqlite3_step(st); sqlite3_finalize(st);
    }
    return exec("COMMIT;", err);
}

std::vector<MillingRecord> StoreDb::get_millings(int limit) const {
    std::vector<MillingRecord> out;
    sqlite3_stmt* st = nullptr;
    if (sqlite3_prepare_v2(db_, "SELECT id, date, end_date, variety, paddy_kg, paddy_bags, rice_kg, broken_kg, husk_bags, meter_start, meter_end, service_done FROM milling ORDER BY COALESCE(date,'') DESC, id DESC LIMIT ?1", -1, &st, nullptr) == SQLITE_OK) {
        sqlite3_bind_int(st, 1, limit);
        while (sqlite3_step(st) == SQLITE_ROW) out.push_back(read_milling(st));
        sqlite3_finalize(st);
    }
    return out;
}

std::optional<MillingDetail> StoreDb::get_milling_detail(int64_t id) const {
    sqlite3_stmt* st = nullptr;
    std::optional<MillingRecord> rec;
    if (sqlite3_prepare_v2(db_, "SELECT id, date, end_date, variety, paddy_kg, paddy_bags, rice_kg, broken_kg, husk_bags, meter_start, meter_end, service_done FROM milling WHERE id = ?1", -1, &st, nullptr) == SQLITE_OK) {
        sqlite3_bind_int64(st, 1, id);
        if (sqlite3_step(st) == SQLITE_ROW) rec = read_milling(st);
        sqlite3_finalize(st);
    }
    if (!rec) return std::nullopt;
    return MillingDetail{*rec, rec->paddy_kg.value_or(0.0), get_machine_service_progress_kg()};
}

std::optional<LedgerEntry> StoreDb::get_ledger_entry(int64_t id) const {
    sqlite3_stmt* st = nullptr;
    std::optional<LedgerEntry> out;
    if (sqlite3_prepare_v2(db_, "SELECT id, date, commodity, delta_kg, delta_bags, kind, variety, harvest_date, destination, note, milling_id, donor_name, donor_phone, donor_address FROM ledger WHERE id = ?1", -1, &st, nullptr) == SQLITE_OK) {
        sqlite3_bind_int64(st, 1, id);
        if (sqlite3_step(st) == SQLITE_ROW) out = read_ledger(st);
        sqlite3_finalize(st);
    }
    return out;
}

std::vector<HistoryItem> StoreDb::get_history(int limit) const {
    std::vector<HistoryItem> items;
    sqlite3_stmt* st = nullptr;
    if (sqlite3_prepare_v2(db_, "SELECT id, date, commodity, delta_kg, delta_bags, kind, variety, harvest_date, destination, note, milling_id, donor_name, donor_phone, donor_address FROM ledger WHERE milling_id IS NULL ORDER BY COALESCE(date,'') DESC, id DESC LIMIT ?1", -1, &st, nullptr) == SQLITE_OK) {
        sqlite3_bind_int(st, 1, limit);
        while (sqlite3_step(st) == SQLITE_ROW) {
            HistoryItem hi; hi.is_milling = false; hi.ledger = read_ledger(st); hi.max_ledger_id = hi.ledger.id;
            items.push_back(hi);
        }
        sqlite3_finalize(st);
    }
    if (sqlite3_prepare_v2(db_, "SELECT m.id, m.date, m.end_date, m.variety, m.paddy_kg, m.paddy_bags, m.rice_kg, m.broken_kg, m.husk_bags, m.meter_start, m.meter_end, m.service_done, COALESCE((SELECT MAX(l.id) FROM ledger l WHERE l.milling_id = m.id), m.id) FROM milling m ORDER BY COALESCE(m.date,'') DESC, m.id DESC LIMIT ?1", -1, &st, nullptr) == SQLITE_OK) {
        sqlite3_bind_int(st, 1, limit);
        while (sqlite3_step(st) == SQLITE_ROW) {
            HistoryItem hi; hi.is_milling = true; hi.milling = read_milling(st); hi.max_ledger_id = sqlite3_column_int64(st, 12);
            items.push_back(hi);
        }
        sqlite3_finalize(st);
    }
    std::sort(items.begin(), items.end(), [](const HistoryItem& a, const HistoryItem& b) {
        std::string da = a.is_milling ? a.milling.date.value_or("") : a.ledger.date.value_or("");
        std::string db = b.is_milling ? b.milling.date.value_or("") : b.ledger.date.value_or("");
        if (da != db) return da > db;
        return a.max_ledger_id > b.max_ledger_id;
    });
    if (items.size() > static_cast<size_t>(limit)) items.resize(static_cast<size_t>(limit));
    return items;
}

PeriodSummary StoreDb::get_period_summary(const std::string& start_date, const std::string& end_date) const {
    PeriodSummary s;
    s.start_date = start_date;
    s.end_date = end_date;
    s.balances = get_balances();
    s.milled_since_last_service_kg = get_machine_service_progress_kg();

    auto sum_add_d = [](std::optional<double>& acc, std::optional<double> v) {
        if (v) acc = validation::round_kg(acc.value_or(0.0) + *v);
    };
    auto sum_add_i = [](std::optional<int64_t>& acc, std::optional<int64_t> v) {
        if (v) acc = acc.value_or(0) + *v;
    };

    sqlite3_stmt* st = nullptr;
    if (sqlite3_prepare_v2(db_, "SELECT id, date, commodity, delta_kg, delta_bags, kind, variety, harvest_date, destination, note, milling_id, donor_name, donor_phone, donor_address FROM ledger WHERE date >= ?1 AND date <= ?2", -1, &st, nullptr) == SQLITE_OK) {
        sqlite3_bind_text(st, 1, start_date.c_str(), -1, SQLITE_TRANSIENT);
        sqlite3_bind_text(st, 2, end_date.c_str(), -1, SQLITE_TRANSIENT);
        while (sqlite3_step(st) == SQLITE_ROW) {
            auto e = read_ledger(st);
            switch (e.kind) {
                case LedgerKind::PaddyIn: sum_add_d(s.paddy_in_kg, e.delta_kg); sum_add_i(s.paddy_in_bags, e.delta_bags); break;
                case LedgerKind::RiceIn:  sum_add_d(s.rice_in_kg, e.delta_kg); sum_add_i(s.rice_in_bags, e.delta_bags); break;
                case LedgerKind::RiceOut: if (e.delta_kg) sum_add_d(s.rice_out_kg, -*e.delta_kg); break;
                case LedgerKind::BrokenOut: if (e.delta_kg) sum_add_d(s.broken_out_kg, -*e.delta_kg); break;
                case LedgerKind::HuskOut: if (e.delta_bags) sum_add_i(s.husk_out_bags, -*e.delta_bags); break;
                case LedgerKind::MillingBrokenIn: sum_add_d(s.broken_produced_kg, e.delta_kg); break;
                default: break;
            }
        }
        sqlite3_finalize(st);
    }

    if (sqlite3_prepare_v2(db_, "SELECT id, date, end_date, variety, paddy_kg, paddy_bags, rice_kg, broken_kg, husk_bags, meter_start, meter_end, service_done FROM milling WHERE date >= ?1 AND date <= ?2 ORDER BY date ASC, id ASC", -1, &st, nullptr) == SQLITE_OK) {
        sqlite3_bind_text(st, 1, start_date.c_str(), -1, SQLITE_TRANSIENT);
        sqlite3_bind_text(st, 2, end_date.c_str(), -1, SQLITE_TRANSIENT);
        while (sqlite3_step(st) == SQLITE_ROW) {
            auto m = read_milling(st);
            s.milling_count++;
            if (m.service_done) s.service_count++;
            sum_add_d(s.milling_paddy_kg, m.paddy_kg);
            sum_add_i(s.milling_paddy_bags, m.paddy_bags);
            sum_add_d(s.milling_rice_kg, m.rice_kg);
            sum_add_d(s.milling_broken_kg, m.broken_kg);
            sum_add_i(s.milling_husk_bags, m.husk_bags);
            sum_add_d(s.milling_units_used, m.units_used());
            s.milling_sessions.push_back(m);
        }
        sqlite3_finalize(st);
    }
    return s;
}

std::vector<std::string> StoreDb::get_distinct_varieties(Commodity c) const {
    std::vector<std::string> out;
    sqlite3_stmt* st = nullptr;
    if (sqlite3_prepare_v2(db_, "SELECT DISTINCT TRIM(variety) FROM ledger WHERE commodity = ?1 AND variety IS NOT NULL AND TRIM(variety) != '' ORDER BY 1 ASC", -1, &st, nullptr) == SQLITE_OK) {
        sqlite3_bind_text(st, 1, commodity_db_value(c), -1, SQLITE_STATIC);
        while (sqlite3_step(st) == SQLITE_ROW) out.push_back(col_str(st, 0));
        sqlite3_finalize(st);
    }
    return out;
}

std::vector<std::string> StoreDb::get_distinct_destinations() const {
    std::vector<std::string> out;
    sqlite3_stmt* st = nullptr;
    if (sqlite3_prepare_v2(db_, "SELECT DISTINCT TRIM(destination) FROM ledger WHERE destination IS NOT NULL AND TRIM(destination) != '' ORDER BY 1 ASC", -1, &st, nullptr) == SQLITE_OK) {
        while (sqlite3_step(st) == SQLITE_ROW) out.push_back(col_str(st, 0));
        sqlite3_finalize(st);
    }
    return out;
}

bool StoreDb::rename_variety(Commodity c, const std::string& old_name, const std::string& new_name, std::string& err) {
    if (!exec("BEGIN TRANSACTION;", err)) return false;
    sqlite3_stmt* st = nullptr;
    const char* sql_l = "UPDATE ledger SET variety = ?1 WHERE commodity = ?2 AND LOWER(TRIM(variety)) = LOWER(TRIM(?3))";
    if (sqlite3_prepare_v2(db_, sql_l, -1, &st, nullptr) == SQLITE_OK) {
        sqlite3_bind_text(st, 1, new_name.c_str(), -1, SQLITE_TRANSIENT);
        sqlite3_bind_text(st, 2, commodity_db_value(c), -1, SQLITE_STATIC);
        sqlite3_bind_text(st, 3, old_name.c_str(), -1, SQLITE_TRANSIENT);
        sqlite3_step(st);
        sqlite3_finalize(st);
    }
    if (c == Commodity::Paddy) {
        const char* sql_m = "UPDATE milling SET variety = ?1 WHERE LOWER(TRIM(variety)) = LOWER(TRIM(?2))";
        if (sqlite3_prepare_v2(db_, sql_m, -1, &st, nullptr) == SQLITE_OK) {
            sqlite3_bind_text(st, 1, new_name.c_str(), -1, SQLITE_TRANSIENT);
            sqlite3_bind_text(st, 2, old_name.c_str(), -1, SQLITE_TRANSIENT);
            sqlite3_step(st);
            sqlite3_finalize(st);
        }
    }
    return exec("COMMIT;", err);
}

bool StoreDb::rename_destination(const std::string& old_name, const std::string& new_name, std::string& err) {
    sqlite3_stmt* st = nullptr;
    const char* sql = "UPDATE ledger SET destination = ?1 WHERE commodity = 'RICE' AND kind = 'RICE_OUT' AND LOWER(TRIM(destination)) = LOWER(TRIM(?2))";
    if (sqlite3_prepare_v2(db_, sql, -1, &st, nullptr) != SQLITE_OK) { err = sqlite3_errmsg(db_); return false; }
    sqlite3_bind_text(st, 1, new_name.c_str(), -1, SQLITE_TRANSIENT);
    sqlite3_bind_text(st, 2, old_name.c_str(), -1, SQLITE_TRANSIENT);
    bool ok = sqlite3_step(st) == SQLITE_DONE;
    if (!ok) err = sqlite3_errmsg(db_);
    sqlite3_finalize(st);
    return ok;
}

std::vector<StoreNotice> StoreDb::get_notices(int limit) const {
    std::vector<StoreNotice> out;
    sqlite3_stmt* st = nullptr;
    if (sqlite3_prepare_v2(db_, "SELECT id, title, note, priority, status, created_by, created_at, updated_at, resolved_by, resolved_at, resolved_note FROM notices ORDER BY CASE status WHEN 'OPEN' THEN 0 ELSE 1 END, CASE priority WHEN 'URGENT' THEN 0 ELSE 1 END, updated_at DESC LIMIT ?1", -1, &st, nullptr) == SQLITE_OK) {
        sqlite3_bind_int(st, 1, limit);
        while (sqlite3_step(st) == SQLITE_ROW) out.push_back(read_notice(st));
        sqlite3_finalize(st);
    }
    return out;
}

bool StoreDb::upsert_notice(const StoreNotice& n, std::string& err) {
    const char* sql = "INSERT INTO notices (id, title, note, priority, status, created_by, created_at, updated_at, resolved_by, resolved_at, resolved_note) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11) ON CONFLICT(id) DO UPDATE SET title=excluded.title, note=excluded.note, priority=excluded.priority, status=excluded.status, created_by=excluded.created_by, created_at=excluded.created_at, updated_at=excluded.updated_at, resolved_by=excluded.resolved_by, resolved_at=excluded.resolved_at, resolved_note=excluded.resolved_note";
    sqlite3_stmt* st = nullptr;
    if (sqlite3_prepare_v2(db_, sql, -1, &st, nullptr) != SQLITE_OK) { err = sqlite3_errmsg(db_); return false; }
    sqlite3_bind_text(st, 1, n.id.c_str(), -1, SQLITE_TRANSIENT);
    sqlite3_bind_text(st, 2, n.title.c_str(), -1, SQLITE_TRANSIENT);
    bind_opt_str(st, 3, n.note);
    sqlite3_bind_text(st, 4, notice_priority_db_value(n.priority), -1, SQLITE_STATIC);
    sqlite3_bind_text(st, 5, notice_status_db_value(n.status), -1, SQLITE_STATIC);
    bind_opt_str(st, 6, n.created_by);
    sqlite3_bind_int64(st, 7, n.created_at);
    sqlite3_bind_int64(st, 8, n.updated_at);
    bind_opt_str(st, 9, n.resolved_by);
    bind_opt_i64(st, 10, n.resolved_at);
    bind_opt_str(st, 11, n.resolved_note);
    bool ok = sqlite3_step(st) == SQLITE_DONE;
    if (!ok) err = sqlite3_errmsg(db_);
    sqlite3_finalize(st);
    return ok;
}

bool StoreDb::delete_notice(const std::string& id, std::string& err) {
    sqlite3_stmt* st = nullptr;
    if (sqlite3_prepare_v2(db_, "DELETE FROM notices WHERE id = ?1", -1, &st, nullptr) != SQLITE_OK) { err = sqlite3_errmsg(db_); return false; }
    sqlite3_bind_text(st, 1, id.c_str(), -1, SQLITE_TRANSIENT);
    bool ok = sqlite3_step(st) == SQLITE_DONE;
    if (!ok) err = sqlite3_errmsg(db_);
    sqlite3_finalize(st);
    return ok;
}

bool StoreDb::replace_notices_from_cloud(const std::vector<StoreNotice>& notices, bool& changed, std::string& err) {
    auto sorted_new = notices;
    std::sort(sorted_new.begin(), sorted_new.end(), [](const auto& a, const auto& b){ return a.id < b.id; });
    std::vector<StoreNotice> cur;
    sqlite3_stmt* st = nullptr;
    if (sqlite3_prepare_v2(db_, "SELECT id, title, note, priority, status, created_by, created_at, updated_at, resolved_by, resolved_at, resolved_note FROM notices ORDER BY id ASC", -1, &st, nullptr) == SQLITE_OK) {
        while (sqlite3_step(st) == SQLITE_ROW) cur.push_back(read_notice(st));
        sqlite3_finalize(st);
    }
    if (cur == sorted_new) { changed = false; return true; }
    if (!exec("BEGIN TRANSACTION; DELETE FROM notices;", err)) return false;
    for (const auto& n : sorted_new) {
        if (!upsert_notice(n, err)) { std::string i; exec("ROLLBACK;", i); return false; }
    }
    changed = true;
    return exec("COMMIT;", err);
}

std::vector<MeterReading> StoreDb::get_standalone_meter_readings() const {
    std::vector<MeterReading> out;
    sqlite3_stmt* st = nullptr;
    if (sqlite3_prepare_v2(db_, "SELECT id, start_date, end_date, meter_start, meter_end, kwh, rice_kg, note, updated_at FROM meter_readings ORDER BY start_date ASC, updated_at ASC", -1, &st, nullptr) == SQLITE_OK) {
        while (sqlite3_step(st) == SQLITE_ROW) out.push_back(read_meter(st));
        sqlite3_finalize(st);
    }
    return out;
}

std::vector<KwhDisplayReading> StoreDb::get_all_kwh_meter_readings() const {
    std::vector<KwhDisplayReading> out;
    for (const auto& m : get_millings(500)) {
        auto u = m.units_used();
        if (u && *u > 0.0) {
            KwhDisplayReading r;
            r.key = "m_" + std::to_string(m.id);
            r.is_from_milling = true;
            r.milling_id = m.id;
            r.start_date = m.date;
            r.end_date = m.end_date;
            r.meter_start = m.meter_start;
            r.meter_end = m.meter_end;
            r.kwh = *u;
            r.rice_kg = m.rice_kg;
            out.push_back(r);
        }
    }
    for (const auto& mr : get_standalone_meter_readings()) {
        KwhDisplayReading r;
        r.key = "k_" + mr.id;
        r.is_from_milling = false;
        r.standalone_id = mr.id;
        r.start_date = mr.start_date;
        r.end_date = mr.end_date;
        r.meter_start = mr.meter_start;
        r.meter_end = mr.meter_end;
        r.kwh = mr.kwh;
        r.rice_kg = mr.rice_kg;
        r.note = mr.note;
        r.updated_at = mr.updated_at;
        out.push_back(r);
    }
    std::sort(out.begin(), out.end(), [](const auto& a, const auto& b) {
        return a.start_date.value_or("") < b.start_date.value_or("");
    });
    return out;
}

bool StoreDb::upsert_meter_reading(const MeterReading& mr, std::string& err) {
    const char* sql = "INSERT INTO meter_readings (id, start_date, end_date, meter_start, meter_end, kwh, rice_kg, note, updated_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9) ON CONFLICT(id) DO UPDATE SET start_date=excluded.start_date, end_date=excluded.end_date, meter_start=excluded.meter_start, meter_end=excluded.meter_end, kwh=excluded.kwh, rice_kg=excluded.rice_kg, note=excluded.note, updated_at=excluded.updated_at";
    sqlite3_stmt* st = nullptr;
    if (sqlite3_prepare_v2(db_, sql, -1, &st, nullptr) != SQLITE_OK) { err = sqlite3_errmsg(db_); return false; }
    sqlite3_bind_text(st, 1, mr.id.c_str(), -1, SQLITE_TRANSIENT);
    sqlite3_bind_text(st, 2, mr.start_date.c_str(), -1, SQLITE_TRANSIENT);
    bind_opt_str(st, 3, mr.end_date);
    bind_opt_dbl(st, 4, mr.meter_start);
    bind_opt_dbl(st, 5, mr.meter_end);
    sqlite3_bind_double(st, 6, validation::round_kg(mr.kwh));
    bind_opt_dbl(st, 7, mr.rice_kg);
    bind_opt_str(st, 8, mr.note);
    sqlite3_bind_int64(st, 9, mr.updated_at);
    bool ok = sqlite3_step(st) == SQLITE_DONE;
    if (!ok) err = sqlite3_errmsg(db_);
    sqlite3_finalize(st);
    return ok;
}

bool StoreDb::delete_meter_reading(const std::string& id, std::string& err) {
    sqlite3_stmt* st = nullptr;
    if (sqlite3_prepare_v2(db_, "DELETE FROM meter_readings WHERE id = ?1", -1, &st, nullptr) != SQLITE_OK) { err = sqlite3_errmsg(db_); return false; }
    sqlite3_bind_text(st, 1, id.c_str(), -1, SQLITE_TRANSIENT);
    bool ok = sqlite3_step(st) == SQLITE_DONE;
    if (!ok) err = sqlite3_errmsg(db_);
    sqlite3_finalize(st);
    return ok;
}

bool StoreDb::replace_meter_readings_from_cloud(const std::vector<MeterReading>& readings, bool& changed, std::string& err) {
    auto sorted_new = readings;
    std::sort(sorted_new.begin(), sorted_new.end(), [](const auto& a, const auto& b){ return a.id < b.id; });
    std::vector<MeterReading> cur;
    sqlite3_stmt* st = nullptr;
    if (sqlite3_prepare_v2(db_, "SELECT id, start_date, end_date, meter_start, meter_end, kwh, rice_kg, note, updated_at FROM meter_readings ORDER BY id ASC", -1, &st, nullptr) == SQLITE_OK) {
        while (sqlite3_step(st) == SQLITE_ROW) cur.push_back(read_meter(st));
        sqlite3_finalize(st);
    }
    if (cur == sorted_new) { changed = false; return true; }
    if (!exec("BEGIN TRANSACTION; DELETE FROM meter_readings;", err)) return false;
    for (const auto& mr : sorted_new) {
        if (!upsert_meter_reading(mr, err)) { std::string i; exec("ROLLBACK;", i); return false; }
    }
    changed = true;
    return exec("COMMIT;", err);
}

std::vector<AramayaRiceNeed> StoreDb::get_aramaya_rice_needs() const {
    std::vector<AramayaRiceNeed> out;
    const char* sql = R"SQL(
        SELECT id, kg, date, note, updated_at, status, priority, due_date, variety, requested_by,
               fulfilled_kg, fulfilled_date, fulfilled_by, fulfilled_at, fulfilled_note
        FROM aramaya_rice_needs
        ORDER BY
            CASE status WHEN 'OPEN' THEN 0 ELSE 1 END,
            CASE priority WHEN 'URGENT' THEN 0 ELSE 1 END,
            CASE WHEN status = 'OPEN' THEN COALESCE(due_date, date, '9999-12-31') ELSE '' END ASC,
            COALESCE(fulfilled_date, date, '') DESC,
            updated_at DESC, id ASC
    )SQL";
    sqlite3_stmt* st = nullptr;
    if (sqlite3_prepare_v2(db_, sql, -1, &st, nullptr) == SQLITE_OK) {
        while (sqlite3_step(st) == SQLITE_ROW) out.push_back(read_aramaya(st));
        sqlite3_finalize(st);
    }
    return out;
}

double StoreDb::get_aramaya_rice_sent_kg() const {
    const char* sql = "SELECT COALESCE(SUM(-delta_kg), 0.0) FROM ledger WHERE kind = 'RICE_OUT' AND delta_kg IS NOT NULL AND LOWER(TRIM(COALESCE(destination, ''))) IN ('aramaya', 'arama', 'ආරාමය')";
    sqlite3_stmt* st = nullptr;
    double sent = 0.0;
    if (sqlite3_prepare_v2(db_, sql, -1, &st, nullptr) == SQLITE_OK) {
        if (sqlite3_step(st) == SQLITE_ROW) sent = validation::round_kg(std::max(0.0, sqlite3_column_double(st, 0)));
        sqlite3_finalize(st);
    }
    return sent;
}

AramayaRiceMeterState StoreDb::get_aramaya_rice_meter_state() const {
    AramayaRiceMeterState st;
    st.needs = get_aramaya_rice_needs();
    st.total_sent_kg = get_aramaya_rice_sent_kg();
    st.store_rice_kg = validation::round_kg(get_balances().rice_kg);
    std::string today = fmt::today_iso();
    std::string mp = today.substr(0, 7);
    for (const auto& n : st.needs) {
        st.total_needed_kg += n.kg;
        if (n.status == AramayaNeedStatus::Fulfilled) {
            st.fulfilled_count++;
            auto pd = n.fulfilled_date ? n.fulfilled_date : n.date;
            if (pd && pd->rfind(mp, 0) == 0) st.fulfilled_this_month_kg += n.fulfilled_kg.value_or(n.kg);
        } else {
            st.pending_count++;
            st.pending_remaining_kg += n.remaining_kg();
            if (n.priority == NoticePriority::Urgent) st.has_urgent_open = true;
            if (n.due_date && !n.due_date->empty() && *n.due_date < today) st.overdue_count++;
            double part = n.fulfilled_kg.value_or(0.0);
            if (part > 0.0) {
                auto pd = n.fulfilled_date ? n.fulfilled_date : n.date;
                if (pd && pd->rfind(mp, 0) == 0) st.fulfilled_this_month_kg += part;
            }
        }
    }
    st.total_needed_kg = validation::round_kg(st.total_needed_kg);
    st.pending_remaining_kg = validation::round_kg(st.pending_remaining_kg);
    st.fulfilled_this_month_kg = validation::round_kg(st.fulfilled_this_month_kg);
    return st;
}

bool StoreDb::upsert_aramaya_need(const AramayaRiceNeed& an, std::string& err) {
    const char* sql = R"SQL(
        INSERT INTO aramaya_rice_needs (id, kg, date, note, updated_at, status, priority, due_date, variety, requested_by, fulfilled_kg, fulfilled_date, fulfilled_by, fulfilled_at, fulfilled_note)
        VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)
        ON CONFLICT(id) DO UPDATE SET
            kg=excluded.kg, date=excluded.date, note=excluded.note, updated_at=excluded.updated_at,
            status=excluded.status, priority=excluded.priority, due_date=excluded.due_date, variety=excluded.variety,
            requested_by=excluded.requested_by, fulfilled_kg=excluded.fulfilled_kg, fulfilled_date=excluded.fulfilled_date,
            fulfilled_by=excluded.fulfilled_by, fulfilled_at=excluded.fulfilled_at, fulfilled_note=excluded.fulfilled_note
    )SQL";
    sqlite3_stmt* st = nullptr;
    if (sqlite3_prepare_v2(db_, sql, -1, &st, nullptr) != SQLITE_OK) { err = sqlite3_errmsg(db_); return false; }
    sqlite3_bind_text(st, 1, an.id.c_str(), -1, SQLITE_TRANSIENT);
    sqlite3_bind_double(st, 2, validation::round_kg(an.kg));
    bind_opt_str(st, 3, an.date); bind_opt_str(st, 4, an.note);
    sqlite3_bind_int64(st, 5, an.updated_at);
    sqlite3_bind_text(st, 6, aramaya_status_db_value(an.status), -1, SQLITE_STATIC);
    sqlite3_bind_text(st, 7, notice_priority_db_value(an.priority), -1, SQLITE_STATIC);
    bind_opt_str(st, 8, an.due_date); bind_opt_str(st, 9, an.variety); bind_opt_str(st, 10, an.requested_by);
    bind_opt_dbl(st, 11, an.fulfilled_kg); bind_opt_str(st, 12, an.fulfilled_date);
    bind_opt_str(st, 13, an.fulfilled_by); bind_opt_i64(st, 14, an.fulfilled_at);
    bind_opt_str(st, 15, an.fulfilled_note);
    bool ok = sqlite3_step(st) == SQLITE_DONE;
    if (!ok) err = sqlite3_errmsg(db_);
    sqlite3_finalize(st);
    return ok;
}

bool StoreDb::delete_aramaya_need(const std::string& id, std::string& err) {
    sqlite3_stmt* st = nullptr;
    if (sqlite3_prepare_v2(db_, "DELETE FROM aramaya_rice_needs WHERE id = ?1", -1, &st, nullptr) != SQLITE_OK) { err = sqlite3_errmsg(db_); return false; }
    sqlite3_bind_text(st, 1, id.c_str(), -1, SQLITE_TRANSIENT);
    bool ok = sqlite3_step(st) == SQLITE_DONE;
    if (!ok) err = sqlite3_errmsg(db_);
    sqlite3_finalize(st);
    return ok;
}

bool StoreDb::replace_aramaya_needs_from_cloud(const std::vector<AramayaRiceNeed>& needs, bool& changed, std::string& err) {
    auto sorted_new = needs;
    std::sort(sorted_new.begin(), sorted_new.end(), [](const auto& a, const auto& b){ return a.id < b.id; });
    std::vector<AramayaRiceNeed> cur;
    sqlite3_stmt* st = nullptr;
    if (sqlite3_prepare_v2(db_, "SELECT id, kg, date, note, updated_at, status, priority, due_date, variety, requested_by, fulfilled_kg, fulfilled_date, fulfilled_by, fulfilled_at, fulfilled_note FROM aramaya_rice_needs ORDER BY id ASC", -1, &st, nullptr) == SQLITE_OK) {
        while (sqlite3_step(st) == SQLITE_ROW) cur.push_back(read_aramaya(st));
        sqlite3_finalize(st);
    }
    if (cur == sorted_new) { changed = false; return true; }
    if (!exec("BEGIN TRANSACTION; DELETE FROM aramaya_rice_needs;", err)) return false;
    for (const auto& an : sorted_new) {
        if (!upsert_aramaya_need(an, err)) { std::string i; exec("ROLLBACK;", i); return false; }
    }
    changed = true;
    return exec("COMMIT;", err);
}

BackupSnapshot StoreDb::export_snapshot() const {
    BackupSnapshot snap;
    sqlite3_stmt* st = nullptr;
    if (sqlite3_prepare_v2(db_, "SELECT id, date, end_date, variety, paddy_kg, paddy_bags, rice_kg, broken_kg, husk_bags, meter_start, meter_end, service_done FROM milling ORDER BY id ASC", -1, &st, nullptr) == SQLITE_OK) {
        while (sqlite3_step(st) == SQLITE_ROW) snap.millings.push_back(read_milling(st));
        sqlite3_finalize(st);
    }
    if (sqlite3_prepare_v2(db_, "SELECT id, date, commodity, delta_kg, delta_bags, kind, variety, harvest_date, destination, note, milling_id, donor_name, donor_phone, donor_address FROM ledger ORDER BY id ASC", -1, &st, nullptr) == SQLITE_OK) {
        while (sqlite3_step(st) == SQLITE_ROW) snap.ledger_entries.push_back(read_ledger(st));
        sqlite3_finalize(st);
    }
    snap.notices = get_notices(500);
    std::sort(snap.notices.begin(), snap.notices.end(), [](const auto& a, const auto& b){ return a.id < b.id; });
    snap.meter_readings = get_standalone_meter_readings();
    std::sort(snap.meter_readings.begin(), snap.meter_readings.end(), [](const auto& a, const auto& b){ return a.id < b.id; });
    snap.aramaya_needs = get_aramaya_rice_needs();
    std::sort(snap.aramaya_needs.begin(), snap.aramaya_needs.end(), [](const auto& a, const auto& b){ return a.id < b.id; });
    snap.includes_notices = snap.includes_meter_readings = snap.includes_aramaya_needs = true;
    return snap;
}

bool StoreDb::apply_validated_backup(const BackupSnapshot& snap, std::string& err) {
    if (!exec("BEGIN TRANSACTION; DELETE FROM ledger; DELETE FROM milling;", err)) return false;
    for (const auto& m : snap.millings) {
        const char* sql = "INSERT INTO milling (id, date, end_date, variety, paddy_kg, paddy_bags, rice_kg, broken_kg, husk_bags, meter_start, meter_end, service_done) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)";
        sqlite3_stmt* st = nullptr;
        if (sqlite3_prepare_v2(db_, sql, -1, &st, nullptr) == SQLITE_OK) {
            sqlite3_bind_int64(st, 1, m.id); bind_opt_str(st, 2, m.date); bind_opt_str(st, 3, m.end_date);
            bind_opt_str(st, 4, m.variety); bind_opt_dbl(st, 5, m.paddy_kg); bind_opt_i64(st, 6, m.paddy_bags);
            bind_opt_dbl(st, 7, m.rice_kg); bind_opt_dbl(st, 8, m.broken_kg); bind_opt_i64(st, 9, m.husk_bags);
            bind_opt_dbl(st, 10, m.meter_start); bind_opt_dbl(st, 11, m.meter_end);
            sqlite3_bind_int(st, 12, m.service_done ? 1 : 0);
            sqlite3_step(st); sqlite3_finalize(st);
        }
    }
    for (const auto& e : snap.ledger_entries) {
        const char* sql = "INSERT INTO ledger (id, date, commodity, delta_kg, delta_bags, kind, variety, harvest_date, destination, note, milling_id, donor_name, donor_phone, donor_address) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14)";
        sqlite3_stmt* st = nullptr;
        if (sqlite3_prepare_v2(db_, sql, -1, &st, nullptr) == SQLITE_OK) {
            sqlite3_bind_int64(st, 1, e.id); bind_opt_str(st, 2, e.date);
            sqlite3_bind_text(st, 3, commodity_db_value(e.commodity), -1, SQLITE_STATIC);
            bind_opt_dbl(st, 4, e.delta_kg); bind_opt_i64(st, 5, e.delta_bags);
            sqlite3_bind_text(st, 6, ledger_kind_db_value(e.kind), -1, SQLITE_STATIC);
            bind_opt_str(st, 7, e.variety); bind_opt_str(st, 8, e.harvest_date); bind_opt_str(st, 9, e.destination);
            bind_opt_str(st, 10, e.note); bind_opt_i64(st, 11, e.milling_id);
            bind_opt_str(st, 12, e.donor_name); bind_opt_str(st, 13, e.donor_phone); bind_opt_str(st, 14, e.donor_address);
            sqlite3_step(st); sqlite3_finalize(st);
        }
    }
    if (snap.includes_notices) {
        exec("DELETE FROM notices;", err);
        for (const auto& n : snap.notices) upsert_notice(n, err);
    }
    if (snap.includes_meter_readings) {
        exec("DELETE FROM meter_readings;", err);
        for (const auto& mr : snap.meter_readings) upsert_meter_reading(mr, err);
    }
    if (snap.includes_aramaya_needs) {
        exec("DELETE FROM aramaya_rice_needs;", err);
        for (const auto& an : snap.aramaya_needs) upsert_aramaya_need(an, err);
    }
    return exec("COMMIT;", err);
}

bool StoreDb::apply_cloud_stock_snapshot_if_changed(const BackupSnapshot& snap, bool remote_initialized, bool& changed, std::string& err) {
    changed = false;
    if (!remote_initialized && snap.millings.empty() && snap.ledger_entries.empty()) {
        return true;
    }
    BackupSnapshot current = export_snapshot();
    if (current.millings == snap.millings && current.ledger_entries == snap.ledger_entries) {
        return true;
    }
    BackupSnapshot stock_only = snap;
    stock_only.includes_notices = false;
    stock_only.includes_meter_readings = false;
    stock_only.includes_aramaya_needs = false;
    if (!apply_validated_backup(stock_only, err)) {
        return false;
    }
    changed = true;
    return true;
}

bool StoreDb::clear_all_data(std::string& err) {
    return exec("BEGIN TRANSACTION; DELETE FROM ledger; DELETE FROM milling; DELETE FROM sqlite_sequence WHERE name IN ('ledger','milling'); COMMIT;", err);
}

bool StoreDb::ensure_translation_cache_table(std::string& err) const {
    return exec("CREATE TABLE IF NOT EXISTS translation_cache (src_text TEXT NOT NULL, target_lang TEXT NOT NULL, translated_text TEXT NOT NULL, updated_at INTEGER NOT NULL, PRIMARY KEY (src_text, target_lang));", err);
}

std::vector<std::tuple<std::string, std::string, std::string>> StoreDb::load_translation_cache() const {
    std::vector<std::tuple<std::string, std::string, std::string>> out;
    sqlite3_stmt* st = nullptr;
    if (sqlite3_prepare_v2(db_, "SELECT src_text, target_lang, translated_text FROM translation_cache", -1, &st, nullptr) == SQLITE_OK) {
        while (sqlite3_step(st) == SQLITE_ROW) {
            out.emplace_back(col_str(st, 0), col_str(st, 1), col_str(st, 2));
        }
        sqlite3_finalize(st);
    }
    return out;
}

bool StoreDb::save_translation_cache(const std::string& src, const std::string& target_lang,
                                     const std::string& translated, int64_t updated_at) const {
    sqlite3_stmt* st = nullptr;
    if (sqlite3_prepare_v2(db_, "INSERT INTO translation_cache (src_text, target_lang, translated_text, updated_at) VALUES (?1,?2,?3,?4) ON CONFLICT(src_text, target_lang) DO UPDATE SET translated_text=excluded.translated_text, updated_at=excluded.updated_at", -1, &st, nullptr) != SQLITE_OK) return false;
    sqlite3_bind_text(st, 1, src.c_str(), -1, SQLITE_TRANSIENT);
    sqlite3_bind_text(st, 2, target_lang.c_str(), -1, SQLITE_TRANSIENT);
    sqlite3_bind_text(st, 3, translated.c_str(), -1, SQLITE_TRANSIENT);
    sqlite3_bind_int64(st, 4, updated_at);
    bool ok = sqlite3_step(st) == SQLITE_DONE;
    sqlite3_finalize(st);
    return ok;
}

} // namespace ps
