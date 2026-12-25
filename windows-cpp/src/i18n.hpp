#pragma once

#include "models.hpp"
#include <array>
#include <string>

namespace ps::i18n {

inline const char* s(Lang l, const char* en, const char* si) { return l == Lang::En ? en : si; }

inline const char* app_name(Lang l) { return s(l, "Paddy Store", "වී ගබඩාව"); }
inline const char* sidebar_subtitle(Lang l) { return s(l, "Temple Grain Ledger", "විහාරස්ථ ධාන්‍ය ගබඩාව"); }
inline const char* switch_lang_button(Lang l) { return s(l, "සිංහල", "English"); }
inline const char* close_label(Lang l) { return s(l, "Close", "වසන්න"); }
inline const char* cancel_btn(Lang l) { return s(l, "Cancel", "අවලංගු"); }
inline const char* save_btn(Lang l) { return s(l, "Save", "සුරකින්න"); }
inline const char* delete_btn(Lang l) { return s(l, "Delete", "මකන්න"); }
inline const char* edit_btn(Lang l) { return s(l, "Edit", "සංස්කරණය"); }
inline const char* back_btn(Lang l) { return s(l, "← Back", "← ආපසු"); }
inline const char* correct_short(Lang l) { return s(l, "Correct", "සංශෝධනය"); }
inline const char* correct_stock_btn(Lang l) { return s(l, "Correct Stock", "නිවැරදි කරන්න"); }
inline const char* label_not_counted(Lang l) { return s(l, "not counted", "ගණන් නොගත්"); }
inline const char* editor_login_btn(Lang l) { return s(l, "Login", "පිවිසුම"); }
inline const char* editor_badge_active(Lang l) { return s(l, "Editor", "සංස්කාරක"); }
inline const char* editor_sign_out_btn(Lang l) { return s(l, "Sign Out", "ඉවත් වන්න"); }
inline const char* ops_group(Lang l) { return s(l, "OPERATIONS", "මෙහෙයුම්"); }
inline const char* tools_group(Lang l) { return s(l, "RECORDS & TOOLS", "වාර්තා සහ මෙවලම්"); }

inline const char* section_title(Lang l, Section sec) {
    switch (sec) {
        case Section::Dashboard:    return s(l, "Store Overview", "ගබඩා පුවරුව");
        case Section::RiceNeeds:    return s(l, "Rice Needs", "සහල් අවශ්‍යතා");
        case Section::DailyUpdates: return s(l, "Daily Updates", "දෛනික යාවත්කාලීන");
        case Section::Paddy:        return s(l, "Paddy", "වී");
        case Section::Rice:         return s(l, "Rice", "සහල්");
        case Section::Broken:       return s(l, "Rice Dust", "සහල් කුඩු");
        case Section::Husk:         return s(l, "Husk", "දහයියා");
        case Section::Milling:      return s(l, "Milling", "කෙටීම");
        case Section::Summary:      return s(l, "Summary", "සාරාංශය");
        case Section::History:      return s(l, "History", "ඉතිහාසය");
        case Section::Report:       return s(l, "Report", "වාර්තාව");
        case Section::MeterReading: return s(l, "Meter Reading", "මීටර් කියවීම");
        case Section::Backup:       return s(l, "Backup", "බැකප්");
        case Section::Settings:     return s(l, "Settings", "සැකසුම්");
    }
    return "Paddy Store";
}

inline const char* commodity_label(Lang l, Commodity c) {
    switch (c) {
        case Commodity::Paddy:  return s(l, "Paddy", "වී");
        case Commodity::Rice:   return s(l, "Rice", "සහල්");
        case Commodity::Broken: return s(l, "Rice Dust", "සහල් කුඩු");
        case Commodity::Husk:   return s(l, "Husk", "දහයියා");
    }
    return "";
}

inline const char* kind_label(Lang l, LedgerKind k) {
    switch (k) {
        case LedgerKind::PaddyIn:         return s(l, "Paddy In", "වී ලැබීම්");
        case LedgerKind::RiceIn:          return s(l, "Rice In (Offering)", "සහල් ලැබීම් (දාන/පූජා)");
        case LedgerKind::RiceOut:         return s(l, "Rice Out", "සහල් නිකුත්");
        case LedgerKind::BrokenOut:       return s(l, "Rice Dust Out", "සහල් කුඩු නිකුත්");
        case LedgerKind::HuskOut:         return s(l, "Husk Out", "දහයියා නිකුත්");
        case LedgerKind::MillingPaddyOut: return s(l, "Milling (Paddy Out)", "කෙටීම (වී ගැනීම)");
        case LedgerKind::MillingRiceIn:   return s(l, "Milling (Rice In)", "කෙටීම (සහල් ලැබීම)");
        case LedgerKind::MillingBrokenIn: return s(l, "Milling (Rice Dust In)", "කෙටීම (සහල් කුඩු)");
        case LedgerKind::MillingHuskIn:   return s(l, "Milling (Husk In)", "කෙටීම (දහයියා)");
        case LedgerKind::Correction:      return s(l, "Stock Correction", "තොග නිවැරදි කිරීම");
    }
    return "";
}

inline const char* theme_short_label(Lang l, ThemeMode m) {
    switch (m) {
        case ThemeMode::Default: return s(l, "Warm", "පෙරනිමි");
        case ThemeMode::Light:   return s(l, "Light", "ආලෝක");
        case ThemeMode::Amoled:  return "AMOLED";
    }
    return "";
}

inline std::string bags_fmt(Lang l, const std::string& b) {
    return l == Lang::En ? (b + " bags") : ("මලු " + b);
}

inline std::string stock_kg_bags_fmt(Lang l, const std::string& kg, const std::string& bags) {
    return l == Lang::En ? (kg + " kg · " + bags + " bags") : (kg + " kg · මලු " + bags);
}

// Dashboard
inline const char* dash_service_title(Lang l) { return s(l, "Service Meter", "සේවා මීටරය"); }
inline const char* dash_kwh_title(Lang l) { return s(l, "kWh Meter", "විදුලි මීටරය (kWh)"); }
inline const char* dash_kwh_empty_short(Lang l) { return s(l, "No readings", "කියවීම් නැත"); }
inline const char* dash_history_title(Lang l) { return s(l, "Recent History", "මෑත ඉතිහාසය"); }
inline const char* dash_history_view_all(Lang l) { return s(l, "View All →", "සියල්ල →"); }
inline const char* dash_history_empty(Lang l) { return s(l, "No history entries yet.", "තවමත් සටහන් නොමැත."); }
inline const char* dash_add_paddy(Lang l) { return s(l, "+ Paddy In", "+ වී ඇතුළත්"); }
inline const char* dash_new_milling(Lang l) { return s(l, "+ New Milling", "+ නව කෙටීම"); }
inline const char* dash_open_rice(Lang l) { return s(l, "Add / Issue →", "ඇතුළත් / නිකුත් →"); }
inline const char* dash_open_out(Lang l) { return s(l, "Issue →", "නිකුත් කරන්න →"); }
inline const char* rice_mode_offering(Lang l) { return s(l, "Rice In (Offering)", "සහල් ලැබීම් (දාන)"); }
inline const char* rice_mode_issue(Lang l) { return s(l, "Rice Out (Issue)", "සහල් නිකුත් කිරීම"); }

// Aramaya Rice Needs Dashboard
inline const char* aramaya_meter_title(Lang l) { return s(l, "Aramaya Rice Needs", "ආරාමයට අවශ්‍ය සහල්"); }
inline const char* aramaya_no_target(Lang l) { return s(l, "No target set · Click to add rice needed", "ඉලක්කයක් නැත · එක් කරන්න"); }
inline const char* aramaya_goal_met_short(Lang l) { return s(l, "Goal met!", "සම්පූර්ණයි!"); }
inline const char* rn_title(Lang l) { return s(l, "Rice Needs", "සහල් අවශ්‍යතා"); }
inline const char* rn_desc(Lang l) {
    return s(l,
        "Track rice requested by the Aramaya, mark deliveries fulfilled with notes and dates, and optionally deduct shipped rice from store stock.",
        "ආරාමයෙන් ඉල්ලූ සහල් ප්‍රමාණයන් නිරීක්ෂණය කරන්න, දිනය සහ සටහන් සමඟ ලැබුණු බව සලකුණු කරන්න, සහ අවශ්‍ය නම් ගබඩා තොගයෙන් ස්වයංක්‍රීයව අඩු කරන්න.");
}
inline const char* rn_kpi_pending(Lang l) { return s(l, "Pending", "ඉතිරි"); }
inline const char* rn_kpi_month(Lang l) { return s(l, "This Month", "මෙම මාසය"); }
inline const char* rn_kpi_store(Lang l) { return s(l, "Store Rice", "ගබඩා සහල්"); }
inline const char* rn_enough_short(Lang l) { return s(l, "Enough in store", "තොගය ඇති"); }
inline const char* rn_no_open_short(Lang l) { return s(l, "All clear", "සම්පූර්ණයි"); }
inline const char* rn_btn_add(Lang l) { return s(l, "+ Request Rice", "+ සහල් ඉල්ලීමක් එක් කරන්න"); }
inline const char* rn_tab_pending(Lang l) { return s(l, "Pending", "ඉතිරි"); }
inline const char* rn_tab_fulfilled(Lang l) { return s(l, "Fulfilled", "ලබා දුන්"); }
inline const char* rn_tab_all(Lang l) { return s(l, "All", "සියල්ල"); }
inline const char* rn_empty_pending(Lang l) { return s(l, "No pending rice requests right now.", "දැනට ඉතිරි සහල් ඉල්ලීම් නැත."); }
inline const char* rn_empty_fulfilled(Lang l) { return s(l, "No fulfilled rice requests yet.", "තවම සම්පූර්ණ කළ සහල් ඉල්ලීම් නැත."); }
inline const char* rn_status_pending(Lang l) { return s(l, "Pending", "ඉතිරි"); }
inline const char* rn_status_partial(Lang l) { return s(l, "Partial", "කොටසක්"); }
inline const char* rn_status_fulfilled(Lang l) { return s(l, "Fulfilled", "ලබා දුන්"); }
inline const char* rn_home_all_fulfilled(Lang l) { return s(l, "All requests fulfilled ✓ · Click to open dashboard", "සියලු ඉල්ලීම් සම්පූර්ණයි ✓ · පුවරුවට ක්ලික් කරන්න"); }
inline const char* rn_chk_auto_deduct(Lang l) { return s(l, "Also record as Rice Out → Aramaya in store ledger", "ගබඩා ලෙජරයේ සහල් නිකුත් → ආරාමය ලෙසද සටහන් කරන්න"); }
inline const char* rn_toast_reopened(Lang l) { return s(l, "Request reopened. Delete any auto-created Rice Out entry from History if needed.", "ඉල්ලීම නැවත විවෘත කළා. ස්වයංක්‍රීයව සෑදූ සහල් නිකුත් සටහනක් ඇත්නම් ඉතිහාසයෙන් මකන්න."); }
inline std::array<const char*, 3> rn_presets(Lang l) {
    if (l == Lang::En) return {"Katina", "Poya day", "Dakkhineyyo"};
    return {"කඨින පින්කම", "පෝය දිනය", "දක්ඛිණෙය්‍යෝ"};
}

// Store Needs Notices
inline const char* notices_title(Lang l) { return s(l, "Store Needs", "ගබඩාවේ අවශ්‍යතා"); }
inline const char* notices_desc(Lang l) { return s(l, "Notices posted by editors about items the paddy store currently needs.", "වී ගබඩාවට දැනට අවශ්‍ය දේවල් පිළිබඳව සංස්කාරකවරුන් පළ කළ දැනුම්දීම්."); }
inline const char* notices_btn_post(Lang l) { return s(l, "+ Post Need", "+ අවශ්‍යතාවක් දමන්න"); }
inline const char* notices_tab_open(Lang l) { return s(l, "Needed", "අවශ්‍යයි"); }
inline const char* notices_tab_fulfilled(Lang l) { return s(l, "Fulfilled", "ලැබුණි"); }
inline const char* notices_priority_normal(Lang l) { return s(l, "Normal", "සාමාන්‍ය"); }
inline const char* notices_priority_urgent(Lang l) { return s(l, "Urgent", "හදිසි"); }
inline const char* notices_btn_mark_fulfilled(Lang l) { return s(l, "Mark Fulfilled", "ලැබුණු ලෙස සලකුණු කරන්න"); }
inline const char* notices_btn_reopen(Lang l) { return s(l, "Reopen", "නැවත විවෘත කරන්න"); }
inline const char* notices_empty_open(Lang l) { return s(l, "No active store needs right now.", "දැනට අවශ්‍යතා දැනුම්දීම් නැත."); }
inline const char* notices_empty_fulfilled(Lang l) { return s(l, "No fulfilled notices yet.", "තවම සම්පූර්ණ කළ දැනුම්දීම් නැත."); }
inline const char* notices_btn_edit(Lang l) { return s(l, "Edit", "සංස්කරණය"); }
inline const char* notices_dialog_post_title(Lang l) { return s(l, "Post Store Need", "ගබඩා අවශ්‍යතාවක් දමන්න"); }
inline const char* notices_dialog_edit_title(Lang l) { return s(l, "Edit Store Need", "දැනුම්දීම සංස්කරණය"); }
inline const char* notices_presets_label(Lang l) { return s(l, "Quick Pick", "ඉක්මන් තේරීම්"); }
inline std::vector<const char*> notices_presets(Lang l) {
    if (l == Lang::En) {
        return {
            "Store needs masks",
            "Need paddy bags",
            "Need bag stitching thread",
            "Need machine oil / grease",
            "Need cleaning supplies"
        };
    }
    return {
        "ගබඩාවට මුඛ ආවරණ (Masks) අවශ්‍යයි",
        "වී මලු අවශ්‍යයි",
        "මලු මහන නූල් අවශ්‍යයි",
        "යන්ත්‍ර තෙල් / ග්‍රීස් අවශ්‍යයි",
        "පිරිසිදු කිරීමේ ද්‍රව්‍ය අවශ්‍යයි"
    };
}
inline const char* notices_field_title(Lang l) { return s(l, "What is needed", "අවශ්‍ය දෙය"); }
inline const char* notices_field_note(Lang l) { return s(l, "Details / Quantity (optional)", "විස්තර / ප්‍රමාණය (අත්‍යවශ්‍ය නොවේ)"); }
inline const char* notices_field_priority(Lang l) { return s(l, "Priority", "ප්‍රමුඛතාව"); }
inline const char* notices_err_title_required(Lang l) { return s(l, "Please enter what the store needs.", "කරුණාකර ගබඩාවට අවශ්‍ය දෙය ඇතුළත් කරන්න."); }
inline const char* notices_err_title_len(Lang l) { return s(l, "Message must be 120 characters or fewer.", "අක්ෂර 120ට අඩුවෙන් ඇතුළත් කරන්න."); }
inline const char* notices_toast_posted(Lang l) { return s(l, "Store need posted.", "දැනුම්දීම පළ කරන ලදී."); }
inline const char* notices_toast_updated(Lang l) { return s(l, "Store need updated.", "දැනුම්දීම යාවත්කාලීන කරන ලදී."); }
inline const char* notices_dialog_fulfill_title(Lang l) { return s(l, "Mark as Fulfilled", "ලැබුණු ලෙස සලකුණු කරන්න"); }
inline const char* notices_field_fulfill_note(Lang l) { return s(l, "Fulfillment message (optional)", "ලැබුණු විස්තර / පණිවිඩය (විකල්ප)"); }
inline std::string notices_label_fulfill_note(Lang l, const std::string& msg) {
    return l == Lang::En ? ("Fulfilled note: " + msg) : ("ලැබුණු පණිවිඩය: " + msg);
}
inline const char* notices_err_fulfill_note_len(Lang l) { return s(l, "Message must be 500 characters or fewer.", "පණිවිඩය අක්ෂර 500ට අඩුවෙන් ඇතුළත් කරන්න."); }
inline const char* notices_toast_fulfilled(Lang l) { return s(l, "Request marked as fulfilled.", "ඉල්ලීම ලැබුණු ලෙස සලකුණු කරන ලදී."); }
inline std::string notices_banner_more(Lang l, size_t count) {
    return l == Lang::En ? ("+" + std::to_string(count) + " more") : ("තවත් +" + std::to_string(count));
}
inline const char* btn_save_changes(Lang l) { return s(l, "Save Changes", "වෙනස්කම් සුරකින්න"); }

// Daily Updates
inline const char* desc_section_daily(Lang l) {
    return s(l,
        "Log what happened at the store today and add or remove Paddy, Rice, Rice Dust, or Husk. Every field is optional.",
        "අද ගබඩාවේ සිදු වූ දේ සටහන් කර වී, සහල්, සහල් කුඩු හෝ දහයියා එකතු හෝ අඩු කරන්න. සියලු කොටු විකල්ප වේ.");
}
inline const char* daily_btn_today(Lang l) { return s(l, "Today", "අද"); }
inline const char* daily_form_title(Lang l) { return s(l, "Record Daily Update", "දෛනික යාවත්කාලීනයක් එක් කරන්න"); }
inline const char* daily_action_add(Lang l) { return s(l, "+ Add (In)", "+ එකතු (ලැබීම්)"); }
inline const char* daily_action_remove(Lang l) { return s(l, "− Remove (Out)", "− අඩු (නිකුත්)"); }
inline const char* daily_label_note(Lang l) { return s(l, "What happened at the store? (optional)", "ගබඩාවේ සිදු වූ දෙය (විකල්ප)"); }
inline std::vector<const char*> daily_presets(Lang l) {
    if (l == Lang::En) {
        return {
            "Morning offering",
            "Sent to Aramaya",
            "Sent to Kitchen",
            "Spoiled / damaged",
            "Given away"
        };
    }
    return {
        "උදෑසන දානය",
        "ආරාමයට යැව්වා",
        "මුළුතැන්ගෙයට යැව්වා",
        "නරක් වූ / හානි",
        "ලබා දුන්නා"
    };
}
inline const char* daily_queue_title(Lang l) { return s(l, "Items ready to save:", "සුරැකීමට සූදානම් අයිතම:"); }
inline const char* daily_btn_add_another(Lang l) { return s(l, "+ Add Another", "+ තවත් එක් කරන්න"); }
inline const char* daily_btn_save(Lang l) { return s(l, "Save Update", "සුරකින්න"); }
inline const char* daily_btn_save_anyway(Lang l) { return s(l, "Save Anyway", "කෙසේ හෝ සුරකින්න"); }
inline const char* daily_activity_title(Lang l) { return s(l, "Activity on This Day", "මෙම දිනයේ සිදුවීම්"); }
inline const char* daily_empty_day(Lang l) { return s(l, "No entries recorded on this date yet.", "මෙම දිනයේ තවම සටහන් නැත."); }
inline const char* daily_warn_short_title(Lang l) { return s(l, "Recorded Stock Is Lower", "සටහන් තොගය අඩුයි"); }
inline std::string daily_warn_short_msg(Lang l, const std::string& lines) {
    return l == Lang::En
        ? ("Removing this would make recorded stock negative:\n\n" + lines + "\n\nSave anyway?")
        : ("මෙය අඩු කළහොත් සටහන් තොගය සෘණ වේ:\n\n" + lines + "\n\nකෙසේ හෝ සුරකින්නද?");
}
inline const char* daily_err_invalid_number(Lang l) { return s(l, "Enter a valid non-negative number.", "නිවැරදි සෘණ නොවන අංකයක් ඇතුළත් කරන්න."); }
inline const char* daily_toast_queued(Lang l) { return s(l, "Added to update batch.", "ලැයිස්තුවට එක් කරන ලදී."); }
inline const char* daily_toast_saved(Lang l) { return s(l, "Daily update saved.", "දෛනික යාවත්කාලීනය සුරකින ලදී."); }
inline const char* field_weight_kg(Lang l) { return s(l, "Weight (kg)", "බර (kg)"); }
inline const char* field_bags(Lang l) { return s(l, "Bags", "මලු ගණන"); }
inline const char* field_paddy_variety(Lang l) { return s(l, "Paddy Variety", "වී ප්‍රභේදය"); }
inline const char* field_destination(Lang l) { return s(l, "Destination", "යවන ස්ථානය"); }
inline std::string display_destination(Lang l, const std::string& dest) {
    if (l == Lang::Si) {
        if (dest == "Aramaya" || dest == "Arama") return "ආරාමය";
        if (dest == "Kitchen") return "මුළුතැන්ගෙය";
    } else {
        if (dest == "ආරාමය") return "Aramaya";
        if (dest == "මුළුතැන්ගෙය") return "Kitchen";
    }
    return dest;
}
inline std::string canonical_destination(const std::string& raw) {
    if (raw == "ආරාමය" || raw == "Arama") return "Aramaya";
    if (raw == "මුළුතැන්ගෙය") return "Kitchen";
    return raw;
}

// Periods & Summary / Report
inline const char* period_today(Lang l) { return s(l, "Today", "අද"); }
inline const char* period_week(Lang l) { return s(l, "This Week", "මෙම සතිය"); }
inline const char* period_monthly(Lang l) { return s(l, "Monthly", "මාසික"); }
inline const char* period_yearly(Lang l) { return s(l, "Yearly", "වාර්ෂික"); }
inline const char* summary_paddy_in(Lang l) { return s(l, "Paddy Received", "ලැබුණු වී"); }
inline const char* summary_paddy_milled(Lang l) { return s(l, "Paddy Milled", "කෙටූ වී"); }
inline const char* summary_rice_milled(Lang l) { return s(l, "Rice from Milling", "කෙටීමෙන් ලැබුණු සහල්"); }
inline const char* summary_rice_offering(Lang l) { return s(l, "Rice Offered / In", "ලැබුණු සහල් (දාන)"); }
inline const char* summary_rice_out(Lang l) { return s(l, "Rice Issued / Out", "නිකුත් කළ සහල්"); }
inline const char* summary_broken_in(Lang l) { return s(l, "Rice Dust from Milling", "කෙටීමෙන් ලැබුණු කුඩු"); }
inline const char* summary_broken_out(Lang l) { return s(l, "Rice Dust Issued", "නිකුත් කළ සහල් කුඩු"); }
inline const char* summary_husk_in(Lang l) { return s(l, "Husk from Milling", "කෙටීමෙන් ලැබුණු දහයියා"); }
inline const char* summary_husk_out(Lang l) { return s(l, "Husk Issued", "නිකුත් කළ දහයියා"); }
inline const char* summary_meter_units(Lang l) { return s(l, "kWh Meter Units Used", "භාවිතා කළ kWh ඒකක"); }
inline const char* summary_milling_count(Lang l) { return s(l, "Milling Sessions", "වී කෙටීම් වාර"); }
inline const char* summary_service_count(Lang l) { return s(l, "Machine Services", "යන්ත්‍ර සේවා"); }
inline const char* report_heading(Lang l) { return s(l, "Summary Report", "සාරාංශ වාර්තාව"); }
inline const char* report_generated_label(Lang l) { return s(l, "Generated", "සකස් කළේ"); }
inline const char* report_current_stock(Lang l) { return s(l, "Current Store Stock", "දැනට ගබඩා තොගය"); }

// Common forms & labels
inline const char* label_rice_variety(Lang l) { return s(l, "Rice Variety", "සහල් වර්ගය"); }
inline const char* meter_btn_add(Lang l) { return s(l, "+ Add Meter Reading", "+ මීටර් කියවීමක් එක් කරන්න"); }
inline const char* meter_screen_desc(Lang l) {
    return s(l,
        "Record kWh electricity readings for a single date or date range. Readings from Milling sessions also appear here.",
        "තනි දිනයක් හෝ දින පරාසයක් සඳහා kWh විදුලි කියවීම් සටහන් කරන්න. කෙටීමේ සැසි වල කියවීම් ද මෙහි පෙන්වයි.");
}
inline const char* settings_language_title(Lang l) { return s(l, "Language", "භාෂාව"); }
inline const char* settings_theme_title(Lang l) { return s(l, "Theme", "තේමාව"); }
inline const char* settings_editor_title(Lang l) { return s(l, "Editor Access", "සංස්කාරක ප්‍රවේශය"); }
inline const char* settings_reset_title(Lang l) { return s(l, "Reset App Data", "ගබඩා දත්ත මකන්න (Reset)"); }
inline const char* backup_export_btn(Lang l) { return s(l, "Export Backup (JSON)", "බැකප් සුරකින්න (JSON)"); }
inline const char* backup_restore_btn(Lang l) { return s(l, "Restore Backup (JSON)", "බැකප් නැවත පිහිටුවන්න (JSON)"); }
inline const char* report_copy_btn(Lang l) { return s(l, "Copy Report", "වාර්තාව පිටපත් කරන්න"); }
inline const char* report_save_btn(Lang l) { return s(l, "Save Report (.txt)", "වාර්තාව සුරකින්න (.txt)"); }

// Extra parity strings (Meter Reading, Backup, Settings, Detail, History, Dropdowns, Toasts)
inline const char* meter_btn_open_milling(Lang l) { return s(l, "Open Milling", "කෙටීම විවෘත කරන්න"); }
inline const char* meter_badge_milling(Lang l) { return s(l, "Milling", "කෙටීම"); }
inline const char* meter_badge_manual(Lang l) { return s(l, "Manual", "අතින්"); }
inline const char* dash_kwh_empty(Lang l) { return s(l, "No kWh meter readings recorded yet.", "තවම kWh මීටර් කියවීම් සටහන් කර නැත."); }
inline const char* filter_all(Lang l) { return s(l, "All", "සියල්ල"); }
inline const char* search_hint(Lang l) { return s(l, "Search...", "සොයන්න..."); }
inline const char* detail_entry_title(Lang l) { return s(l, "Entry Details", "සටහනේ විස්තර"); }
inline const char* detail_milling_title(Lang l) { return s(l, "Milling Session Details", "වී කෙටීමේ සැසි විස්තර"); }
inline const char* detail_date(Lang l) { return s(l, "Date", "දිනය"); }
inline const char* detail_type(Lang l) { return s(l, "Type", "වර්ගය"); }
inline const char* detail_commodity(Lang l) { return s(l, "Item", "ද්‍රව්‍යය"); }
inline const char* detail_weight(Lang l) { return s(l, "Weight", "බර"); }
inline const char* detail_bags_label(Lang l) { return s(l, "Bags", "මලු"); }
inline const char* detail_recovery(Lang l) { return s(l, "Rice Recovery", "සහල් ප්‍රතිශතය"); }
inline const char* detail_cycle(Lang l) { return s(l, "Milled in Cycle", "සේවා චක්‍රයේ කෙටූ වී"); }
inline const char* backup_auto_title(Lang l) { return s(l, "Automatic Backup", "ස්වයංක්‍රීය බැකප්"); }
inline const char* backup_auto_desc(Lang l) { return s(l, "Every save automatically writes a verified JSON copy to your local data folder.", "සෑම සුරැකීමකදීම ස්වයංක්‍රීයව JSON පිටපතක් දේශීය ෆෝල්ඩරයේ සුරැකේ."); }
inline const char* backup_manual_title(Lang l) { return s(l, "Manual Backup & Restore", "අතින් බැකප් සහ නැවත පිහිටුවීම"); }
inline const char* backup_manual_desc(Lang l) { return s(l, "Export a portable SHA-256 verified JSON backup (v9) compatible with Android and Rust.", "Android සහ Rust සමඟ අනුකූල SHA-256 සත්‍යාපිත JSON බැකප් (v9) ගොනුවක් සුරකින්න."); }
inline const char* settings_language_desc(Lang l) { return s(l, "Choose English or Sinhala display language.", "ඉංග්‍රීසි හෝ සිංහල භාෂාව තෝරන්න."); }
inline const char* settings_theme_desc(Lang l) { return s(l, "Switch between Warm, Light, and AMOLED Dark themes.", "Warm, Light සහ AMOLED අඳුරු තේමා අතර මාරු වන්න."); }
inline const char* settings_reset_desc(Lang l) { return s(l, "Permanently deletes local ledger and milling data. Export a backup first.", "දේශීය ලෙජර සහ කෙටීම් දත්ත ස්ථිරවම මකයි. පළමුව බැකප් එකක් ගන්න."); }
inline const char* settings_editor_locked(Lang l) { return s(l, "Viewer mode (read-only). Sign in as an authorized editor to add, edit, or delete records.", "නරඹන්නා ප්‍රකාරය (කියවීමට පමණි). වෙනස්කම් කිරීමට සංස්කාරක ලෙස පිවිසෙන්න."); }
inline std::string settings_editor_unlocked(Lang l, const std::string& email) {
    return l == Lang::En ? ("Signed in as editor: " + email) : ("සංස්කාරක ලෙස පිවිස ඇත: " + email);
}
inline const char* err_firebase_unconfigured(Lang l) { return s(l, "Firebase config is not set. Running in offline mode.", "Firebase සැකසුම හමු නොවීය. Offline ප්‍රකාරයේ ක්‍රියා කරයි."); }
inline const char* toast_saved(Lang l) { return s(l, "Saved.", "සුරකින ලදී."); }
inline const char* toast_deleted(Lang l) { return s(l, "Deleted.", "මකා දැමුණි."); }
inline const char* toast_copied(Lang l) { return s(l, "Report copied to clipboard.", "වාර්තාව පිටපත් කරන ලදී."); }
inline const char* toast_backup_saved(Lang l) { return s(l, "Backup exported.", "බැකප් සුරකින ලදී."); }
inline const char* toast_backup_restored(Lang l) { return s(l, "Backup restored.", "බැකප් නැවත පිහිටුවන ලදී."); }
inline const char* toast_all_cleared(Lang l) { return s(l, "All records cleared.", "සියලු දත්ත මකා දැමුණි."); }
inline const char* manage_list_btn(Lang l) { return s(l, "Manage List", "ලැයිස්තුව සංස්කරණය"); }
inline const char* desc_service_done(Lang l) { return s(l, "Check this so servicing is not forgotten — restarts the 15,000 kg milled-since-service counter.", "සේවාව අමතක නොවීමට සලකුණු කරන්න — 15,000 kg සේවා ගණනය නැවත ආරම්භ කරයි."); }
inline const char* warn_paddy_short_title(Lang l) { return s(l, "Recorded Paddy Stock Is Lower", "සටහන් වී තොගය අඩුයි"); }
inline const char* warn_paddy_short_msg(Lang l) { return s(l, "Recorded paddy stock is less than this milling amount.\n\nSave anyway?", "සටහන් වී තොගය මෙම ප්‍රමාණයට වඩා අඩුයි.\n\nකෙසේ හෝ සුරකින්නද?"); }
inline const char* err_end_before_start(Lang l) { return s(l, "End date cannot be earlier than start date.", "අවසන් දිනය ආරම්භක දිනයට පෙර විය නොහැක."); }
inline const char* err_meter_end_before_start(Lang l) { return s(l, "Meter end reading cannot be lower than start reading.", "මීටර අවසන් කියවීම ආරම්භක කියවීමට වඩා අඩු විය නොහැක."); }
inline const char* desc_overdue(Lang l) { return s(l, "Overdue", "කල් ඉකුත්"); }

} // namespace ps::i18n
