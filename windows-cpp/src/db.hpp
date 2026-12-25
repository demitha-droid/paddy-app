#pragma once

#include "models.hpp"
#include <sqlite3.h>
#include <string>
#include <vector>

namespace ps {

constexpr int DB_VERSION = 9;
constexpr double MACHINE_SERVICE_INTERVAL_KG = 15000.0;

class StoreDb {
public:
    StoreDb() = default;
    ~StoreDb();
    StoreDb(const StoreDb&) = delete;
    StoreDb& operator=(const StoreDb&) = delete;
    StoreDb(StoreDb&& other) noexcept;
    StoreDb& operator=(StoreDb&& other) noexcept;

    bool open(const std::string& path, std::string& err);
    bool open_in_memory(std::string& err);
    void close();

    bool exec(const char* sql, std::string& err) const;

    // Balances & service
    StockBalances get_balances() const;
    double get_machine_service_progress_kg() const;

    // Ledger writes
    bool add_paddy_in(const std::optional<std::string>& date, const std::optional<std::string>& harvest_date,
                      const std::optional<std::string>& variety, std::optional<double> kg,
                      std::optional<int64_t> bags, const std::optional<std::string>& donor_name,
                      const std::optional<std::string>& donor_phone, const std::optional<std::string>& donor_address,
                      const std::optional<std::string>& note, int64_t& out_id, std::string& err);
    bool add_rice_in(const std::optional<std::string>& date, const std::optional<std::string>& variety,
                     std::optional<double> kg, std::optional<int64_t> bags,
                     const std::optional<std::string>& note, int64_t& out_id, std::string& err);
    bool add_rice_out(const std::optional<std::string>& date, const std::optional<std::string>& destination,
                      std::optional<double> kg, const std::optional<std::string>& variety,
                      const std::optional<std::string>& note, int64_t& out_id, std::string& err);
    bool add_broken_out(const std::optional<std::string>& date, const std::optional<std::string>& destination,
                        std::optional<double> kg, const std::optional<std::string>& note,
                        int64_t& out_id, std::string& err);
    bool add_husk_out(const std::optional<std::string>& date, const std::optional<std::string>& destination,
                      std::optional<int64_t> bags, const std::optional<std::string>& note,
                      int64_t& out_id, std::string& err);
    bool correct_stock(Commodity c, std::optional<double> counted_kg, std::optional<int64_t> counted_bags,
                       const std::optional<std::string>& note, std::string& err);
    bool delete_ledger_entry(int64_t id, std::string& err);

    // Daily updates
    std::vector<std::string> check_daily_updates_shortfall(const std::vector<DailyUpdateItem>& items) const;
    bool add_daily_updates(const std::optional<std::string>& date, const std::vector<DailyUpdateItem>& items,
                           std::vector<int64_t>& out_ids, std::string& err);
    StockBalances get_daily_net_deltas(const std::string& date) const;
    std::vector<LedgerEntry> get_daily_activity(const std::string& date) const;

    // Milling
    bool add_milling(const MillingRecord& m, int64_t& out_id, std::string& err);
    bool update_milling(const MillingRecord& m, std::string& err);
    bool delete_milling(int64_t id, std::string& err);
    std::vector<MillingRecord> get_millings(int limit = 200) const;
    std::optional<MillingDetail> get_milling_detail(int64_t id) const;

    // History & Summaries
    std::vector<HistoryItem> get_history(int limit = 400) const;
    std::optional<LedgerEntry> get_ledger_entry(int64_t id) const;
    PeriodSummary get_period_summary(const std::string& start_date, const std::string& end_date) const;

    // Distinct dropdown seeds & renames
    std::vector<std::string> get_distinct_varieties(Commodity c) const;
    std::vector<std::string> get_distinct_destinations() const;
    bool rename_variety(Commodity c, const std::string& old_name, const std::string& new_name, std::string& err);
    bool rename_destination(const std::string& old_name, const std::string& new_name, std::string& err);

    // Notices
    std::vector<StoreNotice> get_notices(int limit = 100) const;
    bool upsert_notice(const StoreNotice& n, std::string& err);
    bool delete_notice(const std::string& id, std::string& err);
    bool replace_notices_from_cloud(const std::vector<StoreNotice>& notices, bool& changed, std::string& err);

    // Meter readings
    std::vector<MeterReading> get_standalone_meter_readings() const;
    std::vector<KwhDisplayReading> get_all_kwh_meter_readings() const;
    bool upsert_meter_reading(const MeterReading& mr, std::string& err);
    bool delete_meter_reading(const std::string& id, std::string& err);
    bool replace_meter_readings_from_cloud(const std::vector<MeterReading>& readings, bool& changed, std::string& err);

    // Aramaya Rice Needs
    std::vector<AramayaRiceNeed> get_aramaya_rice_needs() const;
    double get_aramaya_rice_sent_kg() const;
    AramayaRiceMeterState get_aramaya_rice_meter_state() const;
    bool upsert_aramaya_need(const AramayaRiceNeed& an, std::string& err);
    bool delete_aramaya_need(const std::string& id, std::string& err);
    bool replace_aramaya_needs_from_cloud(const std::vector<AramayaRiceNeed>& needs, bool& changed, std::string& err);

    // Backup & reset
    BackupSnapshot export_snapshot() const;
    bool apply_validated_backup(const BackupSnapshot& snap, std::string& err);
    bool apply_cloud_stock_snapshot_if_changed(const BackupSnapshot& snap, bool remote_initialized, bool& changed, std::string& err);
    bool clear_all_data(std::string& err);

    // Translation cache
    bool ensure_translation_cache_table(std::string& err) const;
    std::vector<std::tuple<std::string, std::string, std::string>> load_translation_cache() const;
    bool save_translation_cache(const std::string& src, const std::string& target_lang,
                                const std::string& translated, int64_t updated_at) const;

private:
    sqlite3* db_ = nullptr;
    bool init_schema(std::string& err);
    bool has_column(const char* table, const char* col) const;
    bool insert_ledger_row(const std::optional<std::string>& date, Commodity c,
                           std::optional<double> dkg, std::optional<int64_t> dbags,
                           LedgerKind kind, const std::optional<std::string>& variety,
                           const std::optional<std::string>& harvest_date,
                           const std::optional<std::string>& destination,
                           const std::optional<std::string>& note,
                           std::optional<int64_t> milling_id,
                           const std::optional<std::string>& donor_name,
                           const std::optional<std::string>& donor_phone,
                           const std::optional<std::string>& donor_address,
                           int64_t& out_id, std::string& err);
    void insert_milling_ledger_rows(int64_t milling_id, const MillingRecord& m, std::string& err);
    static LedgerEntry read_ledger(sqlite3_stmt* st);
    static MillingRecord read_milling(sqlite3_stmt* st);
    static StoreNotice read_notice(sqlite3_stmt* st);
    static MeterReading read_meter(sqlite3_stmt* st);
    static AramayaRiceNeed read_aramaya(sqlite3_stmt* st);
};

} // namespace ps
