#pragma once

#include "formatters.hpp"
#include "i18n.hpp"
#include "models.hpp"
#include <string>

namespace ps::report {

inline void append_period(std::string& sb, Lang lang, const std::string& heading, const PeriodSummary& s) {
    const std::string nc = i18n::label_not_counted(lang);
    auto fmt_kg = [&](const std::optional<double>& v) { return v ? fmt::format_kg_unit(*v) : nc; };
    auto fmt_bags = [&](const std::optional<int64_t>& v) { return v ? i18n::bags_fmt(lang, fmt::format_bags(*v)) : nc; };
    auto fmt_kwh = [&](const std::optional<double>& v) { return v ? fmt::format_kwh(*v) : nc; };

    sb += "[" + heading + "]\n";
    sb += "• " + std::string(i18n::summary_paddy_in(lang)) + ": " + fmt_kg(s.paddy_in_kg) + " (" + fmt_bags(s.paddy_in_bags) + ")\n";
    sb += "• " + std::string(i18n::summary_paddy_milled(lang)) + ": " + fmt_kg(s.milling_paddy_kg) + " (" + fmt_bags(s.milling_paddy_bags) + ")\n";
    sb += "• " + std::string(i18n::summary_rice_milled(lang)) + ": " + fmt_kg(s.milling_rice_kg) + "\n";
    sb += "• " + std::string(i18n::summary_rice_offering(lang)) + ": " + fmt_kg(s.rice_in_kg) + "\n";
    sb += "• " + std::string(i18n::summary_rice_out(lang)) + ": " + fmt_kg(s.rice_out_kg) + "\n";
    sb += "• " + std::string(i18n::summary_broken_in(lang)) + ": " + fmt_kg(s.milling_broken_kg) + "\n";
    sb += "• " + std::string(i18n::summary_broken_out(lang)) + ": " + fmt_kg(s.broken_out_kg) + "\n";
    sb += "• " + std::string(i18n::summary_husk_in(lang)) + ": " + fmt_bags(s.milling_husk_bags) + "\n";
    sb += "• " + std::string(i18n::summary_husk_out(lang)) + ": " + fmt_bags(s.husk_out_bags) + "\n";
    sb += "• " + std::string(i18n::summary_meter_units(lang)) + ": " + fmt_kwh(s.milling_units_used) + "\n";
    sb += "• " + std::string(i18n::summary_milling_count(lang)) + ": " + std::to_string(s.milling_count) + "\n";
    for (const auto& m : s.milling_sessions) {
        std::string range = fmt::format_date_range(m.date, m.end_date);
        std::string var_tag = (m.variety && !m.variety->empty()) ? (" [" + *m.variety + "]") : "";
        auto u = m.units_used();
        std::string kwh_tag = u ? (" | " + fmt::format_kwh(*u)) : "";
        sb += "  - " + range + var_tag + ": " + fmt_kg(m.paddy_kg) + " -> Rice " + fmt_kg(m.rice_kg)
            + ", Dust " + fmt_kg(m.broken_kg) + ", Husk " + fmt_bags(m.husk_bags) + kwh_tag + "\n";
    }
    sb += "• " + std::string(i18n::summary_service_count(lang)) + ": " + std::to_string(s.service_count) + "\n";
}

inline std::string generate_report(
    Lang lang,
    const std::string& today_iso,
    const std::string& week_range_label,
    const std::string& month_label,
    const std::string& year_label,
    const PeriodSummary& today,
    const PeriodSummary& weekly,
    const PeriodSummary& monthly,
    const PeriodSummary& yearly,
    const StockBalances& balances
) {
    std::string sb;
    sb += std::string(i18n::app_name(lang)) + " — " + i18n::report_heading(lang) + "\n";
    sb += std::string(i18n::report_generated_label(lang)) + ": " + today_iso + "\n";
    sb += "========================================\n\n";

    append_period(sb, lang, std::string(i18n::period_today(lang)) + " (" + today_iso + ")", today);
    sb += "\n";
    append_period(sb, lang, std::string(i18n::period_week(lang)) + " (" + week_range_label + ")", weekly);
    sb += "\n";
    append_period(sb, lang, std::string(i18n::period_monthly(lang)) + " (" + month_label + ")", monthly);
    sb += "\n";
    append_period(sb, lang, std::string(i18n::period_yearly(lang)) + " (" + year_label + ")", yearly);
    sb += "\n";

    sb += "[" + std::string(i18n::report_current_stock(lang)) + "]\n";
    sb += "• " + std::string(i18n::commodity_label(lang, Commodity::Paddy)) + ": "
        + i18n::stock_kg_bags_fmt(lang, fmt::format_kg(balances.paddy_kg), fmt::format_bags(balances.paddy_bags)) + "\n";
    sb += "• " + std::string(i18n::commodity_label(lang, Commodity::Rice)) + ": " + fmt::format_kg_unit(balances.rice_kg) + "\n";
    sb += "• " + std::string(i18n::commodity_label(lang, Commodity::Broken)) + ": " + fmt::format_kg_unit(balances.broken_kg) + "\n";
    sb += "• " + std::string(i18n::commodity_label(lang, Commodity::Husk)) + ": " + i18n::bags_fmt(lang, fmt::format_bags(balances.husk_bags)) + "\n";
    return sb;
}

} // namespace ps::report
