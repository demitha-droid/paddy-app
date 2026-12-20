use crate::models::Lang;
use crate::validation::round_kg;
use chrono::{Datelike, Local, NaiveDate, Weekday};

pub fn today_iso() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}

pub fn format_header_date(lang: Lang, date: NaiveDate) -> String {
    let wd = match (lang, date.weekday()) {
        (Lang::En, Weekday::Mon) => "Mon",
        (Lang::En, Weekday::Tue) => "Tue",
        (Lang::En, Weekday::Wed) => "Wed",
        (Lang::En, Weekday::Thu) => "Thu",
        (Lang::En, Weekday::Fri) => "Fri",
        (Lang::En, Weekday::Sat) => "Sat",
        (Lang::En, Weekday::Sun) => "Sun",
        (Lang::Si, Weekday::Mon) => "සඳු",
        (Lang::Si, Weekday::Tue) => "අඟ",
        (Lang::Si, Weekday::Wed) => "බදා",
        (Lang::Si, Weekday::Thu) => "බ්‍රහ",
        (Lang::Si, Weekday::Fri) => "සිකු",
        (Lang::Si, Weekday::Sat) => "සෙන",
        (Lang::Si, Weekday::Sun) => "ඉරි",
    };
    let month = month_short(lang, date.month());
    match lang {
        Lang::En => format!("{}, {} {} {}", wd, date.day(), month, date.year()),
        Lang::Si => format!("{}, {} {} {}", wd, date.year(), month, date.day()),
    }
}

pub fn month_short(lang: Lang, month: u32) -> &'static str {
    match (lang, month) {
        (Lang::En, 1) => "Jan",
        (Lang::En, 2) => "Feb",
        (Lang::En, 3) => "Mar",
        (Lang::En, 4) => "Apr",
        (Lang::En, 5) => "May",
        (Lang::En, 6) => "Jun",
        (Lang::En, 7) => "Jul",
        (Lang::En, 8) => "Aug",
        (Lang::En, 9) => "Sep",
        (Lang::En, 10) => "Oct",
        (Lang::En, 11) => "Nov",
        (Lang::En, 12) => "Dec",
        (Lang::Si, 1) => "ජන.",
        (Lang::Si, 2) => "පෙබ.",
        (Lang::Si, 3) => "මාර්.",
        (Lang::Si, 4) => "අප්‍රේ.",
        (Lang::Si, 5) => "මැයි",
        (Lang::Si, 6) => "ජූනි",
        (Lang::Si, 7) => "ජූලි",
        (Lang::Si, 8) => "අගෝ.",
        (Lang::Si, 9) => "සැප්.",
        (Lang::Si, 10) => "ඔක්.",
        (Lang::Si, 11) => "නොවැ.",
        (Lang::Si, 12) => "දෙසැ.",
        _ => "",
    }
}

pub fn month_full(lang: Lang, month: u32) -> &'static str {
    match (lang, month) {
        (Lang::En, 1) => "January",
        (Lang::En, 2) => "February",
        (Lang::En, 3) => "March",
        (Lang::En, 4) => "April",
        (Lang::En, 5) => "May",
        (Lang::En, 6) => "June",
        (Lang::En, 7) => "July",
        (Lang::En, 8) => "August",
        (Lang::En, 9) => "September",
        (Lang::En, 10) => "October",
        (Lang::En, 11) => "November",
        (Lang::En, 12) => "December",
        (Lang::Si, 1) => "ජනවාරි",
        (Lang::Si, 2) => "පෙබරවාරි",
        (Lang::Si, 3) => "මාර්තු",
        (Lang::Si, 4) => "අප්‍රේල්",
        (Lang::Si, 5) => "මැයි",
        (Lang::Si, 6) => "ජූනි",
        (Lang::Si, 7) => "ජූලි",
        (Lang::Si, 8) => "අගෝස්තු",
        (Lang::Si, 9) => "සැප්තැම්බර්",
        (Lang::Si, 10) => "ඔක්තෝබර්",
        (Lang::Si, 11) => "නොවැම්බර්",
        (Lang::Si, 12) => "දෙසැම්බර්",
        _ => "",
    }
}

pub fn format_commas_int(n: i64) -> String {
    let neg = n < 0;
    let s = n.unsigned_abs().to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3 + 1);
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    if neg {
        out.push('-');
    }
    out.chars().rev().collect()
}

pub fn format_kg(kg: f64) -> String {
    let clean = round_kg(kg);
    if clean == 0.0 {
        return "0".to_string();
    }
    let neg = clean < 0.0;
    let abs = clean.abs();
    let whole = abs.trunc() as i64;
    let millis = ((abs - whole as f64) * 1000.0).round() as i64;
    let mut base = if neg {
        format!("-{}", format_commas_int(whole))
    } else {
        format_commas_int(whole)
    };
    if millis > 0 {
        let frac = format!("{:03}", millis);
        let trimmed = frac.trim_end_matches('0');
        base.push('.');
        base.push_str(trimmed);
    }
    base
}

pub fn format_signed_kg(kg: f64) -> String {
    let clean = round_kg(kg);
    if clean > 0.0 {
        format!("+{}", format_kg(clean))
    } else if clean < 0.0 {
        format!("-{}", format_kg(clean.abs()))
    } else {
        "0".to_string()
    }
}

#[allow(dead_code)]
pub fn format_tons(kg: f64) -> String {
    let tons = round_kg(kg) / 1000.0;
    let neg = tons < 0.0;
    let abs = tons.abs();
    let cents = (abs * 100.0).round() as i64;
    let whole = cents / 100;
    let frac = cents % 100;
    if neg {
        format!("-{}.{:02}", format_commas_int(whole), frac)
    } else {
        format!("{}.{:02}", format_commas_int(whole), frac)
    }
}

pub fn format_kg_unit(kg: f64) -> String {
    format!("{} kg", format_kg(kg))
}

pub fn format_signed_kg_unit(kg: f64) -> String {
    format!("{} kg", format_signed_kg(kg))
}

pub fn format_bags(bags: i64) -> String {
    format_commas_int(bags)
}

pub fn format_signed_bags(bags: i64) -> String {
    if bags > 0 {
        format!("+{}", format_bags(bags))
    } else if bags < 0 {
        format!("-{}", format_bags(bags.abs()))
    } else {
        "0".to_string()
    }
}

pub fn format_plain_kg_input(kg: f64) -> String {
    let clean = round_kg(kg);
    if clean == 0.0 {
        "0".to_string()
    } else if (clean - clean.trunc()).abs() < 1e-9 {
        format!("{}", clean.trunc() as i64)
    } else {
        format!("{}", clean)
    }
}

pub fn format_date_range(start: Option<&str>, end: Option<&str>) -> String {
    let s = start.map(str::trim).unwrap_or("");
    let e = end.map(str::trim).unwrap_or("");
    match (s.is_empty(), e.is_empty()) {
        (true, true) => "—".to_string(),
        (true, false) => e.to_string(),
        (false, true) => s.to_string(),
        (false, false) if s == e => s.to_string(),
        (false, false) => format!("{} – {}", s, e),
    }
}

pub fn format_approx_bags(kg: f64) -> i64 {
    let clean = round_kg(kg);
    if clean <= 0.0 {
        0
    } else {
        (clean / 50.0).round() as i64
    }
}

pub fn format_kwh(kwh: f64) -> String {
    format!("{} kWh", format_kg(kwh))
}
