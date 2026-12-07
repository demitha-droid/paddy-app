use crate::formatters;
use crate::i18n;
use crate::models::{Commodity, Lang, PeriodSummary, StockBalances};

pub fn generate_report(
    lang: Lang,
    today_iso: &str,
    month_label: &str,
    year_label: &str,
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
    sb.push_str(&format!("[{}]\n", heading));
    sb.push_str(&format!(
        "• {}: {}\n",
        i18n::summary_paddy_in(lang),
        i18n::stock_kg_bags_fmt(
            lang,
            &formatters::format_kg(s.paddy_in_kg),
            &formatters::format_bags(s.paddy_in_bags),
        )
    ));
    sb.push_str(&format!(
        "• {}: {}\n",
        i18n::summary_paddy_milled(lang),
        i18n::stock_kg_bags_fmt(
            lang,
            &formatters::format_kg(s.milling_paddy_kg),
            &formatters::format_bags(s.milling_paddy_bags),
        )
    ));
    sb.push_str(&format!(
        "• {}: {}\n",
        i18n::summary_rice_milled(lang),
        formatters::format_kg_unit(s.milling_rice_kg)
    ));
    sb.push_str(&format!(
        "• {}: {}\n",
        i18n::summary_rice_offering(lang),
        formatters::format_kg_unit(s.rice_in_kg)
    ));
    sb.push_str(&format!(
        "• {}: {}\n",
        i18n::summary_rice_out(lang),
        formatters::format_kg_unit(s.rice_out_kg)
    ));
    sb.push_str(&format!(
        "• {}: {}\n",
        i18n::summary_broken_in(lang),
        formatters::format_kg_unit(s.milling_broken_kg)
    ));
    sb.push_str(&format!(
        "• {}: {}\n",
        i18n::summary_broken_out(lang),
        formatters::format_kg_unit(s.broken_out_kg)
    ));
    sb.push_str(&format!(
        "• {}: {}\n",
        i18n::summary_husk_in(lang),
        i18n::bags_fmt(lang, &formatters::format_bags(s.milling_husk_bags))
    ));
    sb.push_str(&format!(
        "• {}: {}\n",
        i18n::summary_husk_out(lang),
        i18n::bags_fmt(lang, &formatters::format_bags(s.husk_out_bags))
    ));
    sb.push_str(&format!(
        "• {}: {}\n",
        i18n::summary_milling_count(lang),
        s.milling_count
    ));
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
            paddy_in_kg: 1000.0,
            paddy_in_bags: 20,
            milling_paddy_kg: 500.0,
            milling_paddy_bags: 10,
            milling_rice_kg: 325.0,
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
            "December 2026",
            "2026",
            &monthly,
            &yearly,
            &balances,
        );
        assert!(en.contains("Paddy Store"));
        assert!(en.contains("1,000 kg · 20 bags"));
        assert!(en.contains("325 kg"));

        let si = generate_report(
            Lang::Si,
            "2026-12-07",
            "දෙසැම්බර් 2026",
            "2026",
            &monthly,
            &yearly,
            &balances,
        );
        assert!(si.contains("වී ගබඩාව"));
        assert!(si.contains("සාරාංශ වාර්තාව"));
    }
}
