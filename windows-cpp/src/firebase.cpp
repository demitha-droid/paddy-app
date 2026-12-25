#include "firebase.hpp"
#include "embedded_firebase_config.hpp"
#include "formatters.hpp"
#include "validation.hpp"
#include "winhttp.hpp"

#define WIN32_LEAN_AND_MEAN
#include <windows.h>

#include <nlohmann/json.hpp>
#include <algorithm>
#include <cctype>
#include <chrono>
#include <cmath>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <set>
#include <sstream>
#include <unordered_set>

using json = nlohmann::json;
namespace fs = std::filesystem;

namespace ps {

namespace {

static std::string wide_to_utf8(const std::wstring& w) {
    if (w.empty()) return "";
    int n = WideCharToMultiByte(CP_UTF8, 0, w.c_str(), static_cast<int>(w.size()), nullptr, 0, nullptr, nullptr);
    std::string out(n, '\0');
    WideCharToMultiByte(CP_UTF8, 0, w.c_str(), static_cast<int>(w.size()), out.data(), n, nullptr, nullptr);
    return out;
}

static std::string get_exe_dir_utf8() {
    wchar_t buf[MAX_PATH] = {};
    DWORD len = GetModuleFileNameW(nullptr, buf, MAX_PATH);
    if (len == 0) return "";
    return wide_to_utf8(fs::path(std::wstring(buf, len)).parent_path().wstring());
}

static bool starts_with(const std::string& s, const char* prefix) {
    size_t plen = std::strlen(prefix);
    return s.size() >= plen && s.compare(0, plen, prefix) == 0;
}

static std::string read_file_text(const std::string& path) {
    std::ifstream ifs(fs::u8path(path), std::ios::binary);
    if (!ifs) return "";
    std::ostringstream ss;
    ss << ifs.rdbuf();
    return ss.str();
}

static void write_file_text(const std::string& path, const std::string& content) {
    std::error_code ec;
    fs::path p = fs::u8path(path);
    if (p.has_parent_path()) fs::create_directories(p.parent_path(), ec);
    std::ofstream ofs(p, std::ios::binary | std::ios::trunc);
    if (ofs) ofs.write(content.data(), static_cast<std::streamsize>(content.size()));
}

// ===== Firestore JSON Helpers =====

static json fs_str(const std::string& s) {
    return json{{"stringValue", s}};
}

static json fs_opt_str(const std::optional<std::string>& s) {
    if (s && !s->empty()) return json{{"stringValue", *s}};
    return json{{"nullValue", nullptr}};
}

static json fs_int(int64_t v) {
    return json{{"integerValue", std::to_string(v)}};
}

static json fs_opt_int(const std::optional<int64_t>& v) {
    if (v) return fs_int(*v);
    return json{{"nullValue", nullptr}};
}

static json fs_double(double v) {
    return json{{"doubleValue", validation::round_kg(v)}};
}

static json fs_opt_double(const std::optional<double>& v) {
    if (v) return fs_double(*v);
    return json{{"nullValue", nullptr}};
}

static json fs_write_with_server_time(const std::string& name, const json& fields) {
    return json{
        {"update", {
            {"name", name},
            {"fields", fields}
        }},
        {"updateTransforms", json::array({
            {
                {"fieldPath", "updatedAt"},
                {"setToServerValue", "REQUEST_TIME"}
            }
        })}
    };
}

static std::optional<int64_t> read_fs_int(const json& fields, const char* key) {
    if (!fields.is_object() || !fields.contains(key)) return std::nullopt;
    const auto& f = fields[key];
    if (!f.is_object() || !f.contains("integerValue")) return std::nullopt;
    if (f["integerValue"].is_string()) {
        try { return std::stoll(f["integerValue"].get<std::string>()); } catch (...) { return std::nullopt; }
    }
    if (f["integerValue"].is_number_integer()) return f["integerValue"].get<int64_t>();
    return std::nullopt;
}

static std::optional<double> read_fs_opt_double(const json& fields, const char* key) {
    if (!fields.is_object() || !fields.contains(key)) return std::nullopt;
    const auto& f = fields[key];
    if (!f.is_object() || f.contains("nullValue")) return std::nullopt;
    if (f.contains("doubleValue") && f["doubleValue"].is_number()) {
        return validation::round_kg(f["doubleValue"].get<double>());
    }
    auto i = read_fs_int(fields, key);
    if (i) return static_cast<double>(*i);
    return std::nullopt;
}

static std::optional<std::string> read_fs_str(const json& fields, const char* key) {
    if (!fields.is_object() || !fields.contains(key)) return std::nullopt;
    const auto& f = fields[key];
    if (!f.is_object() || !f.contains("stringValue") || !f["stringValue"].is_string()) return std::nullopt;
    return f["stringValue"].get<std::string>();
}

static std::optional<std::string> doc_name_id(const json& doc) {
    if (!doc.contains("name") || !doc["name"].is_string()) return std::nullopt;
    std::string name = doc["name"].get<std::string>();
    auto pos = name.rfind('/');
    if (pos == std::string::npos || pos + 1 >= name.size()) return std::nullopt;
    return name.substr(pos + 1);
}

static std::optional<std::string> json_error_message(const std::string& resp) {
    try {
        json v = json::parse(resp);
        if (v.contains("error") && v["error"].is_object() &&
            v["error"].contains("message") && v["error"]["message"].is_string()) {
            return v["error"]["message"].get<std::string>();
        }
    } catch (...) {}
    return std::nullopt;
}

// ===== Stored Auth Session (auth.json) =====

struct StoredAuthSession {
    std::string uid;
    std::string email;
    std::string refresh_token;
};

static std::string auth_session_path(const std::string& data_dir) {
    return data_dir + "\\auth.json";
}

static void save_auth_session(const std::string& data_dir, const StoredAuthSession& s) {
    json j = {
        {"uid", s.uid},
        {"email", s.email},
        {"refresh_token", s.refresh_token}
    };
    write_file_text(auth_session_path(data_dir), j.dump(2));
}

static std::optional<StoredAuthSession> load_auth_session(const std::string& data_dir) {
    std::string raw = read_file_text(auth_session_path(data_dir));
    if (raw.empty()) return std::nullopt;
    try {
        json j = json::parse(raw);
        StoredAuthSession s;
        s.uid = j.value("uid", "");
        s.email = j.value("email", "");
        s.refresh_token = j.value("refresh_token", "");
        if (s.uid.empty() || s.refresh_token.empty()) return std::nullopt;
        return s;
    } catch (...) {
        return std::nullopt;
    }
}

static void clear_auth_session(const std::string& data_dir) {
    std::error_code ec;
    fs::remove(fs::u8path(auth_session_path(data_dir)), ec);
}

// ===== Auth & Firestore REST Helpers =====

// Returns: 1 = exists (true), 0 = denied/not found (false), -1 = network/unknown (None)
static int check_editor_exists(const std::string& project_id, const std::string& uid, const std::string& id_token) {
    std::string url = "https://firestore.googleapis.com/v1/projects/" + project_id +
                      "/databases/(default)/documents/editors/" + uid;
    auto r = winhttp::http_request("GET", url, id_token, "", 10000);
    if (!r.ok) return -1;
    if (r.status == 200) return 1;
    if (r.status == 403 || r.status == 404) return 0;
    return -1;
}

static std::optional<std::pair<std::string, std::string>> refresh_id_token(const std::string& api_key, const std::string& refresh_token) {
    std::string url = "https://securetoken.googleapis.com/v1/token?key=" + api_key;
    json body = {
        {"grant_type", "refresh_token"},
        {"refresh_token", refresh_token}
    };
    auto r = winhttp::http_request("POST", url, "", body.dump(), 10000);
    if (!r.ok || r.status != 200) return std::nullopt;
    try {
        json v = json::parse(r.body);
        std::string id_t = v.value("id_token", "");
        if (id_t.empty()) return std::nullopt;
        std::string ref_t = v.value("refresh_token", refresh_token);
        return std::make_pair(id_t, ref_t);
    } catch (...) {
        return std::nullopt;
    }
}

static std::optional<std::string> fetch_update_marker(const std::string& project_id, const std::string& api_key, const char* rel_path) {
    std::string url = "https://firestore.googleapis.com/v1/projects/" + project_id +
                      "/databases/(default)/documents/stores/main/" + rel_path + "?key=" + api_key;
    auto r = winhttp::http_request("GET", url, "", "", 8000);
    if (!r.ok || r.status != 200) return std::nullopt;
    try {
        json v = json::parse(r.body);
        if (v.contains("updateTime") && v["updateTime"].is_string()) {
            return v["updateTime"].get<std::string>();
        }
    } catch (...) {}
    return std::nullopt;
}

static std::optional<std::vector<json>> list_collection_docs(const std::string& project_id, const std::string& api_key, const char* subcollection) {
    std::vector<json> docs;
    std::string page_token;
    while (true) {
        std::string url = "https://firestore.googleapis.com/v1/projects/" + project_id +
                          "/databases/(default)/documents/stores/main/" + subcollection +
                          "?pageSize=500&key=" + api_key;
        if (!page_token.empty()) {
            url += "&pageToken=" + winhttp::url_encode(page_token);
        }
        auto r = winhttp::http_request("GET", url, "", "", 12000);
        if (!r.ok || r.status != 200) return std::nullopt;
        try {
            json v = json::parse(r.body);
            if (v.contains("documents") && v["documents"].is_array()) {
                for (const auto& d : v["documents"]) docs.push_back(d);
            }
            if (v.contains("nextPageToken") && v["nextPageToken"].is_string()) {
                page_token = v["nextPageToken"].get<std::string>();
                if (page_token.empty()) break;
            } else {
                break;
            }
        } catch (...) {
            return std::nullopt;
        }
    }
    return docs;
}

static std::optional<MillingRecord> parse_fs_milling(const json& doc) {
    if (!doc.contains("fields") || !doc["fields"].is_object()) return std::nullopt;
    const auto& f = doc["fields"];
    auto id = read_fs_int(f, "id");
    if (!id) return std::nullopt;
    auto date = read_fs_str(f, "date");
    auto end_date = read_fs_str(f, "endDate");
    if (!end_date) end_date = date;
    bool svc = false;
    if (f.contains("serviceDone") && f["serviceDone"].is_object() &&
        f["serviceDone"].contains("booleanValue") && f["serviceDone"]["booleanValue"].is_boolean()) {
        svc = f["serviceDone"]["booleanValue"].get<bool>();
    }
    MillingRecord m;
    m.id = *id;
    m.date = date;
    m.end_date = end_date;
    m.variety = read_fs_str(f, "variety");
    m.paddy_kg = read_fs_opt_double(f, "paddyKg");
    m.paddy_bags = read_fs_int(f, "paddyBags");
    m.rice_kg = read_fs_opt_double(f, "riceKg");
    m.broken_kg = read_fs_opt_double(f, "brokenKg");
    m.husk_bags = read_fs_int(f, "huskBags");
    m.meter_start = read_fs_opt_double(f, "meterStart");
    m.meter_end = read_fs_opt_double(f, "meterEnd");
    m.service_done = svc;
    return m;
}

static std::optional<LedgerEntry> parse_fs_ledger(const json& doc) {
    if (!doc.contains("fields") || !doc["fields"].is_object()) return std::nullopt;
    const auto& f = doc["fields"];
    auto id = read_fs_int(f, "id");
    auto comm_s = read_fs_str(f, "commodity");
    auto kind_s = read_fs_str(f, "kind");
    if (!id || !comm_s || !kind_s) return std::nullopt;
    auto comm = commodity_from_db(*comm_s);
    auto kind = ledger_kind_from_db(*kind_s);
    if (!comm || !kind) return std::nullopt;
    LedgerEntry e;
    e.id = *id;
    e.date = read_fs_str(f, "date");
    e.commodity = *comm;
    e.delta_kg = read_fs_opt_double(f, "deltaKg");
    e.delta_bags = read_fs_int(f, "deltaBags");
    e.kind = *kind;
    e.variety = read_fs_str(f, "variety");
    e.harvest_date = read_fs_str(f, "harvestDate");
    e.destination = read_fs_str(f, "destination");
    e.note = read_fs_str(f, "note");
    e.milling_id = read_fs_int(f, "millingId");
    e.donor_name = read_fs_str(f, "donorName");
    e.donor_phone = read_fs_str(f, "donorPhone");
    e.donor_address = read_fs_str(f, "donorAddress");
    return e;
}

static std::optional<StoreNotice> parse_fs_notice(const json& doc) {
    if (!doc.contains("fields") || !doc["fields"].is_object()) return std::nullopt;
    const auto& f = doc["fields"];
    auto id = read_fs_str(f, "id");
    if (!id) id = doc_name_id(doc);
    auto title = read_fs_str(f, "title");
    if (!id || !title || fmt::trim_copy(*title).empty()) return std::nullopt;
    StoreNotice n;
    n.id = *id;
    n.title = *title;
    n.note = read_fs_str(f, "note");
    n.priority = notice_priority_from_db(read_fs_str(f, "priority").value_or("NORMAL"));
    n.status = notice_status_from_db(read_fs_str(f, "status").value_or("OPEN"));
    n.created_by = read_fs_str(f, "createdBy");
    n.created_at = read_fs_int(f, "createdAt").value_or(0);
    n.updated_at = read_fs_int(f, "updatedAt").value_or(0);
    n.resolved_by = read_fs_str(f, "resolvedBy");
    n.resolved_at = read_fs_int(f, "resolvedAt");
    n.resolved_note = read_fs_str(f, "resolvedNote");
    return n;
}

static std::optional<MeterReading> parse_fs_meter_reading(const json& doc) {
    if (!doc.contains("fields") || !doc["fields"].is_object()) return std::nullopt;
    const auto& f = doc["fields"];
    auto id = read_fs_str(f, "id");
    if (!id) id = doc_name_id(doc);
    auto sd = read_fs_str(f, "startDate");
    auto kwh = read_fs_opt_double(f, "kwh");
    if (!id || !sd || !validation::is_valid_iso_date(*sd) || !kwh || *kwh <= 0.0) return std::nullopt;
    MeterReading mr;
    mr.id = *id;
    mr.start_date = *sd;
    auto ed = read_fs_str(f, "endDate");
    if (ed && validation::is_valid_iso_date(*ed)) mr.end_date = ed;
    mr.meter_start = read_fs_opt_double(f, "meterStart");
    mr.meter_end = read_fs_opt_double(f, "meterEnd");
    mr.kwh = validation::round_kg(*kwh);
    auto rk = read_fs_opt_double(f, "riceKg");
    if (rk && std::isfinite(*rk) && *rk >= 0.0) mr.rice_kg = validation::round_kg(*rk);
    mr.note = read_fs_str(f, "note");
    mr.updated_at = read_fs_int(f, "updatedAt").value_or(0);
    return mr;
}

static std::optional<AramayaRiceNeed> parse_fs_aramaya_need(const json& doc) {
    if (!doc.contains("fields") || !doc["fields"].is_object()) return std::nullopt;
    const auto& f = doc["fields"];
    auto id = read_fs_str(f, "id");
    if (!id) id = doc_name_id(doc);
    auto kg = read_fs_opt_double(f, "kg");
    if (!id || !kg || *kg <= 0.0) return std::nullopt;
    AramayaRiceNeed an;
    an.id = *id;
    an.kg = validation::round_kg(*kg);
    auto dt = read_fs_str(f, "date");
    if (dt && validation::is_valid_iso_date(*dt)) an.date = dt;
    an.note = read_fs_str(f, "note");
    an.updated_at = read_fs_int(f, "updatedAt").value_or(0);
    an.status = aramaya_status_from_db(read_fs_str(f, "status").value_or("OPEN"));
    an.priority = notice_priority_from_db(read_fs_str(f, "priority").value_or("NORMAL"));
    auto due = read_fs_str(f, "dueDate");
    if (due && validation::is_valid_iso_date(*due)) an.due_date = due;
    an.variety = read_fs_str(f, "variety");
    an.requested_by = read_fs_str(f, "requestedBy");
    auto fk = read_fs_opt_double(f, "fulfilledKg");
    if (fk && std::isfinite(*fk) && *fk >= 0.0) an.fulfilled_kg = validation::round_kg(*fk);
    auto fd = read_fs_str(f, "fulfilledDate");
    if (fd && validation::is_valid_iso_date(*fd)) an.fulfilled_date = fd;
    an.fulfilled_by = read_fs_str(f, "fulfilledBy");
    an.fulfilled_at = read_fs_int(f, "fulfilledAt");
    an.fulfilled_note = read_fs_str(f, "fulfilledNote");
    return an;
}

static std::optional<std::pair<BackupSnapshot, bool>> fetch_remote_snapshot(const SharedFirebaseConfig& cfg) {
    std::string bal_url = "https://firestore.googleapis.com/v1/projects/" + cfg.project_id +
                          "/databases/(default)/documents/stores/main/stock/balances?key=" + cfg.api_key;
    auto bal_r = winhttp::http_request("GET", bal_url, "", "", 10000);
    if (!bal_r.ok) return std::nullopt;
    bool remote_initialized = (bal_r.status == 200);

    auto m_docs = list_collection_docs(cfg.project_id, cfg.api_key, "millings");
    auto l_docs = list_collection_docs(cfg.project_id, cfg.api_key, "ledger");
    if (!m_docs || !l_docs) return std::nullopt;

    BackupSnapshot snap;
    snap.includes_notices = false;
    snap.includes_meter_readings = false;
    snap.includes_aramaya_needs = false;

    for (const auto& d : *m_docs) {
        if (auto m = parse_fs_milling(d)) snap.millings.push_back(std::move(*m));
    }
    std::sort(snap.millings.begin(), snap.millings.end(), [](const auto& a, const auto& b){ return a.id < b.id; });

    for (const auto& d : *l_docs) {
        if (auto e = parse_fs_ledger(d)) snap.ledger_entries.push_back(std::move(*e));
    }
    std::sort(snap.ledger_entries.begin(), snap.ledger_entries.end(), [](const auto& a, const auto& b){ return a.id < b.id; });

    std::unordered_set<int64_t> m_ids;
    for (const auto& m : snap.millings) m_ids.insert(m.id);
    for (const auto& e : snap.ledger_entries) {
        if (e.milling_id && m_ids.find(*e.milling_id) == m_ids.end()) {
            return std::nullopt;
        }
    }
    return std::make_pair(std::move(snap), remote_initialized);
}

static std::optional<std::vector<StoreNotice>> fetch_remote_notices(const SharedFirebaseConfig& cfg) {
    auto docs = list_collection_docs(cfg.project_id, cfg.api_key, "notices");
    if (!docs) return std::nullopt;
    std::vector<StoreNotice> out;
    for (const auto& d : *docs) {
        if (auto n = parse_fs_notice(d)) out.push_back(std::move(*n));
    }
    std::sort(out.begin(), out.end(), [](const auto& a, const auto& b){ return a.id < b.id; });
    return out;
}

static std::optional<std::vector<MeterReading>> fetch_remote_meter_readings(const SharedFirebaseConfig& cfg) {
    auto docs = list_collection_docs(cfg.project_id, cfg.api_key, "meter_readings");
    if (!docs) return std::nullopt;
    std::vector<MeterReading> out;
    for (const auto& d : *docs) {
        if (auto mr = parse_fs_meter_reading(d)) out.push_back(std::move(*mr));
    }
    std::sort(out.begin(), out.end(), [](const auto& a, const auto& b){ return a.id < b.id; });
    return out;
}

static std::optional<std::vector<AramayaRiceNeed>> fetch_remote_aramaya_needs(const SharedFirebaseConfig& cfg) {
    auto docs = list_collection_docs(cfg.project_id, cfg.api_key, "aramaya_needs");
    if (!docs) return std::nullopt;
    std::vector<AramayaRiceNeed> out;
    for (const auto& d : *docs) {
        if (auto an = parse_fs_aramaya_need(d)) out.push_back(std::move(*an));
    }
    std::sort(out.begin(), out.end(), [](const auto& a, const auto& b){ return a.id < b.id; });
    return out;
}

static bool commit_writes(const std::string& url, const std::string& id_token, const json& writes, std::string& err, const char* label) {
    json body = {{"writes", writes}};
    auto r = winhttp::http_request("POST", url, id_token, body.dump(), 15000);
    if (!r.ok) {
        err = r.error.empty() ? "Network request failed." : r.error;
        return false;
    }
    if (r.status != 200) {
        err = std::string(label) + " " + std::to_string(r.status) + " failed: " + r.body;
        return false;
    }
    return true;
}

static bool push_notice_commit(const SharedFirebaseConfig& cfg, const ActiveEditor& ed,
                               const StoreNotice* upsert, const std::string* delete_id,
                               size_t open_count, std::string& err) {
    std::string prefix = "projects/" + cfg.project_id + "/databases/(default)/documents/stores/main";
    std::string commit_url = "https://firestore.googleapis.com/v1/projects/" + cfg.project_id +
                             "/databases/(default)/documents:commit";
    json writes = json::array();
    if (upsert) {
        const auto& n = *upsert;
        json f = {
            {"id", fs_str(n.id)},
            {"title", fs_str(n.title)},
            {"note", fs_opt_str(n.note)},
            {"priority", fs_str(notice_priority_db_value(n.priority))},
            {"status", fs_str(notice_status_db_value(n.status))},
            {"createdBy", fs_opt_str(n.created_by)},
            {"createdAt", fs_int(n.created_at)},
            {"updatedAt", fs_int(n.updated_at)},
            {"resolvedBy", fs_opt_str(n.resolved_by)},
            {"resolvedAt", fs_opt_int(n.resolved_at)},
            {"resolvedNote", fs_opt_str(n.resolved_note)}
        };
        writes.push_back({{"update", {{"name", prefix + "/notices/" + n.id}, {"fields", f}}}});
    } else if (delete_id) {
        writes.push_back({{"delete", prefix + "/notices/" + *delete_id}});
    }
    json mf = {{"openCount", fs_int(static_cast<int64_t>(open_count))}};
    writes.push_back(fs_write_with_server_time(prefix + "/meta/notices_state", mf));
    return commit_writes(commit_url, ed.id_token, writes, err, "Firestore notice commit");
}

static bool push_meter_reading_commit(const SharedFirebaseConfig& cfg, const ActiveEditor& ed,
                                      const MeterReading* upsert, const std::string* delete_id,
                                      size_t count, std::string& err) {
    std::string prefix = "projects/" + cfg.project_id + "/databases/(default)/documents/stores/main";
    std::string commit_url = "https://firestore.googleapis.com/v1/projects/" + cfg.project_id +
                             "/databases/(default)/documents:commit?key=" + cfg.api_key;
    json writes = json::array();
    if (upsert) {
        const auto& mr = *upsert;
        json f = {
            {"id", fs_str(mr.id)},
            {"startDate", fs_str(mr.start_date)},
            {"endDate", fs_opt_str(mr.end_date)},
            {"meterStart", fs_opt_double(mr.meter_start)},
            {"meterEnd", fs_opt_double(mr.meter_end)},
            {"kwh", fs_double(mr.kwh)},
            {"riceKg", fs_opt_double(mr.rice_kg)},
            {"note", fs_opt_str(mr.note)},
            {"updatedAt", fs_int(mr.updated_at)}
        };
        writes.push_back({{"update", {{"name", prefix + "/meter_readings/" + mr.id}, {"fields", f}}}});
    } else if (delete_id) {
        writes.push_back({{"delete", prefix + "/meter_readings/" + *delete_id}});
    }
    json mf = {{"count", fs_int(static_cast<int64_t>(count))}};
    writes.push_back(fs_write_with_server_time(prefix + "/meta/meter_readings_state", mf));
    return commit_writes(commit_url, ed.id_token, writes, err, "Firestore meter reading commit");
}

static bool push_aramaya_need_commit(const SharedFirebaseConfig& cfg, const ActiveEditor& ed,
                                     const AramayaRiceNeed* upsert, const std::string* delete_id,
                                     size_t count, std::string& err) {
    std::string prefix = "projects/" + cfg.project_id + "/databases/(default)/documents/stores/main";
    std::string commit_url = "https://firestore.googleapis.com/v1/projects/" + cfg.project_id +
                             "/databases/(default)/documents:commit?key=" + cfg.api_key;
    json writes = json::array();
    if (upsert) {
        const auto& an = *upsert;
        json f = {
            {"id", fs_str(an.id)},
            {"kg", fs_double(an.kg)},
            {"date", fs_opt_str(an.date)},
            {"note", fs_opt_str(an.note)},
            {"updatedAt", fs_int(an.updated_at)},
            {"status", fs_str(aramaya_status_db_value(an.status))},
            {"priority", fs_str(notice_priority_db_value(an.priority))},
            {"dueDate", fs_opt_str(an.due_date)},
            {"variety", fs_opt_str(an.variety)},
            {"requestedBy", fs_opt_str(an.requested_by)},
            {"fulfilledKg", fs_opt_double(an.fulfilled_kg)},
            {"fulfilledDate", fs_opt_str(an.fulfilled_date)},
            {"fulfilledBy", fs_opt_str(an.fulfilled_by)},
            {"fulfilledAt", fs_opt_int(an.fulfilled_at)},
            {"fulfilledNote", fs_opt_str(an.fulfilled_note)}
        };
        writes.push_back({{"update", {{"name", prefix + "/aramaya_needs/" + an.id}, {"fields", f}}}});
    } else if (delete_id) {
        writes.push_back({{"delete", prefix + "/aramaya_needs/" + *delete_id}});
    }
    json mf = {{"count", fs_int(static_cast<int64_t>(count))}};
    writes.push_back(fs_write_with_server_time(prefix + "/meta/aramaya_needs_state", mf));
    return commit_writes(commit_url, ed.id_token, writes, err, "Firestore aramaya need commit");
}

static std::string make_farmer_id(const std::string& donor_name, int64_t entry_id) {
    std::string trimmed = fmt::trim_copy(donor_name);
    std::string key;
    key.reserve(trimmed.size());
    for (unsigned char ch : trimmed) {
        if (std::isalnum(ch)) key.push_back(static_cast<char>(std::tolower(ch)));
        else key.push_back('_');
    }
    size_t start = 0;
    while (start < key.size() && key[start] == '_') ++start;
    size_t end = key.size();
    while (end > start && key[end - 1] == '_') --end;
    std::string clean = key.substr(start, end - start);
    return clean.empty() ? ("donor_" + std::to_string(entry_id)) : clean;
}

static json serialize_queued_payload(const BackupSnapshot& snapshot, const StockBalances& balances,
                                     double milled_since_service_kg, const std::string& editor_email) {
    json millings = json::array();
    for (const auto& m : snapshot.millings) {
        millings.push_back({
            {"id", m.id},
            {"date", m.date ? json(*m.date) : json(nullptr)},
            {"end_date", m.end_date ? json(*m.end_date) : json(nullptr)},
            {"variety", m.variety ? json(*m.variety) : json(nullptr)},
            {"paddy_kg", m.paddy_kg ? json(validation::round_kg(*m.paddy_kg)) : json(nullptr)},
            {"paddy_bags", m.paddy_bags ? json(*m.paddy_bags) : json(nullptr)},
            {"rice_kg", m.rice_kg ? json(validation::round_kg(*m.rice_kg)) : json(nullptr)},
            {"broken_kg", m.broken_kg ? json(validation::round_kg(*m.broken_kg)) : json(nullptr)},
            {"husk_bags", m.husk_bags ? json(*m.husk_bags) : json(nullptr)},
            {"meter_start", m.meter_start ? json(validation::round_kg(*m.meter_start)) : json(nullptr)},
            {"meter_end", m.meter_end ? json(validation::round_kg(*m.meter_end)) : json(nullptr)},
            {"service_done", m.service_done}
        });
    }
    json ledger = json::array();
    for (const auto& e : snapshot.ledger_entries) {
        ledger.push_back({
            {"id", e.id},
            {"date", e.date ? json(*e.date) : json(nullptr)},
            {"commodity", commodity_db_value(e.commodity)},
            {"delta_kg", e.delta_kg ? json(validation::round_kg(*e.delta_kg)) : json(nullptr)},
            {"delta_bags", e.delta_bags ? json(*e.delta_bags) : json(nullptr)},
            {"kind", ledger_kind_db_value(e.kind)},
            {"variety", e.variety ? json(*e.variety) : json(nullptr)},
            {"harvest_date", e.harvest_date ? json(*e.harvest_date) : json(nullptr)},
            {"destination", e.destination ? json(*e.destination) : json(nullptr)},
            {"note", e.note ? json(*e.note) : json(nullptr)},
            {"milling_id", e.milling_id ? json(*e.milling_id) : json(nullptr)},
            {"donor_name", e.donor_name ? json(*e.donor_name) : json(nullptr)},
            {"donor_phone", e.donor_phone ? json(*e.donor_phone) : json(nullptr)},
            {"donor_address", e.donor_address ? json(*e.donor_address) : json(nullptr)}
        });
    }
    return {
        {"snapshot", {{"millings", millings}, {"ledger_entries", ledger}}},
        {"balances", {
            {"paddy_kg", validation::round_kg(balances.paddy_kg)},
            {"paddy_bags", balances.paddy_bags},
            {"rice_kg", validation::round_kg(balances.rice_kg)},
            {"broken_kg", validation::round_kg(balances.broken_kg)},
            {"husk_bags", balances.husk_bags}
        }},
        {"milled_since_service_kg", validation::round_kg(milled_since_service_kg)},
        {"editor_email", editor_email}
    };
}

static bool push_commit_to_firestore(const SharedFirebaseConfig& cfg, const ActiveEditor& ed, const json& payload, std::string& err) {
    std::string prefix = "projects/" + cfg.project_id + "/databases/(default)/documents/stores/main";
    std::string commit_url = "https://firestore.googleapis.com/v1/projects/" + cfg.project_id +
                             "/databases/(default)/documents:commit?key=" + cfg.api_key;

    auto existing_m_docs = list_collection_docs(cfg.project_id, cfg.api_key, "millings").value_or(std::vector<json>{});
    auto existing_l_docs = list_collection_docs(cfg.project_id, cfg.api_key, "ledger").value_or(std::vector<json>{});

    const auto& bal = payload["balances"];
    const auto& snap = payload["snapshot"];
    const std::string editor_email = payload.value("editor_email", ed.email);
    const double milled_since = payload.value("milled_since_service_kg", 0.0);

    std::vector<json> writes;

    // 1. Stock balances summary
    json bal_fields = {
        {"paddyKg", fs_double(bal.value("paddy_kg", 0.0))},
        {"paddyBags", fs_int(bal.value("paddy_bags", int64_t{0}))},
        {"riceKg", fs_double(bal.value("rice_kg", 0.0))},
        {"brokenKg", fs_double(bal.value("broken_kg", 0.0))},
        {"huskBags", fs_int(bal.value("husk_bags", int64_t{0}))},
        {"milledSinceLastServiceKg", fs_double(milled_since)},
        {"updatedBy", fs_str(editor_email)}
    };
    writes.push_back(fs_write_with_server_time(prefix + "/stock/balances", bal_fields));

    auto opt_str_j = [](const json& obj, const char* k) -> std::optional<std::string> {
        if (!obj.contains(k) || obj[k].is_null() || !obj[k].is_string()) return std::nullopt;
        return obj[k].get<std::string>();
    };
    auto opt_dbl_j = [](const json& obj, const char* k) -> std::optional<double> {
        if (!obj.contains(k) || obj[k].is_null() || !obj[k].is_number()) return std::nullopt;
        return obj[k].get<double>();
    };
    auto opt_int_j = [](const json& obj, const char* k) -> std::optional<int64_t> {
        if (!obj.contains(k) || obj[k].is_null() || !obj[k].is_number_integer()) return std::nullopt;
        return obj[k].get<int64_t>();
    };

    // 2. Delete removed millings & ledger docs (+ purchases/sales mirrors)
    std::unordered_set<std::string> local_m_names;
    for (const auto& m : snap["millings"]) {
        local_m_names.insert(prefix + "/millings/" + std::to_string(m.value("id", int64_t{0})));
    }
    for (const auto& d : existing_m_docs) {
        if (d.contains("name") && d["name"].is_string()) {
            std::string nm = d["name"].get<std::string>();
            if (local_m_names.find(nm) == local_m_names.end()) {
                writes.push_back({{"delete", nm}});
            }
        }
    }

    std::unordered_set<int64_t> local_l_ids;
    for (const auto& e : snap["ledger_entries"]) {
        local_l_ids.insert(e.value("id", int64_t{0}));
    }
    for (const auto& d : existing_l_docs) {
        if (d.contains("name") && d["name"].is_string()) {
            std::string nm = d["name"].get<std::string>();
            auto pos = nm.rfind('/');
            if (pos != std::string::npos) {
                try {
                    int64_t id_num = std::stoll(nm.substr(pos + 1));
                    if (local_l_ids.find(id_num) == local_l_ids.end()) {
                        writes.push_back({{"delete", nm}});
                        writes.push_back({{"delete", prefix + "/purchases/ledger_" + std::to_string(id_num)}});
                        writes.push_back({{"delete", prefix + "/sales/ledger_" + std::to_string(id_num)}});
                    }
                } catch (...) {}
            }
        }
    }

    // 3. Upsert millings
    for (const auto& m : snap["millings"]) {
        int64_t id = m.value("id", int64_t{0});
        json f = {
            {"id", fs_int(id)},
            {"date", fs_opt_str(opt_str_j(m, "date"))},
            {"endDate", fs_opt_str(opt_str_j(m, "end_date"))},
            {"variety", fs_opt_str(opt_str_j(m, "variety"))},
            {"paddyKg", fs_opt_double(opt_dbl_j(m, "paddy_kg"))},
            {"paddyBags", fs_opt_int(opt_int_j(m, "paddy_bags"))},
            {"riceKg", fs_opt_double(opt_dbl_j(m, "rice_kg"))},
            {"brokenKg", fs_opt_double(opt_dbl_j(m, "broken_kg"))},
            {"huskBags", fs_opt_int(opt_int_j(m, "husk_bags"))},
            {"meterStart", fs_opt_double(opt_dbl_j(m, "meter_start"))},
            {"meterEnd", fs_opt_double(opt_dbl_j(m, "meter_end"))},
            {"serviceDone", {{"booleanValue", m.value("service_done", false)}}},
            {"updatedBy", fs_str(editor_email)}
        };
        writes.push_back(fs_write_with_server_time(prefix + "/millings/" + std::to_string(id), f));
    }

    // 4. Upsert ledger + purchases/sales/farmers mirrors
    for (const auto& e : snap["ledger_entries"]) {
        int64_t id = e.value("id", int64_t{0});
        std::string comm = e.value("commodity", "");
        std::string kind = e.value("kind", "");
        auto dt = opt_str_j(e, "date");
        auto dkg = opt_dbl_j(e, "delta_kg");
        auto dbags = opt_int_j(e, "delta_bags");
        auto var = opt_str_j(e, "variety");
        auto dest = opt_str_j(e, "destination");
        auto note = opt_str_j(e, "note");
        auto dname = opt_str_j(e, "donor_name");
        auto dphone = opt_str_j(e, "donor_phone");
        auto daddr = opt_str_j(e, "donor_address");

        json f = {
            {"id", fs_int(id)},
            {"date", fs_opt_str(dt)},
            {"commodity", fs_str(comm)},
            {"deltaKg", fs_opt_double(dkg)},
            {"deltaBags", fs_opt_int(dbags)},
            {"kind", fs_str(kind)},
            {"variety", fs_opt_str(var)},
            {"harvestDate", fs_opt_str(opt_str_j(e, "harvest_date"))},
            {"destination", fs_opt_str(dest)},
            {"note", fs_opt_str(note)},
            {"millingId", fs_opt_int(opt_int_j(e, "milling_id"))},
            {"donorName", fs_opt_str(dname)},
            {"donorPhone", fs_opt_str(dphone)},
            {"donorAddress", fs_opt_str(daddr)},
            {"updatedBy", fs_str(editor_email)}
        };
        writes.push_back(fs_write_with_server_time(prefix + "/ledger/" + std::to_string(id), f));

        if (kind == "PADDY_IN") {
            json pf = {
                {"ledgerId", fs_int(id)},
                {"date", fs_opt_str(dt)},
                {"variety", fs_opt_str(var)},
                {"kg", fs_opt_double(dkg)},
                {"bags", fs_opt_int(dbags)},
                {"donorName", fs_opt_str(dname)},
                {"donorPhone", fs_opt_str(dphone)},
                {"donorAddress", fs_opt_str(daddr)},
                {"note", fs_opt_str(note)},
                {"updatedBy", fs_str(editor_email)}
            };
            writes.push_back(fs_write_with_server_time(prefix + "/purchases/ledger_" + std::to_string(id), pf));

            if (dname && !fmt::trim_copy(*dname).empty()) {
                std::string farmer_id = make_farmer_id(*dname, id);
                json ff = {
                    {"name", fs_str(fmt::trim_copy(*dname))},
                    {"phone", fs_opt_str(dphone)},
                    {"address", fs_opt_str(daddr)},
                    {"lastDate", fs_opt_str(dt)},
                    {"updatedBy", fs_str(editor_email)}
                };
                writes.push_back(fs_write_with_server_time(prefix + "/farmers/" + farmer_id, ff));
            }
        } else if (kind == "RICE_IN" || kind == "RICE_OUT" || kind == "BROKEN_OUT" || kind == "HUSK_OUT") {
            json sf = {
                {"ledgerId", fs_int(id)},
                {"date", fs_opt_str(dt)},
                {"kind", fs_str(kind)},
                {"commodity", fs_str(comm)},
                {"deltaKg", fs_opt_double(dkg)},
                {"deltaBags", fs_opt_int(dbags)},
                {"destination", fs_opt_str(dest)},
                {"note", fs_opt_str(note)},
                {"updatedBy", fs_str(editor_email)}
            };
            writes.push_back(fs_write_with_server_time(prefix + "/sales/ledger_" + std::to_string(id), sf));
        }
    }

    // Chunk writes into batches of 350 (matches Rust)
    for (size_t i = 0; i < writes.size(); i += 350) {
        size_t end = std::min(writes.size(), i + 350);
        json chunk = json::array();
        for (size_t k = i; k < end; ++k) chunk.push_back(std::move(writes[k]));
        if (!commit_writes(commit_url, ed.id_token, chunk, err, "Firestore commit")) {
            return false;
        }
    }
    return true;
}

} // namespace

// ===== Public Config & Test Helpers =====

std::optional<SharedFirebaseConfig> SharedFirebaseConfig::from_json_str(const std::string& raw) {
    if (raw.empty()) return std::nullopt;
    try {
        json j = json::parse(raw);
        if (!j.is_object()) return std::nullopt;
        SharedFirebaseConfig cfg;
        cfg.project_id = j.value("project_id", "");
        cfg.api_key = j.value("api_key", "");
        cfg.app_id = j.value("app_id", "");
        cfg.messaging_sender_id = j.value("messaging_sender_id", "");
        cfg.storage_bucket = j.value("storage_bucket", "");
        return cfg;
    } catch (...) {
        return std::nullopt;
    }
}

const char* SharedFirebaseConfig::embedded_config_json() {
    return firebase_embedded::CONFIG_JSON;
}

std::optional<SharedFirebaseConfig> SharedFirebaseConfig::load(const std::string& data_dir) {
    std::string exe_dir = get_exe_dir_utf8();
    if (!exe_dir.empty()) {
        std::string side_raw = read_file_text(exe_dir + "\\firebase-config.json");
        if (auto cfg = from_json_str(side_raw)) return cfg;
    }
    if (!data_dir.empty()) {
        std::string data_raw = read_file_text(data_dir + "\\firebase-config.json");
        if (auto cfg = from_json_str(data_raw)) return cfg;
    }
    return from_json_str(firebase_embedded::CONFIG_JSON);
}

bool SharedFirebaseConfig::is_configured() const {
    std::string pid = fmt::trim_copy(project_id);
    std::string key = fmt::trim_copy(api_key);
    return !pid.empty() && !key.empty() && !starts_with(pid, "YOUR_") && !starts_with(key, "YOUR_");
}

std::string firebase_helpers::make_server_time_write_json(const std::string& doc_name, const std::string& updated_by) {
    json fields = {{"updatedBy", fs_str(updated_by)}};
    return fs_write_with_server_time(doc_name, fields).dump();
}

// ===== FirebaseSyncClient =====

FirebaseSyncClient::~FirebaseSyncClient() {
    stop();
}

void FirebaseSyncClient::push_event(SyncEvent ev) {
    std::lock_guard<std::mutex> lk(ev_mtx_);
    events_.push(std::move(ev));
}

std::vector<SyncEvent> FirebaseSyncClient::poll_events() {
    std::vector<SyncEvent> out;
    std::lock_guard<std::mutex> lk(ev_mtx_);
    while (!events_.empty()) {
        out.push_back(std::move(events_.front()));
        events_.pop();
    }
    return out;
}

bool FirebaseSyncClient::is_editor() const {
    std::lock_guard<std::mutex> lk(editor_mtx_);
    return editor_.has_value();
}

std::string FirebaseSyncClient::editor_email() const {
    std::lock_guard<std::mutex> lk(editor_mtx_);
    return editor_ ? editor_->email : "";
}

std::string FirebaseSyncClient::pending_sync_path() const {
    return data_dir_ + "\\pending_sync.json";
}

void FirebaseSyncClient::start(const std::string& data_dir) {
    stop();
    data_dir_ = data_dir;
    auto loaded = SharedFirebaseConfig::load(data_dir_);
    if (loaded && loaded->is_configured()) {
        cfg_ = *loaded;
        configured_.store(true);
    } else {
        cfg_ = std::nullopt;
        configured_.store(false);
        return;
    }

    stop_flag_.store(false);
    SharedFirebaseConfig cfg_copy = *cfg_;
    sync_thread_ = std::thread([this, cfg_copy]() {
        verify_startup_auth(cfg_copy);
        flush_pending_sync(cfg_copy);
        realtime_sync_loop(cfg_copy);
    });
}

void FirebaseSyncClient::stop() {
    stop_flag_.store(true);
    if (sync_thread_.joinable()) sync_thread_.join();
}

void FirebaseSyncClient::verify_startup_auth(const SharedFirebaseConfig& cfg) {
    auto saved = load_auth_session(data_dir_);
    if (!saved) return;
    auto refreshed = refresh_id_token(cfg.api_key, saved->refresh_token);
    if (!refreshed) return;
    int check = check_editor_exists(cfg.project_id, saved->uid, refreshed->first);
    if (check == 1) {
        save_auth_session(data_dir_, {saved->uid, saved->email, refreshed->second});
        {
            std::lock_guard<std::mutex> lk(editor_mtx_);
            editor_ = ActiveEditor{saved->uid, saved->email, refreshed->first, refreshed->second};
        }
        SyncEvent ev;
        ev.kind = SyncEvent::Kind::AuthUpdated;
        ev.is_editor = true;
        ev.email = saved->email;
        ev.unauthorized = false;
        push_event(std::move(ev));
    } else if (check == 0) {
        clear_auth_session(data_dir_);
        {
            std::lock_guard<std::mutex> lk(editor_mtx_);
            editor_ = std::nullopt;
        }
        SyncEvent ev;
        ev.kind = SyncEvent::Kind::AuthUpdated;
        ev.is_editor = false;
        ev.unauthorized = true;
        push_event(std::move(ev));
    }
}

void FirebaseSyncClient::send_password_reset_async(const std::string& email) {
    if (!cfg_) {
        SyncEvent ev;
        ev.kind = SyncEvent::Kind::PasswordResetResult;
        ev.ok = false;
        ev.error = "Firebase config is missing.";
        push_event(std::move(ev));
        return;
    }
    SharedFirebaseConfig cfg = *cfg_;
    std::string mail = fmt::trim_copy(email);
    std::thread([this, cfg, mail]() {
        std::string url = "https://identitytoolkit.googleapis.com/v1/accounts:sendOobCode?key=" + cfg.api_key;
        json body = {{"requestType", "PASSWORD_RESET"}, {"email", mail}};
        auto r = winhttp::http_request("POST", url, "", body.dump(), 15000);
        SyncEvent ev;
        ev.kind = SyncEvent::Kind::PasswordResetResult;
        if (!r.ok) {
            ev.ok = false;
            ev.error = "Cannot reach Firebase Authentication. Check internet connection.";
        } else if (r.status == 200) {
            ev.ok = true;
            ev.email = mail;
        } else {
            ev.ok = false;
            ev.error = json_error_message(r.body).value_or("Failed to send password reset email.");
        }
        push_event(std::move(ev));
    }).detach();
}

void FirebaseSyncClient::sign_in_async(const std::string& email, const std::string& password) {
    if (!cfg_) {
        SyncEvent ev;
        ev.kind = SyncEvent::Kind::SignInResult;
        ev.ok = false;
        ev.error = "Firebase config is not set in firebase-config.json.";
        push_event(std::move(ev));
        return;
    }
    SharedFirebaseConfig cfg = *cfg_;
    std::string mail_in = fmt::trim_copy(email);
    std::thread([this, cfg, mail_in, password]() {
        std::string url = "https://identitytoolkit.googleapis.com/v1/accounts:signInWithPassword?key=" + cfg.api_key;
        json body = {{"email", mail_in}, {"password", password}, {"returnSecureToken", true}};
        auto r = winhttp::http_request("POST", url, "", body.dump(), 15000);
        if (!r.ok) {
            SyncEvent ev;
            ev.kind = SyncEvent::Kind::SignInResult;
            ev.ok = false;
            ev.error = "Cannot reach Firebase Authentication. Check internet connection.";
            push_event(std::move(ev));
            return;
        }
        if (r.status != 200) {
            SyncEvent ev;
            ev.kind = SyncEvent::Kind::SignInResult;
            ev.ok = false;
            ev.error = json_error_message(r.body).value_or("Invalid email or password.");
            push_event(std::move(ev));
            return;
        }
        try {
            json v = json::parse(r.body);
            std::string uid = v.value("localId", "");
            std::string id_token = v.value("idToken", "");
            std::string refresh_token = v.value("refreshToken", "");
            std::string mail = v.value("email", mail_in);
            if (uid.empty() || id_token.empty()) {
                SyncEvent ev;
                ev.kind = SyncEvent::Kind::SignInResult;
                ev.ok = false;
                ev.error = "Invalid auth response.";
                push_event(std::move(ev));
                return;
            }
            if (check_editor_exists(cfg.project_id, uid, id_token) == 1) {
                {
                    std::lock_guard<std::mutex> lk(editor_mtx_);
                    editor_ = ActiveEditor{uid, mail, id_token, refresh_token};
                }
                save_auth_session(data_dir_, {uid, mail, refresh_token});
                {
                    SyncEvent ev;
                    ev.kind = SyncEvent::Kind::AuthUpdated;
                    ev.is_editor = true;
                    ev.email = mail;
                    ev.unauthorized = false;
                    push_event(std::move(ev));
                }
                {
                    SyncEvent ev;
                    ev.kind = SyncEvent::Kind::SignInResult;
                    ev.ok = true;
                    ev.email = mail;
                    push_event(std::move(ev));
                }
                push_signal_.store(true);
            } else {
                clear_auth_session(data_dir_);
                {
                    std::lock_guard<std::mutex> lk(editor_mtx_);
                    editor_ = std::nullopt;
                }
                SyncEvent ev;
                ev.kind = SyncEvent::Kind::SignInResult;
                ev.ok = false;
                ev.error = "Not an authorized editor device.";
                push_event(std::move(ev));
            }
        } catch (...) {
            SyncEvent ev;
            ev.kind = SyncEvent::Kind::SignInResult;
            ev.ok = false;
            ev.error = "Invalid auth response.";
            push_event(std::move(ev));
        }
    }).detach();
}

void FirebaseSyncClient::sign_out() {
    clear_auth_session(data_dir_);
    {
        std::lock_guard<std::mutex> lk(editor_mtx_);
        editor_ = std::nullopt;
    }
    SyncEvent ev;
    ev.kind = SyncEvent::Kind::AuthUpdated;
    ev.is_editor = false;
    ev.unauthorized = false;
    push_event(std::move(ev));
}

void FirebaseSyncClient::queue_editor_push(const BackupSnapshot& snapshot, const StockBalances& balances, double milled_since_service_kg) {
    if (!cfg_) return;
    std::string ed_email;
    {
        std::lock_guard<std::mutex> lk(editor_mtx_);
        if (!editor_) return;
        ed_email = editor_->email;
    }
    json payload = serialize_queued_payload(snapshot, balances, milled_since_service_kg, ed_email);
    write_file_text(pending_sync_path(), payload.dump());
    SharedFirebaseConfig cfg = *cfg_;
    std::thread([this, cfg]() {
        flush_pending_sync(cfg);
    }).detach();
}

void FirebaseSyncClient::flush_pending_sync(const SharedFirebaseConfig& cfg) {
    std::string path = pending_sync_path();
    std::error_code ec;
    if (!fs::exists(fs::u8path(path), ec)) return;
    std::string raw = read_file_text(path);
    if (raw.empty()) return;
    json payload;
    try { payload = json::parse(raw); } catch (...) { return; }

    ActiveEditor active;
    {
        std::lock_guard<std::mutex> lk(editor_mtx_);
        if (!editor_) return;
        active = *editor_;
    }

    if (auto ref = refresh_id_token(cfg.api_key, active.refresh_token)) {
        active.id_token = ref->first;
        active.refresh_token = ref->second;
        std::lock_guard<std::mutex> lk(editor_mtx_);
        editor_ = active;
    }

    std::string err;
    if (push_commit_to_firestore(cfg, active, payload, err)) {
        fs::remove(fs::u8path(path), ec);
    }
}

void FirebaseSyncClient::pull_once(const SharedFirebaseConfig& cfg) {
    if (auto res = fetch_remote_snapshot(cfg)) {
        SyncEvent ev;
        ev.kind = SyncEvent::Kind::RemoteSnapshot;
        ev.snapshot = std::move(res->first);
        ev.remote_initialized = res->second;
        push_event(std::move(ev));
    }
}

void FirebaseSyncClient::pull_notices_once(const SharedFirebaseConfig& cfg) {
    if (auto list = fetch_remote_notices(cfg)) {
        SyncEvent ev;
        ev.kind = SyncEvent::Kind::RemoteNotices;
        ev.notices = std::move(*list);
        push_event(std::move(ev));
    }
}

void FirebaseSyncClient::pull_meter_readings_once(const SharedFirebaseConfig& cfg) {
    if (auto list = fetch_remote_meter_readings(cfg)) {
        SyncEvent ev;
        ev.kind = SyncEvent::Kind::RemoteMeterReadings;
        ev.meter_readings = std::move(*list);
        push_event(std::move(ev));
    }
}

void FirebaseSyncClient::pull_aramaya_needs_once(const SharedFirebaseConfig& cfg) {
    if (auto list = fetch_remote_aramaya_needs(cfg)) {
        SyncEvent ev;
        ev.kind = SyncEvent::Kind::RemoteAramayaNeeds;
        ev.aramaya_needs = std::move(*list);
        push_event(std::move(ev));
    }
}

void FirebaseSyncClient::realtime_sync_loop(const SharedFirebaseConfig& cfg) {
    std::optional<std::string> last_marker, last_notice_marker, last_meter_marker, last_aramaya_marker;
    uint32_t ticks_since_full = 10;

    auto marker_changed = [](const std::optional<std::string>& prev, const std::optional<std::string>& curr) {
        if (!curr) return false;
        if (!prev) return true;
        return *prev != *curr;
    };

    while (!stop_flag_.load()) {
        flush_pending_sync(cfg);

        auto marker = fetch_update_marker(cfg.project_id, cfg.api_key, "stock/balances");
        bool m_chg = marker_changed(last_marker, marker);

        auto n_marker = fetch_update_marker(cfg.project_id, cfg.api_key, "meta/notices_state");
        bool n_chg = marker_changed(last_notice_marker, n_marker);

        auto mr_marker = fetch_update_marker(cfg.project_id, cfg.api_key, "meta/meter_readings_state");
        bool mr_chg = marker_changed(last_meter_marker, mr_marker);

        auto ar_marker = fetch_update_marker(cfg.project_id, cfg.api_key, "meta/aramaya_needs_state");
        bool ar_chg = marker_changed(last_aramaya_marker, ar_marker);

        bool full_tick = (ticks_since_full >= 10);
        if (m_chg || full_tick) {
            if (marker) last_marker = marker;
            pull_once(cfg);
        }
        if (n_chg || full_tick) {
            if (n_marker) last_notice_marker = n_marker;
            pull_notices_once(cfg);
        }
        if (mr_chg || full_tick) {
            if (mr_marker) last_meter_marker = mr_marker;
            pull_meter_readings_once(cfg);
        }
        if (ar_chg || full_tick) {
            if (ar_marker) last_aramaya_marker = ar_marker;
            pull_aramaya_needs_once(cfg);
        }
        if (m_chg || n_chg || mr_chg || ar_chg || full_tick) {
            ticks_since_full = 0;
        } else {
            ++ticks_since_full;
        }

        // Sleep 3s in 500ms slices for instant shutdown
        for (int i = 0; i < 6; ++i) {
            if (stop_flag_.load()) return;
            std::this_thread::sleep_for(std::chrono::milliseconds(500));
        }
    }
}

void FirebaseSyncClient::upsert_notice_async(const StoreNotice& notice, size_t open_count) {
    if (!cfg_) return;
    SharedFirebaseConfig cfg = *cfg_;
    std::thread([this, cfg, notice, open_count]() {
        ActiveEditor active;
        {
            std::lock_guard<std::mutex> lk(editor_mtx_);
            if (!editor_) {
                SyncEvent ev;
                ev.kind = SyncEvent::Kind::NoticeOpResult;
                ev.ok = false;
                ev.error = "Sign in as editor to post notices.";
                push_event(std::move(ev));
                return;
            }
            active = *editor_;
        }
        if (auto ref = refresh_id_token(cfg.api_key, active.refresh_token)) {
            active.id_token = ref->first;
            active.refresh_token = ref->second;
            std::lock_guard<std::mutex> lk(editor_mtx_);
            editor_ = active;
        }
        std::string err;
        bool ok = push_notice_commit(cfg, active, &notice, nullptr, open_count, err);
        SyncEvent ev;
        ev.kind = SyncEvent::Kind::NoticeOpResult;
        ev.ok = ok;
        ev.error = ok ? "" : err;
        push_event(std::move(ev));
    }).detach();
}

void FirebaseSyncClient::delete_notice_async(const std::string& notice_id, size_t open_count) {
    if (!cfg_) return;
    SharedFirebaseConfig cfg = *cfg_;
    std::thread([this, cfg, notice_id, open_count]() {
        ActiveEditor active;
        {
            std::lock_guard<std::mutex> lk(editor_mtx_);
            if (!editor_) {
                SyncEvent ev;
                ev.kind = SyncEvent::Kind::NoticeOpResult;
                ev.ok = false;
                ev.error = "Sign in as editor to delete notices.";
                push_event(std::move(ev));
                return;
            }
            active = *editor_;
        }
        if (auto ref = refresh_id_token(cfg.api_key, active.refresh_token)) {
            active.id_token = ref->first;
            active.refresh_token = ref->second;
            std::lock_guard<std::mutex> lk(editor_mtx_);
            editor_ = active;
        }
        std::string err;
        bool ok = push_notice_commit(cfg, active, nullptr, &notice_id, open_count, err);
        SyncEvent ev;
        ev.kind = SyncEvent::Kind::NoticeOpResult;
        ev.ok = ok;
        ev.error = ok ? "" : err;
        push_event(std::move(ev));
    }).detach();
}

void FirebaseSyncClient::upsert_meter_reading_async(const MeterReading& reading, size_t count) {
    if (!cfg_) return;
    SharedFirebaseConfig cfg = *cfg_;
    std::thread([this, cfg, reading, count]() {
        ActiveEditor active;
        {
            std::lock_guard<std::mutex> lk(editor_mtx_);
            if (!editor_) {
                SyncEvent ev;
                ev.kind = SyncEvent::Kind::MeterReadingOpResult;
                ev.ok = false;
                ev.error = "Sign in as editor to save meter readings.";
                push_event(std::move(ev));
                return;
            }
            active = *editor_;
        }
        if (auto ref = refresh_id_token(cfg.api_key, active.refresh_token)) {
            active.id_token = ref->first;
            active.refresh_token = ref->second;
            std::lock_guard<std::mutex> lk(editor_mtx_);
            editor_ = active;
        }
        std::string err;
        bool ok = push_meter_reading_commit(cfg, active, &reading, nullptr, count, err);
        SyncEvent ev;
        ev.kind = SyncEvent::Kind::MeterReadingOpResult;
        ev.ok = ok;
        ev.error = ok ? "" : err;
        push_event(std::move(ev));
    }).detach();
}

void FirebaseSyncClient::delete_meter_reading_async(const std::string& id, size_t count) {
    if (!cfg_) return;
    SharedFirebaseConfig cfg = *cfg_;
    std::thread([this, cfg, id, count]() {
        ActiveEditor active;
        {
            std::lock_guard<std::mutex> lk(editor_mtx_);
            if (!editor_) {
                SyncEvent ev;
                ev.kind = SyncEvent::Kind::MeterReadingOpResult;
                ev.ok = false;
                ev.error = "Sign in as editor to delete meter readings.";
                push_event(std::move(ev));
                return;
            }
            active = *editor_;
        }
        if (auto ref = refresh_id_token(cfg.api_key, active.refresh_token)) {
            active.id_token = ref->first;
            active.refresh_token = ref->second;
            std::lock_guard<std::mutex> lk(editor_mtx_);
            editor_ = active;
        }
        std::string err;
        bool ok = push_meter_reading_commit(cfg, active, nullptr, &id, count, err);
        SyncEvent ev;
        ev.kind = SyncEvent::Kind::MeterReadingOpResult;
        ev.ok = ok;
        ev.error = ok ? "" : err;
        push_event(std::move(ev));
    }).detach();
}

void FirebaseSyncClient::upsert_aramaya_need_async(const AramayaRiceNeed& need, size_t count) {
    if (!cfg_) return;
    SharedFirebaseConfig cfg = *cfg_;
    std::thread([this, cfg, need, count]() {
        ActiveEditor active;
        {
            std::lock_guard<std::mutex> lk(editor_mtx_);
            if (!editor_) {
                SyncEvent ev;
                ev.kind = SyncEvent::Kind::AramayaNeedOpResult;
                ev.ok = false;
                ev.error = "Sign in as editor to save Aramaya rice needs.";
                push_event(std::move(ev));
                return;
            }
            active = *editor_;
        }
        if (auto ref = refresh_id_token(cfg.api_key, active.refresh_token)) {
            active.id_token = ref->first;
            active.refresh_token = ref->second;
            std::lock_guard<std::mutex> lk(editor_mtx_);
            editor_ = active;
        }
        std::string err;
        bool ok = push_aramaya_need_commit(cfg, active, &need, nullptr, count, err);
        SyncEvent ev;
        ev.kind = SyncEvent::Kind::AramayaNeedOpResult;
        ev.ok = ok;
        ev.error = ok ? "" : err;
        push_event(std::move(ev));
    }).detach();
}

void FirebaseSyncClient::delete_aramaya_need_async(const std::string& id, size_t count) {
    if (!cfg_) return;
    SharedFirebaseConfig cfg = *cfg_;
    std::thread([this, cfg, id, count]() {
        ActiveEditor active;
        {
            std::lock_guard<std::mutex> lk(editor_mtx_);
            if (!editor_) {
                SyncEvent ev;
                ev.kind = SyncEvent::Kind::AramayaNeedOpResult;
                ev.ok = false;
                ev.error = "Sign in as editor to remove Aramaya rice needs.";
                push_event(std::move(ev));
                return;
            }
            active = *editor_;
        }
        if (auto ref = refresh_id_token(cfg.api_key, active.refresh_token)) {
            active.id_token = ref->first;
            active.refresh_token = ref->second;
            std::lock_guard<std::mutex> lk(editor_mtx_);
            editor_ = active;
        }
        std::string err;
        bool ok = push_aramaya_need_commit(cfg, active, nullptr, &id, count, err);
        SyncEvent ev;
        ev.kind = SyncEvent::Kind::AramayaNeedOpResult;
        ev.ok = ok;
        ev.error = ok ? "" : err;
        push_event(std::move(ev));
    }).detach();
}

} // namespace ps
