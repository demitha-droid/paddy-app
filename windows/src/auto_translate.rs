use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use chrono::Local;
use rusqlite::params;
use serde_json::Value;

use crate::db::StoreDb;
use crate::models::Lang;
use crate::winhttp;

const MAX_TEXT_LEN: usize = 500;
const FAIL_COOLDOWN_SECS: u64 = 60;
const HTTP_TIMEOUT_MS: i32 = 6_000;

/// Built-in offline bidirectional pairs (EN, SI) for instant zero-network translation
/// of Store Needs quick picks and core destinations.
const EXACT_PAIRS: &[(&str, &str)] = &[
    ("Aramaya", "ආරාමය"),
    ("Arama", "ආරාමය"),
    ("Kitchen", "මුළුතැන්ගෙය"),
    ("Store needs masks", "ගබඩාවට මුඛ ආවරණ (Masks) අවශ්‍යයි"),
    ("Need paddy bags", "වී මලු අවශ්‍යයි"),
    ("Need bag stitching thread", "මලු මහන නූල් අවශ්‍යයි"),
    ("Need machine oil / grease", "යන්ත්‍ර තෙල් / ග්‍රීස් අවශ්‍යයි"),
    ("Need cleaning supplies", "පිරිසිදු කිරීමේ ද්‍රව්‍ය අවශ්‍යයි"),
    ("Morning offering", "උදෑසන දානය"),
    ("Sent to Aramaya", "ආරාමයට යැව්වා"),
    ("Sent to Kitchen", "මුළුතැන්ගෙයට යැව්වා"),
    ("Spoiled / damaged", "නරක් වූ / හානි"),
    ("Given away", "ලබා දුන්නා"),
    ("Monthly alms", "මාසික දානය"),
    ("Katina", "කඨින පින්කම"),
    ("Poya day", "පෝය දිනය"),
    ("Special dana", "විශේෂ දානය"),
    ("Dakkhineyyo", "දක්ඛිණෙය්‍යෝ"),
];

enum FetchJob {
    Translate {
        text: String,
        source_lang: &'static str,
        target_lang: &'static str,
    },
}

enum FetchResult {
    Ok {
        text: String,
        target_lang: &'static str,
        translated: String,
    },
    Err {
        text: String,
        target_lang: &'static str,
    },
}

/// Display-only Sinhala <-> English auto-translator for user-entered text.
/// - Never mutates stored records, Firestore, or backups.
/// - Persists translations in the local SQLite `translation_cache` table.
/// - Deduplicates in-flight requests and applies a 60s failure cooldown when offline.
pub struct AutoTranslator {
    cache: HashMap<(String, String), String>,
    in_flight: HashSet<(String, String)>,
    failed_until: HashMap<(String, String), Instant>,
    job_tx: Sender<FetchJob>,
    res_rx: Receiver<FetchResult>,
}

impl AutoTranslator {
    pub fn new(db: &StoreDb) -> Self {
        let _ = Self::ensure_cache_table(db);
        let cache = Self::load_cache(db);

        let (job_tx, job_rx) = mpsc::channel::<FetchJob>();
        let (res_tx, res_rx) = mpsc::channel::<FetchResult>();

        thread::spawn(move || {
            while let Ok(job) = job_rx.recv() {
                let FetchJob::Translate {
                    text,
                    source_lang,
                    target_lang,
                } = job;
                match fetch_online_translation(&text, source_lang, target_lang) {
                    Some(translated) if !translated.is_empty() && translated != text => {
                        let _ = res_tx.send(FetchResult::Ok {
                            text,
                            target_lang,
                            translated,
                        });
                    }
                    _ => {
                        let _ = res_tx.send(FetchResult::Err { text, target_lang });
                    }
                }
            }
        });

        Self {
            cache,
            in_flight: HashSet::new(),
            failed_until: HashMap::new(),
            job_tx,
            res_rx,
        }
    }

    pub fn ensure_cache_table(db: &StoreDb) -> Result<(), String> {
        db.conn_exec(
            "CREATE TABLE IF NOT EXISTS translation_cache (
                src_text TEXT NOT NULL,
                target_lang TEXT NOT NULL,
                translated_text TEXT NOT NULL,
                updated_at INTEGER NOT NULL,
                PRIMARY KEY (src_text, target_lang)
            )",
        )
    }

    fn load_cache(db: &StoreDb) -> HashMap<(String, String), String> {
        let mut map = HashMap::new();
        if let Ok(rows) = db.load_translation_cache() {
            for (src, tl, tr) in rows {
                if !tr.trim().is_empty() {
                    map.insert((tl, src), tr);
                }
            }
        }
        map
    }

    /// Drains any completed background translations into the in-memory and SQLite caches.
    /// Returns `true` if at least one new translation arrived (caller should repaint).
    pub fn poll_results(&mut self, db: &mut StoreDb) -> bool {
        let mut changed = false;
        while let Ok(res) = self.res_rx.try_recv() {
            match res {
                FetchResult::Ok {
                    text,
                    target_lang,
                    translated,
                } => {
                    let key = (target_lang.to_string(), text.clone());
                    self.in_flight.remove(&key);
                    self.failed_until.remove(&key);
                    let now = Local::now().timestamp_millis();
                    let _ = db.save_translation_cache(&text, target_lang, &translated, now);
                    self.cache.insert(key, translated);
                    changed = true;
                }
                FetchResult::Err { text, target_lang } => {
                    let key = (target_lang.to_string(), text);
                    self.in_flight.remove(&key);
                    self.failed_until
                        .insert(key, Instant::now() + Duration::from_secs(FAIL_COOLDOWN_SECS));
                }
            }
        }
        changed
    }

    /// Returns display text for `raw` in `lang` synchronously (preset -> cache -> original),
    /// enqueuing a background online lookup if missing.
    pub fn display(&mut self, lang: Lang, raw: &str) -> String {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return String::new();
        }
        let target_lang = match lang {
            Lang::En => "en",
            Lang::Si => "si",
        };

        // 1. Offline exact preset & dropdown lookup
        if let Some(hit) = lookup_exact_preset(trimmed, target_lang) {
            return hit.to_string();
        }

        // 2. Check if translation is needed
        let Some(source_lang) = detect_needed_source_lang(trimmed, target_lang) else {
            return trimmed.to_string();
        };

        // 3. In-memory cache hit
        let key = (target_lang.to_string(), trimmed.to_string());
        if let Some(cached) = self.cache.get(&key) {
            return cached.clone();
        }

        // 4. Cooldown + deduped background request
        if let Some(until) = self.failed_until.get(&key) {
            if Instant::now() < *until {
                return trimmed.to_string();
            }
        }
        if self.in_flight.insert(key) {
            let _ = self.job_tx.send(FetchJob::Translate {
                text: trimmed.to_string(),
                source_lang,
                target_lang,
            });
        }
        trimmed.to_string()
    }
}

pub fn lookup_exact_preset(trimmed: &str, target_lang: &str) -> Option<&'static str> {
    let lower = trimmed.to_lowercase();
    for &(en, si) in EXACT_PAIRS {
        if lower == en.to_lowercase() || lower == si.to_lowercase() {
            return Some(if target_lang == "si" {
                si
            } else if en.eq_ignore_ascii_case("Arama") {
                "Aramaya"
            } else {
                en
            });
        }
    }
    None
}

pub fn detect_needed_source_lang(trimmed: &str, target_lang: &str) -> Option<&'static str> {
    let char_count = trimmed.chars().count();
    if char_count < 2 || char_count > MAX_TEXT_LEN {
        return None;
    }
    if trimmed.contains('@') && trimmed.contains('.') {
        return None;
    }
    if is_iso_date(trimmed) || is_number_or_unit(trimmed) {
        return None;
    }

    let has_si = trimmed.chars().any(|c| ('\u{0D80}'..='\u{0DFF}').contains(&c));
    let has_lat = trimmed.chars().any(|c| c.is_ascii_alphabetic());
    match target_lang {
        "en" if has_si => Some("si"),
        "si" if has_lat && !has_si => Some("en"),
        _ => None,
    }
}

fn is_iso_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b[0..4].iter().all(|c| c.is_ascii_digit())
        && b[5..7].iter().all(|c| c.is_ascii_digit())
        && b[8..10].iter().all(|c| c.is_ascii_digit())
}

fn is_number_or_unit(s: &str) -> bool {
    let lower = s.trim().to_lowercase();
    let stripped = lower
        .trim_end_matches("tons")
        .trim_end_matches("ton")
        .trim_end_matches("bags")
        .trim_end_matches("bag")
        .trim_end_matches("kwh")
        .trim_end_matches("kg")
        .trim_end_matches('g')
        .trim_end_matches('t')
        .trim_end_matches('%')
        .trim();
    !stripped.is_empty()
        && stripped
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '+' | '-' | ' ' | '/' | '(' | ')'))
}

pub fn url_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for byte in input.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push('%');
            out.push_str(&format!("{:02X}", byte));
        }
    }
    out
}

fn fetch_online_translation(text: &str, source_lang: &str, target_lang: &str) -> Option<String> {
    fetch_google_gtx(text, source_lang, target_lang)
        .or_else(|| fetch_mymemory(text, source_lang, target_lang))
}

fn fetch_google_gtx(text: &str, source_lang: &str, target_lang: &str) -> Option<String> {
    let q = url_encode(text);
    let url = format!(
        "https://translate.googleapis.com/translate_a/single?client=gtx&sl={}&tl={}&dt=t&q={}",
        source_lang, target_lang, q
    );
    let (status, body) = winhttp::http_request("GET", &url, None, None, HTTP_TIMEOUT_MS).ok()?;
    if status != 200 {
        return None;
    }
    parse_google_gtx_response(&body)
}

fn fetch_mymemory(text: &str, source_lang: &str, target_lang: &str) -> Option<String> {
    let q = url_encode(text);
    let pair = url_encode(&format!("{}|{}", source_lang, target_lang));
    let url = format!(
        "https://api.mymemory.translated.net/get?q={}&langpair={}",
        q, pair
    );
    let (status, body) = winhttp::http_request("GET", &url, None, None, HTTP_TIMEOUT_MS).ok()?;
    if status != 200 {
        return None;
    }
    parse_mymemory_response(&body)
}

pub fn parse_google_gtx_response(body: &str) -> Option<String> {
    let root: Value = serde_json::from_str(body).ok()?;
    let sentences = root.get(0)?.as_array()?;
    let mut out = String::new();
    for seg in sentences {
        if let Some(chunk) = seg.get(0).and_then(|v| v.as_str()) {
            out.push_str(chunk);
        }
    }
    let trimmed = out.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

pub fn parse_mymemory_response(body: &str) -> Option<String> {
    let root: Value = serde_json::from_str(body).ok()?;
    if root.get("responseStatus").and_then(|v| v.as_i64()) != Some(200) {
        return None;
    }
    let text = root
        .get("responseData")
        .and_then(|d| d.get("translatedText"))
        .and_then(|v| v.as_str())?
        .trim();
    let upper = text.to_uppercase();
    if text.is_empty()
        || upper.contains("MYMEMORY WARNING")
        || upper.contains("PLEASE SELECT TWO DISTINCT")
    {
        None
    } else {
        Some(text.to_string())
    }
}

// Keep unused params import quiet if clippy warns in release
#[allow(dead_code)]
fn _unused_params_check() {
    let _ = params![];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_presets_and_script_detection() {
        assert_eq!(
            lookup_exact_preset("Store needs masks", "si"),
            Some("ගබඩාවට මුඛ ආවරණ (Masks) අවශ්‍යයි")
        );
        assert_eq!(
            lookup_exact_preset("ගබඩාවට මුඛ ආවරණ (Masks) අවශ්‍යයි", "en"),
            Some("Store needs masks")
        );
        assert_eq!(lookup_exact_preset("Arama", "en"), Some("Aramaya"));
        assert_eq!(lookup_exact_preset("ආරාමය", "en"), Some("Aramaya"));
        assert_eq!(lookup_exact_preset("Kitchen", "si"), Some("මුළුතැන්ගෙය"));

        assert_eq!(detect_needed_source_lang("වී මලු", "en"), Some("si"));
        assert_eq!(detect_needed_source_lang("Need masks", "en"), None);
        assert_eq!(detect_needed_source_lang("Need masks", "si"), Some("en"));
        assert_eq!(detect_needed_source_lang("වී මලු", "si"), None);
        assert_eq!(detect_needed_source_lang("a@b.com", "si"), None);
        assert_eq!(detect_needed_source_lang("2026-12-21", "si"), None);
        assert_eq!(detect_needed_source_lang("250 kg", "si"), None);
    }

    #[test]
    fn test_url_encode_and_response_parsers() {
        assert_eq!(url_encode("hello world"), "hello%20world");
        let gtx = r#"[[["Bought 2 boxes","පෙට්ටි 2ක් ගත්තා",null,null,10],[" today"," අද",null,null,10]],null,"si"]"#;
        assert_eq!(
            parse_google_gtx_response(gtx).as_deref(),
            Some("Bought 2 boxes today")
        );
        let mm = r#"{"responseData":{"translatedText":"Need masks"},"responseStatus":200}"#;
        assert_eq!(parse_mymemory_response(mm).as_deref(), Some("Need masks"));
        let warn = r#"{"responseData":{"translatedText":"MYMEMORY WARNING: quota"},"responseStatus":200}"#;
        assert_eq!(parse_mymemory_response(warn), None);
    }
}
