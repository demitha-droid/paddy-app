use crate::models::{
    AramayaNeedStatus, AramayaRiceNeed, BackupSnapshot, Commodity, LedgerEntry, LedgerKind,
    MeterReading, MillingRecord, NoticePriority, NoticeStatus, StoreNotice,
};
use crate::validation::{self, EPSILON, MAX_BAGS, MAX_KG, MAX_KWH};
use chrono::Local;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

pub const APP_ID: &str = "PaddyStore";
pub const FORMAT_VERSION: i64 = 9;
pub const MAX_BACKUP_BYTES: usize = 16 * 1024 * 1024;

fn fmt_java_double(v: f64) -> String {
    let r = validation::round_kg(v);
    if r == 0.0 {
        "0.0".to_string()
    } else if r.fract() == 0.0 {
        format!("{:.1}", r)
    } else {
        r.to_string()
    }
}

fn fmt_opt_double(v: Option<f64>) -> String {
    match v {
        Some(d) => fmt_java_double(d),
        None => "~".to_string(),
    }
}

fn fmt_opt_i64(v: Option<i64>) -> String {
    match v {
        Some(n) => n.to_string(),
        None => "~".to_string(),
    }
}

fn escape_field(v: Option<&str>) -> String {
    match v {
        None => "~".to_string(),
        Some(s) => s
            .replace('\\', "\\\\")
            .replace('|', "\\p")
            .replace('\n', "\\n"),
    }
}

pub fn compute_checksum(
    version: i64,
    millings: &[MillingRecord],
    ledger: &[LedgerEntry],
    notices: &[StoreNotice],
    meter_readings: &[MeterReading],
    aramaya_needs: &[AramayaRiceNeed],
) -> String {
    let mut sb = String::with_capacity(
        256 + (millings.len()
            + ledger.len()
            + notices.len()
            + meter_readings.len()
            + aramaya_needs.len())
            * 64,
    );
    sb.push_str(&format!(
        "{}|{}|{}|{}",
        APP_ID,
        version,
        millings.len(),
        ledger.len()
    ));
    if version >= 4 {
        sb.push('|');
        sb.push_str(&notices.len().to_string());
    }
    if version >= 5 {
        sb.push('|');
        sb.push_str(&meter_readings.len().to_string());
    }
    if version >= 6 {
        sb.push('|');
        sb.push_str(&aramaya_needs.len().to_string());
    }
    sb.push('\n');
    for m in millings {
        sb.push_str(&format!(
            "M|{}|{}|{}|{}|{}|{}|{}|{}",
            m.id,
            escape_field(m.date.as_deref()),
            fmt_opt_double(m.paddy_kg),
            fmt_opt_i64(m.paddy_bags),
            fmt_opt_double(m.rice_kg),
            fmt_opt_double(m.broken_kg),
            fmt_opt_i64(m.husk_bags),
            if m.service_done { 1 } else { 0 }
        ));
        if version >= 3 {
            sb.push('|');
            sb.push_str(&escape_field(m.end_date.as_deref()));
            sb.push('|');
            sb.push_str(&escape_field(m.variety.as_deref()));
            sb.push('|');
            sb.push_str(&fmt_opt_double(m.meter_start));
            sb.push('|');
            sb.push_str(&fmt_opt_double(m.meter_end));
        }
        sb.push('\n');
    }
    for e in ledger {
        sb.push_str(&format!(
            "L|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            e.id,
            escape_field(e.date.as_deref()),
            e.commodity.db_value(),
            fmt_opt_double(e.delta_kg),
            fmt_opt_i64(e.delta_bags),
            e.kind.db_value(),
            escape_field(e.variety.as_deref()),
            escape_field(e.harvest_date.as_deref()),
            escape_field(e.destination.as_deref()),
            escape_field(e.note.as_deref()),
            e.milling_id
                .map(|id| id.to_string())
                .unwrap_or_else(|| "~".to_string())
        ));
        if version >= 2 {
            sb.push('|');
            sb.push_str(&escape_field(e.donor_name.as_deref()));
            sb.push('|');
            sb.push_str(&escape_field(e.donor_phone.as_deref()));
            sb.push('|');
            sb.push_str(&escape_field(e.donor_address.as_deref()));
        }
        sb.push('\n');
    }
    if version >= 4 {
        for n in notices {
            sb.push_str(&format!(
                "N|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
                escape_field(Some(&n.id)),
                escape_field(Some(&n.title)),
                escape_field(n.note.as_deref()),
                n.priority.db_value(),
                n.status.db_value(),
                escape_field(n.created_by.as_deref()),
                n.created_at,
                n.updated_at,
                escape_field(n.resolved_by.as_deref()),
                fmt_opt_i64(n.resolved_at)
            ));
            if version >= 8 {
                sb.push('|');
                sb.push_str(&escape_field(n.resolved_note.as_deref()));
            }
            sb.push('\n');
        }
    }
    if version >= 5 {
        for mr in meter_readings {
            sb.push_str(&format!(
                "K|{}|{}|{}|{}|{}|{}|{}|{}",
                escape_field(Some(&mr.id)),
                escape_field(Some(&mr.start_date)),
                escape_field(mr.end_date.as_deref()),
                fmt_opt_double(mr.meter_start),
                fmt_opt_double(mr.meter_end),
                fmt_java_double(mr.kwh),
                escape_field(mr.note.as_deref()),
                mr.updated_at
            ));
            if version >= 7 {
                sb.push('|');
                sb.push_str(&fmt_opt_double(mr.rice_kg));
            }
            sb.push('\n');
        }
    }
    if version >= 6 {
        for an in aramaya_needs {
            sb.push_str(&format!(
                "A|{}|{}|{}|{}|{}",
                escape_field(Some(&an.id)),
                fmt_java_double(an.kg),
                escape_field(an.date.as_deref()),
                escape_field(an.note.as_deref()),
                an.updated_at
            ));
            if version >= 9 {
                sb.push('|');
                sb.push_str(an.status.db_value());
                sb.push('|');
                sb.push_str(an.priority.db_value());
                sb.push('|');
                sb.push_str(&escape_field(an.due_date.as_deref()));
                sb.push('|');
                sb.push_str(&escape_field(an.variety.as_deref()));
                sb.push('|');
                sb.push_str(&escape_field(an.requested_by.as_deref()));
                sb.push('|');
                sb.push_str(&fmt_opt_double(an.fulfilled_kg));
                sb.push('|');
                sb.push_str(&escape_field(an.fulfilled_date.as_deref()));
                sb.push('|');
                sb.push_str(&escape_field(an.fulfilled_by.as_deref()));
                sb.push('|');
                sb.push_str(&fmt_opt_i64(an.fulfilled_at));
                sb.push('|');
                sb.push_str(&escape_field(an.fulfilled_note.as_deref()));
            }
            sb.push('\n');
        }
    }
    let digest = Sha256::digest(sb.as_bytes());
    hex::encode(digest)
}

pub fn encode_snapshot(snapshot: &BackupSnapshot) -> String {
    let mut sorted_millings = snapshot.millings.clone();
    sorted_millings.sort_by_key(|m| m.id);
    let mut sorted_ledger = snapshot.ledger_entries.clone();
    sorted_ledger.sort_by_key(|e| e.id);
    let mut sorted_notices = snapshot.notices.clone();
    sorted_notices.sort_by(|a, b| a.id.cmp(&b.id));
    let mut sorted_meters = snapshot.meter_readings.clone();
    sorted_meters.sort_by(|a, b| a.id.cmp(&b.id));
    let mut sorted_aramaya = snapshot.aramaya_needs.clone();
    sorted_aramaya.sort_by(|a, b| a.id.cmp(&b.id));

    let checksum = compute_checksum(
        FORMAT_VERSION,
        &sorted_millings,
        &sorted_ledger,
        &sorted_notices,
        &sorted_meters,
        &sorted_aramaya,
    );

    let milling_arr: Vec<Value> = sorted_millings
        .iter()
        .map(|m| {
            json!({
                "id": m.id,
                "date": m.date,
                "end_date": m.end_date,
                "variety": m.variety,
                "paddy_kg": m.paddy_kg.map(validation::round_kg),
                "paddy_bags": m.paddy_bags,
                "rice_kg": m.rice_kg.map(validation::round_kg),
                "broken_kg": m.broken_kg.map(validation::round_kg),
                "husk_bags": m.husk_bags,
                "meter_start": m.meter_start.map(validation::round_kg),
                "meter_end": m.meter_end.map(validation::round_kg),
                "service_done": if m.service_done { 1 } else { 0 }
            })
        })
        .collect();

    let ledger_arr: Vec<Value> = sorted_ledger
        .iter()
        .map(|e| {
            json!({
                "id": e.id,
                "date": e.date,
                "commodity": e.commodity.db_value(),
                "delta_kg": e.delta_kg.map(validation::round_kg),
                "delta_bags": e.delta_bags,
                "kind": e.kind.db_value(),
                "variety": e.variety,
                "harvest_date": e.harvest_date,
                "destination": e.destination,
                "note": e.note,
                "milling_id": e.milling_id,
                "donor_name": e.donor_name,
                "donor_phone": e.donor_phone,
                "donor_address": e.donor_address
            })
        })
        .collect();

    let notices_arr: Vec<Value> = sorted_notices
        .iter()
        .map(|n| {
            json!({
                "id": n.id,
                "title": n.title,
                "note": n.note,
                "priority": n.priority.db_value(),
                "status": n.status.db_value(),
                "created_by": n.created_by,
                "created_at": n.created_at,
                "updated_at": n.updated_at,
                "resolved_by": n.resolved_by,
                "resolved_at": n.resolved_at,
                "resolved_note": n.resolved_note
            })
        })
        .collect();

    let meter_arr: Vec<Value> = sorted_meters
        .iter()
        .map(|mr| {
            json!({
                "id": mr.id,
                "start_date": mr.start_date,
                "end_date": mr.end_date,
                "meter_start": mr.meter_start.map(validation::round_kg),
                "meter_end": mr.meter_end.map(validation::round_kg),
                "kwh": validation::round_kg(mr.kwh),
                "rice_kg": mr.rice_kg.map(validation::round_kg),
                "note": mr.note,
                "updated_at": mr.updated_at
            })
        })
        .collect();

    let aramaya_arr: Vec<Value> = sorted_aramaya
        .iter()
        .map(|an| {
            json!({
                "id": an.id,
                "kg": validation::round_kg(an.kg),
                "date": an.date,
                "note": an.note,
                "updated_at": an.updated_at,
                "status": an.status.db_value(),
                "priority": an.priority.db_value(),
                "due_date": an.due_date,
                "variety": an.variety,
                "requested_by": an.requested_by,
                "fulfilled_kg": an.fulfilled_kg.map(validation::round_kg),
                "fulfilled_date": an.fulfilled_date,
                "fulfilled_by": an.fulfilled_by,
                "fulfilled_at": an.fulfilled_at,
                "fulfilled_note": an.fulfilled_note
            })
        })
        .collect();

    let root = json!({
        "app": APP_ID,
        "version": FORMAT_VERSION,
        "exported_at": Local::now().format("%Y-%m-%dT%H:%M:%S").to_string(),
        "checksum_sha256": checksum,
        "milling": milling_arr,
        "ledger": ledger_arr,
        "notices": notices_arr,
        "meter_readings": meter_arr,
        "aramaya_needs": aramaya_arr,
    });
    serde_json::to_string_pretty(&root).unwrap_or_default()
}

pub fn decode_and_validate(raw_json: &str) -> Result<BackupSnapshot, String> {
    if raw_json.trim().is_empty() {
        return Err("Backup file is empty.".to_string());
    }
    if raw_json.len() > MAX_BACKUP_BYTES {
        return Err("Backup file is too large.".to_string());
    }

    let root_val: Value = serde_json::from_str(raw_json)
        .map_err(|_| "Invalid backup file: not valid JSON.".to_string())?;
    let root = root_val
        .as_object()
        .ok_or_else(|| "Invalid backup file: expected JSON object.".to_string())?;

    if root.get("app").and_then(|v| v.as_str()) != Some(APP_ID) {
        return Err("Invalid backup file: not a Paddy Store backup.".to_string());
    }
    let version = root
        .get("version")
        .and_then(|v| v.as_i64())
        .ok_or_else(|| "Unsupported backup version (-1).".to_string())?;
    if version != 1 && version != 2 && version != 3 && version != 4 && version != 5 && version != 6 && version != 7 && version != 8 && version != FORMAT_VERSION {
        return Err(format!("Unsupported backup version ({}).", version));
    }

    let expected_checksum = root
        .get("checksum_sha256")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_lowercase();
    if expected_checksum.len() != 64 {
        return Err("Backup integrity check failed: missing or invalid checksum.".to_string());
    }

    let milling_arr = root
        .get("milling")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "Invalid backup file: missing 'milling' table.".to_string())?;
    let ledger_arr = root
        .get("ledger")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "Invalid backup file: missing 'ledger' table.".to_string())?;

    let mut millings = Vec::with_capacity(milling_arr.len());
    let mut milling_ids = HashSet::with_capacity(milling_arr.len());
    for (i, item) in milling_arr.iter().enumerate() {
        let obj = item
            .as_object()
            .ok_or_else(|| format!("Invalid milling record at index {}.", i))?;
        let rec = parse_milling_obj(obj, i, version)?;
        if !milling_ids.insert(rec.id) {
            return Err(format!("Invalid backup: duplicate milling id {}.", rec.id));
        }
        millings.push(rec);
    }

    let mut ledger_entries = Vec::with_capacity(ledger_arr.len());
    let mut ledger_ids = HashSet::with_capacity(ledger_arr.len());
    for (i, item) in ledger_arr.iter().enumerate() {
        let obj = item
            .as_object()
            .ok_or_else(|| format!("Invalid ledger record at index {}.", i))?;
        let entry = parse_ledger_obj(obj, i, version)?;
        if !ledger_ids.insert(entry.id) {
            return Err(format!("Invalid backup: duplicate ledger id {}.", entry.id));
        }
        ledger_entries.push(entry);
    }

    millings.sort_by_key(|m| m.id);
    ledger_entries.sort_by_key(|e| e.id);

    let includes_notices = version >= 4;
    let mut notices = Vec::new();
    if includes_notices {
        let notices_arr = root
            .get("notices")
            .and_then(|v| v.as_array())
            .ok_or_else(|| "Invalid backup file: missing 'notices' table.".to_string())?;
        let mut notice_ids = HashSet::with_capacity(notices_arr.len());
        for (i, item) in notices_arr.iter().enumerate() {
            let obj = item
                .as_object()
                .ok_or_else(|| format!("Invalid notice record at index {}.", i))?;
            let id = opt_nullable_string(obj, "id")
                .ok_or_else(|| format!("Invalid notice id at row {}.", i))?;
            if !notice_ids.insert(id.clone()) {
                return Err(format!("Invalid backup: duplicate notice id {}.", id));
            }
            let title = opt_nullable_string(obj, "title")
                .ok_or_else(|| format!("Invalid notice title at row {}.", i))?;
            if title.chars().count() > 120 {
                return Err(format!("Notice title too long at row {}.", i));
            }
            let note = opt_nullable_string(obj, "note");
            if let Some(ref nt) = note {
                if nt.chars().count() > 500 {
                    return Err(format!("Notice note too long at row {}.", i));
                }
            }
            let created_at = opt_strict_i64(obj, "created_at")
                .ok_or_else(|| format!("Invalid notice created_at at row {}.", i))?;
            let updated_at = opt_strict_i64(obj, "updated_at")
                .ok_or_else(|| format!("Invalid notice updated_at at row {}.", i))?;
            let resolved_at = match obj.get("resolved_at") {
                None => None,
                Some(v) if v.is_null() => None,
                Some(_) => Some(
                    opt_strict_i64(obj, "resolved_at")
                        .ok_or_else(|| format!("Invalid notice resolved_at at row {}.", i))?,
                ),
            };
            let resolved_note = if version >= 8 {
                let rn = opt_nullable_string(obj, "resolved_note");
                if let Some(ref text) = rn {
                    if text.chars().count() > 500 {
                        return Err(format!("Notice resolved_note too long at row {}.", i));
                    }
                }
                rn
            } else {
                None
            };
            notices.push(StoreNotice {
                id,
                title,
                note,
                priority: NoticePriority::from_db(
                    obj.get("priority").and_then(|v| v.as_str()).unwrap_or("NORMAL"),
                ),
                status: NoticeStatus::from_db(
                    obj.get("status").and_then(|v| v.as_str()).unwrap_or("OPEN"),
                ),
                created_by: opt_nullable_string(obj, "created_by"),
                created_at,
                updated_at,
                resolved_by: opt_nullable_string(obj, "resolved_by"),
                resolved_at,
                resolved_note,
            });
        }
        notices.sort_by(|a, b| a.id.cmp(&b.id));
    }

    let mut meter_readings = Vec::new();
    let includes_meter_readings = version >= 5;
    if includes_meter_readings {
        let mr_arr = root
            .get("meter_readings")
            .and_then(|v| v.as_array())
            .ok_or_else(|| "Invalid backup file: missing 'meter_readings' table.".to_string())?;
        let mut mr_ids = HashSet::with_capacity(mr_arr.len());
        for (i, item) in mr_arr.iter().enumerate() {
            let obj = item
                .as_object()
                .ok_or_else(|| format!("Invalid meter reading record at index {}.", i))?;
            let id = opt_nullable_string(obj, "id")
                .ok_or_else(|| format!("Invalid meter reading id at row {}.", i))?;
            if !mr_ids.insert(id.clone()) {
                return Err(format!("Invalid backup: duplicate meter reading id {}.", id));
            }
            let start_date = opt_nullable_string(obj, "start_date")
                .ok_or_else(|| format!("Invalid meter reading start_date at row {}.", i))?;
            if !validation::is_valid_iso_date(&start_date) {
                return Err(format!("Invalid meter reading start_date at row {}.", i));
            }
            let end_date = opt_nullable_string(obj, "end_date");
            if let Some(ref ed) = end_date {
                if !validation::is_valid_iso_date(ed) {
                    return Err(format!("Invalid meter reading end_date at row {}.", i));
                }
            }
            let meter_start = opt_finite_f64(obj, "meter_start");
            let meter_end = opt_finite_f64(obj, "meter_end");
            let kwh = opt_finite_f64(obj, "kwh")
                .ok_or_else(|| format!("Invalid meter reading kwh at row {}.", i))?;
            if kwh <= 0.0 || kwh > MAX_KWH {
                return Err(format!("Invalid meter reading kwh value at row {}.", i));
            }
            let rice_kg = if version >= 7 {
                match opt_finite_f64(obj, "rice_kg") {
                    Some(v) if v < 0.0 || v > MAX_KG => {
                        return Err(format!("Invalid meter reading rice_kg value at row {}.", i));
                    }
                    Some(v) => Some(validation::round_kg(v)),
                    None => None,
                }
            } else {
                None
            };
            let note = opt_nullable_string(obj, "note");
            if let Some(ref nt) = note {
                if nt.chars().count() > 300 {
                    return Err(format!("Meter reading note too long at row {}.", i));
                }
            }
            let updated_at = opt_strict_i64(obj, "updated_at").unwrap_or(0);
            meter_readings.push(MeterReading {
                id,
                start_date,
                end_date,
                meter_start,
                meter_end,
                kwh: validation::round_kg(kwh),
                rice_kg,
                note,
                updated_at,
            });
        }
        meter_readings.sort_by(|a, b| a.id.cmp(&b.id));
    }

    let mut aramaya_needs = Vec::new();
    let includes_aramaya_needs = version >= 6;
    if includes_aramaya_needs {
        let an_arr = root
            .get("aramaya_needs")
            .and_then(|v| v.as_array())
            .ok_or_else(|| "Invalid backup file: missing 'aramaya_needs' table.".to_string())?;
        let mut an_ids = HashSet::with_capacity(an_arr.len());
        for (i, item) in an_arr.iter().enumerate() {
            let obj = item
                .as_object()
                .ok_or_else(|| format!("Invalid Aramaya rice need record at index {}.", i))?;
            let id = opt_nullable_string(obj, "id")
                .ok_or_else(|| format!("Invalid Aramaya rice need id at row {}.", i))?;
            if !an_ids.insert(id.clone()) {
                return Err(format!("Invalid backup: duplicate Aramaya rice need id {}.", id));
            }
            let kg = opt_finite_f64(obj, "kg")
                .ok_or_else(|| format!("Invalid Aramaya rice need kg at row {}.", i))?;
            if kg <= 0.0 || kg > MAX_KG {
                return Err(format!("Invalid Aramaya rice need kg value at row {}.", i));
            }
            let date = opt_nullable_string(obj, "date");
            if let Some(ref d) = date {
                if !validation::is_valid_iso_date(d) {
                    return Err(format!("Invalid Aramaya rice need date at row {}.", i));
                }
            }
            let note = opt_nullable_string(obj, "note");
            if let Some(ref nt) = note {
                if nt.chars().count() > 300 {
                    return Err(format!("Aramaya rice need note too long at row {}.", i));
                }
            }
            let updated_at = opt_strict_i64(obj, "updated_at").unwrap_or(0);
            let status = if version >= 9 {
                AramayaNeedStatus::from_db(
                    obj.get("status").and_then(|v| v.as_str()).unwrap_or("OPEN"),
                )
            } else {
                AramayaNeedStatus::Open
            };
            let priority = if version >= 9 {
                NoticePriority::from_db(
                    obj.get("priority").and_then(|v| v.as_str()).unwrap_or("NORMAL"),
                )
            } else {
                NoticePriority::Normal
            };
            let due_date = if version >= 9 {
                let dd = opt_nullable_string(obj, "due_date");
                if let Some(ref d) = dd {
                    if !validation::is_valid_iso_date(d) {
                        return Err(format!("Invalid Aramaya rice need due_date at row {}.", i));
                    }
                }
                dd
            } else {
                None
            };
            let variety = if version >= 9 { opt_nullable_string(obj, "variety") } else { None };
            let requested_by = if version >= 9 { opt_nullable_string(obj, "requested_by") } else { None };
            let fulfilled_kg = if version >= 9 {
                match opt_finite_f64(obj, "fulfilled_kg") {
                    Some(v) if v < 0.0 || v > MAX_KG => {
                        return Err(format!("Invalid Aramaya fulfilled_kg at row {}.", i));
                    }
                    Some(v) => Some(validation::round_kg(v)),
                    None => None,
                }
            } else {
                None
            };
            let fulfilled_date = if version >= 9 {
                let fd = opt_nullable_string(obj, "fulfilled_date");
                if let Some(ref d) = fd {
                    if !validation::is_valid_iso_date(d) {
                        return Err(format!("Invalid Aramaya fulfilled_date at row {}.", i));
                    }
                }
                fd
            } else {
                None
            };
            let fulfilled_by = if version >= 9 { opt_nullable_string(obj, "fulfilled_by") } else { None };
            let fulfilled_at = if version >= 9 {
                match obj.get("fulfilled_at") {
                    None => None,
                    Some(v) if v.is_null() => None,
                    Some(_) => Some(
                        opt_strict_i64(obj, "fulfilled_at")
                            .ok_or_else(|| format!("Invalid Aramaya fulfilled_at at row {}.", i))?,
                    ),
                }
            } else {
                None
            };
            let fulfilled_note = if version >= 9 {
                let fn_s = opt_nullable_string(obj, "fulfilled_note");
                if let Some(ref t) = fn_s {
                    if t.chars().count() > 500 {
                        return Err(format!("Aramaya fulfilled_note too long at row {}.", i));
                    }
                }
                fn_s
            } else {
                None
            };
            aramaya_needs.push(AramayaRiceNeed {
                id,
                kg: validation::round_kg(kg),
                date,
                note,
                updated_at,
                status,
                priority,
                due_date,
                variety,
                requested_by,
                fulfilled_kg,
                fulfilled_date,
                fulfilled_by,
                fulfilled_at,
                fulfilled_note,
            });
        }
        aramaya_needs.sort_by(|a, b| a.id.cmp(&b.id));
    }

    let actual_checksum = compute_checksum(
        version,
        &millings,
        &ledger_entries,
        &notices,
        &meter_readings,
        &aramaya_needs,
    );
    if !constant_time_eq(&expected_checksum, &actual_checksum) {
        return Err("Backup file has been modified or tampered with (checksum mismatch). Existing data kept untouched.".to_string());
    }

    validate_semantics(&millings, &ledger_entries, version)?;
    Ok(BackupSnapshot {
        millings,
        ledger_entries,
        notices,
        includes_notices,
        meter_readings,
        includes_meter_readings,
        aramaya_needs,
        includes_aramaya_needs,
    })
}

fn opt_strict_i64(obj: &Map<String, Value>, key: &str) -> Option<i64> {
    let val = obj.get(key)?;
    if val.is_null() {
        return None;
    }
    if let Some(i) = val.as_i64() {
        return Some(i);
    }
    if let Some(f) = val.as_f64() {
        if f.is_finite() && f.fract() == 0.0 && f >= i64::MIN as f64 && f <= i64::MAX as f64 {
            return Some(f as i64);
        }
    }
    None
}

fn opt_finite_f64(obj: &Map<String, Value>, key: &str) -> Option<f64> {
    let v = obj.get(key)?;
    if v.is_null() {
        return None;
    }
    let f = v.as_f64()?;
    if f.is_finite() {
        Some(f)
    } else {
        None
    }
}

fn opt_nullable_string(obj: &Map<String, Value>, key: &str) -> Option<String> {
    let v = obj.get(key)?;
    if v.is_null() {
        return None;
    }
    let s = v.as_str()?.trim();
    if s.is_empty() {
        None
    } else {
        Some(s.to_string())
    }
}

fn parse_milling_obj(
    obj: &Map<String, Value>,
    idx: usize,
    version: i64,
) -> Result<MillingRecord, String> {
    let id = opt_strict_i64(obj, "id").ok_or_else(|| format!("Invalid milling id at row {}.", idx))?;
    if id <= 0 {
        return Err(format!("Invalid milling id ({}) at row {}.", id, idx));
    }
    let date = if version >= 3 {
        let d = opt_nullable_string(obj, "date");
        if let Some(ref ds) = d {
            if !validation::is_valid_iso_date(ds) {
                return Err(format!("Invalid milling date at row {}.", idx));
            }
        }
        d
    } else {
        let d = obj
            .get("date")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if !validation::is_valid_iso_date(&d) {
            return Err(format!("Invalid milling date at row {}.", idx));
        }
        Some(d)
    };
    let end_date = if version >= 3 {
        let ed = opt_nullable_string(obj, "end_date");
        if let Some(ref eds) = ed {
            if !validation::is_valid_iso_date(eds) {
                return Err(format!("Invalid milling end_date at row {}.", idx));
            }
        }
        ed
    } else {
        date.clone()
    };
    let variety = if version >= 3 {
        opt_nullable_string(obj, "variety")
    } else {
        None
    };

    let paddy_kg = if version >= 3 && obj.get("paddy_kg").map_or(true, |v| v.is_null()) {
        None
    } else {
        Some(opt_finite_f64(obj, "paddy_kg").ok_or_else(|| format!("Invalid milling paddy_kg at row {}.", idx))?)
    };
    let paddy_bags = if version >= 3 && obj.get("paddy_bags").map_or(true, |v| v.is_null()) {
        None
    } else {
        Some(opt_strict_i64(obj, "paddy_bags").ok_or_else(|| format!("Invalid milling paddy_bags at row {}.", idx))?)
    };
    let rice_kg = if version >= 3 && obj.get("rice_kg").map_or(true, |v| v.is_null()) {
        None
    } else {
        Some(opt_finite_f64(obj, "rice_kg").ok_or_else(|| format!("Invalid milling rice_kg at row {}.", idx))?)
    };
    let broken_kg = if version >= 3 && obj.get("broken_kg").map_or(true, |v| v.is_null()) {
        None
    } else {
        Some(opt_finite_f64(obj, "broken_kg").ok_or_else(|| format!("Invalid milling broken_kg at row {}.", idx))?)
    };
    let husk_bags = if version >= 3 && obj.get("husk_bags").map_or(true, |v| v.is_null()) {
        None
    } else {
        Some(opt_strict_i64(obj, "husk_bags").ok_or_else(|| format!("Invalid milling husk_bags at row {}.", idx))?)
    };
    let meter_start = if version >= 3 && !obj.get("meter_start").map_or(true, |v| v.is_null()) {
        Some(opt_finite_f64(obj, "meter_start").ok_or_else(|| format!("Invalid milling meter_start at row {}.", idx))?)
    } else {
        None
    };
    let meter_end = if version >= 3 && !obj.get("meter_end").map_or(true, |v| v.is_null()) {
        Some(opt_finite_f64(obj, "meter_end").ok_or_else(|| format!("Invalid milling meter_end at row {}.", idx))?)
    } else {
        None
    };

    if let Some(pk) = paddy_kg {
        if pk < 0.0 || pk > MAX_KG || (version < 3 && pk <= 0.0) {
            return Err(format!("Out-of-range milling paddy_kg at row {}.", idx));
        }
    }
    if let Some(pb) = paddy_bags {
        if pb < 0 || pb > MAX_BAGS || (version < 3 && pb <= 0) {
            return Err(format!("Out-of-range milling paddy_bags at row {}.", idx));
        }
    }
    if let Some(rk) = rice_kg {
        if rk < 0.0 || rk > MAX_KG || (version < 3 && rk <= 0.0) {
            return Err(format!("Out-of-range milling rice_kg at row {}.", idx));
        }
    }
    if let Some(bk) = broken_kg {
        if bk < 0.0 || bk > MAX_KG {
            return Err(format!("Out-of-range milling broken_kg at row {}.", idx));
        }
    }
    if let Some(hb) = husk_bags {
        if hb < 0 || hb > MAX_BAGS {
            return Err(format!("Out-of-range milling husk_bags at row {}.", idx));
        }
    }
    if let Some(ms) = meter_start {
        if ms < 0.0 || ms > MAX_KWH {
            return Err(format!("Out-of-range milling meter_start at row {}.", idx));
        }
    }
    if let Some(me) = meter_end {
        if me < 0.0 || me > MAX_KWH {
            return Err(format!("Out-of-range milling meter_end at row {}.", idx));
        }
    }

    let svc_val = obj
        .get("service_done")
        .ok_or_else(|| format!("Invalid milling service_done at row {}.", idx))?;
    let service_done = if let Some(b) = svc_val.as_bool() {
        b
    } else if let Some(n) = svc_val.as_i64() {
        match n {
            0 => false,
            1 => true,
            _ => return Err(format!("Invalid milling service_done at row {}.", idx)),
        }
    } else {
        return Err(format!("Invalid milling service_done at row {}.", idx));
    };

    Ok(MillingRecord {
        id,
        date,
        end_date,
        variety,
        paddy_kg: paddy_kg.map(validation::round_kg),
        paddy_bags,
        rice_kg: rice_kg.map(validation::round_kg),
        broken_kg: broken_kg.map(validation::round_kg),
        husk_bags,
        meter_start: meter_start.map(validation::round_kg),
        meter_end: meter_end.map(validation::round_kg),
        service_done,
    })
}

fn parse_ledger_obj(
    obj: &Map<String, Value>,
    idx: usize,
    version: i64,
) -> Result<LedgerEntry, String> {
    let id = opt_strict_i64(obj, "id").ok_or_else(|| format!("Invalid ledger id at row {}.", idx))?;
    if id <= 0 {
        return Err(format!("Invalid ledger id ({}) at row {}.", id, idx));
    }
    let date = if version >= 3 {
        let d = opt_nullable_string(obj, "date");
        if let Some(ref ds) = d {
            if !validation::is_valid_iso_date(ds) {
                return Err(format!("Invalid ledger date at row {}.", idx));
            }
        }
        d
    } else {
        let d = obj
            .get("date")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if !validation::is_valid_iso_date(&d) {
            return Err(format!("Invalid ledger date at row {}.", idx));
        }
        Some(d)
    };
    let commodity = Commodity::from_db(obj.get("commodity").and_then(|v| v.as_str()).unwrap_or(""))
        .ok_or_else(|| format!("Unknown commodity in ledger row {}.", idx))?;
    let kind = LedgerKind::from_db(obj.get("kind").and_then(|v| v.as_str()).unwrap_or(""))
        .ok_or_else(|| format!("Unknown ledger kind in row {}.", idx))?;
    let delta_kg = if version >= 3 && obj.get("delta_kg").map_or(true, |v| v.is_null()) {
        None
    } else {
        Some(opt_finite_f64(obj, "delta_kg").ok_or_else(|| format!("Invalid delta_kg in ledger row {}.", idx))?)
    };
    let delta_bags = if version >= 3 && obj.get("delta_bags").map_or(true, |v| v.is_null()) {
        None
    } else {
        Some(opt_strict_i64(obj, "delta_bags").ok_or_else(|| format!("Invalid delta_bags in ledger row {}.", idx))?)
    };

    if delta_kg.map_or(false, |d| d.abs() > MAX_KG)
        || delta_bags.map_or(false, |b| b.abs() > MAX_BAGS)
    {
        return Err(format!("Out-of-range ledger delta in row {}.", idx));
    }

    let harvest_date = opt_nullable_string(obj, "harvest_date");
    if let Some(ref hd) = harvest_date {
        if !validation::is_valid_iso_date(hd) {
            return Err(format!("Invalid harvest_date in ledger row {}.", idx));
        }
    }

    let milling_id = match obj.get("milling_id") {
        None => None,
        Some(v) if v.is_null() => None,
        Some(_) => Some(
            opt_strict_i64(obj, "milling_id")
                .ok_or_else(|| format!("Invalid milling_id in ledger row {}.", idx))?,
        ),
    };

    Ok(LedgerEntry {
        id,
        date,
        commodity,
        delta_kg: delta_kg.map(validation::round_kg),
        delta_bags,
        kind,
        variety: opt_nullable_string(obj, "variety"),
        harvest_date,
        destination: opt_nullable_string(obj, "destination"),
        note: opt_nullable_string(obj, "note"),
        milling_id,
        donor_name: if version >= 2 {
            opt_nullable_string(obj, "donor_name")
        } else {
            None
        },
        donor_phone: if version >= 2 {
            opt_nullable_string(obj, "donor_phone")
        } else {
            None
        },
        donor_address: if version >= 2 {
            opt_nullable_string(obj, "donor_address")
        } else {
            None
        },
    })
}

fn validate_semantics(
    millings: &[MillingRecord],
    ledger: &[LedgerEntry],
    version: i64,
) -> Result<(), String> {
    let milling_map: HashMap<i64, &MillingRecord> = millings.iter().map(|m| (m.id, m)).collect();
    let mut by_milling: HashMap<i64, Vec<&LedgerEntry>> = HashMap::new();

    let mut paddy_kg = 0.0;
    let mut paddy_bags = 0_i64;
    let mut rice_kg = 0.0;
    let mut broken_kg = 0.0;
    let mut husk_bags = 0_i64;

    for e in ledger {
        let dk = e.delta_kg.unwrap_or(0.0);
        let db = e.delta_bags.unwrap_or(0);
        match e.kind {
            LedgerKind::PaddyIn => {
                if e.commodity != Commodity::Paddy
                    || dk < 0.0
                    || db < 0
                    || (version < 3 && (dk <= 0.0 || db <= 0))
                    || e.milling_id.is_some()
                {
                    return Err(format!("Invalid PADDY_IN ledger entry #{}.", e.id));
                }
            }
            LedgerKind::RiceIn => {
                if e.commodity != Commodity::Rice
                    || dk < 0.0
                    || db < 0
                    || (version < 3 && dk <= 0.0)
                    || e.milling_id.is_some()
                {
                    return Err(format!("Invalid RICE_IN ledger entry #{}.", e.id));
                }
            }
            LedgerKind::RiceOut => {
                if e.commodity != Commodity::Rice
                    || dk > 0.0
                    || db != 0
                    || (version < 3 && dk >= 0.0)
                    || e.milling_id.is_some()
                {
                    return Err(format!("Invalid RICE_OUT ledger entry #{}.", e.id));
                }
            }
            LedgerKind::BrokenOut => {
                if e.commodity != Commodity::Broken
                    || dk > 0.0
                    || db != 0
                    || (version < 3 && dk >= 0.0)
                    || e.milling_id.is_some()
                {
                    return Err(format!("Invalid BROKEN_OUT ledger entry #{}.", e.id));
                }
            }
            LedgerKind::HuskOut => {
                if e.commodity != Commodity::Husk
                    || dk != 0.0
                    || db > 0
                    || (version < 3 && db >= 0)
                    || e.milling_id.is_some()
                {
                    return Err(format!("Invalid HUSK_OUT ledger entry #{}.", e.id));
                }
            }
            LedgerKind::MillingPaddyOut => {
                if e.commodity != Commodity::Paddy
                    || e.milling_id.map_or(true, |mid| !milling_map.contains_key(&mid))
                {
                    return Err(format!("Orphaned or invalid MILLING_PADDY_OUT entry #{}.", e.id));
                }
            }
            LedgerKind::MillingRiceIn => {
                if e.commodity != Commodity::Rice
                    || e.milling_id.map_or(true, |mid| !milling_map.contains_key(&mid))
                {
                    return Err(format!("Orphaned or invalid MILLING_RICE_IN entry #{}.", e.id));
                }
            }
            LedgerKind::MillingBrokenIn => {
                if e.commodity != Commodity::Broken
                    || e.milling_id.map_or(true, |mid| !milling_map.contains_key(&mid))
                {
                    return Err(format!("Orphaned or invalid MILLING_BROKEN_IN entry #{}.", e.id));
                }
            }
            LedgerKind::MillingHuskIn => {
                if e.commodity != Commodity::Husk
                    || e.milling_id.map_or(true, |mid| !milling_map.contains_key(&mid))
                {
                    return Err(format!("Orphaned or invalid MILLING_HUSK_IN entry #{}.", e.id));
                }
            }
            LedgerKind::Correction => {
                if e.milling_id.is_some() {
                    return Err(format!("Invalid CORRECTION entry #{} with milling_id.", e.id));
                }
            }
        }
        if let Some(mid) = e.milling_id {
            by_milling.entry(mid).or_default().push(e);
        }
        match e.commodity {
            Commodity::Paddy => {
                paddy_kg = validation::round_kg(paddy_kg + dk);
                paddy_bags += db;
            }
            Commodity::Rice => rice_kg = validation::round_kg(rice_kg + dk),
            Commodity::Broken => broken_kg = validation::round_kg(broken_kg + dk),
            Commodity::Husk => husk_bags += db,
        }
    }

    for m in millings {
        let rows = by_milling
            .get(&m.id)
            .ok_or_else(|| format!("Milling #{} is missing its ledger entries.", m.id))?;
        if rows.len() != 4 {
            return Err(format!("Milling #{} does not have exactly 4 ledger entries.", m.id));
        }
        let p_out = rows
            .iter()
            .copied()
            .find(|r| r.kind == LedgerKind::MillingPaddyOut)
            .ok_or_else(|| format!("Milling #{} missing MILLING_PADDY_OUT entry.", m.id))?;
        let r_in = rows
            .iter()
            .copied()
            .find(|r| r.kind == LedgerKind::MillingRiceIn)
            .ok_or_else(|| format!("Milling #{} missing MILLING_RICE_IN entry.", m.id))?;
        let b_in = rows
            .iter()
            .copied()
            .find(|r| r.kind == LedgerKind::MillingBrokenIn)
            .ok_or_else(|| format!("Milling #{} missing MILLING_BROKEN_IN entry.", m.id))?;
        let h_in = rows
            .iter()
            .copied()
            .find(|r| r.kind == LedgerKind::MillingHuskIn)
            .ok_or_else(|| format!("Milling #{} missing MILLING_HUSK_IN entry.", m.id))?;

        if (p_out.delta_kg.unwrap_or(0.0) + m.paddy_kg.unwrap_or(0.0)).abs() > EPSILON
            || p_out.delta_bags.unwrap_or(0) != -m.paddy_bags.unwrap_or(0)
            || (r_in.delta_kg.unwrap_or(0.0) - m.rice_kg.unwrap_or(0.0)).abs() > EPSILON
            || (b_in.delta_kg.unwrap_or(0.0) - m.broken_kg.unwrap_or(0.0)).abs() > EPSILON
            || h_in.delta_bags.unwrap_or(0) != m.husk_bags.unwrap_or(0)
            || p_out.date != m.date
            || r_in.date != m.date
            || b_in.date != m.date
            || h_in.date != m.date
        {
            return Err(format!("Milling #{} totals do not match its ledger entries.", m.id));
        }
    }

    if paddy_kg < -EPSILON || paddy_bags < 0 || rice_kg < -EPSILON || broken_kg < -EPSILON || husk_bags < 0 {
        return Err("Invalid backup: total stock would be negative.".to_string());
    }
    Ok(())
}

fn constant_time_eq(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0_u8;
    for (x, y) in a.bytes().zip(b.bytes()) {
        diff |= x ^ y;
    }
    diff == 0
}

pub fn write_atomic_backup_file(path: &Path, snapshot: &BackupSnapshot) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = encode_snapshot(snapshot);
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json.as_bytes()).map_err(|e| e.to_string())?;
    if path.exists() {
        let _ = fs::remove_file(path);
    }
    if fs::rename(&tmp, path).is_err() {
        fs::write(path, json.as_bytes()).map_err(|e| e.to_string())?;
        let _ = fs::remove_file(&tmp);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Commodity, LedgerEntry, LedgerKind, MillingRecord};

    #[test]
    fn test_checksum_matches_android_kotlin_format_v3_and_rejects_tamper() {
        let millings = vec![MillingRecord {
            id: 1,
            date: Some("2026-12-02".to_string()),
            end_date: Some("2026-12-05".to_string()),
            variety: Some("Samba".to_string()),
            paddy_kg: Some(500.0),
            paddy_bags: Some(10),
            rice_kg: Some(325.0),
            broken_kg: Some(25.5),
            husk_bags: Some(12),
            meter_start: Some(100.0),
            meter_end: Some(115.5),
            service_done: false,
        }];
        let entries = vec![
            LedgerEntry {
                id: 1,
                date: Some("2026-12-01".to_string()),
                commodity: Commodity::Paddy,
                delta_kg: Some(1000.0),
                delta_bags: Some(20),
                kind: LedgerKind::PaddyIn,
                variety: Some("Samba".to_string()),
                harvest_date: None,
                destination: None,
                note: Some("Donor | Ref".to_string()),
                milling_id: None,
                donor_name: Some("A. Silva".to_string()),
                donor_phone: Some("0770000000".to_string()),
                donor_address: Some("Kurunegala".to_string()),
            },
            LedgerEntry {
                id: 2,
                date: Some("2026-12-02".to_string()),
                commodity: Commodity::Paddy,
                delta_kg: Some(-500.0),
                delta_bags: Some(-10),
                kind: LedgerKind::MillingPaddyOut,
                variety: Some("Samba".to_string()),
                harvest_date: None,
                destination: None,
                note: None,
                milling_id: Some(1),
                donor_name: None,
                donor_phone: None,
                donor_address: None,
            },
            LedgerEntry {
                id: 3,
                date: Some("2026-12-02".to_string()),
                commodity: Commodity::Rice,
                delta_kg: Some(325.0),
                delta_bags: None,
                kind: LedgerKind::MillingRiceIn,
                variety: Some("Samba".to_string()),
                harvest_date: None,
                destination: None,
                note: None,
                milling_id: Some(1),
                donor_name: None,
                donor_phone: None,
                donor_address: None,
            },
            LedgerEntry {
                id: 4,
                date: Some("2026-12-02".to_string()),
                commodity: Commodity::Broken,
                delta_kg: Some(25.5),
                delta_bags: None,
                kind: LedgerKind::MillingBrokenIn,
                variety: None,
                harvest_date: None,
                destination: None,
                note: None,
                milling_id: Some(1),
                donor_name: None,
                donor_phone: None,
                donor_address: None,
            },
            LedgerEntry {
                id: 5,
                date: Some("2026-12-02".to_string()),
                commodity: Commodity::Husk,
                delta_kg: None,
                delta_bags: Some(12),
                kind: LedgerKind::MillingHuskIn,
                variety: None,
                harvest_date: None,
                destination: None,
                note: None,
                milling_id: Some(1),
                donor_name: None,
                donor_phone: None,
                donor_address: None,
            },
        ];

        assert_eq!(fmt_java_double(500.0), "500.0");
        assert_eq!(fmt_java_double(25.5), "25.5");

        let snap = BackupSnapshot {
            millings,
            ledger_entries: entries,
            notices: vec![StoreNotice {
                id: "n_1".to_string(),
                title: "Store needs masks".to_string(),
                note: Some("2 boxes | dust".to_string()),
                priority: NoticePriority::Urgent,
                status: NoticeStatus::Open,
                created_by: Some("editor@temple.org".to_string()),
                created_at: 1766220000000,
                updated_at: 1766220000000,
                resolved_by: None,
                resolved_at: None,
                resolved_note: None,
            }],
            includes_notices: true,
            meter_readings: Vec::new(),
            includes_meter_readings: true,
            aramaya_needs: Vec::new(),
            includes_aramaya_needs: true,
        };
        let encoded = encode_snapshot(&snap);
        let decoded = decode_and_validate(&encoded).unwrap();
        assert_eq!(decoded, snap);

        let tampered = encoded.replacen("Kurunegala", "Kandy", 1);
        assert!(decode_and_validate(&tampered).is_err());
        let tampered_notice = encoded.replacen("masks", "gloves", 1);
        assert!(decode_and_validate(&tampered_notice).is_err());
    }

    #[test]
    fn test_v1_android_backup_payload_without_donor_fields_validates() {
        let millings: Vec<MillingRecord> = vec![];
        let entries = vec![LedgerEntry {
            id: 1,
            date: Some("2026-11-10".to_string()),
            commodity: Commodity::Paddy,
            delta_kg: Some(250.0),
            delta_bags: Some(5),
            kind: LedgerKind::PaddyIn,
            variety: Some("Nadu".to_string()),
            harvest_date: None,
            destination: None,
            note: None,
            milling_id: None,
            donor_name: None,
            donor_phone: None,
            donor_address: None,
        }];
        let checksum_v1 = compute_checksum(1, &millings, &entries, &[], &[], &[]);
        let raw_v1 = serde_json::json!({
            "app": "PaddyStore",
            "version": 1,
            "exported_at": "2026-11-10T10:00:00",
            "checksum_sha256": checksum_v1,
            "milling": [],
            "ledger": [{
                "id": 1,
                "date": "2026-11-10",
                "commodity": "PADDY",
                "delta_kg": 250.0,
                "delta_bags": 5,
                "kind": "PADDY_IN",
                "variety": "Nadu",
                "harvest_date": null,
                "destination": null,
                "note": null,
                "milling_id": null
            }]
        })
        .to_string();

        let parsed = decode_and_validate(&raw_v1).unwrap();
        assert_eq!(parsed.ledger_entries.len(), 1);
        assert_eq!(parsed.ledger_entries[0].variety.as_deref(), Some("Nadu"));
        assert_eq!(parsed.ledger_entries[0].donor_name, None);
    }
}
