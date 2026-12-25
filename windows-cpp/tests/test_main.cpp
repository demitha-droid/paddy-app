#include "backup.hpp"
#include "db.hpp"
#include "firebase.hpp"
#include "formatters.hpp"
#include "models.hpp"
#include "report.hpp"
#include "validation.hpp"

#include <cmath>
#include <cstdlib>
#include <iostream>
#include <string>
#include <vector>

using namespace ps;

static int g_passed = 0;
static int g_failed = 0;

static void check(bool cond, const char* expr, const char* file, int line) {
    if (!cond) {
        std::cerr << "FAIL [" << file << ":" << line << "]: " << expr << "\n";
        ++g_failed;
    }
}

#define CHECK(expr) check((expr), #expr, __FILE__, __LINE__)
#define CHECK_NEAR(a, b, eps) check(std::fabs((a) - (b)) <= (eps), #a " ~= " #b, __FILE__, __LINE__)

static void run_test(const char* name, void (*fn)()) {
    int before = g_failed;
    fn();
    if (g_failed == before) {
        std::cout << "[PASS] " << name << "\n";
        ++g_passed;
    } else {
        std::cout << "[FAIL] " << name << "\n";
    }
}

static void test_validation_and_formatters() {
    CHECK(validation::is_valid_iso_date("2026-12-25"));
    CHECK(!validation::is_valid_iso_date("2026-13-01"));
    CHECK(!validation::is_valid_iso_date("25-12-2026"));
    CHECK(!validation::is_valid_iso_date(""));

    CHECK_NEAR(validation::round_kg(12.3456), 12.346, 1e-6);
    CHECK(validation::parse_optional_double("  ", 0.0, validation::MAX_KG) == std::nullopt);
    CHECK(validation::parse_optional_double("-5", 0.0, validation::MAX_KG) == std::nullopt);
    CHECK_NEAR(*validation::parse_optional_double("250.5", 0.0, validation::MAX_KG), 250.5, 1e-6);
    CHECK(validation::parse_optional_int64("42", 0, validation::MAX_BAGS).value_or(-1) == 42);
    CHECK(validation::parse_optional_int64("abc", 0, validation::MAX_BAGS) == std::nullopt);

    CHECK(fmt::format_commas_int(1234567) == "1,234,567");
    CHECK(fmt::format_approx_bags(250.0) == 5);
    CHECK(fmt::days_between_iso("2026-12-01", "2026-12-25") == 24);
    CHECK(fmt::add_days_iso("2026-12-28", 5) == "2027-01-02");
    auto wb = fmt::week_bounds_iso("2026-12-25");
    CHECK(wb.first == "2026-12-21" && wb.second == "2026-12-27");
}

static void test_ledger_balances_and_correction() {
    StoreDb db;
    std::string err;
    CHECK(db.open_in_memory(err));

    int64_t id = 0;
    CHECK(db.add_paddy_in("2026-12-01", "2026-11-20", "Samba", 1000.0, 20, "Donor A", "0771234567", "Kandy", "good", id, err));
    CHECK(db.add_rice_in("2026-12-02", "Nadu", 300.0, std::nullopt, "offering", id, err));
    CHECK(db.add_rice_out("2026-12-03", "Aramaya", 120.0, "Nadu", "alms", id, err));
    CHECK(db.add_rice_out("2026-12-04", "Kitchen", 50.0, "Nadu", std::nullopt, id, err));

    auto b = db.get_balances();
    CHECK_NEAR(b.paddy_kg, 1000.0, 1e-4);
    CHECK(b.paddy_bags == 20);
    CHECK_NEAR(b.rice_kg, 130.0, 1e-4);
    CHECK_NEAR(b.broken_kg, 0.0, 1e-4);
    CHECK(b.husk_bags == 0);

    // Correction sets rice to 200 kg
    CHECK(db.correct_stock(Commodity::Rice, 200.0, std::nullopt, "recount", err));
    b = db.get_balances();
    CHECK_NEAR(b.rice_kg, 200.0, 1e-4);

    // Distinct dropdown seeds
    auto paddy_vars = db.get_distinct_varieties(Commodity::Paddy);
    CHECK(!paddy_vars.empty() && paddy_vars[0] == "Samba");
}

static void test_milling_and_service_meter() {
    StoreDb db;
    std::string err;
    CHECK(db.open_in_memory(err));

    int64_t id = 0;
    CHECK(db.add_paddy_in("2026-12-01", std::nullopt, "Nadu", 2000.0, 40, std::nullopt, std::nullopt, std::nullopt, std::nullopt, id, err));

    MillingRecord m;
    m.date = "2026-12-05";
    m.end_date = "2026-12-10";
    m.variety = "Nadu";
    m.paddy_kg = 500.0;
    m.paddy_bags = 10;
    m.meter_start = 100.0;
    m.meter_end = 145.5;
    m.service_done = false;
    int64_t mid = 0;
    CHECK(db.add_milling(m, mid, err));
    CHECK(mid > 0);
    CHECK_NEAR(db.get_machine_service_progress_kg(), 500.0, 1e-4);

    // Update later with outcomes
    m.id = mid;
    m.rice_kg = 320.0;
    m.broken_kg = 40.0;
    m.husk_bags = 8;
    CHECK(db.update_milling(m, err));

    auto b = db.get_balances();
    CHECK_NEAR(b.paddy_kg, 1500.0, 1e-4);
    CHECK_NEAR(b.rice_kg, 320.0, 1e-4);
    CHECK_NEAR(b.broken_kg, 40.0, 1e-4);
    CHECK(b.husk_bags == 8);

    // Service done resets counter
    MillingRecord m2;
    m2.date = "2026-12-15";
    m2.paddy_kg = 300.0;
    m2.service_done = true;
    int64_t mid2 = 0;
    CHECK(db.add_milling(m2, mid2, err));
    CHECK_NEAR(db.get_machine_service_progress_kg(), 0.0, 1e-4);

    // kWh display readings include milling
    auto kwhs = db.get_all_kwh_meter_readings();
    CHECK(!kwhs.empty());
    CHECK(kwhs[0].is_from_milling);
    CHECK_NEAR(kwhs[0].kwh, 45.5, 1e-4);
}

static void test_daily_updates() {
    StoreDb db;
    std::string err;
    CHECK(db.open_in_memory(err));

    DailyUpdateItem add_paddy;
    add_paddy.commodity = Commodity::Paddy;
    add_paddy.is_add = true;
    add_paddy.weight_kg = 400.0;
    add_paddy.bags = 8;
    add_paddy.variety = "Keeri Samba";

    DailyUpdateItem out_rice;
    out_rice.commodity = Commodity::Rice;
    out_rice.is_add = false;
    out_rice.weight_kg = 100.0;
    out_rice.destination = "Aramaya";

    auto shortfalls = db.check_daily_updates_shortfall({add_paddy, out_rice});
    CHECK(shortfalls.size() == 1); // rice shortfall

    std::vector<int64_t> ids;
    CHECK(db.add_daily_updates("2026-12-20", {add_paddy, out_rice}, ids, err));
    CHECK(ids.size() == 2);

    auto deltas = db.get_daily_net_deltas("2026-12-20");
    CHECK_NEAR(deltas.paddy_kg, 400.0, 1e-4);
    CHECK_NEAR(deltas.rice_kg, -100.0, 1e-4);
}

static void test_notices_and_meter_readings() {
    StoreDb db;
    std::string err;
    CHECK(db.open_in_memory(err));

    StoreNotice n;
    n.id = "n1";
    n.title = "Need N95 masks";
    n.note = "For milling dust";
    n.priority = NoticePriority::Urgent;
    n.status = NoticeStatus::Open;
    n.created_by = "editor@test.com";
    n.created_at = 1000;
    n.updated_at = 1000;
    CHECK(db.upsert_notice(n, err));

    n.status = NoticeStatus::Fulfilled;
    n.resolved_note = "Bought 20 masks";
    n.resolved_at = 2000;
    n.updated_at = 2000;
    CHECK(db.upsert_notice(n, err));

    auto notices = db.get_notices();
    CHECK(notices.size() == 1);
    CHECK(notices[0].status == NoticeStatus::Fulfilled);
    CHECK(notices[0].resolved_note.value_or("") == "Bought 20 masks");

    MeterReading mr;
    mr.id = "m1";
    mr.start_date = "2026-12-01";
    mr.end_date = "2026-12-07";
    mr.meter_start = 1000.0;
    mr.meter_end = 1080.0;
    mr.kwh = 80.0;
    mr.rice_kg = 600.0;
    mr.updated_at = 3000;
    CHECK(db.upsert_meter_reading(mr, err));

    auto mrs = db.get_standalone_meter_readings();
    CHECK(mrs.size() == 1);
    CHECK_NEAR(mrs[0].kwh, 80.0, 1e-4);
    CHECK_NEAR(mrs[0].rice_kg.value_or(0.0), 600.0, 1e-4);
}

static void test_aramaya_rice_needs() {
    StoreDb db;
    std::string err;
    CHECK(db.open_in_memory(err));

    int64_t id = 0;
    CHECK(db.add_rice_in("2026-12-01", "Nadu", 2000.0, std::nullopt, std::nullopt, id, err));
    CHECK(db.add_rice_out("2026-12-02", "Aramaya", 500.0, "Nadu", "delivery 1", id, err));

    AramayaRiceNeed a1;
    a1.id = "a1";
    a1.kg = 1000.0;
    a1.date = "2026-12-01";
    a1.note = "Katina";
    a1.priority = NoticePriority::Urgent;
    a1.status = AramayaNeedStatus::Open;
    a1.fulfilled_kg = 400.0;
    a1.updated_at = 100;
    CHECK(db.upsert_aramaya_need(a1, err));

    auto st = db.get_aramaya_rice_meter_state();
    CHECK(st.pending_count == 1);
    CHECK(st.fulfilled_count == 0);
    CHECK(st.has_urgent_open);
    CHECK_NEAR(st.total_needed_kg, 1000.0, 1e-4);
    CHECK_NEAR(st.total_sent_kg, 500.0, 1e-4);
    CHECK_NEAR(st.pending_remaining_kg, 600.0, 1e-4);

    // Complete it
    a1.status = AramayaNeedStatus::Fulfilled;
    a1.fulfilled_kg = 1000.0;
    a1.fulfilled_date = "2026-12-05";
    a1.fulfilled_note = "All sent";
    a1.updated_at = 200;
    CHECK(db.upsert_aramaya_need(a1, err));

    st = db.get_aramaya_rice_meter_state();
    CHECK(st.pending_count == 0);
    CHECK(st.fulfilled_count == 1);
    CHECK(!st.has_urgent_open);
    CHECK_NEAR(st.balance_kg(), -500.0, 1e-4);
}

static void test_backup_v9_roundtrip_and_tamper() {
    StoreDb db;
    std::string err;
    CHECK(db.open_in_memory(err));

    int64_t id = 0;
    CHECK(db.add_paddy_in("2026-12-01", "2026-11-15", "Samba", 750.0, 15, "Temple Donor", "071", "Galle", "ok", id, err));
    MillingRecord m;
    m.date = "2026-12-02";
    m.end_date = "2026-12-05";
    m.paddy_kg = 200.0;
    m.rice_kg = 130.0;
    m.meter_start = 50.0;
    m.meter_end = 70.0;
    CHECK(db.add_milling(m, id, err));

    StoreNotice n;
    n.id = "n-bkp";
    n.title = "Need sacks";
    n.created_at = 100;
    n.updated_at = 100;
    CHECK(db.upsert_notice(n, err));

    MeterReading mr;
    mr.id = "mr-bkp";
    mr.start_date = "2026-12-01";
    mr.kwh = 25.0;
    mr.rice_kg = 200.0;
    mr.updated_at = 100;
    CHECK(db.upsert_meter_reading(mr, err));

    AramayaRiceNeed a;
    a.id = "ar-bkp";
    a.kg = 500.0;
    a.date = "2026-12-01";
    a.note = "Dakkhineyyo";
    a.updated_at = 100;
    CHECK(db.upsert_aramaya_need(a, err));

    auto snap = db.export_snapshot();
    std::string encoded = backup::encode_snapshot(snap);
    CHECK(!encoded.empty());

    BackupSnapshot decoded;
    CHECK(backup::decode_and_validate(encoded, decoded, err));
    CHECK(decoded.millings.size() == 1);
    CHECK(decoded.notices.size() == 1);
    CHECK(decoded.meter_readings.size() == 1);
    CHECK(decoded.aramaya_needs.size() == 1);

    // Restore into a fresh DB
    StoreDb db2;
    CHECK(db2.open_in_memory(err));
    CHECK(db2.apply_validated_backup(decoded, err));
    CHECK_NEAR(db2.get_balances().paddy_kg, 550.0, 1e-4);
    CHECK_NEAR(db2.get_balances().rice_kg, 130.0, 1e-4);

    // Tamper check
    std::string tampered = encoded;
    auto pos = tampered.find("Need sacks");
    CHECK(pos != std::string::npos);
    if (pos != std::string::npos) {
        tampered.replace(pos, 10, "Need BAGS!");
    }
    BackupSnapshot bad;
    CHECK(!backup::decode_and_validate(tampered, bad, err));
}

static void test_report_generation() {
    StoreDb db;
    std::string err;
    CHECK(db.open_in_memory(err));
    int64_t id = 0;
    CHECK(db.add_paddy_in("2026-12-25", std::nullopt, "Samba", 100.0, std::nullopt, std::nullopt, std::nullopt, std::nullopt, std::nullopt, id, err));
    auto sum = db.get_period_summary("2026-12-25", "2026-12-25");
    auto bal = db.get_balances();

    std::string en = report::generate_report(Lang::En, "2026-12-25", "2026-12-21 - 2026-12-27", "Dec 2026", "2026", sum, sum, sum, sum, bal);
    std::string si = report::generate_report(Lang::Si, "2026-12-25", "2026-12-21 - 2026-12-27", "දෙසැ 2026", "2026", sum, sum, sum, sum, bal);
    CHECK(en.find("100") != std::string::npos);
    CHECK(si.find("100") != std::string::npos);
    CHECK(en.find("not counted") != std::string::npos || en.find("Not counted") != std::string::npos || en.find("—") != std::string::npos);
}

static void test_firebase_config_and_cloud_sync() {
    auto cfg = SharedFirebaseConfig::from_json_str(SharedFirebaseConfig::embedded_config_json());
    CHECK(cfg.has_value());
    if (cfg) {
        CHECK(!cfg->project_id.empty());
        CHECK(!cfg->api_key.empty());
        CHECK(cfg->is_configured());
    }

    auto placeholder = SharedFirebaseConfig::from_json_str(
        R"({"project_id":"YOUR_FIREBASE_PROJECT_ID","api_key":"YOUR_KEY"})");
    CHECK(placeholder.has_value() && !placeholder->is_configured());

    std::string write_json = firebase_helpers::make_server_time_write_json(
        "projects/p1/databases/(default)/documents/stores/main/stock/balances",
        "editor@temple.org");
    CHECK(write_json.find("\"fieldPath\":\"updatedAt\"") != std::string::npos);
    CHECK(write_json.find("\"setToServerValue\":\"REQUEST_TIME\"") != std::string::npos);

    // Ensure cloud stock snapshot leaves notices, meter readings, and aramaya needs untouched
    StoreDb db;
    std::string err;
    CHECK(db.open_in_memory(err));
    StoreNotice n;
    n.id = "keep-n"; n.title = "Keep me"; n.created_at = 1; n.updated_at = 1;
    CHECK(db.upsert_notice(n, err));

    BackupSnapshot remote;
    remote.includes_notices = false;
    remote.includes_meter_readings = false;
    remote.includes_aramaya_needs = false;
    LedgerEntry le;
    le.id = 10; le.date = "2026-12-20"; le.commodity = Commodity::Paddy;
    le.delta_kg = 250.0; le.delta_bags = 5; le.kind = LedgerKind::PaddyIn;
    remote.ledger_entries.push_back(le);

    bool changed = false;
    CHECK(db.apply_cloud_stock_snapshot_if_changed(remote, true, changed, err));
    CHECK(changed);
    CHECK_NEAR(db.get_balances().paddy_kg, 250.0, 1e-4);
    CHECK(db.get_notices().size() == 1 && db.get_notices()[0].id == "keep-n");

    // Re-applying identical snapshot reports changed == false
    bool changed2 = true;
    CHECK(db.apply_cloud_stock_snapshot_if_changed(remote, true, changed2, err));
    CHECK(!changed2);
}

static void test_dropdown_renames_and_atomic_backup() {
    StoreDb db;
    std::string err;
    CHECK(db.open_in_memory(err));

    int64_t id = 0;
    CHECK(db.add_paddy_in("2026-12-01", std::nullopt, "Samba", 500.0, 10, std::nullopt, std::nullopt, std::nullopt, std::nullopt, id, err));
    CHECK(db.add_rice_out("2026-12-02", "Aramaya", 100.0, "Samba", std::nullopt, id, err));

    CHECK(db.rename_variety(Commodity::Paddy, "Samba", "Keeri Samba", err));
    auto pvars = db.get_distinct_varieties(Commodity::Paddy);
    CHECK(pvars.size() == 1 && pvars[0] == "Keeri Samba");

    CHECK(db.rename_destination("Aramaya", "Main Hall", err));
    auto dests = db.get_distinct_destinations();
    CHECK(dests.size() == 1 && dests[0] == "Main Hall");

    std::string tmp = "test_auto_backup_tmp.json";
    CHECK(backup::write_atomic_backup_file(tmp, db.export_snapshot(), err));
    std::remove(tmp.c_str());
}

int main() {
    run_test("validation_and_formatters", test_validation_and_formatters);
    run_test("ledger_balances_and_correction", test_ledger_balances_and_correction);
    run_test("milling_and_service_meter", test_milling_and_service_meter);
    run_test("daily_updates", test_daily_updates);
    run_test("notices_and_meter_readings", test_notices_and_meter_readings);
    run_test("aramaya_rice_needs", test_aramaya_rice_needs);
    run_test("backup_v9_roundtrip_and_tamper", test_backup_v9_roundtrip_and_tamper);
    run_test("report_generation", test_report_generation);
    run_test("firebase_config_and_cloud_sync", test_firebase_config_and_cloud_sync);
    run_test("dropdown_renames_and_atomic_backup", test_dropdown_renames_and_atomic_backup);

    std::cout << "\nSummary: " << g_passed << " passed, " << g_failed << " failed assertions.\n";
    return g_failed == 0 ? 0 : 1;
}
