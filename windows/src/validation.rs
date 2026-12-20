use crate::formatters;
use crate::i18n;
use crate::models::Lang;
use chrono::NaiveDate;

pub const MAX_KG: f64 = 1_000_000.0;
pub const MAX_BAGS: i64 = 100_000;
pub const MAX_KWH: f64 = 10_000_000.0;
pub const EPSILON: f64 = 1e-6;

pub fn round_kg(value: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    let rounded = (value * 1000.0).round() / 1000.0;
    if rounded.abs() < EPSILON {
        0.0
    } else {
        rounded
    }
}

pub fn is_valid_iso_date(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.len() != 10 {
        return false;
    }
    NaiveDate::parse_from_str(trimmed, "%Y-%m-%d").is_ok()
}

pub fn parse_date(raw: &str, label: &str, lang: Lang) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(i18n::err_required(lang, label));
    }
    if !is_valid_iso_date(trimmed) {
        return Err(i18n::err_date_format(lang, label));
    }
    Ok(trimmed.to_string())
}

pub fn parse_positive_kg(raw: &str, label: &str, lang: Lang) -> Result<f64, String> {
    parse_kg_inner(raw, label, false, false, lang)
}

pub fn parse_non_negative_kg(
    raw: &str,
    label: &str,
    allow_empty_as_zero: bool,
    lang: Lang,
) -> Result<f64, String> {
    parse_kg_inner(raw, label, true, allow_empty_as_zero, lang)
}

fn parse_kg_inner(
    raw: &str,
    label: &str,
    allow_zero: bool,
    allow_empty_as_zero: bool,
    lang: Lang,
) -> Result<f64, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return if allow_empty_as_zero {
            Ok(0.0)
        } else {
            Err(i18n::err_required(lang, label))
        };
    }
    let parsed: f64 = trimmed
        .parse()
        .map_err(|_| i18n::err_valid_number(lang, label))?;
    if !parsed.is_finite() {
        return Err(i18n::err_valid_number(lang, label));
    }
    if parsed < 0.0 {
        return Err(i18n::err_negative(lang, label));
    }
    if let Some(dot) = trimmed.find('.') {
        if trimmed.len() - dot - 1 > 3 {
            return Err(i18n::err_decimal_places(lang, label));
        }
    }
    if parsed > MAX_KG + EPSILON {
        return Err(i18n::err_max_kg(lang, label, &formatters::format_kg(MAX_KG)));
    }
    let rounded = round_kg(parsed);
    if !allow_zero && rounded <= 0.0 {
        return Err(i18n::err_gt_zero(lang, label));
    }
    Ok(rounded)
}

pub fn parse_positive_bags(raw: &str, label: &str, lang: Lang) -> Result<i64, String> {
    parse_bags_inner(raw, label, false, false, lang)
}

pub fn parse_non_negative_bags(
    raw: &str,
    label: &str,
    allow_empty_as_zero: bool,
    lang: Lang,
) -> Result<i64, String> {
    parse_bags_inner(raw, label, true, allow_empty_as_zero, lang)
}

fn parse_bags_inner(
    raw: &str,
    label: &str,
    allow_zero: bool,
    allow_empty_as_zero: bool,
    lang: Lang,
) -> Result<i64, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return if allow_empty_as_zero {
            Ok(0)
        } else {
            Err(i18n::err_required(lang, label))
        };
    }
    let parsed: i64 = trimmed
        .parse()
        .map_err(|_| i18n::err_whole_number(lang, label))?;
    if parsed < 0 {
        return Err(i18n::err_negative(lang, label));
    }
    if !allow_zero && parsed == 0 {
        return Err(i18n::err_gt_zero(lang, label));
    }
    if parsed > MAX_BAGS {
        return Err(i18n::err_max_bags(lang, label, &formatters::format_bags(MAX_BAGS)));
    }
    Ok(parsed)
}

pub fn parse_required_text(
    raw: &str,
    label: &str,
    max_len: usize,
    lang: Lang,
) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(i18n::err_required(lang, label));
    }
    if trimmed.chars().count() > max_len {
        return Err(i18n::err_max_len(lang, label, max_len));
    }
    Ok(trimmed.to_string())
}

pub fn parse_optional_text(raw: &str, max_len: usize) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let truncated: String = trimmed.chars().take(max_len).collect();
    Some(truncated)
}

pub fn parse_optional_date(raw: &str, label: &str, lang: Lang) -> Result<Option<String>, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    parse_date(trimmed, label, lang).map(Some)
}

pub fn parse_optional_non_negative_kg(
    raw: &str,
    label: &str,
    lang: Lang,
) -> Result<Option<f64>, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    parse_non_negative_kg(trimmed, label, false, lang).map(Some)
}

pub fn parse_optional_non_negative_bags(
    raw: &str,
    label: &str,
    lang: Lang,
) -> Result<Option<i64>, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    parse_non_negative_bags(trimmed, label, false, lang).map(Some)
}

pub fn parse_optional_meter_reading(
    raw: &str,
    label: &str,
    lang: Lang,
) -> Result<Option<f64>, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let parsed: f64 = trimmed
        .parse()
        .map_err(|_| i18n::err_valid_number(lang, label))?;
    if !parsed.is_finite() {
        return Err(i18n::err_valid_number(lang, label));
    }
    if parsed < 0.0 {
        return Err(i18n::err_negative(lang, label));
    }
    if let Some(dot) = trimmed.find('.') {
        if trimmed.len() - dot - 1 > 3 {
            return Err(i18n::err_decimal_places(lang, label));
        }
    }
    if parsed > MAX_KWH + EPSILON {
        return Err(i18n::err_max_kwh(lang, label, &formatters::format_kg(MAX_KWH)));
    }
    Ok(Some(round_kg(parsed)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validation_rules_match_android() {
        assert!(is_valid_iso_date("2026-02-28"));
        assert!(!is_valid_iso_date("2026-02-30"));
        assert!(!is_valid_iso_date("2026/02/28"));

        assert_eq!(
            parse_positive_kg("12.345", "Weight", Lang::En).unwrap(),
            12.345
        );
        assert!(parse_positive_kg("12.3456", "Weight", Lang::En).is_err());
        assert!(parse_positive_kg("0", "Weight", Lang::En).is_err());
        assert_eq!(
            parse_non_negative_kg("", "Broken", true, Lang::En).unwrap(),
            0.0
        );
        assert!(parse_positive_bags("5.5", "Bags", Lang::En).is_err());
        assert_eq!(parse_optional_text("   ", 50), None);
        assert_eq!(
            parse_optional_text("  Donor Note  ", 50).as_deref(),
            Some("Donor Note")
        );
    }
}
