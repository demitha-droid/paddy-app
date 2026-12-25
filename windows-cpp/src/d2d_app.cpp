#include "d2d_app.hpp"
#include "backup.hpp"
#include "formatters.hpp"
#include "i18n.hpp"
#include "report.hpp"
#include "validation.hpp"
#include "win32_dialogs.hpp"

#include <nlohmann/json.hpp>
#include <dwmapi.h>
#include <algorithm>
#include <cmath>
#include <filesystem>
#include <fstream>
#include <sstream>

using json = nlohmann::json;

namespace ps {

static const float SIDEBAR_W = 264.0f;
static const float HEADER_H = 64.0f;

template<typename T>
static void safe_release(T*& p) { if (p) { p->Release(); p = nullptr; } }

PaddyStoreD2DApp::~PaddyStoreD2DApp() {
    destroy_daily_edits();
    firebase_.stop();
    delete translator_;
    translator_ = nullptr;
    discard_device_resources();
    safe_release(fmt_body_); safe_release(fmt_bold_); safe_release(fmt_title_);
    safe_release(fmt_kpi_); safe_release(fmt_small_); safe_release(fmt_small_bold_); safe_release(fmt_mono_);
    safe_release(dw_);
    safe_release(d2d_);
}

bool PaddyStoreD2DApp::init(HWND hwnd, const std::string& data_dir) {
    hwnd_ = hwnd;
    data_dir_ = data_dir;
    daily_date_ = fmt::today_iso();
    summary_date_ = daily_date_;
    { int sy = 2026, sm = 1, sd = 1; fmt::parse_ymd(summary_date_, sy, sm, sd); summary_year_ = sy; summary_month_ = sm; }

    if (FAILED(D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, &d2d_))) return false;
    if (FAILED(DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED, __uuidof(IDWriteFactory), reinterpret_cast<IUnknown**>(&dw_)))) return false;

    auto mk_fmt = [&](float size, DWRITE_FONT_WEIGHT w, const wchar_t* face) {
        IDWriteTextFormat* f = nullptr;
        dw_->CreateTextFormat(face, nullptr, w, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, L"si-LK", &f);
        if (f) { f->SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP); }
        return f;
    };
    fmt_body_       = mk_fmt(13.5f, DWRITE_FONT_WEIGHT_NORMAL, L"Nirmala UI");
    fmt_bold_       = mk_fmt(13.5f, DWRITE_FONT_WEIGHT_BOLD, L"Nirmala UI");
    fmt_title_      = mk_fmt(19.0f, DWRITE_FONT_WEIGHT_BOLD, L"Nirmala UI");
    fmt_kpi_        = mk_fmt(21.0f, DWRITE_FONT_WEIGHT_BOLD, L"Nirmala UI");
    fmt_small_      = mk_fmt(11.5f, DWRITE_FONT_WEIGHT_NORMAL, L"Nirmala UI");
    fmt_small_bold_ = mk_fmt(11.5f, DWRITE_FONT_WEIGHT_BOLD, L"Nirmala UI");
    fmt_mono_       = mk_fmt(12.5f, DWRITE_FONT_WEIGHT_NORMAL, L"Consolas");

    load_prefs();
    std::string err;
    std::filesystem::create_directories(data_dir_);
    db_.open(data_dir_ + "\\paddy_store.db", err);
    translator_ = new AutoTranslator(db_);
    firebase_.start(data_dir_);
    reload_all();
    create_daily_edits();
    create_device_resources();
    apply_dwm_titlebar();
    SetTimer(hwnd_, 1, 250, nullptr);
    return true;
}

void PaddyStoreD2DApp::create_daily_edits() {
    if (du_edit_date_) return;
    // Clip child controls so Direct2D never paints over active edit boxes
    LONG_PTR style = GetWindowLongPtrW(hwnd_, GWL_STYLE);
    SetWindowLongPtrW(hwnd_, GWL_STYLE, style | WS_CLIPCHILDREN);

    du_edit_font_ = CreateFontW(-15, 0, 0, 0, FW_NORMAL, 0, 0, 0, DEFAULT_CHARSET,
                                OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, DEFAULT_PITCH, L"Nirmala UI");
    auto mk = [&](int id, const std::string& init) {
        HWND h = CreateWindowExW(0, L"EDIT", ui::utf8_to_wide(init).c_str(),
                                 WS_CHILD | WS_TABSTOP | ES_AUTOHSCROLL,
                                 0, 0, 100, 24, hwnd_, reinterpret_cast<HMENU>(static_cast<intptr_t>(id)),
                                 GetModuleHandleW(nullptr), nullptr);
        SendMessageW(h, WM_SETFONT, reinterpret_cast<WPARAM>(du_edit_font_), TRUE);
        return h;
    };
    du_edit_date_    = mk(5001, daily_date_);
    du_edit_kg_      = mk(5002, daily_kg_);
    du_edit_bags_    = mk(5003, daily_bags_);
    du_edit_variety_ = mk(5004, daily_variety_);
    du_edit_dest_    = mk(5005, daily_dest_);
    du_edit_note_    = mk(5006, daily_note_);
    hist_edit_search_ = mk(5007, history_search_);
}

void PaddyStoreD2DApp::destroy_daily_edits() {
    HWND* all[] = {&du_edit_date_, &du_edit_kg_, &du_edit_bags_, &du_edit_variety_, &du_edit_dest_, &du_edit_note_, &hist_edit_search_};
    for (HWND* hp : all) {
        if (*hp) { DestroyWindow(*hp); *hp = nullptr; }
    }
    if (du_edit_font_) { DeleteObject(du_edit_font_); du_edit_font_ = nullptr; }
    if (du_edit_brush_) { DeleteObject(du_edit_brush_); du_edit_brush_ = nullptr; }
}

void PaddyStoreD2DApp::hide_all_daily_edits() {
    HWND all[] = {du_edit_date_, du_edit_kg_, du_edit_bags_, du_edit_variety_, du_edit_dest_, du_edit_note_, hist_edit_search_};
    for (HWND h : all) {
        if (h && IsWindowVisible(h)) ShowWindow(h, SW_HIDE);
    }
}

void PaddyStoreD2DApp::set_daily_edit_text(HWND h, const std::string& val) {
    if (!h) return;
    int len = GetWindowTextLengthW(h);
    std::wstring cur(len + 1, L'\0');
    GetWindowTextW(h, cur.data(), len + 1);
    cur.resize(len);
    std::wstring target = ui::utf8_to_wide(val);
    if (cur == target) return;
    du_syncing_ = true;
    SetWindowTextW(h, target.c_str());
    du_syncing_ = false;
}

void PaddyStoreD2DApp::place_daily_edit(HWND h, D2D1_RECT_F outer, const std::string& val, float clip_top, float clip_bot) {
    if (!h) return;
    set_daily_edit_text(h, val);
    if (show_notices_modal_ || outer.top < clip_top + 1.0f || outer.bottom > clip_bot - 1.0f) {
        if (IsWindowVisible(h)) ShowWindow(h, SW_HIDE);
        return;
    }
    int nx = static_cast<int>(std::lround(outer.left + 8.0f));
    int ny = static_cast<int>(std::lround(outer.top + 5.0f));
    int nw = std::max(24, static_cast<int>(std::lround((outer.right - outer.left) - 16.0f)));
    int nh = std::max(18, static_cast<int>(std::lround((outer.bottom - outer.top) - 10.0f)));

    RECT cur{};
    GetWindowRect(h, &cur);
    MapWindowPoints(HWND_DESKTOP, hwnd_, reinterpret_cast<LPPOINT>(&cur), 2);
    if (cur.left != nx || cur.top != ny || (cur.right - cur.left) != nw || (cur.bottom - cur.top) != nh) {
        MoveWindow(h, nx, ny, nw, nh, TRUE);
    }
    if (!IsWindowVisible(h)) ShowWindow(h, SW_SHOW);
}

void PaddyStoreD2DApp::on_command(WPARAM wp, LPARAM lp) {
    if (du_syncing_ || HIWORD(wp) != EN_CHANGE) return;
    int id = LOWORD(wp);
    HWND h = reinterpret_cast<HWND>(lp);
    if (!h) return;
    int len = GetWindowTextLengthW(h);
    std::wstring buf(len + 1, L'\0');
    GetWindowTextW(h, buf.data(), len + 1);
    buf.resize(len);
    std::string val = ui::wide_to_utf8(buf);

    switch (id) {
        case 5001: daily_date_ = val; invalidate(); break;
        case 5002: daily_kg_ = val; break;
        case 5003: daily_bags_ = val; break;
        case 5004: daily_variety_ = val; break;
        case 5005: daily_dest_ = val; break;
        case 5006: daily_note_ = val; break;
        case 5007: history_search_ = val; invalidate(); break;
        default: break;
    }
}

LRESULT PaddyStoreD2DApp::on_ctlcoloredit(HDC hdc) {
    const auto p = get_palette(prefs_.theme);
    COLORREF bg = p.input_bg.colorref();
    if (!du_edit_brush_ || du_edit_bg_col_ != bg) {
        if (du_edit_brush_) DeleteObject(du_edit_brush_);
        du_edit_brush_ = CreateSolidBrush(bg);
        du_edit_bg_col_ = bg;
    }
    SetTextColor(hdc, p.text_primary.colorref());
    SetBkColor(hdc, bg);
    return reinterpret_cast<LRESULT>(du_edit_brush_);
}

bool PaddyStoreD2DApp::parse_daily_draft(DailyUpdateItem& out, std::string& err) const {
    Lang lang = prefs_.lang;
    bool allow_kg = (daily_commodity_ != Commodity::Husk);
    bool allow_bags = (daily_commodity_ == Commodity::Paddy || daily_commodity_ == Commodity::Husk) ||
                      (daily_commodity_ == Commodity::Rice && daily_is_add_);

    std::optional<double> wkg;
    if (allow_kg) {
        std::string t = fmt::trim_copy(daily_kg_);
        if (!t.empty()) {
            double v = 0.0;
            if (!validation::try_parse_strict_double(t, v) || v < 0.0 || v > validation::MAX_KG) {
                err = i18n::daily_err_invalid_number(lang);
                return false;
            }
            wkg = validation::round_kg(v);
        }
    }
    std::optional<int64_t> bags;
    if (allow_bags) {
        std::string t = fmt::trim_copy(daily_bags_);
        if (!t.empty()) {
            int64_t v = 0;
            if (!validation::try_parse_strict_int64(t, v) || v < 0 || v > validation::MAX_BAGS) {
                err = i18n::daily_err_invalid_number(lang);
                return false;
            }
            bags = v;
        }
    }
    std::optional<std::string> var;
    if (daily_commodity_ == Commodity::Paddy || daily_commodity_ == Commodity::Rice) {
        var = validation::parse_optional_text(daily_variety_, 120);
    }
    std::optional<std::string> dest;
    if (!daily_is_add_) {
        std::string cd = i18n::canonical_destination(fmt::trim_copy(daily_dest_));
        if (!cd.empty()) dest = cd;
    }
    out = DailyUpdateItem{daily_commodity_, daily_is_add_, wkg, bags, var, dest, validation::parse_optional_text(daily_note_, 300)};
    return true;
}

void PaddyStoreD2DApp::clear_daily_draft() {
    daily_kg_.clear();
    daily_bags_.clear();
    daily_variety_.clear();
    daily_dest_.clear();
    daily_note_.clear();
    set_daily_edit_text(du_edit_kg_, "");
    set_daily_edit_text(du_edit_bags_, "");
    set_daily_edit_text(du_edit_variety_, "");
    set_daily_edit_text(du_edit_dest_, "");
    set_daily_edit_text(du_edit_note_, "");
}

void PaddyStoreD2DApp::commit_daily_items(const std::string& date, const std::vector<DailyUpdateItem>& items) {
    Lang lang = prefs_.lang;
    std::vector<int64_t> ids;
    std::string err;
    if (db_.add_daily_updates(date, items, ids, err)) {
        daily_queue_.clear();
        clear_daily_draft();
        after_mutation(i18n::daily_toast_saved(lang));
    } else {
        show_toast(err, true);
    }
}

void PaddyStoreD2DApp::create_device_resources() {
    if (rt_) return;
    RECT rc{}; GetClientRect(hwnd_, &rc);
    D2D1_SIZE_U sz = D2D1::SizeU(std::max<LONG>(1, rc.right - rc.left), std::max<LONG>(1, rc.bottom - rc.top));
    d2d_->CreateHwndRenderTarget(D2D1::RenderTargetProperties(), D2D1::HwndRenderTargetProperties(hwnd_, sz), &rt_);
    if (rt_) rt_->CreateSolidColorBrush(D2D1::ColorF(0, 0, 0), &brush_);
}

void PaddyStoreD2DApp::discard_device_resources() {
    safe_release(brush_);
    safe_release(rt_);
}

void PaddyStoreD2DApp::apply_dwm_titlebar() {
    const auto p = get_palette(prefs_.theme);
    BOOL is_dark = (prefs_.theme != ThemeMode::Light) ? TRUE : FALSE;
    DwmSetWindowAttribute(hwnd_, 20 /*DWMWA_USE_IMMERSIVE_DARK_MODE*/, &is_dark, sizeof(is_dark));
    COLORREF cap = p.header_bg.colorref();
    COLORREF txt = p.text_primary.colorref();
    DwmSetWindowAttribute(hwnd_, 35 /*DWMWA_CAPTION_COLOR*/, &cap, sizeof(cap));
    DwmSetWindowAttribute(hwnd_, 36 /*DWMWA_TEXT_COLOR*/, &txt, sizeof(txt));
    SetWindowPos(hwnd_, nullptr, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
    HWND edits[] = {du_edit_date_, du_edit_kg_, du_edit_bags_, du_edit_variety_, du_edit_dest_, du_edit_note_, hist_edit_search_};
    for (HWND h : edits) if (h) InvalidateRect(h, nullptr, TRUE);
}

void PaddyStoreD2DApp::load_prefs() {
    std::ifstream ifs(data_dir_ + "\\prefs.json");
    if (!ifs) return;
    try {
        json j = json::parse(ifs);
        std::string l = j.value("lang", "En");
        prefs_.lang = (l == "Si" || l == "si") ? Lang::Si : Lang::En;
        std::string t = j.value("theme", "Default");
        if (t == "Light") prefs_.theme = ThemeMode::Light;
        else if (t == "Amoled") prefs_.theme = ThemeMode::Amoled;
        else prefs_.theme = ThemeMode::Default;
        prefs_.last_seen_notices_at = j.value("last_seen_notices_at", int64_t{0});
        auto read_vec = [&](const char* k) {
            std::vector<std::string> out;
            if (j.contains(k) && j[k].is_array()) {
                for (const auto& x : j[k]) if (x.is_string()) out.push_back(x.get<std::string>());
            }
            return out;
        };
        prefs_.custom_paddy_varieties = read_vec("custom_paddy_varieties");
        prefs_.custom_rice_varieties = read_vec("custom_rice_varieties");
        prefs_.hidden_paddy_varieties = read_vec("hidden_paddy_varieties");
        prefs_.hidden_rice_varieties = read_vec("hidden_rice_varieties");
        if (j.contains("rice_destinations") && j["rice_destinations"].is_array()) {
            prefs_.rice_destinations = read_vec("rice_destinations");
        } else {
            prefs_.rice_destinations = std::nullopt;
        }
    } catch (...) {}
}

void PaddyStoreD2DApp::save_prefs() const {
    json j = {
        {"lang", prefs_.lang == Lang::Si ? "Si" : "En"},
        {"theme", prefs_.theme == ThemeMode::Light ? "Light" : (prefs_.theme == ThemeMode::Amoled ? "Amoled" : "Default")},
        {"last_seen_notices_at", prefs_.last_seen_notices_at},
        {"custom_paddy_varieties", prefs_.custom_paddy_varieties},
        {"custom_rice_varieties", prefs_.custom_rice_varieties},
        {"hidden_paddy_varieties", prefs_.hidden_paddy_varieties},
        {"hidden_rice_varieties", prefs_.hidden_rice_varieties},
    };
    if (prefs_.rice_destinations) j["rice_destinations"] = *prefs_.rice_destinations;
    std::ofstream ofs(data_dir_ + "\\prefs.json");
    if (ofs) ofs << j.dump(2);
}

void PaddyStoreD2DApp::refresh_dropdown_lists() {
    auto merge_vars = [&](Commodity c, const std::vector<std::string>& custom, const std::vector<std::string>& hidden) {
        std::vector<std::string> out;
        auto push_unique = [&](const std::string& raw) {
            std::string clean = fmt::trim_copy(raw);
            if (clean.empty()) return;
            std::string low = fmt::to_lower_ascii(clean);
            for (const auto& h : hidden) if (fmt::to_lower_ascii(h) == low) return;
            for (const auto& x : out) if (fmt::to_lower_ascii(x) == low) return;
            out.push_back(clean);
        };
        for (const auto& item : db_.get_distinct_varieties(c)) push_unique(item);
        for (const auto& item : custom) push_unique(item);
        std::sort(out.begin(), out.end(), [](const std::string& a, const std::string& b){
            return fmt::to_lower_ascii(a) < fmt::to_lower_ascii(b);
        });
        return out;
    };
    paddy_varieties_list_ = merge_vars(Commodity::Paddy, prefs_.custom_paddy_varieties, prefs_.hidden_paddy_varieties);
    rice_varieties_list_ = merge_vars(Commodity::Rice, prefs_.custom_rice_varieties, prefs_.hidden_rice_varieties);
    rice_destinations_list_ = prefs_.rice_destinations.value_or(std::vector<std::string>{"Aramaya", "Kitchen"});
}

void PaddyStoreD2DApp::write_auto_backup() {
    std::string path = data_dir_ + "\\auto_backup.json";
    auto snap = db_.export_snapshot();
    std::string err;
    if (backup::write_atomic_backup_file(path, snap, err)) {
        size_t total = snap.ledger_entries.size() + snap.millings.size();
        auto_backup_status_ = path + " (" + std::to_string(total) + " records · " + fmt::format_epoch_millis(fmt::now_epoch_ms()) + ")";
    } else {
        auto_backup_status_ = "Auto-backup error: " + err;
    }
}

void PaddyStoreD2DApp::after_mutation(const std::string& msg) {
    reload_all();
    write_auto_backup();
    push_stock_to_cloud();
    show_toast(msg);
}

void PaddyStoreD2DApp::reload_all() {
    balances_ = db_.get_balances();
    service_kg_ = db_.get_machine_service_progress_kg();
    kwh_readings_ = db_.get_all_kwh_meter_readings();
    aramaya_state_ = db_.get_aramaya_rice_meter_state();
    recent_history_ = db_.get_history(10);
    full_history_ = db_.get_history(300);
    notices_ = db_.get_notices(100);
    millings_ = db_.get_millings(200);
    refresh_dropdown_lists();
    if (auto_backup_status_.empty()) {
        std::string abp = data_dir_ + "\\auto_backup.json";
        if (std::filesystem::exists(abp)) {
            auto_backup_status_ = abp + " (present)";
        } else {
            auto_backup_status_ = abp + " (created automatically on first save)";
        }
    }

    std::string today = fmt::today_iso();
    int y = 2026, m = 1, d = 1;
    fmt::parse_ymd(today, y, m, d);
    auto [ws, we] = fmt::week_bounds_iso(today);
    auto [ms, me] = fmt::month_bounds_iso(y, m);
    auto [ys, ye] = fmt::year_bounds_iso(y);

    today_sum_ = db_.get_period_summary(today, today);
    week_sum_ = db_.get_period_summary(ws, we);
    month_sum_ = db_.get_period_summary(ms, me);
    year_sum_ = db_.get_period_summary(ys, ye);

    report_text_ = report::generate_report(
        prefs_.lang, today, ws + " – " + we,
        std::string(fmt::month_full(prefs_.lang, m)) + " " + std::to_string(y),
        std::to_string(y), today_sum_, week_sum_, month_sum_, year_sum_, balances_
    );
}

void PaddyStoreD2DApp::push_stock_to_cloud() {
    if (!firebase_.is_editor()) return;
    firebase_.queue_editor_push(db_.export_snapshot(), db_.get_balances(), db_.get_machine_service_progress_kg());
}

size_t PaddyStoreD2DApp::count_open_notices() const {
    size_t cnt = 0;
    for (const auto& n : db_.get_notices(500)) {
        if (n.status == NoticeStatus::Open) ++cnt;
    }
    return cnt;
}

void PaddyStoreD2DApp::show_toast(const std::string& msg, bool err) {
    toast_msg_ = msg;
    toast_err_ = err;
    toast_until_ms_ = fmt::now_epoch_ms() + 3800;
    invalidate();
}

void PaddyStoreD2DApp::navigate(Section sec) {
    bool is_ed = firebase_.is_editor();
    if (!is_ed && (sec == Section::Paddy || sec == Section::Rice || sec == Section::Broken || sec == Section::Husk || sec == Section::Milling)) {
        sec = Section::Dashboard;
    }
    section_ = sec;
    scroll_y_ = 0.0f;
    hide_all_daily_edits();
    reload_all();
    invalidate();
}

void PaddyStoreD2DApp::invalidate() { if (hwnd_) InvalidateRect(hwnd_, nullptr, FALSE); }

void PaddyStoreD2DApp::on_resize(UINT w, UINT h) {
    if (rt_) rt_->Resize(D2D1::SizeU(std::max<UINT>(1, w), std::max<UINT>(1, h)));
}

void PaddyStoreD2DApp::on_mouse_move(int x, int y) {
    mouse_x_ = static_cast<float>(x);
    mouse_y_ = static_cast<float>(y);
    invalidate();
}

void PaddyStoreD2DApp::on_lbutton_down(int x, int y) {
    float fx = static_cast<float>(x), fy = static_cast<float>(y);
    const auto& list = show_detail_modal_ ? detail_hits_ : (show_notices_modal_ ? modal_hits_ : hits_);
    for (auto it = list.rbegin(); it != list.rend(); ++it) {
        if (fx >= it->rect.left && fx <= it->rect.right && fy >= it->rect.top && fy <= it->rect.bottom) {
            auto cb = it->on_click;
            if (cb) cb();
            return;
        }
    }
}

void PaddyStoreD2DApp::on_mouse_wheel(int delta) {
    if (show_detail_modal_) return;
    if (show_notices_modal_) {
        float view_h = std::max(40.0f, notices_list_rect_.bottom - notices_list_rect_.top);
        float max_scroll = std::max(0.0f, notices_content_h_ - view_h + 8.0f);
        notices_scroll_y_ = std::clamp(notices_scroll_y_ - (delta / 120.0f) * 42.0f, 0.0f, max_scroll);
        invalidate();
        return;
    }
    RECT rc{}; GetClientRect(hwnd_, &rc);
    float view_h = static_cast<float>(rc.bottom - rc.top) - HEADER_H;
    float max_scroll = std::max(0.0f, content_h_ - view_h + 40.0f);
    scroll_y_ = std::clamp(scroll_y_ - (delta / 120.0f) * 48.0f, 0.0f, max_scroll);
    invalidate();
}

void PaddyStoreD2DApp::on_timer() {
    bool dirty = false;
    if (translator_ && translator_->poll_results(db_)) dirty = true;
    for (auto& ev : firebase_.poll_events()) {
        std::string err;
        bool changed = false;
        switch (ev.kind) {
            case SyncEvent::Kind::AuthUpdated:
                if (ev.unauthorized) {
                    show_toast("Not an authorized editor account.", true);
                    if (section_ == Section::Paddy || section_ == Section::Rice ||
                        section_ == Section::Broken || section_ == Section::Husk ||
                        section_ == Section::Milling) {
                        section_ = Section::Dashboard;
                    }
                }
                dirty = true;
                break;
            case SyncEvent::Kind::SignInResult:
                if (ev.ok) show_toast("Signed in as " + ev.email);
                else show_toast(ev.error.empty() ? "Sign-in failed." : ev.error, true);
                dirty = true;
                break;
            case SyncEvent::Kind::PasswordResetResult:
                if (ev.ok) show_toast("Password reset email sent.");
                else show_toast(ev.error.empty() ? "Failed to send password reset email." : ev.error, true);
                break;
            case SyncEvent::Kind::RemoteSnapshot:
                if (db_.apply_cloud_stock_snapshot_if_changed(ev.snapshot, ev.remote_initialized, changed, err) && changed) {
                    dirty = true;
                }
                break;
            case SyncEvent::Kind::RemoteNotices:
                if (db_.replace_notices_from_cloud(ev.notices, changed, err) && changed) dirty = true;
                break;
            case SyncEvent::Kind::NoticeOpResult:
                if (!ev.ok && !ev.error.empty()) show_toast(ev.error, true);
                break;
            case SyncEvent::Kind::RemoteAramayaNeeds:
                if (db_.replace_aramaya_needs_from_cloud(ev.aramaya_needs, changed, err) && changed) dirty = true;
                break;
            case SyncEvent::Kind::AramayaNeedOpResult:
                if (!ev.ok && !ev.error.empty()) show_toast(ev.error, true);
                break;
            case SyncEvent::Kind::RemoteMeterReadings:
                if (db_.replace_meter_readings_from_cloud(ev.meter_readings, changed, err) && changed) dirty = true;
                break;
            case SyncEvent::Kind::MeterReadingOpResult:
                if (!ev.ok && !ev.error.empty()) show_toast(ev.error, true);
                break;
        }
    }
    if (!toast_msg_.empty() && fmt::now_epoch_ms() >= toast_until_ms_) {
        toast_msg_.clear(); dirty = true;
    }
    if (flash_timer_active_) {
        int64_t elapsed = fmt::now_epoch_ms() - urgent_flash_start_ms_;
        if (elapsed >= 2200) {
            KillTimer(hwnd_, 2);
            flash_timer_active_ = false;
        }
        invalidate();
    }
    if (dirty) { reload_all(); invalidate(); }
}

void PaddyStoreD2DApp::set_color(RgbColor c, float a) { brush_->SetColor(D2D1::ColorF(c.rf(), c.gf(), c.bf(), a)); }
void PaddyStoreD2DApp::fill_rrect(D2D1_RECT_F r, float rad, RgbColor c, float a) {
    set_color(c, a); rt_->FillRoundedRectangle(D2D1::RoundedRect(r, rad, rad), brush_);
}
void PaddyStoreD2DApp::stroke_rrect(D2D1_RECT_F r, float rad, RgbColor c, float sw, float a) {
    set_color(c, a); rt_->DrawRoundedRectangle(D2D1::RoundedRect(r, rad, rad), brush_, sw);
}

void PaddyStoreD2DApp::draw_text(const std::string& utf8, D2D1_RECT_F r, IDWriteTextFormat* fmt, RgbColor c,
                                 DWRITE_TEXT_ALIGNMENT halign, DWRITE_PARAGRAPH_ALIGNMENT valign, bool wrap) {
    if (!fmt || utf8.empty()) return;
    std::wstring w = ui::utf8_to_wide(utf8);
    fmt->SetWordWrapping(wrap ? DWRITE_WORD_WRAPPING_WRAP : DWRITE_WORD_WRAPPING_NO_WRAP);
    fmt->SetTextAlignment(halign);
    fmt->SetParagraphAlignment(valign);
    set_color(c);
    rt_->DrawTextW(w.c_str(), static_cast<UINT32>(w.size()), fmt, r, brush_, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
}

float PaddyStoreD2DApp::measure_text_w(const std::string& utf8, IDWriteTextFormat* fmt) {
    if (!fmt || utf8.empty()) return 0.0f;
    std::wstring w = ui::utf8_to_wide(utf8);
    fmt->SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
    IDWriteTextLayout* lay = nullptr;
    if (FAILED(dw_->CreateTextLayout(w.c_str(), static_cast<UINT32>(w.size()), fmt, 4096.0f, 100.0f, &lay))) return 60.0f;
    DWRITE_TEXT_METRICS m{};
    lay->GetMetrics(&m);
    lay->Release();
    return m.widthIncludingTrailingWhitespace;
}

float PaddyStoreD2DApp::measure_text_h(const std::string& utf8, IDWriteTextFormat* fmt, float max_w) {
    if (!fmt || utf8.empty()) return 18.0f;
    std::wstring w = ui::utf8_to_wide(utf8);
    fmt->SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP);
    IDWriteTextLayout* lay = nullptr;
    if (FAILED(dw_->CreateTextLayout(w.c_str(), static_cast<UINT32>(w.size()), fmt, std::max(40.0f, max_w), 2000.0f, &lay))) return 20.0f;
    DWRITE_TEXT_METRICS m{};
    lay->GetMetrics(&m);
    lay->Release();
    return std::max(18.0f, m.height + 4.0f);
}

void PaddyStoreD2DApp::add_hit(D2D1_RECT_F r, std::function<void()> cb) {
    if (active_hits_) active_hits_->push_back({r, std::move(cb)});
    else hits_.push_back({r, std::move(cb)});
}

void PaddyStoreD2DApp::draw_button(D2D1_RECT_F r, const std::string& label, RgbColor bg, RgbColor fg,
                                   RgbColor border, bool has_border, float rad, std::function<void()> cb,
                                   IDWriteTextFormat* fmt) {
    bool interact_ok = !show_notices_modal_ || (active_hits_ == &modal_hits_);
    bool hover = interact_ok && (mouse_x_ >= r.left && mouse_x_ <= r.right && mouse_y_ >= r.top && mouse_y_ <= r.bottom);
    fill_rrect(r, rad, bg, hover ? 0.86f : 1.0f);
    if (has_border) stroke_rrect(r, rad, border, 1.0f);
    draw_text(label, r, fmt ? fmt : fmt_small_bold_, fg, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
    add_hit(r, std::move(cb));
}

void PaddyStoreD2DApp::draw_rice_stalk_emblem(float cx, float cy, float r, const Palette& p) {
    set_color(p.accent_gold, 0.16f);
    rt_->FillEllipse(D2D1::Ellipse(D2D1::Point2F(cx, cy), r, r), brush_);
    set_color(p.accent_gold, 1.0f);
    rt_->DrawEllipse(D2D1::Ellipse(D2D1::Point2F(cx, cy), r, r), brush_, 1.4f);

    float s = r / 10.5f;
    // Upright golden stem
    set_color(p.accent_gold);
    rt_->DrawLine(D2D1::Point2F(cx, cy + 7.6f * s), D2D1::Point2F(cx, cy - 6.2f * s), brush_, 1.8f * s);

    auto grain = [&](float dx, float dy, float rx, float ry, float deg, RgbColor col, float a = 1.0f) {
        D2D1_MATRIX_3X2_F old_t; rt_->GetTransform(&old_t);
        D2D1_POINT_2F gc = D2D1::Point2F(cx + dx * s, cy + dy * s);
        rt_->SetTransform(D2D1::Matrix3x2F::Rotation(deg, gc) * old_t);
        set_color(col, a);
        rt_->FillEllipse(D2D1::Ellipse(gc, rx * s, ry * s), brush_);
        rt_->SetTransform(old_t);
    };
    grain(-3.2f, 3.0f, 1.9f, 3.2f, -38.0f, {0x2C, 0x4C, 0x9B}, 0.88f);
    grain( 3.2f, 3.0f, 1.9f, 3.2f,  38.0f, {0xB8, 0x3B, 0x2B}, 0.88f);
    grain(-2.9f,-1.6f, 1.8f, 3.0f, -35.0f, p.accent_gold);
    grain( 2.9f,-1.6f, 1.8f, 3.0f,  35.0f, p.accent_gold);
    grain( 0.0f,-6.2f, 1.7f, 2.7f,   0.0f, p.accent_gold);
}

void PaddyStoreD2DApp::on_paint() {
    create_device_resources();
    if (!rt_) return;
    const auto p = get_palette(prefs_.theme);
    D2D1_SIZE_F sz = rt_->GetSize();
    hits_.clear();
    modal_hits_.clear();
    detail_hits_.clear();
    active_hits_ = &hits_;

    rt_->BeginDraw();
    rt_->Clear(D2D1::ColorF(p.page_bg.rf(), p.page_bg.gf(), p.page_bg.bf(), 1.0f));

    draw_sidebar(SIDEBAR_W, sz.height, p);
    draw_header(SIDEBAR_W, sz.width - SIDEBAR_W, HEADER_H, p);
    draw_content(SIDEBAR_W, HEADER_H, sz.width - SIDEBAR_W, sz.height - HEADER_H, p);

    if (show_notices_modal_) {
        hide_all_daily_edits();
        draw_notices_modal(sz.width, sz.height, p);
    } else if (show_detail_modal_) {
        hide_all_daily_edits();
        draw_detail_modal(sz.width, sz.height, p);
    } else {
        if (section_ != Section::DailyUpdates) {
            HWND ds[] = {du_edit_date_, du_edit_kg_, du_edit_bags_, du_edit_variety_, du_edit_dest_, du_edit_note_};
            for (HWND h : ds) if (h && IsWindowVisible(h)) ShowWindow(h, SW_HIDE);
        }
        if (section_ != Section::History && hist_edit_search_ && IsWindowVisible(hist_edit_search_)) {
            ShowWindow(hist_edit_search_, SW_HIDE);
        }
    }

    // Toast overlay
    if (!toast_msg_.empty()) {
        float tw = std::min(sz.width - 80.0f, measure_text_w(toast_msg_, fmt_bold_) + 36.0f);
        D2D1_RECT_F tr = D2D1::RectF(SIDEBAR_W + (sz.width - SIDEBAR_W - tw) * 0.5f, sz.height - 56.0f,
                                     SIDEBAR_W + (sz.width - SIDEBAR_W + tw) * 0.5f, sz.height - 20.0f);
        fill_rrect(tr, 18.0f, toast_err_ ? p.accent_crimson : p.accent_green, 0.96f);
        draw_text(toast_msg_, tr, fmt_bold_, {255,255,255}, DWRITE_TEXT_ALIGNMENT_CENTER);
    }

    active_hits_ = nullptr;
    HRESULT hr = rt_->EndDraw();
    if (hr == D2DERR_RECREATE_TARGET) discard_device_resources();
}

void PaddyStoreD2DApp::draw_sidebar(float w, float h, const Palette& p) {
    Lang lang = prefs_.lang;
    set_color(p.sidebar_bg);
    rt_->FillRectangle(D2D1::RectF(0, 0, w, h), brush_);
    set_color(p.divider);
    rt_->DrawLine(D2D1::Point2F(w, 0), D2D1::Point2F(w, h), brush_, 1.0f);

    draw_rice_stalk_emblem(w * 0.5f, 46.0f, 34.0f, p);
    draw_text(i18n::app_name(lang), D2D1::RectF(12, 86, w - 12, 110), fmt_bold_, p.sidebar_text, DWRITE_TEXT_ALIGNMENT_CENTER);
    draw_text(i18n::sidebar_subtitle(lang), D2D1::RectF(12, 110, w - 12, 128), fmt_small_, p.sidebar_muted, DWRITE_TEXT_ALIGNMENT_CENTER);

    float y = 142.0f;
    draw_text(i18n::ops_group(lang), D2D1::RectF(18, y, w - 14, y + 18), fmt_small_bold_, p.sidebar_muted);
    y += 22.0f;

    std::vector<Section> ops = {Section::Dashboard, Section::RiceNeeds, Section::DailyUpdates};
    if (firebase_.is_editor()) {
        ops.push_back(Section::Paddy); ops.push_back(Section::Rice);
        ops.push_back(Section::Broken); ops.push_back(Section::Husk); ops.push_back(Section::Milling);
    }
    for (Section s : ops) {
        D2D1_RECT_F br = D2D1::RectF(12, y, w - 12, y + 32.0f);
        bool active = (section_ == s);
        bool hover = (mouse_x_ >= br.left && mouse_x_ <= br.right && mouse_y_ >= br.top && mouse_y_ <= br.bottom);
        if (active) fill_rrect(br, 9.0f, p.sidebar_active_bg);
        else if (hover) fill_rrect(br, 9.0f, {255,255,255}, 0.08f);
        draw_text(i18n::section_title(lang, s), D2D1::RectF(26, y, w - 18, y + 32.0f),
                  active ? fmt_bold_ : fmt_body_, active ? p.sidebar_active_fg : p.sidebar_text);
        hits_.push_back({br, [this, s]{ navigate(s); }});
        y += 35.0f;
    }

    y += 10.0f;
    draw_text(i18n::tools_group(lang), D2D1::RectF(18, y, w - 14, y + 18), fmt_small_bold_, p.sidebar_muted);
    y += 22.0f;
    for (Section s : {Section::Summary, Section::History, Section::Report, Section::MeterReading, Section::Backup, Section::Settings}) {
        D2D1_RECT_F br = D2D1::RectF(12, y, w - 12, y + 32.0f);
        bool active = (section_ == s);
        bool hover = (mouse_x_ >= br.left && mouse_x_ <= br.right && mouse_y_ >= br.top && mouse_y_ <= br.bottom);
        if (active) fill_rrect(br, 9.0f, p.sidebar_active_bg);
        else if (hover) fill_rrect(br, 9.0f, {255,255,255}, 0.08f);
        draw_text(i18n::section_title(lang, s), D2D1::RectF(26, y, w - 18, y + 32.0f),
                  active ? fmt_bold_ : fmt_body_, active ? p.sidebar_active_fg : p.sidebar_text);
        hits_.push_back({br, [this, s]{ navigate(s); }});
        y += 35.0f;
    }

    // Bottom theme switcher pills (matching Rust: white @ alpha 18/255 when inactive)
    float ty = h - 42.0f;
    float gap = 6.0f;
    float bw = (w - 24.0f - 2.0f * gap) / 3.0f;
    ThemeMode modes[3] = {ThemeMode::Default, ThemeMode::Light, ThemeMode::Amoled};
    for (int i = 0; i < 3; ++i) {
        D2D1_RECT_F br = D2D1::RectF(12 + i * (bw + gap), ty, 12 + i * (bw + gap) + bw, ty + 28.0f);
        bool act = (prefs_.theme == modes[i]);
        bool hov = (mouse_x_ >= br.left && mouse_x_ <= br.right && mouse_y_ >= br.top && mouse_y_ <= br.bottom);
        if (act) fill_rrect(br, 8.0f, p.sidebar_active_bg, 1.0f);
        else fill_rrect(br, 8.0f, {255, 255, 255}, hov ? 0.125f : 0.07f);
        draw_text(i18n::theme_short_label(lang, modes[i]), br, fmt_small_bold_,
                  act ? p.sidebar_active_fg : p.sidebar_text, DWRITE_TEXT_ALIGNMENT_CENTER);
        hits_.push_back({br, [this, m = modes[i]]{
            prefs_.theme = m; save_prefs(); apply_dwm_titlebar(); invalidate();
        }});
    }

    // Live Service Meter pill above theme buttons (matching Rust: white @ alpha 12/255)
    float sy = ty - 52.0f;
    D2D1_RECT_F sr = D2D1::RectF(12, sy, w - 12, sy + 44.0f);
    fill_rrect(sr, 10.0f, {255, 255, 255}, 0.047f);
    int pct = static_cast<int>(std::llround((service_kg_ / MACHINE_SERVICE_INTERVAL_KG) * 100.0));
    RgbColor dot = service_kg_ >= MACHINE_SERVICE_INTERVAL_KG ? p.accent_crimson : (pct >= 85 ? p.accent_orange : p.accent_gold);
    draw_text(i18n::dash_service_title(lang), D2D1::RectF(22, sy + 4, w - 20, sy + 21), fmt_small_, p.sidebar_muted);
    draw_text(fmt::format_kg(service_kg_) + " / 15,000 kg (" + std::to_string(pct) + "%)",
              D2D1::RectF(22, sy + 21, w - 20, sy + 40), fmt_small_bold_, dot);
}

void PaddyStoreD2DApp::draw_header(float x, float w, float h, const Palette& p) {
    Lang lang = prefs_.lang;
    set_color(p.header_bg);
    rt_->FillRectangle(D2D1::RectF(x, 0, x + w, h), brush_);
    set_color(p.divider);
    rt_->DrawLine(D2D1::Point2F(x, h), D2D1::Point2F(x + w, h), brush_, 1.0f);

    float tx = x + 22.0f;
    if (section_ != Section::Dashboard) {
        draw_button(D2D1::RectF(tx, 15, tx + 34.0f, 49), "←", p.pill_bg, p.text_primary, p.card_stroke, true, 8.0f,
                    [this]{ navigate(Section::Dashboard); }, fmt_bold_);
        tx += 46.0f;
    }

    draw_text(i18n::section_title(lang, section_), D2D1::RectF(tx, 8, x + w - 420, 38), fmt_title_, p.text_primary);
    draw_text(fmt::format_header_date_today(lang), D2D1::RectF(tx, 38, x + w - 420, 56), fmt_small_, p.text_muted);

    // Right controls (laid out right-to-left matching Rust draw_header)
    float rx = x + w - 20.0f;
    std::string lbtn = i18n::switch_lang_button(lang);
    float lw = std::max(88.0f, measure_text_w(lbtn, fmt_small_bold_) + 30.0f);
    draw_button(D2D1::RectF(rx - lw, 15, rx, 49), lbtn, p.pill_bg, p.text_primary, p.card_stroke, true, 17.0f,
                [this]{ prefs_.lang = (prefs_.lang == Lang::En ? Lang::Si : Lang::En); save_prefs(); reload_all(); invalidate(); });
    rx -= lw + 6.0f;

    // Crisp circular vector Bell icon + red unread count badge (matching Rust)
    int open_cnt = 0;
    int unread_cnt = 0;
    bool has_urg = false;
    for (const auto& n : notices_) {
        if (n.status == NoticeStatus::Open) {
            ++open_cnt;
            if (n.updated_at > prefs_.last_seen_notices_at) ++unread_cnt;
            if (n.priority == NoticePriority::Urgent) has_urg = true;
        }
    }
    D2D1_RECT_F bell_r = D2D1::RectF(rx - 34.0f, 15.0f, rx, 49.0f);
    bool bell_hov = !show_notices_modal_ && (mouse_x_ >= bell_r.left && mouse_x_ <= bell_r.right && mouse_y_ >= bell_r.top && mouse_y_ <= bell_r.bottom);
    fill_rrect(bell_r, 17.0f, bell_hov ? p.card_alt_bg : p.pill_bg);
    stroke_rrect(bell_r, 17.0f, p.card_stroke, 1.0f);
    {
        float cx = (bell_r.left + bell_r.right) * 0.5f;
        float cy = (bell_r.top + bell_r.bottom) * 0.5f;
        RgbColor bell_col = has_urg ? p.accent_crimson : (open_cnt > 0 ? p.accent_gold : p.text_secondary);
        set_color(bell_col);
        rt_->DrawLine(D2D1::Point2F(cx - 5.5f, cy + 3.0f), D2D1::Point2F(cx + 5.5f, cy + 3.0f), brush_, 1.6f);
        rt_->DrawLine(D2D1::Point2F(cx - 4.5f, cy + 2.5f), D2D1::Point2F(cx - 4.0f, cy - 2.0f), brush_, 1.6f);
        rt_->DrawLine(D2D1::Point2F(cx + 4.5f, cy + 2.5f), D2D1::Point2F(cx + 4.0f, cy - 2.0f), brush_, 1.6f);
        rt_->DrawLine(D2D1::Point2F(cx - 4.0f, cy - 2.0f), D2D1::Point2F(cx - 2.0f, cy - 5.0f), brush_, 1.6f);
        rt_->DrawLine(D2D1::Point2F(cx + 4.0f, cy - 2.0f), D2D1::Point2F(cx + 2.0f, cy - 5.0f), brush_, 1.6f);
        rt_->DrawLine(D2D1::Point2F(cx - 2.0f, cy - 5.0f), D2D1::Point2F(cx + 2.0f, cy - 5.0f), brush_, 1.6f);
        rt_->FillEllipse(D2D1::Ellipse(D2D1::Point2F(cx, cy + 5.2f), 1.4f, 1.4f), brush_);
        if (unread_cnt > 0) {
            std::string btxt = unread_cnt > 9 ? "9+" : std::to_string(unread_cnt);
            D2D1_POINT_2F bc = D2D1::Point2F(bell_r.right - 3.0f, bell_r.top + 5.0f);
            set_color(p.accent_crimson);
            rt_->FillEllipse(D2D1::Ellipse(bc, 7.5f, 7.5f), brush_);
            draw_text(btxt, D2D1::RectF(bc.x - 8.0f, bc.y - 8.0f, bc.x + 8.0f, bc.y + 8.0f),
                      fmt_small_bold_, {255, 255, 255}, DWRITE_TEXT_ALIGNMENT_CENTER);
        }
    }
    hits_.push_back({bell_r, [this]{ open_notices_dialog(); }});
    rx -= 34.0f + 6.0f;

    if (firebase_.is_editor()) {
        std::string so = i18n::editor_sign_out_btn(lang);
        float sw = std::max(86.0f, measure_text_w(so, fmt_small_bold_) + 28.0f);
        draw_button(D2D1::RectF(rx - sw, 15, rx, 49), so, p.pill_bg, p.text_primary, p.card_stroke, true, 17.0f,
                    [this]{ firebase_.sign_out(); show_toast("Signed out."); navigate(Section::Dashboard); });
        rx -= sw + 6.0f;

        std::string eb = i18n::editor_badge_active(lang);
        float ew = measure_text_w(eb, fmt_small_bold_) + 24.0f;
        D2D1_RECT_F er = D2D1::RectF(rx - ew, 16, rx, 48);
        fill_rrect(er, 16.0f, p.accent_green, 0.14f);
        stroke_rrect(er, 16.0f, p.accent_green, 1.0f, 0.50f);
        draw_text(eb, er, fmt_small_bold_, p.accent_green, DWRITE_TEXT_ALIGNMENT_CENTER);
        rx -= ew + 6.0f;

        if (section_ != Section::Milling) {
            std::string nm = i18n::dash_new_milling(lang);
            float nmw = std::max(92.0f, measure_text_w(nm, fmt_small_bold_) + 28.0f);
            draw_button(D2D1::RectF(rx - nmw, 16, rx, 48), nm, p.pill_bg, p.text_primary, p.card_stroke, true, 16.0f,
                        [this]{ navigate(Section::Milling); });
            rx -= nmw + 6.0f;
        }
        if (section_ != Section::Paddy) {
            std::string ap = i18n::dash_add_paddy(lang);
            float apw = std::max(92.0f, measure_text_w(ap, fmt_small_bold_) + 28.0f);
            draw_button(D2D1::RectF(rx - apw, 16, rx, 48), ap, p.accent_primary, p.accent_primary_text, p.accent_primary, false, 16.0f,
                        [this]{ navigate(Section::Paddy); });
        }
    } else {
        std::string lg = i18n::editor_login_btn(lang);
        float lgw = std::max(96.0f, measure_text_w(lg, fmt_small_bold_) + 28.0f);
        draw_button(D2D1::RectF(rx - lgw, 15, rx, 49), lg, p.pill_bg, p.text_secondary, p.card_stroke, true, 17.0f,
                    [this]{ open_login_dialog(); });
    }
}

void PaddyStoreD2DApp::draw_content(float x, float y, float w, float h, const Palette& p) {
    rt_->PushAxisAlignedClip(D2D1::RectF(x, y, x + w, y + h), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
    float pad = 22.0f;
    float cx = x + pad;
    float cw = std::max(260.0f, w - 2.0f * pad);
    float start_y = y + 16.0f - scroll_y_;
    float end_y = start_y;

    switch (section_) {
        case Section::Dashboard:    end_y = draw_dashboard(cx, start_y, cw, p); break;
        case Section::RiceNeeds:    end_y = draw_rice_needs(cx, start_y, cw, p); break;
        case Section::DailyUpdates: end_y = draw_daily_updates(cx, start_y, cw, p); break;
        case Section::Paddy:        end_y = draw_stock_section(cx, start_y, cw, p, Commodity::Paddy); break;
        case Section::Rice:         end_y = draw_stock_section(cx, start_y, cw, p, Commodity::Rice); break;
        case Section::Broken:       end_y = draw_stock_section(cx, start_y, cw, p, Commodity::Broken); break;
        case Section::Husk:         end_y = draw_stock_section(cx, start_y, cw, p, Commodity::Husk); break;
        case Section::Milling:      end_y = draw_milling(cx, start_y, cw, p); break;
        case Section::Summary:      end_y = draw_summary(cx, start_y, cw, p); break;
        case Section::History:      end_y = draw_history(cx, start_y, cw, p); break;
        case Section::Report:       end_y = draw_report(cx, start_y, cw, p); break;
        case Section::MeterReading: end_y = draw_meter_reading(cx, start_y, cw, p); break;
        case Section::Backup:       end_y = draw_backup(cx, start_y, cw, p); break;
        case Section::Settings:     end_y = draw_settings(cx, start_y, cw, p); break;
    }
    content_h_ = (end_y - start_y) + 28.0f;
    rt_->PopAxisAlignedClip();
}

float PaddyStoreD2DApp::draw_dashboard(float x, float y, float w, const Palette& p) {
    Lang lang = prefs_.lang;
    bool is_ed = firebase_.is_editor();

    // Active Store Needs banner (matches Rust: 5 full flashes for Urgent + "+N more")
    std::vector<StoreNotice> open_notices;
    for (const auto& n : notices_) {
        if (n.status == NoticeStatus::Open) open_notices.push_back(n);
    }
    if (!open_notices.empty()) {
        const auto& top = open_notices.front();
        bool urg = top.priority == NoticePriority::Urgent;
        RgbColor ac = urg ? p.accent_crimson : p.accent_gold;

        float flash_alpha = 1.0f;
        if (urg) {
            std::string key = top.id + ":" + std::to_string(top.updated_at);
            int64_t now_ms = fmt::now_epoch_ms();
            if (urgent_flash_key_ != key) {
                urgent_flash_key_ = key;
                urgent_flash_start_ms_ = now_ms;
                SetTimer(hwnd_, 2, 33, nullptr);
                flash_timer_active_ = true;
            }
            float elapsed = static_cast<float>(now_ms - urgent_flash_start_ms_) / 1000.0f;
            const float phase_len = 0.22f;
            const float total_dur = phase_len * 10.0f; // 5 full bright->dim->bright flashes
            if (elapsed >= 0.0f && elapsed < total_dur) {
                int phase = static_cast<int>(std::floor(elapsed / phase_len));
                float frac = (elapsed / phase_len) - static_cast<float>(phase);
                float t = (phase % 2 == 0) ? frac : (1.0f - frac);
                flash_alpha = 1.0f - 0.72f * t;
            }
        } else {
            urgent_flash_key_.clear();
            urgent_flash_start_ms_ = 0;
            if (flash_timer_active_) {
                KillTimer(hwnd_, 2);
                flash_timer_active_ = false;
            }
        }

        D2D1_RECT_F nr = D2D1::RectF(x, y, x + w, y + 48.0f);
        fill_rrect(nr, 12.0f, ac, 0.11f * flash_alpha);
        stroke_rrect(nr, 12.0f, ac, 1.4f, 0.75f * flash_alpha);

        std::string badge = urg ? i18n::notices_priority_urgent(lang) : i18n::notices_priority_normal(lang);
        float bw = std::max(58.0f, measure_text_w(badge, fmt_small_bold_) + 24.0f);
        RgbColor pill_bg = urg ? p.accent_crimson : p.pill_bg;
        RgbColor pill_fg = urg ? RgbColor{255, 255, 255} : p.text_primary;
        fill_rrect(D2D1::RectF(x + 14, y + 11, x + 14 + bw, y + 37), 13.0f, pill_bg, urg ? flash_alpha : 1.0f);
        set_color(pill_fg, urg ? flash_alpha : 1.0f);
        {
            std::wstring wb = ui::utf8_to_wide(badge);
            fmt_small_bold_->SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            fmt_small_bold_->SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
            fmt_small_bold_->SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            rt_->DrawTextW(wb.c_str(), static_cast<UINT32>(wb.size()), fmt_small_bold_, D2D1::RectF(x + 14, y + 11, x + 14 + bw, y + 37), brush_, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
        }

        float more_w = 0.0f;
        std::string more_lbl;
        if (open_notices.size() > 1) {
            more_lbl = i18n::notices_banner_more(lang, open_notices.size() - 1);
            more_w = measure_text_w(more_lbl, fmt_small_bold_) + 18.0f;
            set_color(p.text_secondary, flash_alpha);
            std::wstring wm = ui::utf8_to_wide(more_lbl);
            fmt_small_bold_->SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            fmt_small_bold_->SetTextAlignment(DWRITE_TEXT_ALIGNMENT_TRAILING);
            fmt_small_bold_->SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            rt_->DrawTextW(wm.c_str(), static_cast<UINT32>(wm.size()), fmt_small_bold_, D2D1::RectF(x + w - more_w - 14, y + 6, x + w - 14, y + 42), brush_, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
        }
        {
            std::string btitle = translator_->display(lang, top.title);
            std::wstring wt = ui::utf8_to_wide(btitle);
            fmt_bold_->SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            fmt_bold_->SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING);
            fmt_bold_->SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            set_color(p.text_primary, flash_alpha);
            rt_->DrawTextW(wt.c_str(), static_cast<UINT32>(wt.size()), fmt_bold_, D2D1::RectF(x + 24 + bw, y + 6, x + w - more_w - 18, y + 42), brush_, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
        }
        hits_.push_back({nr, [this]{ open_notices_dialog(); }});
        y += 58.0f;
    } else {
        urgent_flash_key_.clear();
        urgent_flash_start_ms_ = 0;
        if (flash_timer_active_) {
            KillTimer(hwnd_, 2);
            flash_timer_active_ = false;
        }
    }

    // Aramaya Rice Needs Card (navigates to Rice Needs Dashboard)
    {
        D2D1_RECT_F ar = D2D1::RectF(x, y, x + w, y + 70.0f);
        RgbColor acc = p.accent_gold;
        std::string badge = "—";
        std::string status = i18n::aramaya_no_target(lang);
        float fill_ratio = 0.0f;
        if (aramaya_state_.pending_count == 0 && aramaya_state_.fulfilled_count > 0) {
            acc = p.accent_green; badge = i18n::aramaya_goal_met_short(lang); status = i18n::rn_home_all_fulfilled(lang); fill_ratio = 1.0f;
        } else if (aramaya_state_.pending_count > 0) {
            acc = (aramaya_state_.has_urgent_open || aramaya_state_.overdue_count > 0) ? p.accent_crimson :
                  (aramaya_state_.store_rice_kg + validation::EPSILON < aramaya_state_.pending_remaining_kg ? p.accent_orange : p.accent_blue);
            std::string rem = fmt::format_kg_unit(aramaya_state_.pending_remaining_kg);
            badge = aramaya_state_.has_urgent_open ? i18n::notices_priority_urgent(lang) : (std::to_string(aramaya_state_.pending_count) + " pending · " + rem);
            status = std::to_string(aramaya_state_.pending_count) + " pending · " + rem + " remaining";
            if (aramaya_state_.total_needed_kg > 0) fill_ratio = static_cast<float>(std::clamp((aramaya_state_.total_needed_kg - aramaya_state_.pending_remaining_kg) / aramaya_state_.total_needed_kg, 0.0, 1.0));
        }
        fill_rrect(ar, 14.0f, p.card_bg);
        stroke_rrect(ar, 14.0f, p.card_stroke, 1.0f);
        RgbColor atitle_col = (aramaya_state_.pending_count == 0 && aramaya_state_.fulfilled_count == 0) ? p.text_primary : acc;
        draw_text(i18n::aramaya_meter_title(lang), D2D1::RectF(x + 14, y + 8, x + w - 200, y + 30), fmt_bold_, atitle_col);
        float bw = measure_text_w(badge, fmt_small_bold_) + 20.0f;
        fill_rrect(D2D1::RectF(x + w - bw - 14, y + 9, x + w - 14, y + 30), 10.5f, acc, aramaya_state_.has_urgent_open ? 1.0f : 0.16f);
        draw_text(badge, D2D1::RectF(x + w - bw - 14, y + 9, x + w - 14, y + 30), fmt_small_bold_,
                  aramaya_state_.has_urgent_open ? RgbColor{255,255,255} : acc, DWRITE_TEXT_ALIGNMENT_CENTER);
        D2D1_RECT_F bar = D2D1::RectF(x + 14, y + 36, x + w - 14, y + 45);
        fill_rrect(bar, 4.5f, p.pill_bg);
        if (fill_ratio > 0.0f) fill_rrect(D2D1::RectF(bar.left, bar.top, bar.left + std::max(8.0f, (bar.right - bar.left) * fill_ratio), bar.bottom), 4.5f, acc);
        draw_text(status, D2D1::RectF(x + 14, y + 47, x + w - 14, y + 66), fmt_small_, p.text_secondary);
        hits_.push_back({ar, [this]{ navigate(Section::RiceNeeds); }});
        y += 80.0f;
    }

    // Side-by-side kWh Meter & Service Meter bento cards (matching Rust order: ABOVE the 4 stock cards!)
    float gap = 10.0f;
    float mw = (w - gap) * 0.5f;
    static const RgbColor kwh_segs[] = {{0xD4,0xA0,0x17},{0x25,0x63,0xEB},{0xEA,0x58,0x0C},{0x16,0xA3,0x4A},{0xDC,0x26,0x26}};
    // kWh Meter Bento Card
    {
        D2D1_RECT_F kr = D2D1::RectF(x, y, x + mw, y + 108.0f);
        fill_rrect(kr, 14.0f, p.card_bg);
        stroke_rrect(kr, 14.0f, p.card_stroke, 1.0f);
        fill_rrect(D2D1::RectF(x + 14, y + 10, x + 44, y + 13.0f), 2.0f, p.accent_blue);

        double total_kwh = 0.0;
        for (const auto& r : kwh_readings_) total_kwh += r.kwh;

        std::string cnt_lbl = std::to_string(kwh_readings_.size()) + (lang == Lang::Si ? " කියවීම්" : " readings");
        float cbw = measure_text_w(cnt_lbl, fmt_small_bold_) + 18.0f;
        fill_rrect(D2D1::RectF(x + mw - cbw - 14, y + 15, x + mw - 14, y + 35), 10.0f, p.pill_bg);
        stroke_rrect(D2D1::RectF(x + mw - cbw - 14, y + 15, x + mw - 14, y + 35), 10.0f, p.card_stroke, 1.0f);
        draw_text(cnt_lbl, D2D1::RectF(x + mw - cbw - 14, y + 15, x + mw - 14, y + 35), fmt_small_bold_, p.text_primary, DWRITE_TEXT_ALIGNMENT_CENTER);

        draw_text(i18n::dash_kwh_title(lang), D2D1::RectF(x + 14, y + 15, x + mw - cbw - 20, y + 35), fmt_bold_, p.accent_blue);
        draw_text(fmt::format_kwh(total_kwh), D2D1::RectF(x + 14, y + 38, x + mw - 14, y + 66), fmt_kpi_, kwh_readings_.empty() ? p.text_muted : p.text_primary);

        D2D1_RECT_F bar = D2D1::RectF(x + 14, y + 70, x + mw - 14, y + 79);
        fill_rrect(bar, 4.5f, p.pill_bg);
        if (total_kwh > 0.0) {
            float sx = bar.left;
            for (size_t i = 0; i < kwh_readings_.size(); ++i) {
                float sw = static_cast<float>((kwh_readings_[i].kwh / total_kwh) * (bar.right - bar.left));
                fill_rrect(D2D1::RectF(sx, bar.top, std::min(bar.right, sx + sw), bar.bottom), 3.0f, kwh_segs[i % 5]);
                sx += sw;
            }
        }
        if (!kwh_readings_.empty()) {
            size_t li = kwh_readings_.size() - 1;
            RgbColor lc = kwh_segs[li % 5];
            set_color(lc);
            rt_->FillEllipse(D2D1::Ellipse(D2D1::Point2F(x + 18, y + 92), 3.6f, 3.6f), brush_);
            draw_text("+" + fmt::format_kg(kwh_readings_[li].kwh) + " kWh", D2D1::RectF(x + 26, y + 83, x + mw - 14, y + 101), fmt_small_bold_, lc);
        } else {
            draw_text(lang == Lang::Si ? "කියවීම් නැත" : "No readings yet", D2D1::RectF(x + 14, y + 83, x + mw - 14, y + 101), fmt_small_, p.text_muted);
        }
        hits_.push_back({kr, [this]{ navigate(Section::MeterReading); }});
    }
    // Service Meter Bento Card
    {
        float sx = x + mw + gap;
        D2D1_RECT_F sr = D2D1::RectF(sx, y, sx + mw, y + 108.0f);
        double pct_raw = (service_kg_ / MACHINE_SERVICE_INTERVAL_KG) * 100.0;
        int pct = static_cast<int>(std::max<long long>(0LL, std::llround(pct_raw)));
        RgbColor acc = service_kg_ >= MACHINE_SERVICE_INTERVAL_KG ? p.accent_crimson : (pct_raw >= 85.0 ? p.accent_orange : p.accent_gold);
        fill_rrect(sr, 14.0f, p.card_bg);
        stroke_rrect(sr, 14.0f, p.card_stroke, 1.0f);
        fill_rrect(D2D1::RectF(sx + 14, y + 10, sx + 44, y + 13.0f), 2.0f, acc);

        std::string pct_lbl = std::to_string(pct) + "%";
        float pbw = measure_text_w(pct_lbl, fmt_small_bold_) + 18.0f;
        fill_rrect(D2D1::RectF(sx + mw - pbw - 14, y + 15, sx + mw - 14, y + 35), 10.0f, acc, 0.14f);
        draw_text(pct_lbl, D2D1::RectF(sx + mw - pbw - 14, y + 15, sx + mw - 14, y + 35), fmt_small_bold_, acc, DWRITE_TEXT_ALIGNMENT_CENTER);

        draw_text(i18n::dash_service_title(lang), D2D1::RectF(sx + 14, y + 15, sx + mw - pbw - 20, y + 35), fmt_bold_, acc);
        draw_text(fmt::format_kg(service_kg_) + " kg", D2D1::RectF(sx + 14, y + 38, sx + mw - 14, y + 66), fmt_kpi_, p.text_primary);
        D2D1_RECT_F bar = D2D1::RectF(sx + 14, y + 70, sx + mw - 14, y + 79);
        fill_rrect(bar, 4.5f, p.pill_bg);
        float frac = static_cast<float>(std::clamp(service_kg_ / MACHINE_SERVICE_INTERVAL_KG, 0.0, 1.0));
        if (frac > 0.0f) fill_rrect(D2D1::RectF(bar.left, bar.top, bar.left + (bar.right - bar.left) * frac, bar.bottom), 4.5f, acc);
        std::string ssub = service_kg_ >= MACHINE_SERVICE_INTERVAL_KG
            ? (lang == Lang::Si ? "සේවාව කළ යුතුයි!" : "Service due now!")
            : (fmt::format_kg(std::max(0.0, MACHINE_SERVICE_INTERVAL_KG - service_kg_)) + (lang == Lang::Si ? " kg ඉතිරිව ඇත" : " kg until service"));
        draw_text(ssub, D2D1::RectF(sx + 14, y + 83, sx + mw - 14, y + 101), fmt_small_, service_kg_ >= MACHINE_SERVICE_INTERVAL_KG ? p.accent_crimson : p.text_secondary);
        if (is_ed) hits_.push_back({sr, [this]{ navigate(Section::Milling); }});
    }
    y += 118.0f;

    // 4 Stock Bento Cards (4-col when >= 840px, 2x2 otherwise — matches Rust)
    int cols = (w >= 840.0f) ? 4 : 2;
    float cw = (w - (cols - 1) * gap) / cols;
    struct CardInfo { Commodity c; RgbColor acc; std::string val; std::string sub; Section target; };
    CardInfo cards[4] = {
        {Commodity::Paddy,  p.accent_gold,   fmt::format_kg_unit(balances_.paddy_kg), i18n::bags_fmt(lang, fmt::format_bags(balances_.paddy_bags)), Section::Paddy},
        {Commodity::Rice,   p.accent_green,  fmt::format_kg_unit(balances_.rice_kg),  i18n::rice_mode_offering(lang), Section::Rice},
        {Commodity::Broken, p.accent_amber,  fmt::format_kg_unit(balances_.broken_kg), i18n::section_title(lang, Section::Milling), Section::Broken},
        {Commodity::Husk,   p.accent_blue,   i18n::bags_fmt(lang, fmt::format_bags(balances_.husk_bags)), i18n::section_title(lang, Section::Milling), Section::Husk},
    };
    for (int i = 0; i < 4; ++i) {
        int col = i % cols, row = i / cols;
        float cx = x + col * (cw + gap);
        float cy = y + row * 116.0f;
        D2D1_RECT_F cr = D2D1::RectF(cx, cy, cx + cw, cy + 104.0f);
        fill_rrect(cr, 14.0f, p.card_bg);
        stroke_rrect(cr, 14.0f, p.card_stroke, 1.0f);
        fill_rrect(D2D1::RectF(cx + 14, cy + 11, cx + 44, cy + 14.5f), 2.0f, cards[i].acc);
        draw_text(i18n::commodity_label(lang, cards[i].c), D2D1::RectF(cx + 14, cy + 18, cx + cw - 92, cy + 38), fmt_bold_, cards[i].acc);
        if (is_ed) {
            std::string corr = i18n::correct_short(lang);
            float bw = std::max(58.0f, measure_text_w(corr, fmt_small_bold_) + 20.0f);
            draw_button(D2D1::RectF(cx + cw - bw - 12, cy + 14, cx + cw - 12, cy + 38), corr,
                        p.pill_bg, p.text_primary, p.card_stroke, true, 10.0f,
                        [this, c = cards[i].c]{ open_correct_dialog(c); });
        }
        draw_text(cards[i].val, D2D1::RectF(cx + 14, cy + 44, cx + cw - 14, cy + 74), fmt_kpi_, p.text_primary);
        draw_text(cards[i].sub, D2D1::RectF(cx + 14, cy + 75, cx + cw - 14, cy + 95), fmt_small_, p.text_secondary);
        if (is_ed) hits_.push_back({D2D1::RectF(cx, cy + 40, cx + cw, cy + 104), [this, t = cards[i].target]{ navigate(t); }});
    }
    y += ((4 + cols - 1) / cols) * 116.0f + 4.0f;

    // 2-Column Workspace Split (matches Rust: Left = Monthly Summary + Quick Actions, Right = Recent History)
    bool two_col = (w >= 820.0f);
    float left_w = two_col ? std::clamp((w - gap) * 0.43f, 340.0f, 500.0f) : w;
    float right_w = two_col ? std::max(360.0f, w - gap - left_w) : w;
    float rx = two_col ? (x + left_w + gap) : x;

    // Left Card: Monthly Pulse + Quick Actions
    float left_h = 224.0f + (is_ed ? 52.0f : 0.0f);
    {
        fill_rrect(D2D1::RectF(x, y, x + left_w, y + left_h), 14.0f, p.card_bg);
        stroke_rrect(D2D1::RectF(x, y, x + left_w, y + left_h), 14.0f, p.card_stroke, 1.0f);

        std::string today = fmt::today_iso();
        int yy = 2026, mm = 1, dd = 1;
        fmt::parse_ymd(today, yy, mm, dd);
        std::string mh = std::string(i18n::section_title(lang, Section::Summary)) + " — " + fmt::month_full(lang, mm) + " " + std::to_string(yy);
        std::string vall = i18n::dash_history_view_all(lang);
        float vw = measure_text_w(vall, fmt_small_bold_) + 16.0f;
        draw_button(D2D1::RectF(x + left_w - vw - 14, y + 12, x + left_w - 14, y + 36), vall, p.card_bg, p.accent_gold, p.card_stroke, false, 8.0f,
                    [this]{ navigate(Section::Summary); });
        draw_text(mh, D2D1::RectF(x + 16, y + 12, x + left_w - vw - 18, y + 36), fmt_bold_, p.text_primary);

        std::string nc = i18n::label_not_counted(lang);
        auto fk = [&](const std::optional<double>& v){ return v ? fmt::format_kg_unit(*v) : nc; };
        float msw = (left_w - 40.0f) * 0.5f;
        auto draw_mini = [&](int col, int row, const char* lbl, const std::string& val, RgbColor ac) {
            float mx = x + 16.0f + col * (msw + 8.0f);
            float my = y + 48.0f + row * 76.0f;
            fill_rrect(D2D1::RectF(mx, my, mx + msw, my + 68.0f), 10.0f, p.card_alt_bg);
            stroke_rrect(D2D1::RectF(mx, my, mx + msw, my + 68.0f), 10.0f, p.card_stroke, 0.8f);
            draw_text(lbl, D2D1::RectF(mx + 12, my + 8, mx + msw - 12, my + 28), fmt_small_, p.text_secondary);
            draw_text(val, D2D1::RectF(mx + 12, my + 30, mx + msw - 12, my + 58), fmt_bold_, ac);
        };
        draw_mini(0, 0, i18n::summary_paddy_in(lang), fk(month_sum_.paddy_in_kg), p.accent_gold);
        draw_mini(1, 0, i18n::summary_paddy_milled(lang), fk(month_sum_.milling_paddy_kg), p.accent_orange);
        draw_mini(0, 1, i18n::summary_rice_milled(lang), fk(month_sum_.milling_rice_kg), p.accent_green);
        draw_mini(1, 1, i18n::summary_rice_out(lang), fk(month_sum_.rice_out_kg), p.accent_blue);

        if (is_ed) {
            float by = y + 206.0f;
            draw_button(D2D1::RectF(x + 16, by, x + 16 + msw, by + 40), i18n::dash_add_paddy(lang),
                        p.accent_primary, p.accent_primary_text, p.accent_primary, false, 12.0f,
                        [this]{ navigate(Section::Paddy); }, fmt_bold_);
            draw_button(D2D1::RectF(x + 24 + msw, by, x + left_w - 16, by + 40), i18n::dash_new_milling(lang),
                        p.pill_bg, p.text_primary, p.card_stroke, true, 12.0f,
                        [this]{ navigate(Section::Milling); }, fmt_bold_);
        }
    }

    // Right Card: Recent History (clickable rows opening Detail Modal!)
    float right_y = two_col ? y : (y + left_h + 14.0f);
    float hist_h = std::max(312.0f, 52.0f + std::max<size_t>(1, recent_history_.size()) * 36.0f);
    {
        fill_rrect(D2D1::RectF(rx, right_y, rx + right_w, right_y + hist_h), 14.0f, p.card_bg);
        stroke_rrect(D2D1::RectF(rx, right_y, rx + right_w, right_y + hist_h), 14.0f, p.card_stroke, 1.0f);
        draw_text(i18n::dash_history_title(lang), D2D1::RectF(rx + 16, right_y + 12, rx + right_w - 110, right_y + 36), fmt_bold_, p.text_primary);
        std::string vall = i18n::dash_history_view_all(lang);
        float vw = measure_text_w(vall, fmt_small_bold_) + 16.0f;
        draw_button(D2D1::RectF(rx + right_w - vw - 14, right_y + 12, rx + right_w - 14, right_y + 36), vall, p.card_bg, p.accent_gold, p.card_stroke, false, 8.0f,
                    [this]{ navigate(Section::History); });

        float ry = right_y + 44.0f;
        if (recent_history_.empty()) {
            draw_text(i18n::dash_history_empty(lang), D2D1::RectF(rx + 16, ry + 18, rx + right_w - 16, ry + 48), fmt_body_, p.text_muted, DWRITE_TEXT_ALIGNMENT_CENTER);
        } else {
            for (const auto& it : recent_history_) {
                auto [title, sub, amt, ac, ds] = format_history_display(it, p);
                D2D1_RECT_F hrr = D2D1::RectF(rx + 14, ry, rx + right_w - 14, ry + 30.0f);
                bool hhov = !show_notices_modal_ && !show_detail_modal_ && (mouse_x_ >= hrr.left && mouse_x_ <= hrr.right && mouse_y_ >= hrr.top && mouse_y_ <= hrr.bottom);
                fill_rrect(hrr, 7.0f, p.card_alt_bg, hhov ? 0.78f : 1.0f);
                draw_text(ds, D2D1::RectF(rx + 22, ry, rx + 104, ry + 30), fmt_small_, p.text_muted);
                draw_text(title, D2D1::RectF(rx + 108, ry, rx + right_w - 146, ry + 30), fmt_small_, p.text_primary);
                draw_text(amt, D2D1::RectF(rx + right_w - 142, ry, rx + right_w - 22, ry + 30), fmt_small_bold_, ac, DWRITE_TEXT_ALIGNMENT_TRAILING);
                hits_.push_back({hrr, [this, it]{ open_history_detail(it); }});
                ry += 36.0f;
            }
        }
    }
    return (two_col ? (y + std::max(left_h, hist_h)) : (right_y + hist_h)) + 14.0f;
}

float PaddyStoreD2DApp::draw_rice_needs(float x, float y, float w, const Palette& p) {
    Lang lang = prefs_.lang;
    bool is_ed = firebase_.is_editor();

    // Header + KPI card
    float hh = aramaya_state_.pending_remaining_kg > 0 ? 156.0f : 122.0f;
    fill_rrect(D2D1::RectF(x, y, x + w, y + hh), 14.0f, p.card_bg);
    stroke_rrect(D2D1::RectF(x, y, x + w, y + hh), 14.0f, p.card_stroke, 1.0f);
    draw_text(i18n::rn_title(lang), D2D1::RectF(x + 16, y + 10, x + w - 210, y + 34), fmt_bold_, p.text_primary);
    draw_text(i18n::rn_desc(lang), D2D1::RectF(x + 16, y + 32, x + w - 210, y + 54), fmt_small_, p.text_secondary, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, true);
    if (is_ed) {
        std::string ab = i18n::rn_btn_add(lang);
        float aw = std::max(140.0f, measure_text_w(ab, fmt_small_bold_) + 26.0f);
        draw_button(D2D1::RectF(x + w - aw - 16, y + 14, x + w - 16, y + 48), ab, p.accent_gold, {255,255,255}, p.accent_gold, false, 10.0f,
                    [this]{ open_request_rice_dialog(); });
    }
    float kw = (w - 52.0f) / 3.0f;
    double diff = validation::round_kg(aramaya_state_.store_rice_kg - aramaya_state_.pending_remaining_kg);
    bool is_short = aramaya_state_.pending_remaining_kg > validation::EPSILON && diff < -validation::EPSILON;
    auto kpi_box = [&](int idx, const char* lbl, const std::string& val, RgbColor ac) {
        float kx = x + 16 + idx * (kw + 10.0f);
        fill_rrect(D2D1::RectF(kx, y + 60, kx + kw, y + 110), 10.0f, p.card_alt_bg);
        draw_text(lbl, D2D1::RectF(kx + 10, y + 64, kx + kw - 10, y + 82), fmt_small_, p.text_muted);
        draw_text(val, D2D1::RectF(kx + 10, y + 82, kx + kw - 10, y + 106), fmt_bold_, ac);
    };
    kpi_box(0, i18n::rn_kpi_pending(lang), fmt::format_kg_unit(aramaya_state_.pending_remaining_kg) + " (" + std::to_string(aramaya_state_.pending_count) + ")", p.accent_orange);
    kpi_box(1, i18n::rn_kpi_month(lang), fmt::format_kg_unit(aramaya_state_.fulfilled_this_month_kg), p.accent_blue);
    kpi_box(2, i18n::rn_kpi_store(lang), fmt::format_kg_unit(aramaya_state_.store_rice_kg), is_short ? p.accent_crimson : p.accent_green);

    if (aramaya_state_.pending_remaining_kg > 0) {
        RgbColor bc = is_short ? p.accent_crimson : p.accent_green;
        std::string bmsg = is_short
            ? ("Store has " + fmt::format_kg_unit(aramaya_state_.store_rice_kg) + " · Short by " + fmt::format_kg_unit(-diff))
            : ("Store has " + fmt::format_kg_unit(aramaya_state_.store_rice_kg) + " · Enough to cover pending requests");
        fill_rrect(D2D1::RectF(x + 16, y + 118, x + w - 16, y + 146), 8.0f, bc, 0.14f);
        draw_text(bmsg, D2D1::RectF(x + 26, y + 118, x + w - 26, y + 146), fmt_small_bold_, bc);
    }
    y += hh + 12.0f;

    // Filter tabs
    std::string tlabels[3] = {
        std::string(i18n::rn_tab_pending(lang)) + " (" + std::to_string(aramaya_state_.pending_count) + ")",
        std::string(i18n::rn_tab_fulfilled(lang)) + " (" + std::to_string(aramaya_state_.fulfilled_count) + ")",
        i18n::rn_tab_all(lang)
    };
    float tx = x;
    for (int i = 0; i < 3; ++i) {
        float tw = std::max(96.0f, measure_text_w(tlabels[i], fmt_small_bold_) + 26.0f);
        bool sel = (rn_tab_ == i);
        draw_button(D2D1::RectF(tx, y, tx + tw, y + 34), tlabels[i], sel ? p.accent_gold : p.pill_bg,
                    sel ? p.sidebar_active_fg : p.text_primary, p.card_stroke, !sel, 10.0f,
                    [this, i]{ rn_tab_ = i; invalidate(); });
        tx += tw + 8.0f;
    }
    y += 44.0f;

    std::string today_iso = fmt::today_iso();
    int shown = 0;
    for (const auto& n : aramaya_state_.needs) {
        bool ful = n.status == AramayaNeedStatus::Fulfilled;
        if (rn_tab_ == 0 && ful) continue;
        if (rn_tab_ == 1 && !ful) continue;
        shown++;
        bool urg = !ful && n.priority == NoticePriority::Urgent;
        bool overdue = !ful && n.due_date && !n.due_date->empty() && *n.due_date < today_iso;
        bool part = !ful && n.fulfilled_kg.value_or(0.0) > validation::EPSILON;
        RgbColor bc = ful ? p.accent_green : ((urg || overdue) ? p.accent_crimson : (part ? p.accent_blue : p.card_stroke));
        float ch = 84.0f + (part ? 14.0f : 0.0f) + (n.fulfilled_note ? 28.0f : 0.0f) + (is_ed ? 36.0f : 0.0f);
        fill_rrect(D2D1::RectF(x, y, x + w, y + ch), 12.0f, (urg || overdue) ? p.accent_crimson : p.card_bg, (urg || overdue) ? 0.06f : 1.0f);
        stroke_rrect(D2D1::RectF(x, y, x + w, y + ch), 12.0f, bc, 1.3f);

        std::string btxt = ful ? i18n::rn_status_fulfilled(lang)
                         : (urg ? i18n::notices_priority_urgent(lang)
                         : (overdue ? i18n::desc_overdue(lang)
                         : (part ? i18n::rn_status_partial(lang) : i18n::rn_status_pending(lang))));
        float bw = measure_text_w(btxt, fmt_small_bold_) + 18.0f;
        fill_rrect(D2D1::RectF(x + 12, y + 10, x + 12 + bw, y + 32), 11.0f, bc, (urg || overdue) ? 1.0f : 0.18f);
        draw_text(btxt, D2D1::RectF(x + 12, y + 10, x + 12 + bw, y + 32), fmt_small_bold_, (urg || overdue) ? RgbColor{255,255,255} : bc, DWRITE_TEXT_ALIGNMENT_CENTER);

        std::string title = n.note ? translator_->display(lang, *n.note) : std::string(i18n::aramaya_meter_title(lang));
        draw_text(title, D2D1::RectF(x + 20 + bw, y + 9, x + w - 120, y + 33), fmt_bold_, p.text_primary);
        draw_text(fmt::format_kg_unit(n.kg), D2D1::RectF(x + w - 120, y + 9, x + w - 14, y + 33), fmt_bold_, ful ? p.accent_green : p.accent_gold, DWRITE_TEXT_ALIGNMENT_TRAILING);

        std::string meta = (lang == Lang::Si ? "ඉල්ලුම: " : "Requested: ") + n.date.value_or("—");
        if (n.due_date) meta += (lang == Lang::Si ? "  ·  අවශ්‍ය දිනය: " : "  ·  Due: ") + *n.due_date;
        if (n.variety) meta += "  ·  " + translator_->display(lang, *n.variety);
        if (part) meta += (lang == Lang::Si ? "  ·  ලබා දුන්නා " : "  ·  Delivered ") + fmt::format_kg_unit(*n.fulfilled_kg) + " / " + fmt::format_kg_unit(n.kg);
        if (n.fulfilled_date) meta += (lang == Lang::Si ? "  ·  සම්පූර්ණ: " : "  ·  Fulfilled: ") + *n.fulfilled_date;
        draw_text(meta, D2D1::RectF(x + 14, y + 38, x + w - 14, y + 60), fmt_small_, overdue ? p.accent_crimson : p.text_secondary);

        float cy = y + 64.0f;
        if (part && n.kg > 0.0) {
            D2D1_RECT_F pr = D2D1::RectF(x + 14, cy, x + w - 14, cy + 7.0f);
            fill_rrect(pr, 3.5f, p.pill_bg);
            float frac = static_cast<float>(std::clamp(n.fulfilled_kg.value_or(0.0) / n.kg, 0.0, 1.0));
            fill_rrect(D2D1::RectF(pr.left, pr.top, pr.left + std::max(6.0f, (pr.right - pr.left) * frac), pr.bottom), 3.5f, p.accent_blue);
            cy += 14.0f;
        }
        if (n.fulfilled_note && !n.fulfilled_note->empty()) {
            fill_rrect(D2D1::RectF(x + 14, cy, x + w - 14, cy + 26), 7.0f, p.accent_green, 0.14f);
            draw_text((lang == Lang::Si ? "සටහන: " : "Note: ") + translator_->display(lang, *n.fulfilled_note), D2D1::RectF(x + 22, cy, x + w - 22, cy + 26), fmt_small_, p.text_primary);
            cy += 32.0f;
        }
        if (is_ed) {
            float bx = x + 14.0f;
            if (!ful) {
                std::string fl = i18n::notices_btn_mark_fulfilled(lang);
                float fw = measure_text_w(fl, fmt_small_bold_) + 24.0f;
                draw_button(D2D1::RectF(bx, cy, bx + fw, cy + 28), fl, p.accent_gold, {255,255,255}, p.accent_gold, false, 8.0f,
                            [this, n]{ open_fulfill_rice_dialog(n); });
                bx += fw + 8.0f;
            } else {
                std::string rl = i18n::notices_btn_reopen(lang);
                float rw = measure_text_w(rl, fmt_small_bold_) + 24.0f;
                draw_button(D2D1::RectF(bx, cy, bx + rw, cy + 28), rl, p.pill_bg, p.text_primary, p.card_stroke, true, 8.0f,
                            [this, n]{
                                AramayaRiceNeed upd = n;
                                upd.status = AramayaNeedStatus::Open;
                                upd.fulfilled_kg = std::nullopt; upd.fulfilled_date = std::nullopt;
                                upd.fulfilled_by = std::nullopt; upd.fulfilled_at = std::nullopt;
                                upd.fulfilled_note = std::nullopt; upd.updated_at = fmt::now_epoch_ms();
                                std::string e; db_.upsert_aramaya_need(upd, e);
                                firebase_.upsert_aramaya_need_async(upd, db_.get_aramaya_rice_needs().size());
                                show_toast(i18n::rn_toast_reopened(prefs_.lang));
                                reload_all(); invalidate();
                            });
                bx += rw + 8.0f;
            }
            std::string el = i18n::edit_btn(lang);
            float ew = measure_text_w(el, fmt_small_bold_) + 22.0f;
            draw_button(D2D1::RectF(bx, cy, bx + ew, cy + 28), el, p.pill_bg, p.text_primary, p.card_stroke, true, 8.0f,
                        [this, n]{ open_request_rice_dialog(&n); });
            bx += ew + 8.0f;
            std::string dl = i18n::delete_btn(lang);
            float dw = measure_text_w(dl, fmt_small_bold_) + 26.0f;
            D2D1_RECT_F dr = D2D1::RectF(bx, cy, bx + dw, cy + 28);
            bool dhov = (mouse_x_ >= dr.left && mouse_x_ <= dr.right && mouse_y_ >= dr.top && mouse_y_ <= dr.bottom);
            fill_rrect(dr, 14.0f, p.accent_crimson, dhov ? 0.24f : 0.14f);
            draw_text(dl, dr, fmt_small_bold_, p.accent_crimson, DWRITE_TEXT_ALIGNMENT_CENTER);
            hits_.push_back({dr, [this, id = n.id]{
                if (ui::show_confirm_box(hwnd_, "Delete Request", "Remove this rice request?")) {
                    std::string e; db_.delete_aramaya_need(id, e);
                    firebase_.delete_aramaya_need_async(id, db_.get_aramaya_rice_needs().size());
                    show_toast("Removed."); reload_all(); invalidate();
                }
            }});
        }
        y += ch + 10.0f;
    }
    if (shown == 0) {
        fill_rrect(D2D1::RectF(x, y, x + w, y + 64), 12.0f, p.card_bg);
        draw_text(rn_tab_ == 1 ? i18n::rn_empty_fulfilled(lang) : i18n::rn_empty_pending(lang),
                  D2D1::RectF(x, y, x + w, y + 64), fmt_body_, p.text_muted, DWRITE_TEXT_ALIGNMENT_CENTER);
        y += 74.0f;
    }
    return y;
}

float PaddyStoreD2DApp::draw_daily_updates(float x, float y, float w, const Palette& p) {
    Lang lang = prefs_.lang;
    bool is_ed = firebase_.is_editor();
    float clip_top = HEADER_H;
    RECT rc{};
    GetClientRect(hwnd_, &rc);
    float clip_bot = static_cast<float>(rc.bottom - rc.top);
    std::string active_date = fmt::trim_copy(daily_date_);

    // 1. Date header card (matches Rust: ‹ [yyyy-MM-dd] [Today] ›)
    D2D1_RECT_F dcard = D2D1::RectF(x, y, x + w, y + 58.0f);
    fill_rrect(dcard, 14.0f, p.card_bg);
    stroke_rrect(dcard, 14.0f, p.card_stroke, 1.0f);
    float dx = x + 16.0f;
    float dy = y + 13.0f;
    draw_button(D2D1::RectF(dx, dy, dx + 36.0f, dy + 32.0f), "‹", p.pill_bg, p.text_primary, p.card_stroke, true, 10.0f,
                [this]{
                    std::string next = fmt::add_days_iso(fmt::trim_copy(daily_date_), -1);
                    if (!next.empty()) { daily_date_ = next; set_daily_edit_text(du_edit_date_, daily_date_); invalidate(); }
                }, fmt_bold_);
    dx += 42.0f;
    D2D1_RECT_F date_box = D2D1::RectF(dx, dy, dx + 130.0f, dy + 32.0f);
    fill_rrect(date_box, 8.0f, p.input_bg);
    stroke_rrect(date_box, 8.0f, p.card_stroke, 1.0f);
    place_daily_edit(du_edit_date_, date_box, daily_date_, clip_top, clip_bot);
    dx += 136.0f;
    float today_w = std::max(72.0f, measure_text_w(i18n::daily_btn_today(lang), fmt_small_bold_) + 28.0f);
    draw_button(D2D1::RectF(dx, dy, dx + today_w, dy + 32.0f), i18n::daily_btn_today(lang), p.pill_bg, p.text_primary, p.card_stroke, true, 12.0f,
                [this]{ daily_date_ = fmt::today_iso(); set_daily_edit_text(du_edit_date_, daily_date_); invalidate(); });
    dx += today_w + 6.0f;
    draw_button(D2D1::RectF(dx, dy, dx + 36.0f, dy + 32.0f), "›", p.pill_bg, p.text_primary, p.card_stroke, true, 10.0f,
                [this]{
                    std::string next = fmt::add_days_iso(fmt::trim_copy(daily_date_), 1);
                    if (!next.empty()) { daily_date_ = next; set_daily_edit_text(du_edit_date_, daily_date_); invalidate(); }
                }, fmt_bold_);
    y += 68.0f;

    // 2. Four Net Delta Cards (Paddy, Rice, Rice Dust, Husk)
    StockBalances deltas = db_.get_daily_net_deltas(active_date);
    auto fmt_skg = [](double v) {
        return std::fabs(v) < validation::EPSILON ? std::string("0 kg") : fmt::format_signed_kg_unit(v);
    };
    auto fmt_sb = [](int64_t v) {
        return v == 0 ? std::string("0") : fmt::format_signed_bags(v);
    };
    float dgap = 10.0f;
    float dcw = (w - 3.0f * dgap) * 0.25f;
    struct DeltaInfo { Commodity c; std::string val; RgbColor col; };
    DeltaInfo dcards[4] = {
        {Commodity::Paddy,  fmt_skg(deltas.paddy_kg),  p.accent_gold},
        {Commodity::Rice,   fmt_skg(deltas.rice_kg),   p.accent_blue},
        {Commodity::Broken, fmt_skg(deltas.broken_kg), p.accent_orange},
        {Commodity::Husk,   fmt_sb(deltas.husk_bags),  p.accent_amber},
    };
    for (int i = 0; i < 4; ++i) {
        float cx = x + i * (dcw + dgap);
        D2D1_RECT_F dr = D2D1::RectF(cx, y, cx + dcw, y + 60.0f);
        fill_rrect(dr, 10.0f, p.card_bg);
        stroke_rrect(dr, 10.0f, dcards[i].col, 1.0f, 0.45f);
        draw_text(i18n::commodity_label(lang, dcards[i].c), D2D1::RectF(cx + 12, y + 8, cx + dcw - 12, y + 26), fmt_small_bold_, dcards[i].col);
        draw_text(dcards[i].val, D2D1::RectF(cx + 12, y + 27, cx + dcw - 12, y + 52), fmt_bold_, p.text_primary);
    }
    y += 72.0f;

    // 3. Main 2-column layout (Editors: Left = Editor Card, Right = Activity Card; Viewers: Activity Card full width)
    bool show_editor = is_ed;
    if (!show_editor) {
        if (du_edit_kg_) ShowWindow(du_edit_kg_, SW_HIDE);
        if (du_edit_bags_) ShowWindow(du_edit_bags_, SW_HIDE);
        if (du_edit_variety_) ShowWindow(du_edit_variety_, SW_HIDE);
        if (du_edit_dest_) ShowWindow(du_edit_dest_, SW_HIDE);
        if (du_edit_note_) ShowWindow(du_edit_note_, SW_HIDE);
    }

    auto draw_activity = [&](float ax, float ay, float aw) -> float {
        auto act = db_.get_daily_activity(active_date);
        float ah = 54.0f + (act.empty() ? 66.0f : 0.0f);
        std::vector<std::tuple<std::string, std::string, std::string, RgbColor, std::string>> rows;
        std::string nc = i18n::label_not_counted(lang);
        auto fk_opt = [&](const std::optional<double>& v) { return v ? fmt::format_kg_unit(*v) : nc; };
        auto fb_opt = [&](const std::optional<int64_t>& v) { return v ? i18n::bags_fmt(lang, fmt::format_bags(*v)) : nc; };

        for (const auto& e : act) {
            std::string dest = e.destination ? translator_->display(lang, i18n::display_destination(lang, *e.destination)) : "—";
            std::string evar = (e.variety && !e.variety->empty()) ? (" (" + translator_->display(lang, *e.variety) + ")") : "";
            std::string title;
            switch (e.kind) {
                case LedgerKind::PaddyIn:
                    title = (lang == Lang::Si) ? ("වී " + fk_opt(e.delta_kg) + " ගෙන ආවා" + evar)
                                               : ("Brought in " + fk_opt(e.delta_kg) + " paddy" + evar);
                    break;
                case LedgerKind::RiceIn:
                    title = (lang == Lang::Si) ? ("දාන සහල් " + fk_opt(e.delta_kg) + " ලැබුණා")
                                               : ("Received " + fk_opt(e.delta_kg) + " rice offering");
                    break;
                case LedgerKind::RiceOut: {
                    std::optional<double> ak = e.delta_kg ? std::optional<double>(std::fabs(*e.delta_kg)) : std::nullopt;
                    title = (lang == Lang::Si) ? ("සහල් " + fk_opt(ak) + " " + dest + " වෙත යැව්වා")
                                               : ("Sent " + fk_opt(ak) + " rice to " + dest);
                    break;
                }
                case LedgerKind::BrokenOut: {
                    std::optional<double> ak = e.delta_kg ? std::optional<double>(std::fabs(*e.delta_kg)) : std::nullopt;
                    title = (lang == Lang::Si) ? ("සහල් කුඩු " + fk_opt(ak) + " " + dest + " වෙත යැව්වා")
                                               : ("Sent " + fk_opt(ak) + " rice dust to " + dest);
                    break;
                }
                case LedgerKind::HuskOut: {
                    std::optional<int64_t> ab = e.delta_bags ? std::optional<int64_t>(std::llabs(*e.delta_bags)) : std::nullopt;
                    title = (lang == Lang::Si) ? ("දහයියා " + fb_opt(ab) + " " + dest + " වෙත යැව්වා")
                                               : ("Sent " + fb_opt(ab) + " husk to " + dest);
                    break;
                }
                default:
                    title = std::string(i18n::kind_label(lang, e.kind)) + " (" + i18n::commodity_label(lang, e.commodity) + ")";
                    break;
            }
            std::string sub;
            if (e.donor_name && !e.donor_name->empty()) sub = *e.donor_name;
            if (e.note && !e.note->empty()) {
                if (!sub.empty()) sub += " · ";
                sub += translator_->display(lang, *e.note);
            }
            std::string qty;
            if (e.commodity == Commodity::Husk) {
                qty = e.delta_bags ? i18n::bags_fmt(lang, fmt::format_signed_bags(*e.delta_bags)) : nc;
            } else if (e.commodity == Commodity::Paddy) {
                std::string kgs = e.delta_kg ? fmt::format_signed_kg_unit(*e.delta_kg) : nc;
                std::string bs = e.delta_bags ? i18n::bags_fmt(lang, fmt::format_signed_bags(*e.delta_bags)) : nc;
                qty = kgs + " / " + bs;
            } else {
                qty = e.delta_kg ? fmt::format_signed_kg_unit(*e.delta_kg) : nc;
            }
            RgbColor col = (e.delta_kg.value_or(0.0) > validation::EPSILON || e.delta_bags.value_or(0) > 0) ? p.accent_green
                         : (e.delta_kg.value_or(0.0) < -validation::EPSILON || e.delta_bags.value_or(0) < 0) ? p.accent_orange
                         : p.text_secondary;
            rows.emplace_back(e.date.value_or("—"), title, sub, col, qty);
            ah += (sub.empty() ? 48.0f : 64.0f) + 6.0f;
        }

        fill_rrect(D2D1::RectF(ax, ay, ax + aw, ay + ah), 14.0f, p.card_bg);
        stroke_rrect(D2D1::RectF(ax, ay, ax + aw, ay + ah), 14.0f, p.card_stroke, 1.0f);
        draw_text(i18n::daily_activity_title(lang), D2D1::RectF(ax + 16, ay + 12, ax + aw - 16, ay + 36), fmt_bold_, p.text_primary);
        float ry = ay + 44.0f;
        if (rows.empty()) {
            draw_text(i18n::daily_empty_day(lang), D2D1::RectF(ax + 16, ry + 16, ax + aw - 16, ry + 48), fmt_body_, p.text_muted, DWRITE_TEXT_ALIGNMENT_CENTER);
        } else {
            for (const auto& [dstr, title, sub, col, qty] : rows) {
                float rh = sub.empty() ? 48.0f : 64.0f;
                fill_rrect(D2D1::RectF(ax + 14, ry, ax + aw - 14, ry + rh), 10.0f, p.card_alt_bg);
                stroke_rrect(D2D1::RectF(ax + 14, ry, ax + aw - 14, ry + rh), 10.0f, p.card_stroke, 0.8f);
                float qw = std::clamp(measure_text_w(qty, fmt_small_bold_) + 14.0f, 100.0f, aw * 0.42f);
                float dw = 84.0f;
                draw_text(dstr, D2D1::RectF(ax + 24, ry, ax + 24 + dw, ry + rh), fmt_small_, p.text_muted);
                if (sub.empty()) {
                    draw_text(title, D2D1::RectF(ax + 28 + dw, ry, ax + aw - qw - 24, ry + rh), fmt_body_, p.text_primary);
                } else {
                    draw_text(title, D2D1::RectF(ax + 28 + dw, ry + 8, ax + aw - qw - 24, ry + 32), fmt_body_, p.text_primary);
                    draw_text(sub, D2D1::RectF(ax + 28 + dw, ry + 32, ax + aw - qw - 24, ry + 54), fmt_small_, p.text_muted);
                }
                draw_text(qty, D2D1::RectF(ax + aw - qw - 22, ry, ax + aw - 22, ry + rh), fmt_small_bold_, col, DWRITE_TEXT_ALIGNMENT_TRAILING);
                ry += rh + 6.0f;
            }
        }
        return ay + ah;
    };

    if (!show_editor) {
        return draw_activity(x, y, w) + 14.0f;
    }

    bool two_col = (w >= 780.0f);
    float gap = 12.0f;
    float ew = two_col ? (w - gap) * 0.5f : w;
    float aw = two_col ? (w - gap - ew) : w;
    float ax = two_col ? (x + ew + gap) : x;

    // Pre-compute editor card height so background frame hugs content tightly
    bool show_kg = (daily_commodity_ != Commodity::Husk);
    bool show_bags = (daily_commodity_ == Commodity::Paddy || daily_commodity_ == Commodity::Husk) ||
                     (daily_commodity_ == Commodity::Rice && daily_is_add_);
    bool show_var = (daily_commodity_ == Commodity::Paddy || daily_commodity_ == Commodity::Rice);
    bool show_dest = !daily_is_add_;
    float inner_w = ew - 32.0f;
    float desc_h = measure_text_h(i18n::desc_section_daily(lang), fmt_small_, inner_w);
    auto presets = i18n::daily_presets(lang);

    // Measure wrapped preset rows height
    float preset_h = 28.0f;
    {
        float px = 0.0f;
        for (const char* pr : presets) {
            float pw = std::min(inner_w, std::max(64.0f, measure_text_w(pr, fmt_small_bold_) + 26.0f));
            if (px > 0.0f && px + pw > inner_w) { px = 0.0f; preset_h += 32.0f; }
            px += pw + 6.0f;
        }
    }
    float queue_h = daily_queue_.empty() ? 0.0f : (28.0f + static_cast<float>(daily_queue_.size()) * 37.0f + 8.0f);
    float ecard_h = 16.0f + 26.0f + desc_h + 10.0f + 36.0f + 8.0f + 36.0f + 10.0f + 58.0f
                  + (show_var ? 62.0f : 0.0f) + (show_dest ? 94.0f : 0.0f)
                  + 24.0f + preset_h + 40.0f + queue_h + 12.0f + 40.0f + 18.0f;

    fill_rrect(D2D1::RectF(x, y, x + ew, y + ecard_h), 14.0f, p.card_bg);
    stroke_rrect(D2D1::RectF(x, y, x + ew, y + ecard_h), 14.0f, p.card_stroke, 1.0f);

    float fx = x + 16.0f;
    float fy = y + 14.0f;
    draw_text(i18n::daily_form_title(lang), D2D1::RectF(fx, fy, fx + inner_w, fy + 24.0f), fmt_bold_, p.text_primary);
    fy += 24.0f;
    draw_text(i18n::desc_section_daily(lang), D2D1::RectF(fx, fy, fx + inner_w, fy + desc_h), fmt_small_, p.text_secondary,
              DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_PARAGRAPH_ALIGNMENT_NEAR, true);
    fy += desc_h + 10.0f;

    // 4 equal Commodity chips
    float cgap = 6.0f;
    float cw = (inner_w - 3.0f * cgap) * 0.25f;
    Commodity comms[4] = {Commodity::Paddy, Commodity::Rice, Commodity::Broken, Commodity::Husk};
    for (int i = 0; i < 4; ++i) {
        bool act = (daily_commodity_ == comms[i]);
        draw_button(D2D1::RectF(fx + i * (cw + cgap), fy, fx + i * (cw + cgap) + cw, fy + 36.0f),
                    i18n::commodity_label(lang, comms[i]),
                    act ? p.accent_gold : p.pill_bg,
                    act ? p.sidebar_active_fg : p.text_primary,
                    act ? p.accent_gold : p.card_stroke, !act, 10.0f,
                    [this, c = comms[i]]{ daily_commodity_ = c; invalidate(); }, fmt_bold_);
    }
    fy += 44.0f;

    // 2 equal Action chips: + Add (In) [green] | − Remove (Out) [crimson]
    float half_w = (inner_w - cgap) * 0.5f;
    draw_button(D2D1::RectF(fx, fy, fx + half_w, fy + 36.0f), i18n::daily_action_add(lang),
                daily_is_add_ ? p.accent_green : p.pill_bg,
                daily_is_add_ ? RgbColor{255, 255, 255} : p.text_primary,
                daily_is_add_ ? p.accent_green : p.card_stroke, true, 10.0f,
                [this]{ daily_is_add_ = true; invalidate(); }, fmt_bold_);
    draw_button(D2D1::RectF(fx + half_w + cgap, fy, fx + inner_w, fy + 36.0f), i18n::daily_action_remove(lang),
                !daily_is_add_ ? p.accent_crimson : p.pill_bg,
                !daily_is_add_ ? RgbColor{255, 255, 255} : p.text_primary,
                !daily_is_add_ ? p.accent_crimson : p.card_stroke, true, 10.0f,
                [this]{ daily_is_add_ = false; invalidate(); }, fmt_bold_);
    fy += 46.0f;

    // Dynamic Weight (kg) & Bags boxes
    auto draw_input_slot = [&](float ix, float iy, float iw, const char* lbl, HWND edit, const std::string& val) {
        draw_text(lbl, D2D1::RectF(ix, iy, ix + iw, iy + 18.0f), fmt_small_bold_, p.text_secondary);
        D2D1_RECT_F box = D2D1::RectF(ix, iy + 21.0f, ix + iw, iy + 52.0f);
        fill_rrect(box, 8.0f, p.input_bg);
        stroke_rrect(box, 8.0f, p.card_stroke, 1.0f);
        place_daily_edit(edit, box, val, clip_top, clip_bot);
    };

    if (show_kg && show_bags) {
        draw_input_slot(fx, fy, half_w, i18n::field_weight_kg(lang), du_edit_kg_, daily_kg_);
        draw_input_slot(fx + half_w + cgap, fy, half_w, i18n::field_bags(lang), du_edit_bags_, daily_bags_);
    } else if (show_kg) {
        draw_input_slot(fx, fy, inner_w, i18n::field_weight_kg(lang), du_edit_kg_, daily_kg_);
        if (du_edit_bags_) ShowWindow(du_edit_bags_, SW_HIDE);
    } else {
        draw_input_slot(fx, fy, inner_w, i18n::field_bags(lang), du_edit_bags_, daily_bags_);
        if (du_edit_kg_) ShowWindow(du_edit_kg_, SW_HIDE);
    }
    fy += 58.0f;

    if (show_var) {
        const char* vlbl = (daily_commodity_ == Commodity::Rice) ? i18n::label_rice_variety(lang) : i18n::field_paddy_variety(lang);
        draw_input_slot(fx, fy, inner_w, vlbl, du_edit_variety_, daily_variety_);
        fy += 62.0f;
    } else if (du_edit_variety_) {
        ShowWindow(du_edit_variety_, SW_HIDE);
    }

    if (show_dest) {
        draw_input_slot(fx, fy, inner_w, i18n::field_destination(lang), du_edit_dest_, daily_dest_);
        fy += 58.0f;
        float dxp = fx;
        for (const char* opt : {"Aramaya", "Kitchen"}) {
            std::string lbl = i18n::display_destination(lang, opt);
            float bw = std::max(68.0f, measure_text_w(lbl, fmt_small_bold_) + 26.0f);
            std::string opt_s(opt);
            draw_button(D2D1::RectF(dxp, fy, dxp + bw, fy + 28.0f), lbl, p.pill_bg, p.text_primary, p.card_stroke, true, 14.0f,
                        [this, opt_s]{ daily_dest_ = opt_s; set_daily_edit_text(du_edit_dest_, daily_dest_); invalidate(); });
            dxp += bw + 6.0f;
        }
        fy += 36.0f;
    } else if (du_edit_dest_) {
        ShowWindow(du_edit_dest_, SW_HIDE);
    }

    // Note label + 5 wrapped quick-pick presets + input box
    draw_text(i18n::daily_label_note(lang), D2D1::RectF(fx, fy, fx + inner_w, fy + 18.0f), fmt_small_bold_, p.text_secondary);
    fy += 22.0f;
    {
        float px = fx;
        for (const char* pr : presets) {
            std::string ps_lbl(pr);
            float pw = std::min(inner_w, std::max(64.0f, measure_text_w(ps_lbl, fmt_small_bold_) + 26.0f));
            if (px > fx && px + pw > fx + inner_w) { px = fx; fy += 32.0f; }
            draw_button(D2D1::RectF(px, fy, px + pw, fy + 26.0f), ps_lbl, p.pill_bg, p.text_primary, p.card_stroke, true, 13.0f,
                        [this, ps_lbl]{ daily_note_ = ps_lbl; set_daily_edit_text(du_edit_note_, daily_note_); invalidate(); });
            px += pw + 6.0f;
        }
        fy += 32.0f;
    }
    {
        D2D1_RECT_F nbox = D2D1::RectF(fx, fy, fx + inner_w, fy + 32.0f);
        fill_rrect(nbox, 8.0f, p.input_bg);
        stroke_rrect(nbox, 8.0f, p.card_stroke, 1.0f);
        place_daily_edit(du_edit_note_, nbox, daily_note_, clip_top, clip_bot);
        fy += 40.0f;
    }

    // Batch Queue ("Items ready to save:")
    if (!daily_queue_.empty()) {
        draw_text(i18n::daily_queue_title(lang), D2D1::RectF(fx, fy, fx + inner_w, fy + 20.0f), fmt_small_bold_, p.accent_gold);
        fy += 24.0f;
        for (size_t i = 0; i < daily_queue_.size(); ++i) {
            const auto& it = daily_queue_[i];
            std::string sign = it.is_add ? "+" : "−";
            std::string qty;
            if (it.weight_kg) qty += fmt::format_kg_unit(*it.weight_kg);
            if (it.bags) { if (!qty.empty()) qty += ", "; qty += i18n::bags_fmt(lang, fmt::format_bags(*it.bags)); }
            if (qty.empty()) qty = i18n::label_not_counted(lang);
            RgbColor qcol = it.is_add ? p.accent_green : p.accent_crimson;
            fill_rrect(D2D1::RectF(fx, fy, fx + inner_w, fy + 32.0f), 8.0f, qcol, 0.10f);
            draw_text(sign + " " + i18n::commodity_label(lang, it.commodity) + " · " + qty,
                      D2D1::RectF(fx + 10, fy, fx + inner_w - 42, fy + 32.0f), fmt_small_bold_, p.text_primary);
            // Match Rust: crimson-tinted X button (0.15 idle, 0.28 hover, crimson text)
            D2D1_RECT_F xr = D2D1::RectF(fx + inner_w - 34, fy + 3, fx + inner_w - 4, fy + 29);
            bool xhov = (mouse_x_ >= xr.left && mouse_x_ <= xr.right && mouse_y_ >= xr.top && mouse_y_ <= xr.bottom);
            fill_rrect(xr, 13.0f, p.accent_crimson, xhov ? 0.28f : 0.15f);
            draw_text("×", xr, fmt_small_bold_, p.accent_crimson, DWRITE_TEXT_ALIGNMENT_CENTER);
            hits_.push_back({xr, [this, i]{ if (i < daily_queue_.size()) daily_queue_.erase(daily_queue_.begin() + i); invalidate(); }});
            fy += 36.0f;
        }
        fy += 8.0f;
    }

    // Bottom 2 equal buttons: + Add Another | Save Update
    float btop = std::max(fy + 8.0f, y + ecard_h - 54.0f);
    draw_button(D2D1::RectF(fx, btop, fx + half_w, btop + 40.0f), i18n::daily_btn_add_another(lang),
                p.pill_bg, p.text_primary, p.card_stroke, true, 12.0f, [this]{
                    DailyUpdateItem item;
                    std::string err;
                    if (parse_daily_draft(item, err)) {
                        daily_queue_.push_back(item);
                        clear_daily_draft();
                        show_toast(i18n::daily_toast_queued(prefs_.lang));
                        invalidate();
                    } else {
                        show_toast(err, true);
                    }
                }, fmt_bold_);
    draw_button(D2D1::RectF(fx + half_w + cgap, btop, fx + inner_w, btop + 40.0f), i18n::daily_btn_save(lang),
                p.accent_primary, p.accent_primary_text, p.accent_primary, false, 12.0f, [this]{
                    std::vector<DailyUpdateItem> to_save = daily_queue_;
                    bool draft_any = !fmt::trim_copy(daily_kg_).empty() || !fmt::trim_copy(daily_bags_).empty() ||
                                     !fmt::trim_copy(daily_variety_).empty() || !fmt::trim_copy(daily_dest_).empty() ||
                                     !fmt::trim_copy(daily_note_).empty();
                    if (draft_any || to_save.empty()) {
                        DailyUpdateItem item;
                        std::string err;
                        if (!parse_daily_draft(item, err)) { show_toast(err, true); return; }
                        to_save.push_back(item);
                    }
                    auto warns = db_.check_daily_updates_shortfall(to_save);
                    if (!warns.empty()) {
                        std::string joined = "• " + warns[0];
                        for (size_t i = 1; i < warns.size(); ++i) joined += "\n• " + warns[i];
                        if (!ui::show_confirm_box(hwnd_, i18n::daily_warn_short_title(prefs_.lang),
                                                  i18n::daily_warn_short_msg(prefs_.lang, joined))) {
                            return;
                        }
                    }
                    commit_daily_items(fmt::trim_copy(daily_date_), to_save);
                }, fmt_bold_);

    float act_end = draw_activity(ax, two_col ? y : (y + ecard_h + 14.0f), aw);
    return (two_col ? std::max(y + ecard_h, act_end) : act_end) + 14.0f;
}

float PaddyStoreD2DApp::draw_stock_section(float x, float y, float w, const Palette& p, Commodity comm) {
    Lang lang = prefs_.lang;
    bool is_ed = firebase_.is_editor();
    bool wide = (w >= 860.0f);
    float gap = 14.0f;
    float left_w = wide ? std::max(440.0f, (w - gap) * 0.56f) : w;
    float right_w = wide ? (w - gap - left_w) : w;
    float rx = wide ? (x + left_w + gap) : x;

    auto collect_donors = [&]() {
        std::vector<std::string> out;
        for (const auto& it : full_history_) {
            if (!it.is_milling && it.ledger.donor_name && !fmt::trim_copy(*it.ledger.donor_name).empty()) {
                std::string dn = fmt::trim_copy(*it.ledger.donor_name);
                if (std::find(out.begin(), out.end(), dn) == out.end()) out.push_back(dn);
                if (out.size() >= 8) break;
            }
        }
        return out;
    };

    auto draw_chip_group = [&](float gx, float gy, float gw, const std::string& title, const std::vector<std::string>& items, std::function<void(const std::string&)> on_pick) -> float {
        if (items.empty()) return gy;
        draw_text(title, D2D1::RectF(gx, gy, gx + gw, gy + 20.0f), fmt_small_bold_, p.text_secondary);
        gy += 24.0f;
        float cx = gx;
        for (const auto& item : items) {
            float cw = std::min(gw, std::max(58.0f, measure_text_w(item, fmt_small_bold_) + 26.0f));
            if (cx > gx && cx + cw > gx + gw) {
                cx = gx;
                gy += 32.0f;
            }
            draw_button(D2D1::RectF(cx, gy, cx + cw, gy + 26.0f), item, p.pill_bg, p.text_primary, p.card_stroke, true, 13.0f,
                        [on_pick, item]{ on_pick(item); });
            cx += cw + 6.0f;
        }
        return gy + 36.0f;
    };

    // Available stock banner (right col on wide screens, top on narrow)
    std::string bal_str = (comm == Commodity::Paddy) ? i18n::stock_kg_bags_fmt(lang, fmt::format_kg(balances_.paddy_kg), fmt::format_bags(balances_.paddy_bags)) :
                          (comm == Commodity::Rice)  ? fmt::format_kg_unit(balances_.rice_kg) :
                          (comm == Commodity::Broken)? fmt::format_kg_unit(balances_.broken_kg) :
                                                       i18n::bags_fmt(lang, fmt::format_bags(balances_.husk_bags));
    auto draw_side_panel = [&](float sx, float sy, float sw) -> float {
        fill_rrect(D2D1::RectF(sx, sy, sx + sw, sy + 84.0f), 14.0f, p.card_bg);
        stroke_rrect(D2D1::RectF(sx, sy, sx + sw, sy + 84.0f), 14.0f, p.accent_gold, 1.2f);
        draw_text(i18n::commodity_label(lang, comm), D2D1::RectF(sx + 16, sy + 10, sx + sw - 160, sy + 30), fmt_small_, p.text_secondary);
        draw_text(bal_str, D2D1::RectF(sx + 16, sy + 32, sx + sw - 160, sy + 68), fmt_kpi_, p.accent_gold);
        if (is_ed) {
            std::string cb = i18n::correct_stock_btn(lang);
            float cbw = std::max(108.0f, measure_text_w(cb, fmt_small_bold_) + 24.0f);
            draw_button(D2D1::RectF(sx + sw - cbw - 14, sy + 24, sx + sw - 14, sy + 58), cb, p.pill_bg, p.text_primary, p.card_stroke, true, 10.0f,
                        [this, comm]{ open_correct_dialog(comm); });
        }
        sy += 96.0f;

        // Filtered recent entries for this commodity
        std::vector<LedgerEntry> recent;
        for (const auto& it : full_history_) {
            if (!it.is_milling && it.ledger.commodity == comm) {
                recent.push_back(it.ledger);
                if (recent.size() >= 8) break;
            }
        }
        float rh = 46.0f + std::max<size_t>(1, recent.size()) * 34.0f;
        fill_rrect(D2D1::RectF(sx, sy, sx + sw, sy + rh), 14.0f, p.card_bg);
        stroke_rrect(D2D1::RectF(sx, sy, sx + sw, sy + rh), 14.0f, p.card_stroke, 1.0f);
        draw_text(lang == Lang::Si ? "මෑත සටහන්" : "Recent Entries", D2D1::RectF(sx + 16, sy + 10, sx + sw - 16, sy + 34), fmt_bold_, p.text_primary);
        float ry = sy + 40.0f;
        if (recent.empty()) {
            draw_text(i18n::dash_history_empty(lang), D2D1::RectF(sx + 16, ry, sx + sw - 16, ry + 28), fmt_small_, p.text_muted);
        } else {
            for (const auto& e : recent) {
                fill_rrect(D2D1::RectF(sx + 12, ry, sx + sw - 12, ry + 28.0f), 6.0f, p.card_alt_bg);
                std::string desc = i18n::kind_label(lang, e.kind);
                if (e.destination) desc += " → " + translator_->display(lang, *e.destination);
                else if (e.variety) desc += " · " + *e.variety;
                std::string amt = e.delta_kg ? fmt::format_signed_kg_unit(*e.delta_kg) : (e.delta_bags ? fmt::format_signed_bags(*e.delta_bags) + " bags" : "—");
                draw_text(e.date.value_or("—"), D2D1::RectF(sx + 18, ry, sx + 94, ry + 28), fmt_small_, p.text_muted);
                draw_text(desc, D2D1::RectF(sx + 98, ry, sx + sw - 118, ry + 28), fmt_small_, p.text_primary);
                draw_text(amt, D2D1::RectF(sx + sw - 114, ry, sx + sw - 18, ry + 28), fmt_small_bold_,
                          (e.delta_kg.value_or(0.0) >= 0 && e.delta_bags.value_or(0) >= 0) ? p.accent_green : p.accent_orange, DWRITE_TEXT_ALIGNMENT_TRAILING);
                ry += 34.0f;
            }
        }
        return sy + rh;
    };

    float form_y = y;
    float side_y = y;
    if (!wide) {
        form_y = draw_side_panel(x, y, w) + 14.0f;
    }

    // Left Form Card with mode toggle, description, visible Quick-Pick Tags/Chips & primary button
    float fx = x + 16.0f;
    float fw = left_w - 32.0f;
    float fy = form_y + 16.0f;

    // Reserve card background (estimate then draw after measuring? Use clean two-pass layout height!)
    float est_card_h = 260.0f;
    if (comm == Commodity::Rice) est_card_h = 290.0f;
    fill_rrect(D2D1::RectF(x, form_y, x + left_w, form_y + est_card_h), 14.0f, p.card_bg);
    stroke_rrect(D2D1::RectF(x, form_y, x + left_w, form_y + est_card_h), 14.0f, p.card_stroke, 1.0f);

    if (comm == Commodity::Paddy) {
        draw_text(lang == Lang::Si ? "ගබඩාවට ගෙන ආ වී (ප්‍රභේදය, ප්‍රමාණය, දායකයා) සටහන් කරන්න."
                                   : "Record paddy brought into the store (variety, quantity, optional donor details).",
                  D2D1::RectF(fx, fy, fx + fw, fy + 34), fmt_small_, p.text_secondary,
                  DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_PARAGRAPH_ALIGNMENT_NEAR, true);
        fy += 40.0f;
        auto vars = paddy_varieties_list_.empty() ? std::vector<std::string>{"Samba", "Nadu", "Keeri Samba"} : paddy_varieties_list_;
        fy = draw_chip_group(fx, fy, fw, lang == Lang::Si ? "වී ප්‍රභේද (ඉක්මන් තේරීම්):" : "Paddy Varieties (tap to add):", vars,
                             [this](const std::string& v){ open_paddy_in_dialog(v, ""); });
        if (is_ed) {
            float mw = std::max(104.0f, measure_text_w(i18n::manage_list_btn(lang), fmt_small_bold_) + 24.0f);
            draw_button(D2D1::RectF(fx, fy - 4.0f, fx + mw, fy + 22.0f), i18n::manage_list_btn(lang),
                        p.card_alt_bg, p.accent_gold, p.card_stroke, true, 13.0f,
                        [this]{ open_manage_dropdown_dialog(0); });
            fy += 28.0f;
        }
        auto donors = collect_donors();
        if (!donors.empty()) {
            fy = draw_chip_group(fx, fy, fw, lang == Lang::Si ? "දායකයන් (ඉක්මන් තේරීම්):" : "Quick Donor Suggestions:", donors,
                                 [this](const std::string& d){ open_paddy_in_dialog("", d); });
        }
        draw_button(D2D1::RectF(fx, std::max(fy + 6.0f, form_y + est_card_h - 56.0f), fx + fw, std::max(fy + 46.0f, form_y + est_card_h - 16.0f)),
                    i18n::dash_add_paddy(lang), p.accent_primary, p.accent_primary_text, p.accent_primary, false, 12.0f,
                    [this]{ open_paddy_in_dialog(); }, fmt_bold_);
    } else if (comm == Commodity::Rice) {
        float tg = 8.0f, tw = (fw - tg) * 0.5f;
        bool in_sel = (rice_mode_ == 0);
        draw_button(D2D1::RectF(fx, fy, fx + tw, fy + 36.0f), i18n::rice_mode_offering(lang),
                    in_sel ? p.accent_gold : p.pill_bg, in_sel ? p.sidebar_active_fg : p.text_primary,
                    in_sel ? p.accent_gold : p.card_stroke, !in_sel, 10.0f,
                    [this]{ rice_mode_ = 0; invalidate(); }, fmt_bold_);
        draw_button(D2D1::RectF(fx + tw + tg, fy, fx + fw, fy + 36.0f), lang == Lang::Si ? "සහල් නිකුත්" : "Rice Out (Issue)",
                    !in_sel ? p.accent_gold : p.pill_bg, !in_sel ? p.sidebar_active_fg : p.text_primary,
                    !in_sel ? p.accent_gold : p.card_stroke, in_sel, 10.0f,
                    [this]{ rice_mode_ = 1; invalidate(); }, fmt_bold_);
        fy += 46.0f;

        if (rice_mode_ == 0) {
            draw_text(lang == Lang::Si ? "පූජා / දාන වශයෙන් ලැබුණු සහල් සටහන් කරන්න."
                                       : "Record rice received as offerings. Tap a variety or weight below to open pre-filled.",
                      D2D1::RectF(fx, fy, fx + fw, fy + 34), fmt_small_, p.text_secondary,
                      DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_PARAGRAPH_ALIGNMENT_NEAR, true);
            fy += 40.0f;
            auto vars = rice_varieties_list_.empty() ? std::vector<std::string>{"Samba", "Nadu", "Keeri Samba", "Raw White", "Red Raw"} : rice_varieties_list_;
            fy = draw_chip_group(fx, fy, fw, lang == Lang::Si ? "සහල් ප්‍රභේද:" : "Rice Varieties:", vars,
                                 [this](const std::string& v){ open_rice_in_dialog(v, ""); });
            if (is_ed) {
                float mw = std::max(104.0f, measure_text_w(i18n::manage_list_btn(lang), fmt_small_bold_) + 24.0f);
                draw_button(D2D1::RectF(fx, fy - 4.0f, fx + mw, fy + 22.0f), i18n::manage_list_btn(lang),
                            p.card_alt_bg, p.accent_gold, p.card_stroke, true, 13.0f,
                            [this]{ open_manage_dropdown_dialog(1); });
                fy += 28.0f;
            }
            fy = draw_chip_group(fx, fy, fw, lang == Lang::Si ? "ඉක්මන් බර:" : "Quick Weights:", {"50 kg", "100 kg", "250 kg", "500 kg"},
                                 [this](const std::string& wv){ open_rice_in_dialog("", wv.substr(0, wv.size() - 3)); });
            draw_button(D2D1::RectF(fx, std::max(fy + 6.0f, form_y + est_card_h - 56.0f), fx + fw, std::max(fy + 46.0f, form_y + est_card_h - 16.0f)),
                        lang == Lang::Si ? "+ සහල් ලැබීම් සටහන් කරන්න" : "+ Save Rice In (Offering)",
                        p.accent_primary, p.accent_primary_text, p.accent_primary, false, 12.0f,
                        [this]{ open_rice_in_dialog(); }, fmt_bold_);
        } else {
            draw_text(lang == Lang::Si ? "ආරාමයට හෝ මුළුතැන්ගෙයට නිකුත් කළ සහල් සටහන් කරන්න."
                                       : "Send rice to Aramaya or Kitchen. Tap a destination or weight below to open pre-filled.",
                      D2D1::RectF(fx, fy, fx + fw, fy + 34), fmt_small_, p.text_secondary,
                      DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_PARAGRAPH_ALIGNMENT_NEAR, true);
            fy += 40.0f;
            std::string lbl_ara = i18n::display_destination(lang, rice_destinations_list_.empty() ? "Aramaya" : rice_destinations_list_[0]);
            std::vector<std::string> dchips;
            for (const auto& d : rice_destinations_list_) dchips.push_back(i18n::display_destination(lang, d));
            if (dchips.empty()) dchips = {i18n::display_destination(lang, "Aramaya"), i18n::display_destination(lang, "Kitchen")};
            fy = draw_chip_group(fx, fy, fw, lang == Lang::Si ? "යවන ස්ථානය:" : "Destination:", dchips,
                                 [this](const std::string& d){ open_rice_out_dialog(i18n::canonical_destination(d), ""); });
            if (is_ed) {
                float mw = std::max(104.0f, measure_text_w(i18n::manage_list_btn(lang), fmt_small_bold_) + 24.0f);
                draw_button(D2D1::RectF(fx, fy - 4.0f, fx + mw, fy + 22.0f), i18n::manage_list_btn(lang),
                            p.card_alt_bg, p.accent_gold, p.card_stroke, true, 13.0f,
                            [this]{ open_manage_dropdown_dialog(2); });
                fy += 28.0f;
            }
            fy = draw_chip_group(fx, fy, fw, lang == Lang::Si ? "ඉක්මන් බර:" : "Quick Weights:", {"50 kg", "100 kg", "250 kg", "500 kg"},
                                 [this](const std::string& wv){ open_rice_out_dialog("Aramaya", wv.substr(0, wv.size() - 3)); });
            draw_button(D2D1::RectF(fx, std::max(fy + 6.0f, form_y + est_card_h - 56.0f), fx + fw, std::max(fy + 46.0f, form_y + est_card_h - 16.0f)),
                        lang == Lang::Si ? "− සහල් නිකුත් සටහන් කරන්න" : "− Record Rice Out",
                        p.accent_primary, p.accent_primary_text, p.accent_primary, false, 12.0f,
                        [this]{ open_rice_out_dialog(); }, fmt_bold_);
        }
    } else if (comm == Commodity::Broken) {
        draw_text(lang == Lang::Si ? "කෙටීමෙන් ලැබුණු සහල් කුඩු / නිකුත් කිරීම් සටහන් කරන්න."
                                   : "Record rice dust / broken rice sent out (destination, date, weight).",
                  D2D1::RectF(fx, fy, fx + fw, fy + 34), fmt_small_, p.text_secondary,
                  DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_PARAGRAPH_ALIGNMENT_NEAR, true);
        fy += 40.0f;
        auto dests = db_.get_distinct_destinations();
        if (dests.empty()) dests = {"Sold", "Animal feed", "Given away"};
        fy = draw_chip_group(fx, fy, fw, lang == Lang::Si ? "ඉක්මන් තේරීම්:" : "Quick Suggestions:", dests,
                             [this](const std::string& d){ open_broken_out_dialog(d); });
        draw_button(D2D1::RectF(fx, std::max(fy + 6.0f, form_y + est_card_h - 56.0f), fx + fw, std::max(fy + 46.0f, form_y + est_card_h - 16.0f)),
                    lang == Lang::Si ? "− සහල් කුඩු නිකුත් කරන්න" : "− Record Rice Dust Out",
                    p.accent_primary, p.accent_primary_text, p.accent_primary, false, 12.0f,
                    [this]{ open_broken_out_dialog(); }, fmt_bold_);
    } else {
        draw_text(lang == Lang::Si ? "කෙටීමෙන් ලැබුණු දහයියා / නිකුත් කිරීම් සටහන් කරන්න."
                                   : "Record husk produced and husk bags sent out (destination, date, bags).",
                  D2D1::RectF(fx, fy, fx + fw, fy + 34), fmt_small_, p.text_secondary,
                  DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_PARAGRAPH_ALIGNMENT_NEAR, true);
        fy += 40.0f;
        auto dests = db_.get_distinct_destinations();
        if (dests.empty()) dests = {"Given away", "Sold", "Compost"};
        fy = draw_chip_group(fx, fy, fw, lang == Lang::Si ? "ඉක්මන් තේරීම්:" : "Quick Suggestions:", dests,
                             [this](const std::string& d){ open_husk_out_dialog(d); });
        draw_button(D2D1::RectF(fx, std::max(fy + 6.0f, form_y + est_card_h - 56.0f), fx + fw, std::max(fy + 46.0f, form_y + est_card_h - 16.0f)),
                    lang == Lang::Si ? "− දහයියා නිකුත් කරන්න" : "− Record Husk Out",
                    p.accent_primary, p.accent_primary_text, p.accent_primary, false, 12.0f,
                    [this]{ open_husk_out_dialog(); }, fmt_bold_);
    }

    float end_left = form_y + est_card_h;
    float end_right = wide ? draw_side_panel(rx, side_y, right_w) : end_left;
    return std::max(end_left, end_right) + 14.0f;
}

float PaddyStoreD2DApp::draw_milling(float x, float y, float w, const Palette& p) {
    Lang lang = prefs_.lang;
    draw_text(lang == Lang::Si ? "කෙටීමට ගත් වී සහ ඉන් ලැබුණු සහල්, සහල් කුඩු, දහයියා සහ kWh මීටර කියවීම් සටහන් කරන්න."
                               : "Record paddy taken for milling and outcomes (rice, dust, husk, kWh meter). Save first and edit outcomes later.",
              D2D1::RectF(x, y, x + w, y + 28), fmt_small_, p.text_secondary,
              DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_PARAGRAPH_ALIGNMENT_NEAR, true);
    y += 32.0f;

    // Quick-pick paddy variety chips right above New Milling button
    auto vars = paddy_varieties_list_.empty() ? std::vector<std::string>{"Samba", "Nadu", "Keeri Samba"} : paddy_varieties_list_;
    draw_button(D2D1::RectF(x, y, x + 210, y + 38), i18n::dash_new_milling(lang), p.accent_primary, p.accent_primary_text, p.accent_primary, false, 12.0f,
                [this]{ open_milling_dialog(); }, fmt_bold_);
    float cx = x + 222.0f;
    for (const auto& v : vars) {
        float cw = std::max(60.0f, measure_text_w(v, fmt_small_bold_) + 24.0f);
        if (cx + cw > x + w) break;
        draw_button(D2D1::RectF(cx, y + 6, cx + cw, y + 32), v, p.pill_bg, p.text_primary, p.card_stroke, true, 13.0f,
                    [this, v]{ open_milling_dialog(nullptr, v); });
        cx += cw + 6.0f;
    }
    if (firebase_.is_editor()) {
        float mw = std::max(104.0f, measure_text_w(i18n::manage_list_btn(lang), fmt_small_bold_) + 24.0f);
        if (cx + mw <= x + w) {
            draw_button(D2D1::RectF(cx, y + 6, cx + mw, y + 32), i18n::manage_list_btn(lang),
                        p.card_alt_bg, p.accent_gold, p.card_stroke, true, 13.0f,
                        [this]{ open_manage_dropdown_dialog(0); });
        }
    }
    y += 50.0f;

    for (const auto& m : millings_) {
        fill_rrect(D2D1::RectF(x, y, x + w, y + 58), 10.0f, p.card_bg);
        stroke_rrect(D2D1::RectF(x, y, x + w, y + 58), 10.0f, p.card_stroke, 1.0f);
        std::string line1 = fmt::format_date_range(m.date, m.end_date) + (m.variety ? (" · " + *m.variety) : "") + (m.service_done ? " [Serviced]" : "");
        std::string line2 = "Paddy: " + (m.paddy_kg ? fmt::format_kg_unit(*m.paddy_kg) : "—") +
                            "  →  Rice: " + (m.rice_kg ? fmt::format_kg_unit(*m.rice_kg) : "—") +
                            " · Dust: " + (m.broken_kg ? fmt::format_kg_unit(*m.broken_kg) : "—") +
                            " · Husk: " + (m.husk_bags ? std::to_string(*m.husk_bags) + " bags" : "—");
        if (auto u = m.units_used()) line2 += " · " + fmt::format_kwh(*u);
        draw_text(line1, D2D1::RectF(x + 14, y + 6, x + w - 160, y + 28), fmt_bold_, p.text_primary);
        draw_text(line2, D2D1::RectF(x + 14, y + 28, x + w - 160, y + 50), fmt_small_, p.text_secondary);
        draw_button(D2D1::RectF(x + w - 144, y + 15, x + w - 80, y + 43), i18n::notices_btn_edit(lang), p.pill_bg, p.text_primary, p.card_stroke, true, 14.0f, [this, m]{ open_milling_dialog(&m); });
        {
            std::string dl = i18n::delete_btn(lang);
            D2D1_RECT_F dr = D2D1::RectF(x + w - 72, y + 15, x + w - 12, y + 43);
            bool dhov = (mouse_x_ >= dr.left && mouse_x_ <= dr.right && mouse_y_ >= dr.top && mouse_y_ <= dr.bottom);
            fill_rrect(dr, 14.0f, p.accent_crimson, dhov ? 0.24f : 0.14f);
            draw_text(dl, dr, fmt_small_bold_, p.accent_crimson, DWRITE_TEXT_ALIGNMENT_CENTER);
            hits_.push_back({dr, [this, id = m.id]{
                if (ui::show_confirm_box(hwnd_, i18n::delete_btn(prefs_.lang), prefs_.lang == Lang::Si ? "මෙම කෙටීමේ සැසිය මකන්නද?" : "Delete this milling session?")) {
                    std::string e; if (db_.delete_milling(id, e)) after_mutation(i18n::toast_deleted(prefs_.lang)); else show_toast(e, true);
                }
            }});
        }
        y += 66.0f;
    }
    return y;
}

std::tuple<std::string, std::string, std::string, RgbColor, std::string> PaddyStoreD2DApp::format_history_display(const HistoryItem& item, const Palette& p) {
    Lang lang = prefs_.lang;
    std::string nc = i18n::label_not_counted(lang);
    auto fk_opt = [&](const std::optional<double>& v) { return v ? fmt::format_kg_unit(*v) : nc; };
    auto fb_opt = [&](const std::optional<int64_t>& v) { return v ? i18n::bags_fmt(lang, fmt::format_bags(*v)) : nc; };

    if (item.is_milling) {
        const auto& m = item.milling;
        std::string range = fmt::format_date_range(m.date, m.end_date);
        std::string var_s = (m.variety && !m.variety->empty()) ? (" (" + translator_->display(lang, *m.variety) + ")") : "";
        std::string title = (lang == Lang::Si)
            ? ("වී " + fk_opt(m.paddy_kg) + " කෙටුවා" + var_s)
            : ("Milled " + fk_opt(m.paddy_kg) + " paddy" + var_s);
        std::string sub = (lang == Lang::Si)
            ? ("සහල් " + fk_opt(m.rice_kg) + " · කුඩු " + fk_opt(m.broken_kg) + " · දහයියා " + fb_opt(m.husk_bags))
            : ("Rice " + fk_opt(m.rice_kg) + " · Dust " + fk_opt(m.broken_kg) + " · Husk " + fb_opt(m.husk_bags));
        if (auto u = m.units_used()) sub += " · " + fmt::format_kwh(*u);
        std::string amt = fk_opt(m.paddy_kg) + " → " + fk_opt(m.rice_kg);
        return {title, sub, amt, p.accent_gold, range};
    }
    const auto& e = item.ledger;
    std::string d_str = e.date.value_or("—");
    std::string dest = e.destination ? translator_->display(lang, i18n::display_destination(lang, *e.destination)) : "—";
    std::string evar = (e.variety && !e.variety->empty()) ? (" (" + translator_->display(lang, *e.variety) + ")") : "";
    std::string title;
    switch (e.kind) {
        case LedgerKind::PaddyIn:
            title = (lang == Lang::Si) ? ("වී " + fk_opt(e.delta_kg) + " ගෙන ආවා" + evar) : ("Brought in " + fk_opt(e.delta_kg) + " paddy" + evar); break;
        case LedgerKind::RiceIn:
            title = (lang == Lang::Si) ? ("දාන සහල් " + fk_opt(e.delta_kg) + " ලැබුණා") : ("Received " + fk_opt(e.delta_kg) + " rice offering"); break;
        case LedgerKind::RiceOut: {
            auto ak = e.delta_kg ? std::optional<double>(std::fabs(*e.delta_kg)) : std::nullopt;
            title = (lang == Lang::Si) ? ("සහල් " + fk_opt(ak) + " " + dest + " වෙත යැව්වා") : ("Sent " + fk_opt(ak) + " rice to " + dest); break;
        }
        case LedgerKind::BrokenOut: {
            auto ak = e.delta_kg ? std::optional<double>(std::fabs(*e.delta_kg)) : std::nullopt;
            title = (lang == Lang::Si) ? ("සහල් කුඩු " + fk_opt(ak) + " " + dest + " වෙත යැව්වා") : ("Sent " + fk_opt(ak) + " rice dust to " + dest); break;
        }
        case LedgerKind::HuskOut: {
            auto ab = e.delta_bags ? std::optional<int64_t>(std::llabs(*e.delta_bags)) : std::nullopt;
            title = (lang == Lang::Si) ? ("දහයියා " + fb_opt(ab) + " " + dest + " වෙත යැව්වා") : ("Sent " + fb_opt(ab) + " husk to " + dest); break;
        }
        default:
            title = std::string(i18n::kind_label(lang, e.kind)) + " (" + i18n::commodity_label(lang, e.commodity) + ")"; break;
    }
    std::string sub;
    if (e.donor_name && !e.donor_name->empty()) sub = *e.donor_name;
    if (e.note && !e.note->empty()) { if (!sub.empty()) sub += " · "; sub += translator_->display(lang, *e.note); }
    std::string qty;
    if (e.commodity == Commodity::Husk) qty = e.delta_bags ? i18n::bags_fmt(lang, fmt::format_signed_bags(*e.delta_bags)) : nc;
    else if (e.commodity == Commodity::Paddy) {
        qty = (e.delta_kg ? fmt::format_signed_kg_unit(*e.delta_kg) : nc) + " / " + (e.delta_bags ? i18n::bags_fmt(lang, fmt::format_signed_bags(*e.delta_bags)) : nc);
    } else qty = e.delta_kg ? fmt::format_signed_kg_unit(*e.delta_kg) : nc;
    RgbColor col = (e.delta_kg.value_or(0.0) > validation::EPSILON || e.delta_bags.value_or(0) > 0) ? p.accent_green
                 : (e.delta_kg.value_or(0.0) < -validation::EPSILON || e.delta_bags.value_or(0) < 0) ? p.accent_orange : p.text_secondary;
    return {title, sub, qty, col, d_str};
}

void PaddyStoreD2DApp::open_history_detail(const HistoryItem& item) {
    if (item.is_milling) {
        if (auto det = db_.get_milling_detail(item.milling.id)) {
            detail_is_milling_ = true;
            detail_milling_ = *det;
            show_detail_modal_ = true;
            invalidate();
        }
    } else {
        if (auto fresh = db_.get_ledger_entry(item.ledger.id)) {
            detail_is_milling_ = false;
            detail_ledger_ = *fresh;
            show_detail_modal_ = true;
            invalidate();
        }
    }
}

void PaddyStoreD2DApp::draw_detail_modal(float win_w, float win_h, const Palette& p) {
    Lang lang = prefs_.lang;
    bool is_ed = firebase_.is_editor();
    std::string nc = i18n::label_not_counted(lang);
    active_hits_ = &detail_hits_;

    set_color({0, 0, 0}, 0.44f);
    rt_->FillRectangle(D2D1::RectF(0, 0, win_w, win_h), brush_);
    detail_hits_.push_back({D2D1::RectF(0, 0, win_w, win_h), [this]{ show_detail_modal_ = false; invalidate(); }});

    std::vector<std::pair<std::string, std::string>> kvs;
    if (detail_is_milling_) {
        const auto& m = detail_milling_.milling;
        kvs.emplace_back(i18n::detail_date(lang), fmt::format_date_range(m.date, m.end_date));
        if (m.variety && !m.variety->empty()) kvs.emplace_back(i18n::field_paddy_variety(lang), translator_->display(lang, *m.variety));
        std::string p_str = (m.paddy_kg ? fmt::format_kg_unit(*m.paddy_kg) : nc) + " (" + (m.paddy_bags ? i18n::bags_fmt(lang, fmt::format_bags(*m.paddy_bags)) : nc) + ")";
        kvs.emplace_back(lang == Lang::Si ? "කෙටීමට ගත් වී" : "Paddy Taken", p_str);
        kvs.emplace_back(lang == Lang::Si ? "ලැබුණු සහල්" : "Rice Produced", m.rice_kg ? fmt::format_kg_unit(*m.rice_kg) : nc);
        kvs.emplace_back(lang == Lang::Si ? "සහල් කුඩු" : "Rice Dust", m.broken_kg ? fmt::format_kg_unit(*m.broken_kg) : nc);
        kvs.emplace_back(lang == Lang::Si ? "දහයියා" : "Husk", m.husk_bags ? i18n::bags_fmt(lang, fmt::format_bags(*m.husk_bags)) : nc);
        if (m.meter_start || m.meter_end) {
            std::string ms = m.meter_start ? fmt::format_kwh(*m.meter_start) : "—";
            std::string me = m.meter_end ? fmt::format_kwh(*m.meter_end) : "—";
            std::string mv = m.units_used() ? (fmt::format_kwh(*m.units_used()) + " (" + ms + " → " + me + ")") : (ms + " → " + me);
            kvs.emplace_back(i18n::summary_meter_units(lang), mv);
        }
        if (m.paddy_kg && m.rice_kg && *m.paddy_kg > 0.0) {
            char buf[32];
            std::snprintf(buf, sizeof(buf), "%.1f%%", (*m.rice_kg / *m.paddy_kg) * 100.0);
            kvs.emplace_back(i18n::detail_recovery(lang), buf);
        }
        kvs.emplace_back(i18n::detail_cycle(lang), fmt::format_kg_unit(detail_milling_.milled_in_cycle_up_to_this_kg));
    } else {
        const auto& e = detail_ledger_;
        kvs.emplace_back(i18n::detail_date(lang), e.date.value_or("—"));
        kvs.emplace_back(i18n::detail_type(lang), i18n::kind_label(lang, e.kind));
        kvs.emplace_back(i18n::detail_commodity(lang), i18n::commodity_label(lang, e.commodity));
        if (e.delta_kg && std::fabs(*e.delta_kg) > validation::EPSILON) kvs.emplace_back(i18n::detail_weight(lang), fmt::format_signed_kg_unit(*e.delta_kg));
        if (e.delta_bags && *e.delta_bags != 0) kvs.emplace_back(i18n::detail_bags_label(lang), i18n::bags_fmt(lang, fmt::format_signed_bags(*e.delta_bags)));
        if (e.variety && !e.variety->empty()) kvs.emplace_back(i18n::field_paddy_variety(lang), translator_->display(lang, *e.variety));
        if (e.destination && !e.destination->empty()) kvs.emplace_back(i18n::field_destination(lang), translator_->display(lang, i18n::display_destination(lang, *e.destination)));
        if (e.donor_name && !e.donor_name->empty()) kvs.emplace_back(lang == Lang::Si ? "දායකයා" : "Donor Name", *e.donor_name);
        if (e.donor_phone && !e.donor_phone->empty()) kvs.emplace_back(lang == Lang::Si ? "දුරකථන" : "Phone", *e.donor_phone);
        if (e.donor_address && !e.donor_address->empty()) kvs.emplace_back(lang == Lang::Si ? "ලිපිනය" : "Address", *e.donor_address);
        if (e.note && !e.note->empty()) kvs.emplace_back(lang == Lang::Si ? "සටහන" : "Note", translator_->display(lang, *e.note));
    }

    float mw = std::min(470.0f, win_w - 40.0f);
    float mh = 122.0f + static_cast<float>(kvs.size()) * 29.0f;
    float mx = (win_w - mw) * 0.5f;
    float my = (win_h - mh) * 0.5f;
    D2D1_RECT_F mr = D2D1::RectF(mx, my, mx + mw, my + mh);
    fill_rrect(mr, 14.0f, p.card_bg);
    stroke_rrect(mr, 14.0f, p.card_stroke, 1.2f);
    detail_hits_.push_back({mr, []{}});

    draw_text(detail_is_milling_ ? i18n::detail_milling_title(lang) : i18n::detail_entry_title(lang),
              D2D1::RectF(mx + 20, my + 16, mx + mw - 20, my + 44), fmt_title_, p.text_primary);
    float ry = my + 52.0f;
    for (const auto& [k, v] : kvs) {
        draw_text(k, D2D1::RectF(mx + 20, ry, mx + mw * 0.48f, ry + 26), fmt_small_, p.text_muted);
        draw_text(v, D2D1::RectF(mx + mw * 0.48f, ry, mx + mw - 20, ry + 26), fmt_bold_, p.text_primary, DWRITE_TEXT_ALIGNMENT_TRAILING);
        ry += 29.0f;
    }

    float by = my + mh - 56.0f;
    float iw = mw - 40.0f;
    if (is_ed && detail_is_milling_) {
        float bw = (iw - 16.0f) / 3.0f;
        draw_button(D2D1::RectF(mx + 20, by, mx + 20 + bw, by + 38), i18n::close_label(lang), p.pill_bg, p.text_primary, p.card_stroke, true, 10.0f,
                    [this]{ show_detail_modal_ = false; invalidate(); });
        draw_button(D2D1::RectF(mx + 28 + bw, by, mx + 28 + 2 * bw, by + 38), i18n::edit_btn(lang), p.accent_gold, p.sidebar_active_fg, p.accent_gold, false, 10.0f,
                    [this]{ MillingRecord copy = detail_milling_.milling; show_detail_modal_ = false; open_milling_dialog(&copy); });
        draw_button(D2D1::RectF(mx + 36 + 2 * bw, by, mx + mw - 20, by + 38), i18n::delete_btn(lang), p.accent_crimson, {255,255,255}, p.accent_crimson, false, 10.0f,
                    [this]{
                        if (ui::show_confirm_box(hwnd_, i18n::delete_btn(prefs_.lang), prefs_.lang == Lang::Si ? "මෙම කෙටීම මකන්නද?" : "Delete this milling session?")) {
                            std::string e; if (db_.delete_milling(detail_milling_.milling.id, e)) { show_detail_modal_ = false; after_mutation(i18n::toast_deleted(prefs_.lang)); }
                        }
                    });
    } else if (is_ed) {
        float bw = (iw - 8.0f) * 0.5f;
        draw_button(D2D1::RectF(mx + 20, by, mx + 20 + bw, by + 38), i18n::close_label(lang), p.pill_bg, p.text_primary, p.card_stroke, true, 10.0f,
                    [this]{ show_detail_modal_ = false; invalidate(); });
        draw_button(D2D1::RectF(mx + 28 + bw, by, mx + mw - 20, by + 38), i18n::delete_btn(lang), p.accent_crimson, {255,255,255}, p.accent_crimson, false, 10.0f,
                    [this]{
                        if (ui::show_confirm_box(hwnd_, i18n::delete_btn(prefs_.lang), prefs_.lang == Lang::Si ? "මෙම සටහන මකන්නද?" : "Delete this entry?")) {
                            std::string e; if (db_.delete_ledger_entry(detail_ledger_.id, e)) { show_detail_modal_ = false; after_mutation(i18n::toast_deleted(prefs_.lang)); }
                        }
                    });
    } else {
        draw_button(D2D1::RectF(mx + 20, by, mx + mw - 20, by + 38), i18n::close_label(lang), p.pill_bg, p.text_primary, p.card_stroke, true, 10.0f,
                    [this]{ show_detail_modal_ = false; invalidate(); });
    }
    active_hits_ = &hits_;
}

void PaddyStoreD2DApp::open_manage_dropdown_dialog(int target) {
    Lang lang = prefs_.lang;
    auto& list = (target == 0) ? paddy_varieties_list_ : ((target == 1) ? rice_varieties_list_ : rice_destinations_list_);
    std::string title = (target == 0) ? i18n::field_paddy_variety(lang) : ((target == 1) ? i18n::label_rice_variety(lang) : i18n::field_destination(lang));
    std::vector<std::string> items = {"(Add New)"};
    for (const auto& s : list) items.push_back(s);
    auto r = ui::show_form_dialog(
        hwnd_, std::string(i18n::manage_list_btn(lang)) + " — " + title,
        {
            {lang == Lang::Si ? "අයිතමය තෝරන්න" : "Select item (or Add New)", "", false, false, {}, items, 0, false},
            {lang == Lang::Si ? "නව නම (මැකීමට හිස්ව තබන්න)" : "New Name (leave blank to hide selected)", ""}
        },
        i18n::btn_save_changes(lang), i18n::cancel_btn(lang));
    if (!r.ok) return;
    int idx = r.combo_indices.empty() ? 0 : r.combo_indices[0];
    std::string new_name = fmt::trim_copy(r.values[1]);
    std::string err;

    auto add_unique = [](std::vector<std::string>& vec, const std::string& val) {
        std::string low = fmt::to_lower_ascii(val);
        for (const auto& x : vec) if (fmt::to_lower_ascii(x) == low) return;
        vec.push_back(val);
    };
    auto remove_ci = [](std::vector<std::string>& vec, const std::string& val) {
        std::string low = fmt::to_lower_ascii(val);
        vec.erase(std::remove_if(vec.begin(), vec.end(), [&](const std::string& x){ return fmt::to_lower_ascii(x) == low; }), vec.end());
    };

    if (idx == 0) {
        if (new_name.empty()) return;
        if (target == 0) { remove_ci(prefs_.hidden_paddy_varieties, new_name); add_unique(prefs_.custom_paddy_varieties, new_name); }
        else if (target == 1) { remove_ci(prefs_.hidden_rice_varieties, new_name); add_unique(prefs_.custom_rice_varieties, new_name); }
        else { auto d = prefs_.rice_destinations.value_or(std::vector<std::string>{"Aramaya", "Kitchen"}); add_unique(d, new_name); prefs_.rice_destinations = d; }
    } else if (idx > 0 && idx - 1 < static_cast<int>(list.size())) {
        std::string old_name = list[idx - 1];
        if (new_name.empty()) {
            if (target == 0) { remove_ci(prefs_.custom_paddy_varieties, old_name); add_unique(prefs_.hidden_paddy_varieties, old_name); }
            else if (target == 1) { remove_ci(prefs_.custom_rice_varieties, old_name); add_unique(prefs_.hidden_rice_varieties, old_name); }
            else { auto d = prefs_.rice_destinations.value_or(std::vector<std::string>{"Aramaya", "Kitchen"}); remove_ci(d, old_name); prefs_.rice_destinations = d; }
        } else {
            if (target == 0) { db_.rename_variety(Commodity::Paddy, old_name, new_name, err); remove_ci(prefs_.custom_paddy_varieties, old_name); add_unique(prefs_.custom_paddy_varieties, new_name); }
            else if (target == 1) { db_.rename_variety(Commodity::Rice, old_name, new_name, err); remove_ci(prefs_.custom_rice_varieties, old_name); add_unique(prefs_.custom_rice_varieties, new_name); }
            else { db_.rename_destination(old_name, new_name, err); auto d = prefs_.rice_destinations.value_or(std::vector<std::string>{"Aramaya", "Kitchen"}); remove_ci(d, old_name); add_unique(d, new_name); prefs_.rice_destinations = d; }
        }
    }
    save_prefs();
    after_mutation(i18n::toast_saved(lang));
}

float PaddyStoreD2DApp::draw_summary(float x, float y, float w, const Palette& p) {
    Lang lang = prefs_.lang;
    // Period tabs + < [Period Label] > stepper card (matches Rust)
    fill_rrect(D2D1::RectF(x, y, x + w, y + 58.0f), 14.0f, p.card_bg);
    stroke_rrect(D2D1::RectF(x, y, x + w, y + 58.0f), 14.0f, p.card_stroke, 1.0f);
    const char* tabs[4] = {i18n::period_today(lang), i18n::period_week(lang), i18n::period_monthly(lang), i18n::period_yearly(lang)};
    float tx = x + 14.0f;
    for (int i = 0; i < 4; ++i) {
        bool sel = (summary_tab_ == i);
        float tw = std::max(88.0f, measure_text_w(tabs[i], fmt_small_bold_) + 26.0f);
        draw_button(D2D1::RectF(tx, y + 12, tx + tw, y + 46), tabs[i], sel ? p.accent_gold : p.pill_bg,
                    sel ? p.sidebar_active_fg : p.text_primary, p.card_stroke, !sel, 10.0f,
                    [this, i]{ summary_tab_ = i; invalidate(); }, fmt_bold_);
        tx += tw + 8.0f;
    }

    auto step_period = [&](int dir) {
        if (summary_tab_ == 0) summary_date_ = fmt::add_days_iso(summary_date_, dir);
        else if (summary_tab_ == 1) summary_date_ = fmt::add_days_iso(summary_date_, dir * 7);
        else if (summary_tab_ == 2) {
            summary_month_ += dir;
            if (summary_month_ < 1) { summary_month_ = 12; summary_year_--; }
            if (summary_month_ > 12) { summary_month_ = 1; summary_year_++; }
        } else summary_year_ += dir;
        invalidate();
    };

    std::string period_label;
    PeriodSummary s;
    if (summary_tab_ == 0) {
        period_label = summary_date_;
        s = db_.get_period_summary(summary_date_, summary_date_);
    } else if (summary_tab_ == 1) {
        auto [ws, we] = fmt::week_bounds_iso(summary_date_);
        period_label = fmt::format_date_range(ws, we);
        s = db_.get_period_summary(ws, we);
    } else if (summary_tab_ == 2) {
        auto [ms, me] = fmt::month_bounds_iso(summary_year_, summary_month_);
        period_label = std::string(fmt::month_full(lang, summary_month_)) + " " + std::to_string(summary_year_);
        s = db_.get_period_summary(ms, me);
    } else {
        auto [ys, ye] = fmt::year_bounds_iso(summary_year_);
        period_label = std::to_string(summary_year_);
        s = db_.get_period_summary(ys, ye);
    }

    float rx = x + w - 14.0f;
    draw_button(D2D1::RectF(rx - 32, y + 14, rx, y + 44), "›", p.pill_bg, p.text_primary, p.card_stroke, true, 10.0f,
                [step_period]{ step_period(1); }, fmt_bold_);
    rx -= 38.0f;
    float lw = std::max(110.0f, measure_text_w(period_label, fmt_bold_) + 18.0f);
    draw_text(period_label, D2D1::RectF(rx - lw, y + 12, rx, y + 46), fmt_bold_, p.text_primary, DWRITE_TEXT_ALIGNMENT_CENTER);
    rx -= lw + 6.0f;
    draw_button(D2D1::RectF(rx - 32, y + 14, rx, y + 44), "‹", p.pill_bg, p.text_primary, p.card_stroke, true, 10.0f,
                [step_period]{ step_period(-1); }, fmt_bold_);

    y += 70.0f;
    std::string nc = i18n::label_not_counted(lang);
    auto fk = [&](const std::optional<double>& v){ return v ? fmt::format_kg_unit(*v) : nc; };
    auto fb = [&](const std::optional<int64_t>& v){ return v ? i18n::bags_fmt(lang, fmt::format_bags(*v)) : nc; };
    std::pair<const char*, std::string> rows[] = {
        {i18n::summary_paddy_in(lang), fk(s.paddy_in_kg) + " (" + fb(s.paddy_in_bags) + ")"},
        {i18n::summary_paddy_milled(lang), fk(s.milling_paddy_kg) + " (" + fb(s.milling_paddy_bags) + ")"},
        {i18n::summary_rice_milled(lang), fk(s.milling_rice_kg)},
        {i18n::summary_rice_offering(lang), fk(s.rice_in_kg)},
        {i18n::summary_rice_out(lang), fk(s.rice_out_kg)},
        {i18n::summary_broken_in(lang), fk(s.milling_broken_kg)},
        {i18n::summary_broken_out(lang), fk(s.broken_out_kg)},
        {i18n::summary_husk_in(lang), fb(s.milling_husk_bags)},
        {i18n::summary_husk_out(lang), fb(s.husk_out_bags)},
        {i18n::summary_meter_units(lang), s.milling_units_used ? fmt::format_kwh(*s.milling_units_used) : nc},
        {i18n::summary_milling_count(lang), std::to_string(s.milling_count)},
        {i18n::summary_service_count(lang), std::to_string(s.service_count)},
    };
    fill_rrect(D2D1::RectF(x, y, x + w, y + 400), 14.0f, p.card_bg);
    stroke_rrect(D2D1::RectF(x, y, x + w, y + 400), 14.0f, p.card_stroke, 1.0f);
    float ry = y + 12.0f;
    for (const auto& [k, v] : rows) {
        draw_text(k, D2D1::RectF(x + 18, ry, x + w * 0.58f, ry + 26), fmt_body_, p.text_secondary);
        draw_text(v, D2D1::RectF(x + w * 0.58f, ry, x + w - 18, ry + 26), fmt_bold_, p.text_primary, DWRITE_TEXT_ALIGNMENT_TRAILING);
        ry += 31.0f;
    }
    return y + 414.0f;
}

float PaddyStoreD2DApp::draw_history(float x, float y, float w, const Palette& p) {
    Lang lang = prefs_.lang;
    float clip_top = HEADER_H;
    RECT rc{}; GetClientRect(hwnd_, &rc);
    float clip_bot = static_cast<float>(rc.bottom - rc.top);

    // Filter chips + Search input card (matches Rust)
    fill_rrect(D2D1::RectF(x, y, x + w, y + 58.0f), 14.0f, p.card_bg);
    stroke_rrect(D2D1::RectF(x, y, x + w, y + 58.0f), 14.0f, p.card_stroke, 1.0f);
    const char* flbls[6] = {
        i18n::filter_all(lang),
        i18n::commodity_label(lang, Commodity::Paddy),
        i18n::commodity_label(lang, Commodity::Rice),
        i18n::commodity_label(lang, Commodity::Broken),
        i18n::commodity_label(lang, Commodity::Husk),
        i18n::section_title(lang, Section::Milling)
    };
    float fx = x + 14.0f;
    for (int i = 0; i < 6; ++i) {
        float fw = std::max(76.0f, measure_text_w(flbls[i], fmt_small_bold_) + 24.0f);
        bool sel = (history_filter_ == i);
        draw_button(D2D1::RectF(fx, y + 12, fx + fw, y + 46), flbls[i],
                    sel ? p.accent_gold : p.pill_bg,
                    sel ? p.sidebar_active_fg : p.text_primary,
                    p.card_stroke, !sel, 10.0f, [this, i]{ history_filter_ = i; scroll_y_ = 0; invalidate(); }, fmt_small_bold_);
        fx += fw + 6.0f;
    }
    float sw = std::min(220.0f, std::max(140.0f, x + w - fx - 20.0f));
    D2D1_RECT_F sbox = D2D1::RectF(x + w - sw - 14, y + 13, x + w - 14, y + 45);
    fill_rrect(sbox, 8.0f, p.input_bg);
    stroke_rrect(sbox, 8.0f, p.card_stroke, 1.0f);
    place_daily_edit(hist_edit_search_, sbox, history_search_, clip_top, clip_bot);
    y += 70.0f;

    std::string q = fmt::to_lower_ascii(fmt::trim_copy(history_search_));
    auto matches_filter = [&](const HistoryItem& it) {
        if (history_filter_ == 0) return true;
        if (history_filter_ == 5) return it.is_milling;
        if (it.is_milling) return false;
        return static_cast<int>(it.ledger.commodity) == (history_filter_ - 1);
    };
    auto matches_q = [&](const HistoryItem& it) {
        if (q.empty()) return true;
        auto has = [&](const std::optional<std::string>& s) { return s && fmt::to_lower_ascii(*s).find(q) != std::string::npos; };
        if (it.is_milling) return has(it.milling.date) || has(it.milling.end_date) || has(it.milling.variety);
        return has(it.ledger.date) || has(it.ledger.variety) || has(it.ledger.destination) || has(it.ledger.donor_name) || has(it.ledger.note);
    };

    int shown = 0;
    for (const auto& it : full_history_) {
        if (!matches_filter(it) || !matches_q(it)) continue;
        ++shown;
        auto [title, sub, amt, col, ds] = format_history_display(it, p);
        float rh = sub.empty() ? 46.0f : 60.0f;
        D2D1_RECT_F rr = D2D1::RectF(x, y, x + w, y + rh);
        bool hov = !show_notices_modal_ && !show_detail_modal_ && (mouse_x_ >= rr.left && mouse_x_ <= rr.right && mouse_y_ >= rr.top && mouse_y_ <= rr.bottom);
        fill_rrect(rr, 10.0f, p.card_bg, hov ? 0.86f : 1.0f);
        stroke_rrect(rr, 10.0f, p.card_stroke, 0.9f);
        float qw = std::clamp(measure_text_w(amt, fmt_small_bold_) + 18.0f, 120.0f, w * 0.42f);
        draw_text(ds, D2D1::RectF(x + 14, y, x + 104, y + rh), fmt_small_, p.text_muted);
        if (sub.empty()) {
            draw_text(title, D2D1::RectF(x + 108, y, x + w - qw - 18, y + rh), fmt_body_, p.text_primary);
        } else {
            draw_text(title, D2D1::RectF(x + 108, y + 6, x + w - qw - 18, y + 30), fmt_body_, p.text_primary);
            draw_text(sub, D2D1::RectF(x + 108, y + 30, x + w - qw - 18, y + 52), fmt_small_, p.text_muted);
        }
        draw_text(amt, D2D1::RectF(x + w - qw - 14, y, x + w - 14, y + rh), fmt_small_bold_, col, DWRITE_TEXT_ALIGNMENT_TRAILING);
        hits_.push_back({rr, [this, it]{ open_history_detail(it); }});
        y += rh + 6.0f;
    }
    if (shown == 0) {
        fill_rrect(D2D1::RectF(x, y, x + w, y + 60), 12.0f, p.card_bg);
        draw_text(i18n::dash_history_empty(lang), D2D1::RectF(x, y, x + w, y + 60), fmt_body_, p.text_muted, DWRITE_TEXT_ALIGNMENT_CENTER);
        y += 72.0f;
    }
    return y;
}

float PaddyStoreD2DApp::draw_report(float x, float y, float w, const Palette& p) {
    Lang lang = prefs_.lang;
    bool wide = (w >= 840.0f);
    float gap = 14.0f;
    float left_w = wide ? (w - gap) * 0.66f : w;
    float right_w = wide ? (w - gap - left_w) : w;
    float rx = wide ? (x + left_w + gap) : x;

    auto draw_actions = [&](float ax, float ay, float aw) -> float {
        fill_rrect(D2D1::RectF(ax, ay, ax + aw, ay + 266.0f), 14.0f, p.card_bg);
        stroke_rrect(D2D1::RectF(ax, ay, ax + aw, ay + 266.0f), 14.0f, p.card_stroke, 1.0f);
        draw_text(i18n::report_current_stock(lang), D2D1::RectF(ax + 16, ay + 14, ax + aw - 16, ay + 38), fmt_bold_, p.text_primary);
        std::pair<const char*, std::string> kvs[4] = {
            {i18n::commodity_label(lang, Commodity::Paddy), i18n::stock_kg_bags_fmt(lang, fmt::format_kg(balances_.paddy_kg), fmt::format_bags(balances_.paddy_bags))},
            {i18n::commodity_label(lang, Commodity::Rice), fmt::format_kg_unit(balances_.rice_kg)},
            {i18n::commodity_label(lang, Commodity::Broken), fmt::format_kg_unit(balances_.broken_kg)},
            {i18n::commodity_label(lang, Commodity::Husk), i18n::bags_fmt(lang, fmt::format_bags(balances_.husk_bags))},
        };
        float ky = ay + 46.0f;
        for (const auto& [k, v] : kvs) {
            draw_text(k, D2D1::RectF(ax + 16, ky, ax + aw * 0.45f, ky + 26), fmt_small_, p.text_muted);
            draw_text(v, D2D1::RectF(ax + aw * 0.45f, ky, ax + aw - 16, ky + 26), fmt_bold_, p.text_primary, DWRITE_TEXT_ALIGNMENT_TRAILING);
            ky += 28.0f;
        }
        draw_button(D2D1::RectF(ax + 16, ay + 166, ax + aw - 16, ay + 206), i18n::report_copy_btn(lang),
                    p.accent_primary, p.accent_primary_text, p.accent_primary, false, 12.0f,
                    [this]{ ui::copy_text_to_clipboard(hwnd_, report_text_); show_toast(i18n::toast_copied(prefs_.lang)); }, fmt_bold_);
        draw_button(D2D1::RectF(ax + 16, ay + 214, ax + aw - 16, ay + 252), i18n::report_save_btn(lang),
                    p.pill_bg, p.text_primary, p.card_stroke, true, 12.0f,
                    [this]{
                        auto path = ui::show_save_file_dialog(hwnd_, L"Text Files (*.txt)\0*.txt\0", L"txt", "paddy-store-report-" + fmt::today_iso() + ".txt");
                        if (!path.empty()) { std::ofstream o(path); o << report_text_; show_toast(i18n::toast_saved(prefs_.lang)); }
                    }, fmt_bold_);
        return ay + 266.0f;
    };

    float py = wide ? y : (draw_actions(x, y, w) + 14.0f);
    float rh = std::max(360.0f, measure_text_h(report_text_, fmt_mono_, left_w - 52.0f) + 52.0f);
    fill_rrect(D2D1::RectF(x, py, x + left_w, py + rh), 14.0f, p.card_bg);
    stroke_rrect(D2D1::RectF(x, py, x + left_w, py + rh), 14.0f, p.card_stroke, 1.0f);
    fill_rrect(D2D1::RectF(x + 14, py + 14, x + left_w - 14, py + rh - 14), 10.0f, p.input_bg);
    stroke_rrect(D2D1::RectF(x + 14, py + 14, x + left_w - 14, py + rh - 14), 10.0f, p.card_stroke, 1.0f);
    draw_text(report_text_, D2D1::RectF(x + 26, py + 24, x + left_w - 26, py + rh - 24), fmt_mono_, p.text_primary,
              DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_PARAGRAPH_ALIGNMENT_NEAR, true);
    float right_end = wide ? draw_actions(rx, y, right_w) : (py + rh);
    return std::max(py + rh, right_end) + 14.0f;
}

float PaddyStoreD2DApp::draw_meter_reading(float x, float y, float w, const Palette& p) {
    Lang lang = prefs_.lang;
    bool is_ed = firebase_.is_editor();
    static const RgbColor kwh_segs[] = {{0xD4,0xA0,0x17},{0x25,0x63,0xEB},{0xEA,0x58,0x0C},{0x16,0xA3,0x4A},{0xDC,0x26,0x26}};
    double total_kwh = 0.0;
    for (const auto& r : kwh_readings_) total_kwh += r.kwh;

    float hcard = is_ed ? 148.0f : 102.0f;
    fill_rrect(D2D1::RectF(x, y, x + w, y + hcard), 14.0f, p.card_bg);
    stroke_rrect(D2D1::RectF(x, y, x + w, y + hcard), 14.0f, p.card_stroke, 1.0f);
    draw_text(i18n::dash_kwh_title(lang), D2D1::RectF(x + 18, y + 12, x + w * 0.6f, y + 36), fmt_bold_, p.text_primary);
    draw_text(fmt::format_kwh(total_kwh), D2D1::RectF(x + w * 0.6f, y + 12, x + w - 18, y + 36), fmt_bold_,
              kwh_readings_.empty() ? p.text_muted : p.accent_blue, DWRITE_TEXT_ALIGNMENT_TRAILING);
    draw_text(i18n::meter_screen_desc(lang), D2D1::RectF(x + 18, y + 38, x + w - 18, y + 60), fmt_small_, p.text_secondary);
    D2D1_RECT_F bar = D2D1::RectF(x + 18, y + 68, x + w - 18, y + 84);
    fill_rrect(bar, 8.0f, p.pill_bg);
    if (total_kwh > 0.0) {
        float sx = bar.left;
        for (size_t i = 0; i < kwh_readings_.size(); ++i) {
            float sw = static_cast<float>((kwh_readings_[i].kwh / total_kwh) * (bar.right - bar.left));
            fill_rrect(D2D1::RectF(sx, bar.top, std::min(bar.right, sx + sw), bar.bottom), 4.0f, kwh_segs[i % 5]);
            sx += sw;
        }
    }
    if (is_ed) {
        draw_button(D2D1::RectF(x + 18, y + 98, x + 230, y + 134), i18n::meter_btn_add(lang), p.accent_gold, p.sidebar_active_fg, p.accent_gold, false, 10.0f,
                    [this]{ open_meter_dialog(); }, fmt_bold_);
        draw_button(D2D1::RectF(x + 240, y + 98, x + 410, y + 134), i18n::meter_btn_open_milling(lang), p.pill_bg, p.text_primary, p.card_stroke, true, 10.0f,
                    [this]{ navigate(Section::Milling); }, fmt_bold_);
    }
    y += hcard + 14.0f;

    if (kwh_readings_.empty()) {
        fill_rrect(D2D1::RectF(x, y, x + w, y + 70), 14.0f, p.card_bg);
        stroke_rrect(D2D1::RectF(x, y, x + w, y + 70), 14.0f, p.card_stroke, 1.0f);
        draw_text(i18n::dash_kwh_empty(lang), D2D1::RectF(x, y, x + w, y + 70), fmt_body_, p.text_muted, DWRITE_TEXT_ALIGNMENT_CENTER);
        return y + 84.0f;
    }

    for (int i = static_cast<int>(kwh_readings_.size()) - 1; i >= 0; --i) {
        const auto& r = kwh_readings_[i];
        RgbColor col = kwh_segs[i % 5];
        std::string extra;
        if (r.meter_start && r.meter_end) extra += fmt::format_kg(*r.meter_start) + " → " + fmt::format_kg(*r.meter_end);
        if (r.rice_kg) { if (!extra.empty()) extra += " · "; extra += (lang == Lang::Si ? "කෙටූ සහල්: " : "Rice milled: ") + fmt::format_kg_unit(*r.rice_kg); }
        if (r.note && !r.note->empty()) { if (!extra.empty()) extra += " · "; extra += translator_->display(lang, *r.note); }

        float ch = extra.empty() ? 52.0f : 68.0f;
        fill_rrect(D2D1::RectF(x, y, x + w, y + ch), 10.0f, col, 0.09f);
        stroke_rrect(D2D1::RectF(x, y, x + w, y + ch), 10.0f, col, 1.1f, 0.45f);
        set_color(col);
        rt_->FillEllipse(D2D1::Ellipse(D2D1::Point2F(x + 20, y + ch * 0.5f), 4.5f, 4.5f), brush_);

        std::string ds = fmt::format_date_range(r.start_date, r.end_date);
        float dsw = measure_text_w(ds, fmt_bold_) + 8.0f;
        draw_text(ds, D2D1::RectF(x + 34, y + 8, x + 34 + dsw, y + 32), fmt_bold_, p.text_primary);
        std::string badge = r.is_from_milling ? i18n::meter_badge_milling(lang) : i18n::meter_badge_manual(lang);
        float bw = measure_text_w(badge, fmt_small_bold_) + 18.0f;
        fill_rrect(D2D1::RectF(x + 40 + dsw, y + 10, x + 40 + dsw + bw, y + 30), 10.0f, r.is_from_milling ? col : p.pill_bg);
        draw_text(badge, D2D1::RectF(x + 40 + dsw, y + 10, x + 40 + dsw + bw, y + 30), fmt_small_bold_, r.is_from_milling ? RgbColor{255,255,255} : p.text_primary, DWRITE_TEXT_ALIGNMENT_CENTER);
        if (!extra.empty()) {
            draw_text(extra, D2D1::RectF(x + 34, y + 34, x + w - 260, y + 58), fmt_small_, p.text_secondary);
        }

        float rx = x + w - 14.0f;
        if (is_ed && !r.is_from_milling && r.standalone_id) {
            std::string sid = *r.standalone_id;
            std::string dl = i18n::delete_btn(lang);
            float dw = std::max(64.0f, measure_text_w(dl, fmt_small_bold_) + 24.0f);
            D2D1_RECT_F dr = D2D1::RectF(rx - dw, y + ch * 0.5f - 14, rx, y + ch * 0.5f + 14);
            bool dhov = (mouse_x_ >= dr.left && mouse_x_ <= dr.right && mouse_y_ >= dr.top && mouse_y_ <= dr.bottom);
            fill_rrect(dr, 14.0f, p.accent_crimson, dhov ? 0.24f : 0.14f);
            draw_text(dl, dr, fmt_small_bold_, p.accent_crimson, DWRITE_TEXT_ALIGNMENT_CENTER);
            hits_.push_back({dr, [this, sid]{
                if (ui::show_confirm_box(hwnd_, i18n::delete_btn(prefs_.lang), prefs_.lang == Lang::Si ? "මෙම මීටර් කියවීම මකන්නද?" : "Delete this meter reading?")) {
                    std::string e;
                    if (db_.delete_meter_reading(sid, e)) {
                        firebase_.delete_meter_reading_async(sid, db_.get_standalone_meter_readings().size());
                        after_mutation(i18n::toast_deleted(prefs_.lang));
                    } else show_toast(e, true);
                }
            }});
            rx -= dw + 6.0f;

            MeterReading copy;
            copy.id = sid;
            copy.start_date = r.start_date.value_or(fmt::today_iso());
            copy.end_date = r.end_date;
            copy.meter_start = r.meter_start;
            copy.meter_end = r.meter_end;
            copy.kwh = r.kwh;
            copy.rice_kg = r.rice_kg;
            copy.note = r.note;
            copy.updated_at = r.updated_at;
            std::string el = i18n::edit_btn(lang);
            float ew = std::max(60.0f, measure_text_w(el, fmt_small_bold_) + 24.0f);
            draw_button(D2D1::RectF(rx - ew, y + ch * 0.5f - 14, rx, y + ch * 0.5f + 14), el, p.pill_bg, p.text_primary, p.card_stroke, true, 14.0f,
                        [this, copy]{ open_meter_dialog(&copy); });
            rx -= ew + 14.0f;
        }
        draw_text(fmt::format_kwh(r.kwh), D2D1::RectF(rx - 130, y, rx, y + ch), fmt_bold_, col, DWRITE_TEXT_ALIGNMENT_TRAILING);
        y += ch + 8.0f;
    }
    return y + 8.0f;
}

float PaddyStoreD2DApp::draw_backup(float x, float y, float w, const Palette& p) {
    Lang lang = prefs_.lang;
    bool is_ed = firebase_.is_editor();
    float gap = 14.0f;
    float cw = (w - gap) * 0.5f;

    // Left: Auto-backup card
    fill_rrect(D2D1::RectF(x, y, x + cw, y + 216.0f), 14.0f, p.card_bg);
    stroke_rrect(D2D1::RectF(x, y, x + cw, y + 216.0f), 14.0f, p.card_stroke, 1.0f);
    draw_text(i18n::backup_auto_title(lang), D2D1::RectF(x + 18, y + 16, x + cw - 18, y + 40), fmt_bold_, p.text_primary);
    draw_text(i18n::backup_auto_desc(lang), D2D1::RectF(x + 18, y + 44, x + cw - 18, y + 92), fmt_small_, p.text_secondary,
              DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_PARAGRAPH_ALIGNMENT_NEAR, true);
    fill_rrect(D2D1::RectF(x + 18, y + 100, x + cw - 18, y + 194), 8.0f, p.input_bg);
    stroke_rrect(D2D1::RectF(x + 18, y + 100, x + cw - 18, y + 194), 8.0f, p.card_stroke, 1.0f);
    draw_text(auto_backup_status_, D2D1::RectF(x + 28, y + 110, x + cw - 28, y + 184), fmt_small_, p.text_muted,
              DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_PARAGRAPH_ALIGNMENT_NEAR, true);

    // Right: Manual Backup card (Restore gated behind is_editor!)
    float rx = x + cw + gap;
    fill_rrect(D2D1::RectF(rx, y, rx + cw, y + 216.0f), 14.0f, p.card_bg);
    stroke_rrect(D2D1::RectF(rx, y, rx + cw, y + 216.0f), 14.0f, p.card_stroke, 1.0f);
    draw_text(i18n::backup_manual_title(lang), D2D1::RectF(rx + 18, y + 16, rx + cw - 18, y + 40), fmt_bold_, p.text_primary);
    draw_text(i18n::backup_manual_desc(lang), D2D1::RectF(rx + 18, y + 44, rx + cw - 18, y + 92), fmt_small_, p.text_secondary,
              DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_PARAGRAPH_ALIGNMENT_NEAR, true);
    draw_button(D2D1::RectF(rx + 18, y + 114, rx + cw - 18, y + 154), i18n::backup_export_btn(lang),
                p.accent_primary, p.accent_primary_text, p.accent_primary, false, 12.0f, [this]{ export_backup_dialog(); }, fmt_bold_);
    if (is_ed) {
        draw_button(D2D1::RectF(rx + 18, y + 162, rx + cw - 18, y + 200), i18n::backup_restore_btn(lang),
                    p.pill_bg, p.text_primary, p.card_stroke, true, 12.0f, [this]{ restore_backup_dialog(); }, fmt_bold_);
    }
    return y + 230.0f;
}

float PaddyStoreD2DApp::draw_settings(float x, float y, float w, const Palette& p) {
    Lang lang = prefs_.lang;
    bool is_ed = firebase_.is_editor();
    float gap = 14.0f;
    float cw = (w - gap) * 0.5f;

    // Row 1: Language | Theme
    fill_rrect(D2D1::RectF(x, y, x + cw, y + 152.0f), 14.0f, p.card_bg);
    stroke_rrect(D2D1::RectF(x, y, x + cw, y + 152.0f), 14.0f, p.card_stroke, 1.0f);
    draw_text(i18n::settings_language_title(lang), D2D1::RectF(x + 18, y + 14, x + cw - 18, y + 38), fmt_bold_, p.text_primary);
    draw_text(i18n::settings_language_desc(lang), D2D1::RectF(x + 18, y + 40, x + cw - 18, y + 84), fmt_small_, p.text_secondary,
              DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_PARAGRAPH_ALIGNMENT_NEAR, true);
    float lw = (cw - 44.0f) * 0.5f;
    draw_button(D2D1::RectF(x + 18, y + 98, x + 18 + lw, y + 134), "English",
                lang == Lang::En ? p.accent_gold : p.pill_bg, lang == Lang::En ? p.sidebar_active_fg : p.text_primary, p.card_stroke, lang != Lang::En, 10.0f,
                [this]{ prefs_.lang = Lang::En; save_prefs(); reload_all(); invalidate(); }, fmt_bold_);
    draw_button(D2D1::RectF(x + 26 + lw, y + 98, x + cw - 18, y + 134), "සිංහල",
                lang == Lang::Si ? p.accent_gold : p.pill_bg, lang == Lang::Si ? p.sidebar_active_fg : p.text_primary, p.card_stroke, lang != Lang::Si, 10.0f,
                [this]{ prefs_.lang = Lang::Si; save_prefs(); reload_all(); invalidate(); }, fmt_bold_);

    float rx = x + cw + gap;
    fill_rrect(D2D1::RectF(rx, y, rx + cw, y + 152.0f), 14.0f, p.card_bg);
    stroke_rrect(D2D1::RectF(rx, y, rx + cw, y + 152.0f), 14.0f, p.card_stroke, 1.0f);
    draw_text(i18n::settings_theme_title(lang), D2D1::RectF(rx + 18, y + 14, rx + cw - 18, y + 38), fmt_bold_, p.text_primary);
    draw_text(i18n::settings_theme_desc(lang), D2D1::RectF(rx + 18, y + 40, rx + cw - 18, y + 84), fmt_small_, p.text_secondary,
              DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_PARAGRAPH_ALIGNMENT_NEAR, true);
    ThemeMode ms[3] = {ThemeMode::Default, ThemeMode::Light, ThemeMode::Amoled};
    float tw = (cw - 52.0f) / 3.0f;
    for (int i = 0; i < 3; ++i) {
        bool act = prefs_.theme == ms[i];
        draw_button(D2D1::RectF(rx + 18 + i * (tw + 8.0f), y + 98, rx + 18 + i * (tw + 8.0f) + tw, y + 134),
                    i18n::theme_short_label(lang, ms[i]),
                    act ? p.accent_gold : p.pill_bg, act ? p.sidebar_active_fg : p.text_primary, p.card_stroke, !act, 10.0f,
                    [this, m = ms[i]]{ prefs_.theme = m; save_prefs(); apply_dwm_titlebar(); invalidate(); }, fmt_bold_);
    }
    y += 166.0f;

    // Row 2: Editor Access card (matches Rust)
    fill_rrect(D2D1::RectF(x, y, x + w, y + 104.0f), 14.0f, p.card_bg);
    stroke_rrect(D2D1::RectF(x, y, x + w, y + 104.0f), 14.0f, p.card_stroke, 1.0f);
    draw_text(i18n::settings_editor_title(lang), D2D1::RectF(x + 18, y + 16, x + w - 250, y + 40), fmt_bold_, p.text_primary);
    std::string ed_desc = is_ed ? i18n::settings_editor_unlocked(lang, firebase_.editor_email()) : i18n::settings_editor_locked(lang);
    draw_text(ed_desc, D2D1::RectF(x + 18, y + 42, x + w - 250, y + 72), fmt_small_, p.text_secondary,
              DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_PARAGRAPH_ALIGNMENT_NEAR, true);
    if (!firebase_.is_configured()) {
        draw_text(i18n::err_firebase_unconfigured(lang), D2D1::RectF(x + 18, y + 72, x + w - 250, y + 96), fmt_small_, p.accent_orange);
    }
    if (is_ed) {
        draw_button(D2D1::RectF(x + w - 238, y + 32, x + w - 18, y + 72), i18n::editor_sign_out_btn(lang),
                    p.pill_bg, p.text_primary, p.card_stroke, true, 12.0f,
                    [this]{ firebase_.sign_out(); show_toast("Signed out."); navigate(Section::Dashboard); }, fmt_bold_);
    } else {
        draw_button(D2D1::RectF(x + w - 238, y + 32, x + w - 18, y + 72), i18n::editor_login_btn(lang),
                    p.accent_primary, p.accent_primary_text, p.accent_primary, false, 12.0f,
                    [this]{ open_login_dialog(); }, fmt_bold_);
    }
    y += 118.0f;

    // Row 3: Reset App Data (editor-only, matching Rust!)
    if (is_ed) {
        fill_rrect(D2D1::RectF(x, y, x + w, y + 96.0f), 14.0f, p.card_bg);
        stroke_rrect(D2D1::RectF(x, y, x + w, y + 96.0f), 14.0f, p.accent_crimson, 1.0f);
        draw_text(i18n::settings_reset_title(lang), D2D1::RectF(x + 18, y + 16, x + w - 250, y + 40), fmt_bold_, p.accent_crimson);
        draw_text(i18n::settings_reset_desc(lang), D2D1::RectF(x + 18, y + 44, x + w - 250, y + 80), fmt_small_, p.text_secondary,
                  DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_PARAGRAPH_ALIGNMENT_NEAR, true);
        draw_button(D2D1::RectF(x + w - 238, y + 28, x + w - 18, y + 68),
                    lang == Lang::Si ? "දත්ත මකන්න" : "Clear All Data",
                    p.accent_crimson, {255,255,255}, p.accent_crimson, false, 12.0f,
                    [this]{ reset_all_data_dialog(); }, fmt_bold_);
        y += 110.0f;
    }
    return y;
}

// ===== Native Win32 Dialog Actions =====

void PaddyStoreD2DApp::open_login_dialog() {
    auto r = ui::show_form_dialog(hwnd_, "Editor Login",
        {{"Email", "", false, false}, {"Password", "", true, false}},
        "Sign In", "Cancel", "", false, "", {}, 0, "Forgot Password?");
    if (r.extra_action && !r.values.empty() && !r.values[0].empty()) {
        firebase_.send_password_reset_async(r.values[0]);
    } else if (r.ok && r.values.size() >= 2) {
        firebase_.sign_in_async(r.values[0], r.values[1]);
    }
}

void PaddyStoreD2DApp::open_correct_dialog(Commodity c) {
    auto r = ui::show_form_dialog(hwnd_, "Correct Stock",
        {{"Counted Weight (kg, optional)", ""}, {"Counted Bags (optional)", ""}, {"Reason / Note", ""}},
        "Apply", "Cancel");
    if (!r.ok) return;
    auto kg = validation::parse_optional_double(r.values[0], 0.0, validation::MAX_KG);
    auto bags = validation::parse_optional_int64(r.values[1], 0, validation::MAX_BAGS);
    auto note = validation::parse_optional_text(r.values[2], 200);
    std::string err;
    if (db_.correct_stock(c, kg, bags, note, err)) after_mutation(i18n::toast_saved(prefs_.lang));
    else show_toast(err, true);
}

void PaddyStoreD2DApp::open_request_rice_dialog(const AramayaRiceNeed* existing) {
    Lang lang = prefs_.lang;
    auto presets = i18n::rn_presets(lang);
    std::vector<std::string> note_chips;
    for (const char* p : presets) note_chips.emplace_back(p);

    std::vector<std::string> var_opts = {"—"};
    for (const auto& v : rice_varieties_list_) var_opts.push_back(v);
    int var_def = 0;
    if (existing && existing->variety && !existing->variety->empty()) {
        auto it = std::find(var_opts.begin(), var_opts.end(), *existing->variety);
        if (it != var_opts.end()) var_def = static_cast<int>(it - var_opts.begin());
        else { var_opts.push_back(*existing->variety); var_def = static_cast<int>(var_opts.size()) - 1; }
    }
    int pri_def = (existing && existing->priority == NoticePriority::Urgent) ? 1 : 0;

    std::vector<ui::FormField> fields = {
        {lang == Lang::Si ? "සහල් ප්‍රමාණය (kg)" : "Rice Quantity (kg)", existing ? fmt::format_plain_kg_input(existing->kg) : "", false, false, {"500 kg", "1000 kg", "3000 kg", "5000 kg"}},
        {i18n::notices_field_priority(lang), "", false, false, {}, {i18n::notices_priority_normal(lang), i18n::notices_priority_urgent(lang)}, pri_def, false},
        {lang == Lang::Si ? "ඉල්ලුම් දිනය (yyyy-MM-dd)" : "Requested Date (yyyy-MM-dd)", existing ? existing->date.value_or("") : fmt::today_iso()},
        {lang == Lang::Si ? "අවශ්‍ය දිනය (විකල්ප)" : "Needed By / Due Date (optional)", existing ? existing->due_date.value_or("") : ""},
        {lang == Lang::Si ? "සහල් ප්‍රභේදය (විකල්ප)" : "Rice Variety (optional)", (existing && existing->variety) ? *existing->variety : "", false, false, {}, var_opts, var_def, true},
        {lang == Lang::Si ? "සටහන (විකල්ප)" : "Note (optional)", existing ? existing->note.value_or("") : "", false, false, note_chips},
    };
    bool edit_ful = existing && (existing->status == AramayaNeedStatus::Fulfilled || existing->fulfilled_kg.value_or(0.0) > 0);
    if (edit_ful) {
        fields.push_back({lang == Lang::Si ? "ලබා දුන් දිනය (yyyy-MM-dd)" : "Fulfilled Date (yyyy-MM-dd)", existing->fulfilled_date.value_or("")});
        fields.push_back({lang == Lang::Si ? "ලබා දුන් ප්‍රමාණය (kg)" : "Fulfilled Quantity (kg)", existing->fulfilled_kg ? fmt::format_plain_kg_input(*existing->fulfilled_kg) : ""});
        fields.push_back({lang == Lang::Si ? "ලබා දුන් සටහන" : "Fulfillment Note", existing->fulfilled_note.value_or(""), false, true});
    }
    auto r = ui::show_form_dialog(hwnd_, existing ? (lang == Lang::Si ? "සහල් ඉල්ලීම සංස්කරණය" : "Edit Rice Request") : i18n::rn_btn_add(lang),
                                  fields, i18n::btn_save_changes(lang), i18n::cancel_btn(lang));
    if (!r.ok) return;
    auto kg = validation::parse_optional_double(r.values[0], 0.001, validation::MAX_KG);
    if (!kg) { show_toast("Enter a valid positive quantity.", true); return; }
    AramayaRiceNeed an = existing ? *existing : AramayaRiceNeed{};
    if (!existing) an.id = "ar_" + std::to_string(fmt::now_epoch_ms());
    an.kg = *kg;
    an.priority = (r.combo_indices.size() > 1 && r.combo_indices[1] == 1) ? NoticePriority::Urgent : NoticePriority::Normal;
    an.date = validation::parse_optional_text(r.values[2], 10);
    an.due_date = validation::parse_optional_text(r.values[3], 10);
    std::string raw_var = fmt::trim_copy(r.values[4]);
    an.variety = (raw_var.empty() || raw_var == "—") ? std::nullopt : validation::parse_optional_text(raw_var, 120);
    an.note = validation::parse_optional_text(r.values[5], 300);
    if (!existing) an.requested_by = firebase_.editor_email();
    if (edit_ful && r.values.size() >= 9) {
        an.fulfilled_date = validation::parse_optional_text(r.values[6], 10);
        an.fulfilled_kg = validation::parse_optional_double(r.values[7], 0.0, validation::MAX_KG);
        an.fulfilled_note = validation::parse_optional_text(r.values[8], 500);
    }
    an.updated_at = fmt::now_epoch_ms();
    std::string err;
    if (db_.upsert_aramaya_need(an, err)) {
        firebase_.upsert_aramaya_need_async(an, db_.get_aramaya_rice_needs().size());
        show_toast("Rice request saved."); reload_all(); invalidate();
    } else show_toast(err, true);
}

void PaddyStoreD2DApp::open_fulfill_rice_dialog(const AramayaRiceNeed& need) {
    auto r = ui::show_form_dialog(hwnd_, "Mark as Fulfilled",
        {
            {"Quantity Delivered Now (kg)", fmt::format_plain_kg_input(need.remaining_kg())},
            {"Fulfilled Date (yyyy-MM-dd)", fmt::today_iso()},
            {"Fulfillment Note (optional)", need.fulfilled_note.value_or(""), false, true}
        },
        "Mark Fulfilled", "Cancel",
        i18n::rn_chk_auto_deduct(prefs_.lang), true);
    if (!r.ok) return;
    auto dn = validation::parse_optional_double(r.values[0], 0.001, validation::MAX_KG);
    if (!dn || !validation::is_valid_iso_date(r.values[1])) { show_toast("Invalid quantity or date.", true); return; }
    AramayaRiceNeed upd = need;
    double tot = validation::round_kg(need.fulfilled_kg.value_or(0.0) + *dn);
    bool ful = (tot + validation::EPSILON >= need.kg);
    upd.status = ful ? AramayaNeedStatus::Fulfilled : AramayaNeedStatus::Open;
    upd.fulfilled_kg = tot;
    upd.fulfilled_date = r.values[1];
    upd.fulfilled_by = firebase_.editor_email();
    upd.fulfilled_at = fmt::now_epoch_ms();
    upd.fulfilled_note = validation::parse_optional_text(r.values[2], 500);
    upd.updated_at = fmt::now_epoch_ms();
    std::string err;
    db_.upsert_aramaya_need(upd, err);
    if (r.checkbox) {
        std::vector<int64_t> ids;
        DailyUpdateItem di{Commodity::Rice, false, *dn, std::nullopt, upd.variety, "Aramaya", upd.fulfilled_note ? upd.fulfilled_note : upd.note};
        if (db_.add_daily_updates(upd.fulfilled_date, {di}, ids, err)) push_stock_to_cloud();
    }
    firebase_.upsert_aramaya_need_async(upd, db_.get_aramaya_rice_needs().size());
    show_toast(ful ? "Request marked fulfilled." : "Partial delivery saved.");
    reload_all(); invalidate();
}

void PaddyStoreD2DApp::open_daily_add_dialog() {
    auto r = ui::show_form_dialog(hwnd_, "Record Daily Update",
        {{"Weight (kg, optional)", ""}, {"Bags (optional)", ""}, {"Destination (optional)", ""}, {"Note (optional)", ""}},
        "Save", "Cancel", "+ Add (In) — uncheck for Remove (Out)", true,
        "Commodity", {"Paddy", "Rice", "Rice Dust", "Husk"}, 1);
    if (!r.ok) return;
    Commodity c = static_cast<Commodity>(std::clamp(r.combo_index, 0, 3));
    DailyUpdateItem di{c, r.checkbox, validation::parse_optional_double(r.values[0], 0.0, validation::MAX_KG),
                       validation::parse_optional_int64(r.values[1], 0, validation::MAX_BAGS),
                       std::nullopt, validation::parse_optional_text(r.values[2], 120),
                       validation::parse_optional_text(r.values[3], 300)};
    auto warns = db_.check_daily_updates_shortfall({di});
    if (!warns.empty() && !ui::show_confirm_box(hwnd_, "Stock Lower", "Recorded stock would become negative. Save anyway?")) return;
    std::vector<int64_t> ids; std::string err;
    if (db_.add_daily_updates(daily_date_, {di}, ids, err)) { push_stock_to_cloud(); show_toast("Daily update saved."); reload_all(); invalidate(); }
}

void PaddyStoreD2DApp::open_paddy_in_dialog(const std::string& prefill_variety, const std::string& prefill_donor) {
    Lang lang = prefs_.lang;
    std::vector<std::string> vars = paddy_varieties_list_.empty() ? std::vector<std::string>{"Samba", "Nadu", "Keeri Samba"} : paddy_varieties_list_;
    std::vector<std::string> donors;
    for (const auto& it : full_history_) {
        if (!it.is_milling && it.ledger.donor_name && !fmt::trim_copy(*it.ledger.donor_name).empty()) {
            std::string dn = fmt::trim_copy(*it.ledger.donor_name);
            if (std::find(donors.begin(), donors.end(), dn) == donors.end()) donors.push_back(dn);
            if (donors.size() >= 6) break;
        }
    }
    std::vector<ui::FormField> fields = {
        {lang == Lang::Si ? "දිනය (yyyy-MM-dd)" : "Date (yyyy-MM-dd)", fmt::today_iso()},
        {lang == Lang::Si ? "වී ප්‍රභේදය" : "Paddy Variety", prefill_variety, false, false, vars, vars, 0, true},
        {lang == Lang::Si ? "බර (kg)" : "Weight (kg)", "", false, false, {"50 kg", "100 kg", "250 kg", "500 kg", "1000 kg"}},
        {lang == Lang::Si ? "මලු ගණන (විකල්ප)" : "Bags (optional)", ""},
        {lang == Lang::Si ? "දායකයාගේ නම (විකල්ප)" : "Donor Name (optional)", prefill_donor, false, false, donors},
        {lang == Lang::Si ? "දුරකථන (විකල්ප)" : "Donor Phone (optional)", ""},
        {lang == Lang::Si ? "ලිපිනය (විකල්ප)" : "Donor Address (optional)", ""},
        {lang == Lang::Si ? "සටහන (විකල්ප)" : "Note (optional)", ""}
    };
    auto r = ui::show_form_dialog(hwnd_, i18n::dash_add_paddy(lang), fields,
                                  i18n::btn_save_changes(lang), i18n::cancel_btn(lang));
    if (!r.ok) return;
    int64_t id = 0; std::string err;
    if (db_.add_paddy_in(validation::parse_optional_text(r.values[0], 10), std::nullopt,
                     validation::parse_optional_text(r.values[1], 120),
                     validation::parse_optional_double(r.values[2], 0.0, validation::MAX_KG),
                     validation::parse_optional_int64(r.values[3], 0, validation::MAX_BAGS),
                     validation::parse_optional_text(r.values[4], 120),
                     validation::parse_optional_text(r.values[5], 40),
                     validation::parse_optional_text(r.values[6], 200),
                     validation::parse_optional_text(r.values[7], 300), id, err)) {
        after_mutation(i18n::toast_saved(lang));
    } else show_toast(err, true);
}

void PaddyStoreD2DApp::open_rice_in_dialog(const std::string& prefill_variety, const std::string& prefill_kg) {
    Lang lang = prefs_.lang;
    std::vector<std::string> vars = rice_varieties_list_.empty() ? std::vector<std::string>{"Samba", "Nadu", "Keeri Samba", "Raw White", "Red Raw"} : rice_varieties_list_;
    std::vector<ui::FormField> fields = {
        {lang == Lang::Si ? "දිනය (yyyy-MM-dd)" : "Date (yyyy-MM-dd)", fmt::today_iso()},
        {lang == Lang::Si ? "සහල් ප්‍රභේදය" : "Rice Variety", prefill_variety, false, false, vars, vars, 0, true},
        {lang == Lang::Si ? "බර (kg)" : "Weight (kg)", prefill_kg, false, false, {"50 kg", "100 kg", "250 kg", "500 kg"}},
        {lang == Lang::Si ? "මලු ගණන (විකල්ප)" : "Bags (optional)", ""},
        {lang == Lang::Si ? "සටහන (විකල්ප)" : "Note (optional)", ""}
    };
    auto r = ui::show_form_dialog(hwnd_, i18n::rice_mode_offering(lang), fields,
                                  i18n::btn_save_changes(lang), i18n::cancel_btn(lang));
    if (!r.ok) return;
    int64_t id = 0; std::string err;
    if (db_.add_rice_in(validation::parse_optional_text(r.values[0], 10),
                    validation::parse_optional_text(r.values[1], 120),
                    validation::parse_optional_double(r.values[2], 0.0, validation::MAX_KG),
                    validation::parse_optional_int64(r.values[3], 0, validation::MAX_BAGS),
                    validation::parse_optional_text(r.values[4], 300), id, err)) {
        after_mutation(i18n::toast_saved(lang));
    } else show_toast(err, true);
}

void PaddyStoreD2DApp::open_rice_out_dialog(const std::string& prefill_dest, const std::string& prefill_kg) {
    Lang lang = prefs_.lang;
    std::vector<std::string> vars = {"—"};
    for (const auto& v : rice_varieties_list_) vars.push_back(v);
    std::vector<std::string> dest_labels;
    for (const auto& d : rice_destinations_list_) dest_labels.push_back(i18n::display_destination(lang, d));
    if (dest_labels.empty()) dest_labels = {i18n::display_destination(lang, "Aramaya"), i18n::display_destination(lang, "Kitchen")};
    int dest_def = 0;
    for (size_t i = 0; i < rice_destinations_list_.size(); ++i) {
        if (rice_destinations_list_[i] == prefill_dest) { dest_def = static_cast<int>(i); break; }
    }
    std::vector<ui::FormField> fields = {
        {lang == Lang::Si ? "දිනය (yyyy-MM-dd)" : "Date (yyyy-MM-dd)", fmt::today_iso()},
        {lang == Lang::Si ? "යවන ස්ථානය" : "Destination", "", false, false, {}, dest_labels, dest_def, false},
        {lang == Lang::Si ? "බර (kg)" : "Weight (kg)", prefill_kg, false, false, {"50 kg", "100 kg", "250 kg", "500 kg"}},
        {lang == Lang::Si ? "සහල් ප්‍රභේදය (විකල්ප)" : "Rice Variety (optional)", "", false, false, {}, vars, 0, true},
        {lang == Lang::Si ? "සටහන (විකල්ප)" : "Note (optional)", ""}
    };
    auto r = ui::show_form_dialog(hwnd_, lang == Lang::Si ? "සහල් නිකුත්" : "Rice Out (Issue)", fields,
                                  i18n::btn_save_changes(lang), i18n::cancel_btn(lang));
    if (!r.ok) return;
    int dsel = (r.combo_indices.size() > 1 && r.combo_indices[1] >= 0) ? r.combo_indices[1] : 0;
    std::string dest = (dsel < static_cast<int>(rice_destinations_list_.size())) ? rice_destinations_list_[dsel] : "Aramaya";
    std::string raw_var = fmt::trim_copy(r.values[3]);
    auto var_opt = (raw_var.empty() || raw_var == "—") ? std::nullopt : validation::parse_optional_text(raw_var, 120);
    int64_t id = 0; std::string err;
    if (db_.add_rice_out(validation::parse_optional_text(r.values[0], 10), dest,
                     validation::parse_optional_double(r.values[2], 0.0, validation::MAX_KG),
                     var_opt,
                     validation::parse_optional_text(r.values[4], 300), id, err)) {
        after_mutation(i18n::toast_saved(lang));
    } else show_toast(err, true);
}

void PaddyStoreD2DApp::open_broken_out_dialog(const std::string& prefill_dest) {
    Lang lang = prefs_.lang;
    auto dests = db_.get_distinct_destinations();
    if (dests.empty()) dests = {"Sold", "Animal feed", "Given away"};
    std::vector<ui::FormField> fields = {
        {lang == Lang::Si ? "දිනය (yyyy-MM-dd)" : "Date (yyyy-MM-dd)", fmt::today_iso()},
        {lang == Lang::Si ? "හේතුව / යවන ස්ථානය" : "Destination / Reason", prefill_dest, false, false, dests},
        {lang == Lang::Si ? "බර (kg)" : "Weight (kg)", "", false, false, {"25 kg", "50 kg", "100 kg", "250 kg"}},
        {lang == Lang::Si ? "සටහන (විකල්ප)" : "Note (optional)", ""}
    };
    auto r = ui::show_form_dialog(hwnd_, lang == Lang::Si ? "සහල් කුඩු නිකුත්" : "Rice Dust Out", fields,
                                  i18n::btn_save_changes(lang), i18n::cancel_btn(lang));
    if (!r.ok) return;
    int64_t id = 0; std::string err;
    if (db_.add_broken_out(validation::parse_optional_text(r.values[0], 10),
                       validation::parse_optional_text(r.values[1], 120),
                       validation::parse_optional_double(r.values[2], 0.0, validation::MAX_KG),
                       validation::parse_optional_text(r.values[3], 300), id, err)) {
        after_mutation(i18n::toast_saved(lang));
    } else show_toast(err, true);
}

void PaddyStoreD2DApp::open_husk_out_dialog(const std::string& prefill_dest) {
    Lang lang = prefs_.lang;
    auto dests = db_.get_distinct_destinations();
    if (dests.empty()) dests = {"Given away", "Sold", "Compost"};
    std::vector<ui::FormField> fields = {
        {lang == Lang::Si ? "දිනය (yyyy-MM-dd)" : "Date (yyyy-MM-dd)", fmt::today_iso()},
        {lang == Lang::Si ? "හේතුව / යවන ස්ථානය" : "Destination / Reason", prefill_dest, false, false, dests},
        {lang == Lang::Si ? "මලු ගණන" : "Bags", "", false, false, {"10", "25", "50", "100"}},
        {lang == Lang::Si ? "සටහන (විකල්ප)" : "Note (optional)", ""}
    };
    auto r = ui::show_form_dialog(hwnd_, lang == Lang::Si ? "දහයියා නිකුත්" : "Husk Out", fields,
                                  i18n::btn_save_changes(lang), i18n::cancel_btn(lang));
    if (!r.ok) return;
    int64_t id = 0; std::string err;
    if (db_.add_husk_out(validation::parse_optional_text(r.values[0], 10),
                     validation::parse_optional_text(r.values[1], 120),
                     validation::parse_optional_int64(r.values[2], 0, validation::MAX_BAGS),
                     validation::parse_optional_text(r.values[3], 300), id, err)) {
        after_mutation(i18n::toast_saved(lang));
    } else show_toast(err, true);
}

void PaddyStoreD2DApp::open_milling_dialog(const MillingRecord* existing, const std::string& prefill_variety) {
    Lang lang = prefs_.lang;
    auto vars = paddy_varieties_list_.empty() ? std::vector<std::string>{"Samba", "Nadu", "Keeri Samba"} : paddy_varieties_list_;
    std::string init_var = existing ? existing->variety.value_or("") : prefill_variety;
    std::vector<ui::FormField> fields = {
        {lang == Lang::Si ? "ආරම්භක දිනය (yyyy-MM-dd)" : "Start Date (yyyy-MM-dd)", existing ? existing->date.value_or("") : fmt::today_iso()},
        {lang == Lang::Si ? "අවසන් දිනය (විකල්ප)" : "End Date (optional)", existing ? existing->end_date.value_or("") : ""},
        {lang == Lang::Si ? "වී ප්‍රභේදය (විකල්ප)" : "Paddy Variety (optional)", init_var, false, false, vars, vars, 0, true},
        {lang == Lang::Si ? "කෙටීමට ගත් වී (kg)" : "Paddy Taken (kg)", existing && existing->paddy_kg ? fmt::format_plain_kg_input(*existing->paddy_kg) : ""},
        {lang == Lang::Si ? "කෙටීමට ගත් මලු (විකල්ප)" : "Paddy Taken (bags, optional)", existing && existing->paddy_bags ? std::to_string(*existing->paddy_bags) : ""},
        {lang == Lang::Si ? "ලැබුණු සහල් (kg)" : "Rice Produced (kg)", existing && existing->rice_kg ? fmt::format_plain_kg_input(*existing->rice_kg) : ""},
        {lang == Lang::Si ? "සහල් කුඩු (kg)" : "Rice Dust (kg)", existing && existing->broken_kg ? fmt::format_plain_kg_input(*existing->broken_kg) : ""},
        {lang == Lang::Si ? "දහයියා (මලු)" : "Husk (bags)", existing && existing->husk_bags ? std::to_string(*existing->husk_bags) : ""},
        {lang == Lang::Si ? "kWh මීටර ආරම්භය (විකල්ප)" : "kWh Meter Start (optional)", existing && existing->meter_start ? fmt::format_plain_kg_input(*existing->meter_start) : ""},
        {lang == Lang::Si ? "kWh මීටර අවසානය (විකල්ප)" : "kWh Meter End (optional)", existing && existing->meter_end ? fmt::format_plain_kg_input(*existing->meter_end) : ""},
    };
    auto r = ui::show_form_dialog(hwnd_, existing ? (lang == Lang::Si ? "කෙටීම සංස්කරණය" : "Edit Milling Session") : i18n::dash_new_milling(lang),
        fields, i18n::btn_save_changes(lang), i18n::cancel_btn(lang),
        i18n::desc_service_done(lang), existing && existing->service_done);
    if (!r.ok) return;

    auto start_d = validation::parse_optional_text(r.values[0], 10);
    auto end_d = validation::parse_optional_text(r.values[1], 10);
    if (start_d && end_d && *end_d < *start_d) {
        show_toast(i18n::err_end_before_start(lang), true);
        return;
    }
    auto ms = validation::parse_optional_double(r.values[8], 0.0, validation::MAX_KWH);
    auto me = validation::parse_optional_double(r.values[9], 0.0, validation::MAX_KWH);
    if (ms && me && *me < *ms) {
        show_toast(i18n::err_meter_end_before_start(lang), true);
        return;
    }
    auto p_kg = validation::parse_optional_double(r.values[3], 0.0, validation::MAX_KG);
    double available_paddy = balances_.paddy_kg + (existing ? existing->paddy_kg.value_or(0.0) : 0.0);
    if (p_kg && *p_kg > available_paddy + validation::EPSILON) {
        if (!ui::show_confirm_box(hwnd_, i18n::warn_paddy_short_title(lang), i18n::warn_paddy_short_msg(lang))) {
            return;
        }
    }

    MillingRecord m = existing ? *existing : MillingRecord{};
    m.date = start_d;
    m.end_date = end_d;
    m.variety = validation::parse_optional_text(r.values[2], 120);
    m.paddy_kg = p_kg;
    m.paddy_bags = validation::parse_optional_int64(r.values[4], 0, validation::MAX_BAGS);
    m.rice_kg = validation::parse_optional_double(r.values[5], 0.0, validation::MAX_KG);
    m.broken_kg = validation::parse_optional_double(r.values[6], 0.0, validation::MAX_KG);
    m.husk_bags = validation::parse_optional_int64(r.values[7], 0, validation::MAX_BAGS);
    m.meter_start = ms;
    m.meter_end = me;
    m.service_done = r.checkbox;
    std::string err; int64_t id = 0;
    bool ok = existing ? db_.update_milling(m, err) : db_.add_milling(m, id, err);
    if (ok) after_mutation(i18n::toast_saved(lang));
    else show_toast(err, true);
}

void PaddyStoreD2DApp::open_meter_dialog(const MeterReading* existing) {
    Lang lang = prefs_.lang;
    auto r = ui::show_form_dialog(hwnd_, existing ? (lang == Lang::Si ? "මීටර් කියවීම සංස්කරණය" : "Edit Meter Reading") : i18n::meter_btn_add(lang),
        {
            {lang == Lang::Si ? "දිනය / ආරම්භක දිනය (yyyy-MM-dd)" : "Date / Start Date (yyyy-MM-dd)", existing ? existing->start_date : fmt::today_iso()},
            {lang == Lang::Si ? "අවසන් දිනය (විකල්ප)" : "End Date (optional)", existing ? existing->end_date.value_or("") : ""},
            {lang == Lang::Si ? "මීටර ආරම්භය (විකල්ප)" : "Meter Start (optional)", existing && existing->meter_start ? fmt::format_plain_kg_input(*existing->meter_start) : ""},
            {lang == Lang::Si ? "මීටර අවසානය (විකල්ප)" : "Meter End (optional)", existing && existing->meter_end ? fmt::format_plain_kg_input(*existing->meter_end) : ""},
            {lang == Lang::Si ? "භාවිතා කළ kWh (හෝ ඉහත මීටර කියවීම්)" : "kWh Used (or enter Start/End above)", existing ? fmt::format_plain_kg_input(existing->kwh) : ""},
            {lang == Lang::Si ? "කෙටූ සහල් (kg, විකල්ප)" : "Rice Milled (kg, optional)", existing && existing->rice_kg ? fmt::format_plain_kg_input(*existing->rice_kg) : ""},
            {lang == Lang::Si ? "සටහන (විකල්ප)" : "Note (optional)", existing ? existing->note.value_or("") : ""}
        }, i18n::btn_save_changes(lang), i18n::cancel_btn(lang));
    if (!r.ok) return;
    if (!validation::is_valid_iso_date(r.values[0])) {
        show_toast(lang == Lang::Si ? "නිවැරදි දිනයක් ඇතුළත් කරන්න." : "Enter a valid start date.", true);
        return;
    }
    auto end_d = validation::parse_optional_text(r.values[1], 10);
    if (end_d && *end_d < r.values[0]) {
        show_toast(i18n::err_end_before_start(lang), true);
        return;
    }
    auto ms = validation::parse_optional_double(r.values[2], 0.0, validation::MAX_KWH);
    auto me = validation::parse_optional_double(r.values[3], 0.0, validation::MAX_KWH);
    auto direct_kwh = validation::parse_optional_double(r.values[4], 0.001, validation::MAX_KWH);
    if (ms && me && *me < *ms) {
        show_toast(i18n::err_meter_end_before_start(lang), true);
        return;
    }
    std::optional<double> kwh = (ms && me && *me > *ms) ? std::optional<double>(validation::round_kg(*me - *ms)) : direct_kwh;
    if (!kwh || *kwh <= 0.0) {
        show_toast(lang == Lang::Si ? "නිවැරදි kWh අගයක් ඇතුළත් කරන්න." : "Enter valid kWh or Meter Start/End.", true);
        return;
    }
    MeterReading mr = existing ? *existing : MeterReading{};
    if (!existing) mr.id = "mr_" + std::to_string(fmt::now_epoch_ms());
    mr.start_date = r.values[0];
    mr.end_date = end_d;
    mr.meter_start = ms;
    mr.meter_end = me;
    mr.kwh = *kwh;
    mr.rice_kg = validation::parse_optional_double(r.values[5], 0.0, validation::MAX_KG);
    mr.note = validation::parse_optional_text(r.values[6], 300);
    mr.updated_at = fmt::now_epoch_ms();
    std::string err;
    if (db_.upsert_meter_reading(mr, err)) {
        firebase_.upsert_meter_reading_async(mr, db_.get_standalone_meter_readings().size());
        after_mutation(i18n::toast_saved(lang));
    } else show_toast(err, true);
}

void PaddyStoreD2DApp::draw_notices_modal(float win_w, float win_h, const Palette& p) {
    Lang lang = prefs_.lang;
    bool is_ed = firebase_.is_editor();
    active_hits_ = &modal_hits_;

    // Backdrop scrim (click outside closes modal)
    set_color({0, 0, 0}, 0.41f);
    rt_->FillRectangle(D2D1::RectF(0, 0, win_w, win_h), brush_);
    modal_hits_.push_back({D2D1::RectF(0, 0, win_w, win_h), [this]{ show_notices_modal_ = false; invalidate(); }});

    std::vector<StoreNotice> filtered;
    for (const auto& n : notices_) {
        if ((notices_tab_ == 0 && n.status == NoticeStatus::Open) ||
            (notices_tab_ == 1 && n.status == NoticeStatus::Fulfilled)) {
            filtered.push_back(n);
        }
    }

    float modal_w = std::min(560.0f, win_w - 40.0f);
    float inner_w = modal_w - 40.0f;
    float list_max_h = 300.0f;
    if (filtered.empty()) list_max_h = 88.0f;
    else if (filtered.size() == 1) list_max_h = 165.0f;
    else if (filtered.size() == 2) list_max_h = 278.0f;
    float modal_h = std::min(win_h - 48.0f, 198.0f + list_max_h);

    float mx = (win_w - modal_w) * 0.5f;
    float my = (win_h - modal_h) * 0.5f;
    D2D1_RECT_F mr = D2D1::RectF(mx, my, mx + modal_w, my + modal_h);

    // Modal card (swallows clicks so clicking card doesn't dismiss modal)
    fill_rrect(mr, 14.0f, p.card_bg);
    stroke_rrect(mr, 14.0f, p.card_stroke, 1.2f);
    modal_hits_.push_back({mr, []{}});

    float cx = mx + 20.0f;
    float y = my + 18.0f;

    // Header: Title + "+ Post Need" button (editors only)
    float post_w = 0.0f;
    if (is_ed) {
        std::string plbl = i18n::notices_btn_post(lang);
        post_w = std::max(132.0f, measure_text_w(plbl, fmt_small_bold_) + 32.0f);
        draw_button(D2D1::RectF(cx + inner_w - post_w, y, cx + inner_w, y + 40.0f), plbl,
                    p.accent_primary, p.accent_primary_text, p.accent_primary, false, 12.0f,
                    [this]{ open_edit_notice_dialog(nullptr); }, fmt_bold_);
    }
    draw_text(i18n::notices_title(lang), D2D1::RectF(cx, y, cx + inner_w - post_w - (is_ed ? 12.0f : 0.0f), y + 40.0f),
              fmt_title_, p.text_primary);
    y += 42.0f;

    // Description
    float desc_h = measure_text_h(i18n::notices_desc(lang), fmt_small_, inner_w);
    draw_text(i18n::notices_desc(lang), D2D1::RectF(cx, y, cx + inner_w, y + desc_h), fmt_small_, p.text_secondary,
              DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_PARAGRAPH_ALIGNMENT_NEAR, true);
    y += desc_h + 10.0f;

    // Tabs: Needed / Fulfilled (exact Rust option_chip styling)
    float tab_gap = 8.0f;
    float tab_w = (inner_w - tab_gap) * 0.5f;
    bool open_sel = (notices_tab_ == 0);
    draw_button(D2D1::RectF(cx, y, cx + tab_w, y + 36.0f), i18n::notices_tab_open(lang),
                open_sel ? p.accent_gold : p.pill_bg,
                open_sel ? p.sidebar_active_fg : p.text_primary,
                open_sel ? p.accent_gold : p.card_stroke, !open_sel, 10.0f,
                [this]{ notices_tab_ = 0; notices_scroll_y_ = 0.0f; invalidate(); }, fmt_bold_);
    draw_button(D2D1::RectF(cx + tab_w + tab_gap, y, cx + inner_w, y + 36.0f), i18n::notices_tab_fulfilled(lang),
                !open_sel ? p.accent_gold : p.pill_bg,
                !open_sel ? p.sidebar_active_fg : p.text_primary,
                !open_sel ? p.accent_gold : p.card_stroke, open_sel, 10.0f,
                [this]{ notices_tab_ = 1; notices_scroll_y_ = 0.0f; invalidate(); }, fmt_bold_);
    y += 46.0f;

    // Scrollable notice list area
    float close_btn_h = 40.0f;
    float list_bottom = my + modal_h - 18.0f - close_btn_h - 12.0f;
    notices_list_rect_ = D2D1::RectF(cx, y, cx + inner_w, std::max(y + 40.0f, list_bottom));
    float list_view_h = notices_list_rect_.bottom - notices_list_rect_.top;

    if (filtered.empty()) {
        fill_rrect(notices_list_rect_, 10.0f, p.card_alt_bg);
        stroke_rrect(notices_list_rect_, 10.0f, p.card_stroke, 1.0f);
        draw_text(notices_tab_ == 0 ? i18n::notices_empty_open(lang) : i18n::notices_empty_fulfilled(lang),
                  notices_list_rect_, fmt_body_, p.text_muted, DWRITE_TEXT_ALIGNMENT_CENTER);
        notices_content_h_ = list_view_h;
    } else {
        rt_->PushAxisAlignedClip(notices_list_rect_, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        float iy = notices_list_rect_.top - notices_scroll_y_;
        float content_start = iy;

        for (const auto& n : filtered) {
            bool is_ful = (n.status == NoticeStatus::Fulfilled);
            bool is_urg = (!is_ful && n.priority == NoticePriority::Urgent);
            float card_pad = 12.0f;
            float cw = inner_w;
            float text_w = cw - card_pad * 2.0f;

            std::string badge_lbl = is_ful ? i18n::notices_tab_fulfilled(lang)
                                           : (is_urg ? i18n::notices_priority_urgent(lang) : i18n::notices_priority_normal(lang));
            float badge_w = std::max(54.0f, measure_text_w(badge_lbl, fmt_small_bold_) + 20.0f);
            std::string tr_title = translator_->display(lang, n.title);
            float title_x_off = badge_w + 8.0f;
            float title_w = std::max(100.0f, text_w - title_x_off);
            float title_h = std::max(22.0f, measure_text_h(tr_title, fmt_bold_, title_w));

            std::string tr_note;
            float note_h = 0.0f;
            if (n.note && !fmt::trim_copy(*n.note).empty()) {
                tr_note = translator_->display(lang, *n.note);
                note_h = measure_text_h(tr_note, fmt_small_, text_w) + 4.0f;
            }

            std::string rnote_lbl;
            float rnote_box_h = 0.0f;
            if (is_ful && n.resolved_note && !fmt::trim_copy(*n.resolved_note).empty()) {
                std::string tr_rn = translator_->display(lang, fmt::trim_copy(*n.resolved_note));
                rnote_lbl = i18n::notices_label_fulfill_note(lang, tr_rn);
                rnote_box_h = measure_text_h(rnote_lbl, fmt_small_, text_w - 18.0f) + 12.0f + 5.0f;
            }

            int64_t ts = is_ful ? n.resolved_at.value_or(n.updated_at) : n.updated_at;
            std::string date_s = fmt::format_epoch_millis(ts);
            std::string who = is_ful
                ? (n.resolved_by.value_or(n.created_by.value_or("")))
                : n.created_by.value_or("");
            std::string meta = who.empty() ? date_s : (date_s + " · " + who);

            // Compute wrapped action button layout height
            float btn_area_h = 0.0f;
            if (is_ed) {
                btn_area_h = 8.0f + 28.0f;
                float bx = 0.0f;
                std::string tgl_lbl = is_ful ? i18n::notices_btn_reopen(lang) : i18n::notices_btn_mark_fulfilled(lang);
                float tgl_w = std::max(72.0f, measure_text_w(tgl_lbl, fmt_small_bold_) + 26.0f);
                float ed_w = std::max(64.0f, measure_text_w(i18n::notices_btn_edit(lang), fmt_small_bold_) + 26.0f);
                float del_w = std::max(68.0f, measure_text_w(i18n::delete_btn(lang), fmt_small_bold_) + 26.0f);
                bx += tgl_w + 6.0f;
                if (bx + ed_w > text_w) { btn_area_h += 34.0f; bx = 0.0f; }
                bx += ed_w + 6.0f;
                if (bx + del_w > text_w) { btn_area_h += 34.0f; }
            }

            float card_h = card_pad * 2.0f + title_h + note_h + rnote_box_h + 5.0f + 18.0f + btn_area_h;
            D2D1_RECT_F cr = D2D1::RectF(cx, iy, cx + cw, iy + card_h);
            bool visible = (cr.bottom >= notices_list_rect_.top && cr.top <= notices_list_rect_.bottom);

            if (visible) {
                RgbColor border = is_urg ? p.accent_crimson : p.card_stroke;
                if (is_urg) {
                    fill_rrect(cr, 10.0f, p.accent_crimson, 0.08f);
                    stroke_rrect(cr, 10.0f, border, 1.0f, 0.65f);
                } else {
                    fill_rrect(cr, 10.0f, p.card_alt_bg);
                    stroke_rrect(cr, 10.0f, border, 1.0f);
                }

                float ry = iy + card_pad;
                RgbColor badge_bg = is_urg ? p.accent_crimson : p.pill_bg;
                RgbColor badge_fg = is_urg ? RgbColor{255, 255, 255} : p.text_secondary;
                fill_rrect(D2D1::RectF(cx + card_pad, ry, cx + card_pad + badge_w, ry + 22.0f), 11.0f, badge_bg);
                draw_text(badge_lbl, D2D1::RectF(cx + card_pad, ry, cx + card_pad + badge_w, ry + 22.0f),
                          fmt_small_bold_, badge_fg, DWRITE_TEXT_ALIGNMENT_CENTER);
                draw_text(tr_title, D2D1::RectF(cx + card_pad + title_x_off, ry, cx + cw - card_pad, ry + title_h),
                          fmt_bold_, p.text_primary, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_PARAGRAPH_ALIGNMENT_NEAR, true);
                ry += title_h;

                if (!tr_note.empty()) {
                    ry += 4.0f;
                    float nh = measure_text_h(tr_note, fmt_small_, text_w);
                    draw_text(tr_note, D2D1::RectF(cx + card_pad, ry, cx + cw - card_pad, ry + nh),
                              fmt_small_, p.text_secondary, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_PARAGRAPH_ALIGNMENT_NEAR, true);
                    ry += nh;
                }

                if (!rnote_lbl.empty()) {
                    ry += 5.0f;
                    float rbh = measure_text_h(rnote_lbl, fmt_small_, text_w - 18.0f) + 12.0f;
                    D2D1_RECT_F rbr = D2D1::RectF(cx + card_pad, ry, cx + cw - card_pad, ry + rbh);
                    fill_rrect(rbr, 8.0f, p.accent_green, 0.11f);
                    stroke_rrect(rbr, 8.0f, p.accent_green, 1.0f, 0.38f);
                    draw_text(rnote_lbl, D2D1::RectF(rbr.left + 9.0f, rbr.top + 5.0f, rbr.right - 9.0f, rbr.bottom - 5.0f),
                              fmt_small_, p.text_primary, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, true);
                    ry += rbh;
                }

                ry += 5.0f;
                draw_text(meta, D2D1::RectF(cx + card_pad, ry, cx + cw - card_pad, ry + 18.0f), fmt_small_, p.text_muted);
                ry += 18.0f;

                if (is_ed) {
                    ry += 8.0f;
                    float bx = cx + card_pad;
                    float max_bx = cx + cw - card_pad;

                    auto draw_clip_btn = [&](const std::string& lbl, float bw, RgbColor bg, float bg_alpha, RgbColor fg, RgbColor brd, bool has_b, std::function<void()> cb) {
                        if (bx > cx + card_pad && bx + bw > max_bx) {
                            bx = cx + card_pad;
                            ry += 34.0f;
                        }
                        D2D1_RECT_F br = D2D1::RectF(bx, ry, bx + bw, ry + 28.0f);
                        bool hov = (mouse_x_ >= br.left && mouse_x_ <= br.right &&
                                    mouse_y_ >= std::max(br.top, notices_list_rect_.top) &&
                                    mouse_y_ <= std::min(br.bottom, notices_list_rect_.bottom));
                        fill_rrect(br, 14.0f, bg, hov ? std::min(1.0f, bg_alpha + 0.10f) : bg_alpha);
                        if (has_b) stroke_rrect(br, 14.0f, brd, 1.0f);
                        draw_text(lbl, br, fmt_small_bold_, fg, DWRITE_TEXT_ALIGNMENT_CENTER);
                        // Intersect hit rect with clipped scroll viewport
                        D2D1_RECT_F hrect = D2D1::RectF(
                            std::max(br.left, notices_list_rect_.left),
                            std::max(br.top, notices_list_rect_.top),
                            std::min(br.right, notices_list_rect_.right),
                            std::min(br.bottom, notices_list_rect_.bottom));
                        if (hrect.bottom > hrect.top && hrect.right > hrect.left) {
                            modal_hits_.push_back({hrect, std::move(cb)});
                        }
                        bx += bw + 6.0f;
                    };

                    std::string tgl_lbl = is_ful ? i18n::notices_btn_reopen(lang) : i18n::notices_btn_mark_fulfilled(lang);
                    float tgl_w = std::max(72.0f, measure_text_w(tgl_lbl, fmt_small_bold_) + 28.0f);
                    draw_clip_btn(tgl_lbl, tgl_w, p.pill_bg, 1.0f, p.text_primary, p.card_stroke, true, [this, n]{
                        if (n.status == NoticeStatus::Open) {
                            open_fulfill_notice_dialog(n);
                        } else {
                            StoreNotice upd = n;
                            upd.status = NoticeStatus::Open;
                            upd.updated_at = fmt::now_epoch_ms();
                            upd.resolved_by = std::nullopt;
                            upd.resolved_at = std::nullopt;
                            upd.resolved_note = std::nullopt;
                            std::string e;
                            if (db_.upsert_notice(upd, e)) {
                                firebase_.upsert_notice_async(upd, count_open_notices());
                                reload_all();
                                invalidate();
                            } else {
                                show_toast(e, true);
                            }
                        }
                    });

                    std::string ed_lbl = i18n::notices_btn_edit(lang);
                    float ed_w = std::max(64.0f, measure_text_w(ed_lbl, fmt_small_bold_) + 28.0f);
                    draw_clip_btn(ed_lbl, ed_w, p.pill_bg, 1.0f, p.text_primary, p.card_stroke, true, [this, n]{
                        open_edit_notice_dialog(&n);
                    });

                    // Match Rust: crimson-tinted pill (0.14 fill, 0.24 hover, NO border, crimson text)
                    std::string del_lbl = i18n::delete_btn(lang);
                    float del_w = std::max(68.0f, measure_text_w(del_lbl, fmt_small_bold_) + 26.0f);
                    draw_clip_btn(del_lbl, del_w, p.accent_crimson, 0.14f, p.accent_crimson, p.accent_crimson, false, [this, id = n.id]{
                        if (ui::show_confirm_box(hwnd_, i18n::delete_btn(prefs_.lang), "Delete this store notice?")) {
                            std::string e;
                            if (db_.delete_notice(id, e)) {
                                firebase_.delete_notice_async(id, count_open_notices());
                                reload_all();
                                invalidate();
                            } else {
                                show_toast(e, true);
                            }
                        }
                    });
                }
            }
            iy += card_h + 8.0f;
        }
        notices_content_h_ = (iy - content_start);
        rt_->PopAxisAlignedClip();
    }

    // Bottom full-width Close button (exact Rust secondary_btn: 40px height, 12px rounding)
    float close_y = my + modal_h - 18.0f - close_btn_h;
    draw_button(D2D1::RectF(cx, close_y, cx + inner_w, close_y + close_btn_h), i18n::close_label(lang),
                p.pill_bg, p.text_primary, p.card_stroke, true, 12.0f,
                [this]{ show_notices_modal_ = false; invalidate(); }, fmt_bold_);

    active_hits_ = &hits_;
}

void PaddyStoreD2DApp::open_notices_dialog() {
    prefs_.last_seen_notices_at = fmt::now_epoch_ms();
    save_prefs();
    notices_scroll_y_ = 0.0f;
    show_notices_modal_ = true;
    reload_all();
    invalidate();
}

void PaddyStoreD2DApp::open_edit_notice_dialog(const StoreNotice* existing) {
    Lang lang = prefs_.lang;
    auto presets = i18n::notices_presets(lang);
    std::vector<std::string> title_chips;
    for (const char* p : presets) title_chips.emplace_back(p);

    int pri_default = (existing && existing->priority == NoticePriority::Urgent) ? 1 : 0;
    auto r = ui::show_form_dialog(
        hwnd_,
        existing ? i18n::notices_dialog_edit_title(lang) : i18n::notices_dialog_post_title(lang),
        {
            {std::string(i18n::notices_field_title(lang)) + " (" + i18n::notices_presets_label(lang) + ")", existing ? existing->title : "", false, false, title_chips},
            {i18n::notices_field_note(lang), existing ? existing->note.value_or("") : "", false, true},
            {i18n::notices_field_priority(lang), "", false, false, {}, {i18n::notices_priority_normal(lang), i18n::notices_priority_urgent(lang)}, pri_default, false}
        },
        existing ? i18n::btn_save_changes(lang) : i18n::notices_btn_post(lang),
        i18n::cancel_btn(lang)
    );
    if (!r.ok) return;

    std::string clean_title = fmt::trim_copy(r.values[0]);
    if (clean_title.empty()) {
        show_toast(i18n::notices_err_title_required(lang), true);
        return;
    }
    if (fmt::utf8_char_count(clean_title) > 120) {
        show_toast(i18n::notices_err_title_len(lang), true);
        return;
    }
    auto clean_note = validation::parse_optional_text(r.values[1], 500);
    NoticePriority pri = (r.combo_indices.size() > 2 && r.combo_indices[2] == 1) ? NoticePriority::Urgent : NoticePriority::Normal;
    int64_t now_ms = fmt::now_epoch_ms();

    StoreNotice n = existing ? *existing : StoreNotice{};
    if (!existing) {
        uint64_t seq = static_cast<uint64_t>(now_ms) ^ (static_cast<uint64_t>(notices_.size()) * 31ULL);
        char hexbuf[16];
        std::snprintf(hexbuf, sizeof(hexbuf), "%llx", static_cast<unsigned long long>(seq & 0xffffULL));
        n.id = "n_" + std::to_string(now_ms) + "_" + hexbuf;
        n.status = NoticeStatus::Open;
        n.created_by = firebase_.editor_email();
        n.created_at = now_ms;
    }
    n.title = clean_title;
    n.note = clean_note;
    n.priority = pri;
    n.updated_at = now_ms;

    std::string err;
    if (db_.upsert_notice(n, err)) {
        firebase_.upsert_notice_async(n, count_open_notices());
        show_toast(existing ? i18n::notices_toast_updated(lang) : i18n::notices_toast_posted(lang));
        reload_all();
        invalidate();
    } else {
        show_toast(err, true);
    }
}

void PaddyStoreD2DApp::open_fulfill_notice_dialog(const StoreNotice& notice) {
    Lang lang = prefs_.lang;
    std::string tr_title = translator_->display(lang, notice.title);
    auto r = ui::show_form_dialog(
        hwnd_,
        std::string(i18n::notices_dialog_fulfill_title(lang)) + " — " + tr_title,
        {
            {i18n::notices_field_fulfill_note(lang), "", false, true}
        },
        i18n::notices_btn_mark_fulfilled(lang),
        i18n::cancel_btn(lang)
    );
    if (!r.ok) return;
    std::string trimmed = fmt::trim_copy(r.values[0]);
    if (fmt::utf8_char_count(trimmed) > 500) {
        show_toast(i18n::notices_err_fulfill_note_len(lang), true);
        return;
    }
    int64_t now_ms = fmt::now_epoch_ms();
    StoreNotice upd = notice;
    upd.status = NoticeStatus::Fulfilled;
    upd.updated_at = now_ms;
    upd.resolved_by = firebase_.editor_email();
    upd.resolved_at = now_ms;
    upd.resolved_note = trimmed.empty() ? std::nullopt : std::optional<std::string>(trimmed);

    std::string err;
    if (db_.upsert_notice(upd, err)) {
        firebase_.upsert_notice_async(upd, count_open_notices());
        show_toast(i18n::notices_toast_fulfilled(lang));
        reload_all();
        invalidate();
    } else {
        show_toast(err, true);
    }
}

void PaddyStoreD2DApp::export_backup_dialog() {
    auto path = ui::show_save_file_dialog(hwnd_, L"JSON Backup (*.json)\0*.json\0", L"json", "paddy-store-backup-" + fmt::today_iso() + ".json");
    if (path.empty()) return;
    std::ofstream ofs(path, std::ios::binary);
    ofs << backup::encode_snapshot(db_.export_snapshot());
    show_toast("Backup exported.");
}

void PaddyStoreD2DApp::restore_backup_dialog() {
    auto path = ui::show_open_file_dialog(hwnd_, L"JSON Backup (*.json)\0*.json\0");
    if (path.empty()) return;
    std::ifstream ifs(path, std::ios::binary);
    std::stringstream ss; ss << ifs.rdbuf();
    BackupSnapshot snap; std::string err;
    if (!backup::decode_and_validate(ss.str(), snap, err)) {
        ui::show_info_box(hwnd_, "Invalid Backup", err); return;
    }
    if (!ui::show_confirm_box(hwnd_, "Confirm Restore", "Backup verified successfully. Replace current local data?")) return;
    if (db_.apply_validated_backup(snap, err)) after_mutation(i18n::toast_backup_restored(prefs_.lang));
    else show_toast(err, true);
}

void PaddyStoreD2DApp::reset_all_data_dialog() {
    if (!ui::show_confirm_box(hwnd_, "Clear All Data?", "This permanently deletes all local ledger and milling records. Continue?")) return;
    if (!ui::show_confirm_box(hwnd_, "Final Confirmation", "Are you sure? Export a backup first if needed.")) return;
    std::string err;
    if (db_.clear_all_data(err)) after_mutation(i18n::toast_all_cleared(prefs_.lang));
    else show_toast(err, true);
}

} // namespace ps
