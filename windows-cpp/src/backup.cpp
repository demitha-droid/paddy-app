#include "backup.hpp"
#include "formatters.hpp"
#include "validation.hpp"

#include <nlohmann/json.hpp>
#include <algorithm>
#include <cmath>
#include <cstdio>
#include <filesystem>
#include <fstream>
#include <unordered_set>

#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <bcrypt.h>

using json = nlohmann::json;

namespace ps::backup {

std::string sha256_hex(const std::string& input) {
    BCRYPT_ALG_HANDLE alg = nullptr;
    if (BCryptOpenAlgorithmProvider(&alg, BCRYPT_SHA256_ALGORITHM, nullptr, 0) != 0) {
        return "";
    }
    DWORD hash_len = 32;
    uint8_t hash[32]{};
    BCRYPT_HASH_HANDLE h = nullptr;
    NTSTATUS st = BCryptCreateHash(alg, &h, nullptr, 0, nullptr, 0, 0);
    if (st == 0) {
        if (!input.empty()) {
            BCryptHashData(h, reinterpret_cast<PUCHAR>(const_cast<char*>(input.data())), static_cast<ULONG>(input.size()), 0);
        }
        BCryptFinishHash(h, hash, hash_len, 0);
        BCryptDestroyHash(h);
    }
    BCryptCloseAlgorithmProvider(alg, 0);
    char hex[65];
    for (size_t i = 0; i < 32; ++i) {
        std::snprintf(hex + i * 2, 3, "%02x", hash[i]);
    }
    hex[64] = '\0';
    return hex;
}

static std::string fmt_java_double(double v) {
    double r = validation::round_kg(v);
    if (r == 0.0) return "0.0";
    if (std::fabs(r - std::trunc(r)) < 1e-9) {
        char buf[64];
        std::snprintf(buf, sizeof(buf), "%.1f", r);
        return buf;
    }
    char buf[64];
    std::snprintf(buf, sizeof(buf), "%.3f", r);
    std::string s = buf;
    while (s.size() > 1 && s.back() == '0' && s[s.size() - 2] != '.') s.pop_back();
    return s;
}

static std::string fmt_opt_double(const std::optional<double>& v) {
    return v ? fmt_java_double(*v) : "~";
}

static std::string fmt_opt_i64(const std::optional<int64_t>& v) {
    return v ? std::to_string(*v) : "~";
}

static std::string escape_field(const std::optional<std::string>& v) {
    if (!v) return "~";
    std::string out;
    out.reserve(v->size());
    for (char c : *v) {
        if (c == '\\') out += "\\\\";
        else if (c == '|') out += "\\p";
        else if (c == '\n') out += "\\n";
        else out.push_back(c);
    }
    return out;
}

std::string compute_checksum(
    int64_t version,
    const std::vector<MillingRecord>& millings,
    const std::vector<LedgerEntry>& ledger,
    const std::vector<StoreNotice>& notices,
    const std::vector<MeterReading>& meter_readings,
    const std::vector<AramayaRiceNeed>& aramaya_needs
) {
    std::string sb;
    sb += std::string(APP_ID) + "|" + std::to_string(version) + "|" + std::to_string(millings.size()) + "|" + std::to_string(ledger.size());
    if (version >= 4) sb += "|" + std::to_string(notices.size());
    if (version >= 5) sb += "|" + std::to_string(meter_readings.size());
    if (version >= 6) sb += "|" + std::to_string(aramaya_needs.size());
    sb.push_back('\n');

    for (const auto& m : millings) {
        sb += "M|" + std::to_string(m.id) + "|" + escape_field(m.date) + "|" + fmt_opt_double(m.paddy_kg)
            + "|" + fmt_opt_i64(m.paddy_bags) + "|" + fmt_opt_double(m.rice_kg) + "|" + fmt_opt_double(m.broken_kg)
            + "|" + fmt_opt_i64(m.husk_bags) + "|" + (m.service_done ? "1" : "0");
        if (version >= 3) {
            sb += "|" + escape_field(m.end_date) + "|" + escape_field(m.variety)
                + "|" + fmt_opt_double(m.meter_start) + "|" + fmt_opt_double(m.meter_end);
        }
        sb.push_back('\n');
    }
    for (const auto& e : ledger) {
        sb += "L|" + std::to_string(e.id) + "|" + escape_field(e.date) + "|" + commodity_db_value(e.commodity)
            + "|" + fmt_opt_double(e.delta_kg) + "|" + fmt_opt_i64(e.delta_bags) + "|" + ledger_kind_db_value(e.kind)
            + "|" + escape_field(e.variety) + "|" + escape_field(e.harvest_date) + "|" + escape_field(e.destination)
            + "|" + escape_field(e.note) + "|" + (e.milling_id ? std::to_string(*e.milling_id) : "~");
        if (version >= 2) {
            sb += "|" + escape_field(e.donor_name) + "|" + escape_field(e.donor_phone) + "|" + escape_field(e.donor_address);
        }
        sb.push_back('\n');
    }
    if (version >= 4) {
        for (const auto& n : notices) {
            sb += "N|" + escape_field(n.id) + "|" + escape_field(n.title) + "|" + escape_field(n.note)
                + "|" + notice_priority_db_value(n.priority) + "|" + notice_status_db_value(n.status)
                + "|" + escape_field(n.created_by) + "|" + std::to_string(n.created_at) + "|" + std::to_string(n.updated_at)
                + "|" + escape_field(n.resolved_by) + "|" + fmt_opt_i64(n.resolved_at);
            if (version >= 8) sb += "|" + escape_field(n.resolved_note);
            sb.push_back('\n');
        }
    }
    if (version >= 5) {
        for (const auto& mr : meter_readings) {
            sb += "K|" + escape_field(mr.id) + "|" + escape_field(mr.start_date) + "|" + escape_field(mr.end_date)
                + "|" + fmt_opt_double(mr.meter_start) + "|" + fmt_opt_double(mr.meter_end)
                + "|" + fmt_java_double(mr.kwh) + "|" + escape_field(mr.note) + "|" + std::to_string(mr.updated_at);
            if (version >= 7) sb += "|" + fmt_opt_double(mr.rice_kg);
            sb.push_back('\n');
        }
    }
    if (version >= 6) {
        for (const auto& an : aramaya_needs) {
            sb += "A|" + escape_field(an.id) + "|" + fmt_java_double(an.kg)
                + "|" + escape_field(an.date) + "|" + escape_field(an.note) + "|" + std::to_string(an.updated_at);
            if (version >= 9) {
                sb += "|" + std::string(aramaya_status_db_value(an.status))
                    + "|" + notice_priority_db_value(an.priority)
                    + "|" + escape_field(an.due_date)
                    + "|" + escape_field(an.variety)
                    + "|" + escape_field(an.requested_by)
                    + "|" + fmt_opt_double(an.fulfilled_kg)
                    + "|" + escape_field(an.fulfilled_date)
                    + "|" + escape_field(an.fulfilled_by)
                    + "|" + fmt_opt_i64(an.fulfilled_at)
                    + "|" + escape_field(an.fulfilled_note);
            }
            sb.push_back('\n');
        }
    }
    return sha256_hex(sb);
}

static json j_opt_str(const std::optional<std::string>& v) { return v ? json(*v) : json(nullptr); }
static json j_opt_dbl(const std::optional<double>& v) { return v ? json(validation::round_kg(*v)) : json(nullptr); }
static json j_opt_i64(const std::optional<int64_t>& v) { return v ? json(*v) : json(nullptr); }

std::string encode_snapshot(const BackupSnapshot& snapshot) {
    auto millings = snapshot.millings;
    std::sort(millings.begin(), millings.end(), [](const auto& a, const auto& b){ return a.id < b.id; });
    auto ledger = snapshot.ledger_entries;
    std::sort(ledger.begin(), ledger.end(), [](const auto& a, const auto& b){ return a.id < b.id; });
    auto notices = snapshot.notices;
    std::sort(notices.begin(), notices.end(), [](const auto& a, const auto& b){ return a.id < b.id; });
    auto meters = snapshot.meter_readings;
    std::sort(meters.begin(), meters.end(), [](const auto& a, const auto& b){ return a.id < b.id; });
    auto aramaya = snapshot.aramaya_needs;
    std::sort(aramaya.begin(), aramaya.end(), [](const auto& a, const auto& b){ return a.id < b.id; });

    std::string checksum = compute_checksum(FORMAT_VERSION, millings, ledger, notices, meters, aramaya);

    json m_arr = json::array();
    for (const auto& m : millings) {
        m_arr.push_back({
            {"id", m.id}, {"date", j_opt_str(m.date)}, {"end_date", j_opt_str(m.end_date)},
            {"variety", j_opt_str(m.variety)}, {"paddy_kg", j_opt_dbl(m.paddy_kg)},
            {"paddy_bags", j_opt_i64(m.paddy_bags)}, {"rice_kg", j_opt_dbl(m.rice_kg)},
            {"broken_kg", j_opt_dbl(m.broken_kg)}, {"husk_bags", j_opt_i64(m.husk_bags)},
            {"meter_start", j_opt_dbl(m.meter_start)}, {"meter_end", j_opt_dbl(m.meter_end)},
            {"service_done", m.service_done ? 1 : 0}
        });
    }
    json l_arr = json::array();
    for (const auto& e : ledger) {
        l_arr.push_back({
            {"id", e.id}, {"date", j_opt_str(e.date)}, {"commodity", commodity_db_value(e.commodity)},
            {"delta_kg", j_opt_dbl(e.delta_kg)}, {"delta_bags", j_opt_i64(e.delta_bags)},
            {"kind", ledger_kind_db_value(e.kind)}, {"variety", j_opt_str(e.variety)},
            {"harvest_date", j_opt_str(e.harvest_date)}, {"destination", j_opt_str(e.destination)},
            {"note", j_opt_str(e.note)}, {"milling_id", j_opt_i64(e.milling_id)},
            {"donor_name", j_opt_str(e.donor_name)}, {"donor_phone", j_opt_str(e.donor_phone)},
            {"donor_address", j_opt_str(e.donor_address)}
        });
    }
    json n_arr = json::array();
    for (const auto& n : notices) {
        n_arr.push_back({
            {"id", n.id}, {"title", n.title}, {"note", j_opt_str(n.note)},
            {"priority", notice_priority_db_value(n.priority)}, {"status", notice_status_db_value(n.status)},
            {"created_by", j_opt_str(n.created_by)}, {"created_at", n.created_at}, {"updated_at", n.updated_at},
            {"resolved_by", j_opt_str(n.resolved_by)}, {"resolved_at", j_opt_i64(n.resolved_at)},
            {"resolved_note", j_opt_str(n.resolved_note)}
        });
    }
    json k_arr = json::array();
    for (const auto& mr : meters) {
        k_arr.push_back({
            {"id", mr.id}, {"start_date", mr.start_date}, {"end_date", j_opt_str(mr.end_date)},
            {"meter_start", j_opt_dbl(mr.meter_start)}, {"meter_end", j_opt_dbl(mr.meter_end)},
            {"kwh", validation::round_kg(mr.kwh)}, {"rice_kg", j_opt_dbl(mr.rice_kg)},
            {"note", j_opt_str(mr.note)}, {"updated_at", mr.updated_at}
        });
    }
    json a_arr = json::array();
    for (const auto& an : aramaya) {
        a_arr.push_back({
            {"id", an.id}, {"kg", validation::round_kg(an.kg)}, {"date", j_opt_str(an.date)},
            {"note", j_opt_str(an.note)}, {"updated_at", an.updated_at},
            {"status", aramaya_status_db_value(an.status)}, {"priority", notice_priority_db_value(an.priority)},
            {"due_date", j_opt_str(an.due_date)}, {"variety", j_opt_str(an.variety)},
            {"requested_by", j_opt_str(an.requested_by)}, {"fulfilled_kg", j_opt_dbl(an.fulfilled_kg)},
            {"fulfilled_date", j_opt_str(an.fulfilled_date)}, {"fulfilled_by", j_opt_str(an.fulfilled_by)},
            {"fulfilled_at", j_opt_i64(an.fulfilled_at)}, {"fulfilled_note", j_opt_str(an.fulfilled_note)}
        });
    }

    json root = {
        {"app", APP_ID}, {"version", FORMAT_VERSION},
        {"exported_at", fmt::now_timestamp_iso()},
        {"checksum_sha256", checksum},
        {"milling", m_arr}, {"ledger", l_arr},
        {"notices", n_arr}, {"meter_readings", k_arr}, {"aramaya_needs", a_arr}
    };
    return root.dump(2);
}

static std::optional<std::string> opt_str(const json& obj, const char* key) {
    if (!obj.contains(key) || obj[key].is_null() || !obj[key].is_string()) return std::nullopt;
    std::string s = fmt::trim_copy(obj[key].get<std::string>());
    return s.empty() ? std::nullopt : std::optional<std::string>(s);
}
static std::optional<double> opt_dbl(const json& obj, const char* key) {
    if (!obj.contains(key) || obj[key].is_null() || !obj[key].is_number()) return std::nullopt;
    double v = obj[key].get<double>();
    return std::isfinite(v) ? std::optional<double>(v) : std::nullopt;
}
static std::optional<int64_t> opt_i64(const json& obj, const char* key) {
    if (!obj.contains(key) || obj[key].is_null()) return std::nullopt;
    if (obj[key].is_number_integer()) return obj[key].get<int64_t>();
    if (obj[key].is_number_float()) {
        double d = obj[key].get<double>();
        if (std::isfinite(d) && std::fabs(d - std::trunc(d)) < 1e-9) return static_cast<int64_t>(d);
    }
    return std::nullopt;
}

static bool const_time_eq(const std::string& a, const std::string& b) {
    if (a.size() != b.size()) return false;
    unsigned char diff = 0;
    for (size_t i = 0; i < a.size(); ++i) diff |= static_cast<unsigned char>(a[i] ^ b[i]);
    return diff == 0;
}

bool decode_and_validate(const std::string& raw_json, BackupSnapshot& out, std::string& err) {
    if (fmt::trim_copy(raw_json).empty()) { err = "Backup file is empty."; return false; }
    if (raw_json.size() > MAX_BACKUP_BYTES) { err = "Backup file is too large."; return false; }

    json root;
    try { root = json::parse(raw_json); } catch (...) { err = "Invalid backup file: not valid JSON."; return false; }
    if (!root.is_object()) { err = "Invalid backup file: expected JSON object."; return false; }
    if (opt_str(root, "app") != APP_ID) { err = "Invalid backup file: not a Paddy Store backup."; return false; }

    auto ver_opt = opt_i64(root, "version");
    if (!ver_opt || *ver_opt < 1 || *ver_opt > FORMAT_VERSION) {
        err = "Unsupported backup version.";
        return false;
    }
    int64_t version = *ver_opt;
    auto exp_cs = opt_str(root, "checksum_sha256");
    if (!exp_cs || exp_cs->size() != 64) { err = "Missing or invalid checksum."; return false; }
    std::string expected_cs = fmt::to_lower_ascii(*exp_cs);

    if (!root.contains("milling") || !root["milling"].is_array() || !root.contains("ledger") || !root["ledger"].is_array()) {
        err = "Invalid backup file: missing milling or ledger table.";
        return false;
    }

    BackupSnapshot snap;
    std::unordered_set<int64_t> m_ids;
    for (const auto& obj : root["milling"]) {
        if (!obj.is_object()) { err = "Invalid milling row."; return false; }
        auto id = opt_i64(obj, "id");
        if (!id || *id <= 0 || !m_ids.insert(*id).second) { err = "Invalid/duplicate milling id."; return false; }
        MillingRecord m;
        m.id = *id;
        m.date = opt_str(obj, "date");
        m.end_date = version >= 3 ? opt_str(obj, "end_date") : m.date;
        m.variety = version >= 3 ? opt_str(obj, "variety") : std::nullopt;
        m.paddy_kg = opt_dbl(obj, "paddy_kg");
        m.paddy_bags = opt_i64(obj, "paddy_bags");
        m.rice_kg = opt_dbl(obj, "rice_kg");
        m.broken_kg = opt_dbl(obj, "broken_kg");
        m.husk_bags = opt_i64(obj, "husk_bags");
        m.meter_start = version >= 3 ? opt_dbl(obj, "meter_start") : std::nullopt;
        m.meter_end = version >= 3 ? opt_dbl(obj, "meter_end") : std::nullopt;
        if (obj.contains("service_done") && obj["service_done"].is_boolean()) m.service_done = obj["service_done"].get<bool>();
        else m.service_done = opt_i64(obj, "service_done").value_or(0) != 0;
        snap.millings.push_back(m);
    }
    std::sort(snap.millings.begin(), snap.millings.end(), [](const auto& a, const auto& b){ return a.id < b.id; });

    std::unordered_set<int64_t> l_ids;
    for (const auto& obj : root["ledger"]) {
        if (!obj.is_object()) { err = "Invalid ledger row."; return false; }
        auto id = opt_i64(obj, "id");
        auto comm_s = opt_str(obj, "commodity");
        auto kind_s = opt_str(obj, "kind");
        if (!id || *id <= 0 || !l_ids.insert(*id).second || !comm_s || !kind_s) {
            err = "Invalid/duplicate ledger row."; return false;
        }
        auto comm = commodity_from_db(*comm_s);
        auto kind = ledger_kind_from_db(*kind_s);
        if (!comm || !kind) { err = "Unknown commodity or kind in ledger."; return false; }
        LedgerEntry e;
        e.id = *id;
        e.date = opt_str(obj, "date");
        e.commodity = *comm;
        e.delta_kg = opt_dbl(obj, "delta_kg");
        e.delta_bags = opt_i64(obj, "delta_bags");
        e.kind = *kind;
        e.variety = opt_str(obj, "variety");
        e.harvest_date = opt_str(obj, "harvest_date");
        e.destination = opt_str(obj, "destination");
        e.note = opt_str(obj, "note");
        e.milling_id = opt_i64(obj, "milling_id");
        if (version >= 2) {
            e.donor_name = opt_str(obj, "donor_name");
            e.donor_phone = opt_str(obj, "donor_phone");
            e.donor_address = opt_str(obj, "donor_address");
        }
        snap.ledger_entries.push_back(e);
    }
    std::sort(snap.ledger_entries.begin(), snap.ledger_entries.end(), [](const auto& a, const auto& b){ return a.id < b.id; });

    snap.includes_notices = version >= 4;
    if (snap.includes_notices) {
        if (!root.contains("notices") || !root["notices"].is_array()) { err = "Missing notices table."; return false; }
        for (const auto& obj : root["notices"]) {
            auto id = opt_str(obj, "id");
            auto title = opt_str(obj, "title");
            if (!id || !title) { err = "Invalid notice row."; return false; }
            StoreNotice n;
            n.id = *id;
            n.title = *title;
            n.note = opt_str(obj, "note");
            n.priority = notice_priority_from_db(opt_str(obj, "priority").value_or("NORMAL"));
            n.status = notice_status_from_db(opt_str(obj, "status").value_or("OPEN"));
            n.created_by = opt_str(obj, "created_by");
            n.created_at = opt_i64(obj, "created_at").value_or(0);
            n.updated_at = opt_i64(obj, "updated_at").value_or(0);
            n.resolved_by = opt_str(obj, "resolved_by");
            n.resolved_at = opt_i64(obj, "resolved_at");
            n.resolved_note = version >= 8 ? opt_str(obj, "resolved_note") : std::nullopt;
            snap.notices.push_back(n);
        }
        std::sort(snap.notices.begin(), snap.notices.end(), [](const auto& a, const auto& b){ return a.id < b.id; });
    }

    snap.includes_meter_readings = version >= 5;
    if (snap.includes_meter_readings) {
        if (!root.contains("meter_readings") || !root["meter_readings"].is_array()) { err = "Missing meter_readings table."; return false; }
        for (const auto& obj : root["meter_readings"]) {
            auto id = opt_str(obj, "id");
            auto sd = opt_str(obj, "start_date");
            auto kwh = opt_dbl(obj, "kwh");
            if (!id || !sd || !kwh || *kwh <= 0.0 || *kwh > validation::MAX_KWH) { err = "Invalid meter reading row."; return false; }
            MeterReading mr;
            mr.id = *id;
            mr.start_date = *sd;
            mr.end_date = opt_str(obj, "end_date");
            mr.meter_start = opt_dbl(obj, "meter_start");
            mr.meter_end = opt_dbl(obj, "meter_end");
            mr.kwh = validation::round_kg(*kwh);
            mr.rice_kg = version >= 7 ? opt_dbl(obj, "rice_kg") : std::nullopt;
            mr.note = opt_str(obj, "note");
            mr.updated_at = opt_i64(obj, "updated_at").value_or(0);
            snap.meter_readings.push_back(mr);
        }
        std::sort(snap.meter_readings.begin(), snap.meter_readings.end(), [](const auto& a, const auto& b){ return a.id < b.id; });
    }

    snap.includes_aramaya_needs = version >= 6;
    if (snap.includes_aramaya_needs) {
        if (!root.contains("aramaya_needs") || !root["aramaya_needs"].is_array()) { err = "Missing aramaya_needs table."; return false; }
        for (const auto& obj : root["aramaya_needs"]) {
            auto id = opt_str(obj, "id");
            auto kg = opt_dbl(obj, "kg");
            if (!id || !kg || *kg <= 0.0 || *kg > validation::MAX_KG) { err = "Invalid aramaya_needs row."; return false; }
            AramayaRiceNeed an;
            an.id = *id;
            an.kg = validation::round_kg(*kg);
            an.date = opt_str(obj, "date");
            an.note = opt_str(obj, "note");
            an.updated_at = opt_i64(obj, "updated_at").value_or(0);
            if (version >= 9) {
                an.status = aramaya_status_from_db(opt_str(obj, "status").value_or("OPEN"));
                an.priority = notice_priority_from_db(opt_str(obj, "priority").value_or("NORMAL"));
                an.due_date = opt_str(obj, "due_date");
                an.variety = opt_str(obj, "variety");
                an.requested_by = opt_str(obj, "requested_by");
                an.fulfilled_kg = opt_dbl(obj, "fulfilled_kg");
                an.fulfilled_date = opt_str(obj, "fulfilled_date");
                an.fulfilled_by = opt_str(obj, "fulfilled_by");
                an.fulfilled_at = opt_i64(obj, "fulfilled_at");
                an.fulfilled_note = opt_str(obj, "fulfilled_note");
            }
            snap.aramaya_needs.push_back(an);
        }
        std::sort(snap.aramaya_needs.begin(), snap.aramaya_needs.end(), [](const auto& a, const auto& b){ return a.id < b.id; });
    }

    std::string actual_cs = compute_checksum(version, snap.millings, snap.ledger_entries, snap.notices, snap.meter_readings, snap.aramaya_needs);
    if (!const_time_eq(expected_cs, actual_cs)) {
        err = "Backup integrity check failed (checksum mismatch).";
        return false;
    }

    out = std::move(snap);
    return true;
}

bool write_atomic_backup_file(const std::string& path, const BackupSnapshot& snapshot, std::string& err) {
    namespace fs = std::filesystem;
    std::string encoded = encode_snapshot(snapshot);
    std::error_code ec;
    fs::path dst(path);
    if (dst.has_parent_path()) {
        fs::create_directories(dst.parent_path(), ec);
    }
    std::string tmp_path = path + ".tmp";
    {
        std::ofstream ofs(tmp_path, std::ios::binary | std::ios::trunc);
        if (!ofs) {
            err = "Failed to open temporary backup file for writing.";
            return false;
        }
        ofs.write(encoded.data(), static_cast<std::streamsize>(encoded.size()));
        ofs.flush();
        if (!ofs.good()) {
            err = "Failed to write backup data.";
            return false;
        }
    }
    fs::rename(tmp_path, dst, ec);
    if (ec) {
        fs::remove(dst, ec);
        ec.clear();
        fs::rename(tmp_path, dst, ec);
        if (ec) {
            err = "Failed to move backup file into place: " + ec.message();
            fs::remove(tmp_path, ec);
            return false;
        }
    }
    return true;
}

} // namespace ps::backup
