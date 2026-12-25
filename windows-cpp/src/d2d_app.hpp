#pragma once

#include "auto_translate.hpp"
#include "db.hpp"
#include "firebase.hpp"
#include "models.hpp"
#include "theme.hpp"

#include <windows.h>
#include <d2d1.h>
#include <dwrite.h>
#include <functional>
#include <string>
#include <vector>

namespace ps {

class PaddyStoreD2DApp {
public:
    PaddyStoreD2DApp() = default;
    ~PaddyStoreD2DApp();

    bool init(HWND hwnd, const std::string& data_dir);
    void on_resize(UINT w, UINT h);
    void on_paint();
    void on_mouse_move(int x, int y);
    void on_lbutton_down(int x, int y);
    void on_mouse_wheel(int delta);
    void on_timer();
    void on_command(WPARAM wp, LPARAM lp);
    LRESULT on_ctlcoloredit(HDC hdc);

private:
    struct HitRect {
        D2D1_RECT_F rect;
        std::function<void()> on_click;
    };

    HWND hwnd_ = nullptr;
    ID2D1Factory* d2d_ = nullptr;
    ID2D1HwndRenderTarget* rt_ = nullptr;
    IDWriteFactory* dw_ = nullptr;
    ID2D1SolidColorBrush* brush_ = nullptr;

    IDWriteTextFormat* fmt_body_ = nullptr;
    IDWriteTextFormat* fmt_bold_ = nullptr;
    IDWriteTextFormat* fmt_title_ = nullptr;
    IDWriteTextFormat* fmt_kpi_ = nullptr;
    IDWriteTextFormat* fmt_small_ = nullptr;
    IDWriteTextFormat* fmt_small_bold_ = nullptr;
    IDWriteTextFormat* fmt_mono_ = nullptr;

    std::string data_dir_;
    StoreDb db_;
    AutoTranslator* translator_ = nullptr;
    FirebaseSyncClient firebase_;
    AppPrefs prefs_;
    Section section_ = Section::Dashboard;

    // Cached state
    StockBalances balances_;
    double service_kg_ = 0.0;
    std::vector<KwhDisplayReading> kwh_readings_;
    AramayaRiceMeterState aramaya_state_;
    std::vector<HistoryItem> recent_history_;
    std::vector<HistoryItem> full_history_;
    std::vector<StoreNotice> notices_;
    std::vector<MillingRecord> millings_;
    PeriodSummary today_sum_, week_sum_, month_sum_, year_sum_;
    std::string report_text_;

    int rn_tab_ = 0;       // 0=Pending, 1=Fulfilled, 2=All
    int rice_mode_ = 0;    // 0=Offering In, 1=Issue Out
    int summary_tab_ = 2;  // 0=Today, 1=Week, 2=Month, 3=Year
    std::string summary_date_;
    int summary_month_ = 1;
    int summary_year_ = 2026;
    int history_filter_ = 0; // 0=All, 1=Paddy, 2=Rice, 3=Broken, 4=Husk, 5=Milling
    std::string history_search_;
    HWND hist_edit_search_ = nullptr;
    std::string auto_backup_status_;

    // Detail modal state (click any History/Dashboard row)
    bool show_detail_modal_ = false;
    bool detail_is_milling_ = false;
    LedgerEntry detail_ledger_;
    MillingDetail detail_milling_;
    std::vector<HitRect> detail_hits_;

    // Dropdown lists merged with prefs.json (custom/hidden/destinations)
    std::vector<std::string> paddy_varieties_list_;
    std::vector<std::string> rice_varieties_list_;
    std::vector<std::string> rice_destinations_list_;

    int notices_tab_ = 0;  // 0=Needed, 1=Fulfilled
    bool show_notices_modal_ = false;
    float notices_scroll_y_ = 0.0f;
    float notices_content_h_ = 0.0f;
    D2D1_RECT_F notices_list_rect_{};
    std::string urgent_flash_key_;
    int64_t urgent_flash_start_ms_ = 0;
    bool flash_timer_active_ = false;
    std::string daily_date_;
    Commodity daily_commodity_ = Commodity::Paddy;
    bool daily_is_add_ = true;
    std::string daily_kg_;
    std::string daily_bags_;
    std::string daily_variety_;
    std::string daily_dest_;
    std::string daily_note_;
    std::vector<DailyUpdateItem> daily_queue_;

    // Embedded native Win32 EDIT controls for inline Daily Updates form (full Sinhala IME)
    HWND du_edit_date_ = nullptr;
    HWND du_edit_kg_ = nullptr;
    HWND du_edit_bags_ = nullptr;
    HWND du_edit_variety_ = nullptr;
    HWND du_edit_dest_ = nullptr;
    HWND du_edit_note_ = nullptr;
    HFONT du_edit_font_ = nullptr;
    HBRUSH du_edit_brush_ = nullptr;
    COLORREF du_edit_bg_col_ = 0;
    bool du_syncing_ = false;
    void create_daily_edits();
    void destroy_daily_edits();
    void hide_all_daily_edits();
    void place_daily_edit(HWND h, D2D1_RECT_F outer, const std::string& val, float clip_top, float clip_bot);
    void set_daily_edit_text(HWND h, const std::string& val);
    bool parse_daily_draft(DailyUpdateItem& out, std::string& err) const;
    void clear_daily_draft();
    void commit_daily_items(const std::string& date, const std::vector<DailyUpdateItem>& items);

    float scroll_y_ = 0.0f;
    float content_h_ = 0.0f;
    float mouse_x_ = -1.0f;
    float mouse_y_ = -1.0f;
    std::vector<HitRect> hits_;
    std::vector<HitRect> modal_hits_;
    std::vector<HitRect>* active_hits_ = nullptr;

    std::string toast_msg_;
    bool toast_err_ = false;
    int64_t toast_until_ms_ = 0;

    void create_device_resources();
    void discard_device_resources();
    void apply_dwm_titlebar();
    void load_prefs();
    void save_prefs() const;
    void refresh_dropdown_lists();
    void write_auto_backup();
    void after_mutation(const std::string& msg);
    void reload_all();
    void push_stock_to_cloud();
    size_t count_open_notices() const;
    void show_toast(const std::string& msg, bool err = false);
    void navigate(Section sec);
    void open_history_detail(const HistoryItem& item);
    void draw_detail_modal(float win_w, float win_h, const Palette& p);
    void open_manage_dropdown_dialog(int target); // 0=PaddyVar, 1=RiceVar, 2=RiceDest
    std::tuple<std::string, std::string, std::string, RgbColor, std::string> format_history_display(const HistoryItem& item, const Palette& p);

    // Drawing helpers
    void set_color(RgbColor c, float alpha = 1.0f);
    void fill_rrect(D2D1_RECT_F r, float radius, RgbColor c, float alpha = 1.0f);
    void stroke_rrect(D2D1_RECT_F r, float radius, RgbColor c, float stroke_w = 1.0f, float alpha = 1.0f);
    void draw_text(const std::string& utf8, D2D1_RECT_F r, IDWriteTextFormat* fmt, RgbColor c,
                   DWRITE_TEXT_ALIGNMENT halign = DWRITE_TEXT_ALIGNMENT_LEADING,
                   DWRITE_PARAGRAPH_ALIGNMENT valign = DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
                   bool wrap = false);
    float measure_text_w(const std::string& utf8, IDWriteTextFormat* fmt);
    float measure_text_h(const std::string& utf8, IDWriteTextFormat* fmt, float max_w);
    void draw_button(D2D1_RECT_F r, const std::string& label, RgbColor bg, RgbColor fg,
                     RgbColor border, bool has_border, float radius, std::function<void()> cb,
                     IDWriteTextFormat* fmt = nullptr);
    void draw_rice_stalk_emblem(float cx, float cy, float radius, const Palette& p);
    void draw_sidebar(float w, float h, const Palette& p);
    void draw_header(float x, float w, float h, const Palette& p);
    void draw_content(float x, float y, float w, float h, const Palette& p);

    // Screens
    float draw_dashboard(float x, float y, float w, const Palette& p);
    float draw_rice_needs(float x, float y, float w, const Palette& p);
    float draw_daily_updates(float x, float y, float w, const Palette& p);
    float draw_stock_section(float x, float y, float w, const Palette& p, Commodity comm);
    float draw_milling(float x, float y, float w, const Palette& p);
    float draw_summary(float x, float y, float w, const Palette& p);
    float draw_history(float x, float y, float w, const Palette& p);
    float draw_report(float x, float y, float w, const Palette& p);
    float draw_meter_reading(float x, float y, float w, const Palette& p);
    float draw_backup(float x, float y, float w, const Palette& p);
    float draw_settings(float x, float y, float w, const Palette& p);
    void draw_notices_modal(float win_w, float win_h, const Palette& p);
    void add_hit(D2D1_RECT_F r, std::function<void()> cb);

    // Actions / native Win32 dialogs
    void open_login_dialog();
    void open_correct_dialog(Commodity c);
    void open_request_rice_dialog(const AramayaRiceNeed* existing = nullptr);
    void open_fulfill_rice_dialog(const AramayaRiceNeed& need);
    void open_daily_add_dialog();
    void open_paddy_in_dialog(const std::string& prefill_variety = "", const std::string& prefill_donor = "");
    void open_rice_in_dialog(const std::string& prefill_variety = "", const std::string& prefill_kg = "");
    void open_rice_out_dialog(const std::string& prefill_dest = "", const std::string& prefill_kg = "");
    void open_broken_out_dialog(const std::string& prefill_dest = "");
    void open_husk_out_dialog(const std::string& prefill_dest = "");
    void open_milling_dialog(const MillingRecord* existing = nullptr, const std::string& prefill_variety = "");
    void open_meter_dialog(const MeterReading* existing = nullptr);
    void open_notices_dialog();
    void open_edit_notice_dialog(const StoreNotice* existing = nullptr);
    void open_fulfill_notice_dialog(const StoreNotice& notice);
    void export_backup_dialog();
    void restore_backup_dialog();
    void reset_all_data_dialog();
    void invalidate();
};

} // namespace ps
