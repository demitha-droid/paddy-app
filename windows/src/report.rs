use crate::formatters;
use crate::i18n;
use crate::models::{Commodity, Lang, PeriodSummary, StockBalances};

pub fn generate_report(
    lang: Lang,
    today_iso: &str,
    week_range_label: &str,
    month_label: &str,
    year_label: &str,
    today: &PeriodSummary,
    weekly: &PeriodSummary,
    monthly: &PeriodSummary,
    yearly: &PeriodSummary,
    balances: &StockBalances,
) -> String {
    let mut sb = String::new();
    let app = i18n::app_name(lang);
    let title = i18n::report_heading(lang);
    sb.push_str(&format!("{} — {}\n", app, title));
    sb.push_str(&format!("{}: {}\n", i18n::report_generated_label(lang), today_iso));
    sb.push_str("========================================\n\n");

    append_period_block(
        &mut sb,
        lang,
        &format!("{} ({})", i18n::period_today(lang), today_iso),
        today,
    );
    sb.push('\n');
    append_period_block(
        &mut sb,
        lang,
        &format!("{} ({})", i18n::period_week(lang), week_range_label),
        weekly,
    );
    sb.push('\n');
    append_period_block(
        &mut sb,
        lang,
        &format!("{} ({})", i18n::period_monthly(lang), month_label),
        monthly,
    );
    sb.push('\n');
    append_period_block(
        &mut sb,
        lang,
        &format!("{} ({})", i18n::period_yearly(lang), year_label),
        yearly,
    );
    sb.push('\n');

    sb.push_str(&format!("[{}]\n", i18n::report_current_stock(lang)));
    sb.push_str(&format!(
        "• {}: {}\n",
        i18n::commodity_label(lang, Commodity::Paddy),
        i18n::stock_kg_bags_fmt(
            lang,
            &formatters::format_kg(balances.paddy_kg),
            &formatters::format_bags(balances.paddy_bags),
        )
    ));
    sb.push_str(&format!(
        "• {}: {}\n",
        i18n::commodity_label(lang, Commodity::Rice),
        formatters::format_kg_unit(balances.rice_kg)
    ));
    sb.push_str(&format!(
        "• {}: {}\n",
        i18n::commodity_label(lang, Commodity::Broken),
        formatters::format_kg_unit(balances.broken_kg)
    ));
    sb.push_str(&format!(
        "• {}: {}\n",
        i18n::commodity_label(lang, Commodity::Husk),
        i18n::bags_fmt(lang, &formatters::format_bags(balances.husk_bags))
    ));
    sb
}

fn append_period_block(sb: &mut String, lang: Lang, heading: &str, s: &PeriodSummary) {
    let nc = i18n::label_not_counted(lang);
    let fmt_kg_opt = |v: Option<f64>| v.map(formatters::format_kg_unit).unwrap_or_else(|| nc.to_string());
    let fmt_bags_opt = |v: Option<i64>| {
        v.map(|b| i18n::bags_fmt(lang, &formatters::format_bags(b)))
            .unwrap_or_else(|| nc.to_string())
    };
    let fmt_kwh_opt = |v: Option<f64>| v.map(formatters::format_kwh).unwrap_or_else(|| nc.to_string());

    sb.push_str(&format!("[{}]\n", heading));
    sb.push_str(&format!(
        "• {}: {} ({})\n",
        i18n::summary_paddy_in(lang),
        fmt_kg_opt(s.paddy_in_kg),
        fmt_bags_opt(s.paddy_in_bags)
    ));
    sb.push_str(&format!(
        "• {}: {} ({})\n",
        i18n::summary_paddy_milled(lang),
        fmt_kg_opt(s.milling_paddy_kg),
        fmt_bags_opt(s.milling_paddy_bags)
    ));
    sb.push_str(&format!(
        "• {}: {}\n",
        i18n::summary_rice_milled(lang),
        fmt_kg_opt(s.milling_rice_kg)
    ));
    sb.push_str(&format!(
        "• {}: {}\n",
        i18n::summary_rice_offering(lang),
        fmt_kg_opt(s.rice_in_kg)
    ));
    sb.push_str(&format!(
        "• {}: {}\n",
        i18n::summary_rice_out(lang),
        fmt_kg_opt(s.rice_out_kg)
    ));
    sb.push_str(&format!(
        "• {}: {}\n",
        i18n::summary_broken_in(lang),
        fmt_kg_opt(s.milling_broken_kg)
    ));
    sb.push_str(&format!(
        "• {}: {}\n",
        i18n::summary_broken_out(lang),
        fmt_kg_opt(s.broken_out_kg)
    ));
    sb.push_str(&format!(
        "• {}: {}\n",
        i18n::summary_husk_in(lang),
        fmt_bags_opt(s.milling_husk_bags)
    ));
    sb.push_str(&format!(
        "• {}: {}\n",
        i18n::summary_husk_out(lang),
        fmt_bags_opt(s.husk_out_bags)
    ));
    sb.push_str(&format!(
        "• {}: {}\n",
        i18n::summary_meter_units(lang),
        fmt_kwh_opt(s.milling_units_used)
    ));
    sb.push_str(&format!(
        "• {}: {}\n",
        i18n::summary_milling_count(lang),
        s.milling_count
    ));
    for m in &s.milling_sessions {
        let range = formatters::format_date_range(m.date.as_deref(), m.end_date.as_deref());
        let var_tag = m
            .variety
            .as_deref()
            .filter(|v| !v.is_empty())
            .map(|v| format!(" [{}]", v))
            .unwrap_or_default();
        let kwh_tag = m
            .units_used()
            .map(|u| format!(" | {}", formatters::format_kwh(u)))
            .unwrap_or_default();
        sb.push_str(&format!(
            "  - {}{}: {} -> Rice {}, Dust {}, Husk {}{}\n",
            range,
            var_tag,
            fmt_kg_opt(m.paddy_kg),
            fmt_kg_opt(m.rice_kg),
            fmt_kg_opt(m.broken_kg),
            fmt_bags_opt(m.husk_bags),
            kwh_tag
        ));
    }
    sb.push_str(&format!(
        "• {}: {}\n",
        i18n::summary_service_count(lang),
        s.service_count
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bilingual_report_generation() {
        let monthly = PeriodSummary {
            paddy_in_kg: Some(1000.0),
            paddy_in_bags: Some(20),
            milling_paddy_kg: Some(500.0),
            milling_paddy_bags: Some(10),
            milling_rice_kg: Some(325.0),
            milling_units_used: Some(14.5),
            milling_count: 1,
            ..Default::default()
        };
        let yearly = monthly.clone();
        let balances = StockBalances {
            paddy_kg: 500.0,
            paddy_bags: 10,
            rice_kg: 325.0,
            broken_kg: 20.0,
            husk_bags: 8,
        };

        let en = generate_report(
            Lang::En,
            "2026-12-07",
            "2026-12-07 – 2026-12-13",
            "December 2026",
            "2026",
            &monthly,
            &monthly,
            &monthly,
            &yearly,
            &balances,
        );
        assert!(en.contains("Paddy Store"));
        assert!(en.contains("1,000 kg"));
        assert!(en.contains("14.5 kWh"));
        assert!(en.contains("not counted"));

        let si = generate_report(
            Lang::Si,
            "2026-12-07",
            "2026-12-07 – 2026-12-13",
            "දෙසැම්බර් 2026",
            "2026",
            &monthly,
            &monthly,
            &monthly,
            &yearly,
            &balances,
        );
        assert!(si.contains("වී ගබඩාව"));
        assert!(si.contains("සාරාංශ වාර්තාව"));
    }
}
