use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension};

use crate::formatters;
use crate::i18n;
use crate::models::{
    BackupSnapshot, Commodity, HistoryItem, Lang, LedgerEntry, LedgerKind, MillingDetail,
    MillingRecord, PeriodSummary, StockBalances,
};
use crate::validation;

pub const DB_VERSION: i32 = 2;
pub const MACHINE_SERVICE_INTERVAL_KG: f64 = 15_000.0;

pub struct StoreDb {
    conn: Connection,
}

impl StoreDb {
    pub fn open(path: &Path) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("Create DB dir failed: {}", e))?;
        }
        let conn = Connection::open(path).map_err(|e| format!("Open DB failed: {}", e))?;
        let mut db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    #[allow(dead_code)]
    pub fn open_in_memory() -> Result<Self, String> {
        let conn =
            Connection::open_in_memory().map_err(|e| format!("Open memory DB failed: {}", e))?;
        let mut db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&mut self) -> Result<(), String> {
        self.conn
            .execute_batch(
                "
                PRAGMA journal_mode = WAL;
                PRAGMA foreign_keys = ON;
                CREATE TABLE IF NOT EXISTS milling (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    date TEXT NOT NULL,
                    paddy_kg REAL NOT NULL,
                    paddy_bags INTEGER NOT NULL,
                    rice_kg REAL NOT NULL,
                    broken_kg REAL NOT NULL,
                    husk_bags INTEGER NOT NULL,
                    service_done INTEGER NOT NULL DEFAULT 0
                );
                CREATE TABLE IF NOT EXISTS ledger (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    date TEXT NOT NULL,
                    commodity TEXT NOT NULL,
                    delta_kg REAL NOT NULL DEFAULT 0,
                    delta_bags INTEGER NOT NULL DEFAULT 0,
                    kind TEXT NOT NULL,
                    variety TEXT,
                    harvest_date TEXT,
                    destination TEXT,
                    note TEXT,
                    milling_id INTEGER,
                    donor_name TEXT,
                    donor_phone TEXT,
                    donor_address TEXT
                );
                CREATE INDEX IF NOT EXISTS idx_ledger_date ON ledger(date);
                CREATE INDEX IF NOT EXISTS idx_ledger_commodity ON ledger(commodity);
                CREATE INDEX IF NOT EXISTS idx_ledger_milling_id ON ledger(milling_id);
                CREATE INDEX IF NOT EXISTS idx_milling_date ON milling(date);
                ",
            )
            .map_err(|e| format!("Init schema failed: {}", e))?;

        let user_version: i32 = self
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(|e| format!("Read user_version failed: {}", e))?;

        if user_version < DB_VERSION {
            for col in ["donor_name", "donor_phone", "donor_address"] {
                if !self.has_column("ledger", col)? {
                    self.conn
                        .execute(&format!("ALTER TABLE ledger ADD COLUMN {} TEXT", col), [])
                        .map_err(|e| format!("Migrate column {} failed: {}", col, e))?;
                }
            }
            self.conn
                .execute_batch(&format!("PRAGMA user_version = {}", DB_VERSION))
                .map_err(|e| format!("Set user_version failed: {}", e))?;
        }
        Ok(())
    }

    fn has_column(&self, table: &str, column: &str) -> Result<bool, String> {
        let mut stmt = self
            .conn
            .prepare(&format!("PRAGMA table_info({})", table))
            .map_err(|e| format!("Check table_info failed: {}", e))?;
        let rows = stmt
            .query_map([], |row| row.get::<_, String>(1))
            .map_err(|e| format!("Query table_info failed: {}", e))?;
        for r in rows {
            if r.map_err(|e| format!("Read col name failed: {}", e))? == column {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub fn get_balances(&self) -> Result<StockBalances, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT commodity, COALESCE(SUM(delta_kg), 0), COALESCE(SUM(delta_bags), 0)
                 FROM ledger GROUP BY commodity",
            )
            .map_err(|e| format!("Prepare balances failed: {}", e))?;
        let mut out = StockBalances::default();
        let rows = stmt
            .query_map([], |row| {
                let c: String = row.get(0)?;
                let kg: f64 = row.get(1)?;
                let bags: i64 = row.get(2)?;
                Ok((c, kg, bags))
            })
            .map_err(|e| format!("Query balances failed: {}", e))?;
        for row in rows {
            let (c_str, kg, bags) = row.map_err(|e| format!("Read balance row failed: {}", e))?;
            if let Some(c) = Commodity::from_db(&c_str) {
                match c {
                    Commodity::Paddy => {
                        out.paddy_kg = validation::round_kg(kg.max(0.0));
                        out.paddy_bags = bags.max(0);
                    }
                    Commodity::Rice => out.rice_kg = validation::round_kg(kg.max(0.0)),
                    Commodity::Broken => out.broken_kg = validation::round_kg(kg.max(0.0)),
                    Commodity::Husk => out.husk_bags = bags.max(0),
                }
            }
        }
        Ok(out)
    }

    pub fn get_machine_service_progress_kg(&self) -> Result<f64, String> {
        let last_service: Option<(String, i64)> = self
            .conn
            .query_row(
                "SELECT date, id FROM milling
                 WHERE service_done = 1
                 ORDER BY date DESC, id DESC
                 LIMIT 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|e| format!("Query last service failed: {}", e))?;

        let sum: f64 = match last_service {
            Some((s_date, s_id)) => self
                .conn
                .query_row(
                    "SELECT COALESCE(SUM(paddy_kg), 0) FROM milling
                     WHERE (date > ?1) OR (date = ?1 AND id > ?2)",
                    params![s_date, s_id],
                    |row| row.get(0),
                )
                .map_err(|e| format!("Query service progress failed: {}", e))?,
            None => self
                .conn
                .query_row(
                    "SELECT COALESCE(SUM(paddy_kg), 0) FROM milling",
                    [],
                    |row| row.get(0),
                )
                .map_err(|e| format!("Query total milling kg failed: {}", e))?,
        };
        Ok(validation::round_kg(sum.max(0.0)))
    }

    pub fn get_distinct_varieties(&self) -> Result<Vec<String>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT DISTINCT TRIM(variety) FROM ledger
                 WHERE variety IS NOT NULL AND TRIM(variety) != ''
                 ORDER BY id DESC
                 LIMIT 30",
            )
            .map_err(|e| format!("Prepare varieties failed: {}", e))?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(|e| format!("Query varieties failed: {}", e))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| format!("Read variety failed: {}", e))?);
        }
        Ok(out)
    }

    pub fn get_distinct_destinations(&self) -> Result<Vec<String>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT DISTINCT TRIM(destination) FROM ledger
                 WHERE destination IS NOT NULL AND TRIM(destination) != ''
                 ORDER BY id DESC
                 LIMIT 30",
            )
            .map_err(|e| format!("Prepare destinations failed: {}", e))?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(|e| format!("Query destinations failed: {}", e))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| format!("Read destination failed: {}", e))?);
        }
        Ok(out)
    }

    pub fn get_distinct_donor_names(&self) -> Result<Vec<String>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT DISTINCT TRIM(donor_name) FROM ledger
                 WHERE donor_name IS NOT NULL AND TRIM(donor_name) != ''
                 ORDER BY id DESC
                 LIMIT 30",
            )
            .map_err(|e| format!("Prepare donor names failed: {}", e))?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(|e| format!("Query donor names failed: {}", e))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| format!("Read donor name failed: {}", e))?);
        }
        Ok(out)
    }

    pub fn add_paddy_in(
        &mut self,
        date: &str,
        variety: &str,
        bags: i64,
        weight_kg: f64,
        donor_name: &str,
        donor_phone: &str,
        donor_address: &str,
        note: &str,
        lang: Lang,
    ) -> Result<i64, String> {
        let d = validation::parse_date(date, i18n::field_date(lang), lang)?;
        let var_clean =
            validation::parse_required_text(variety, i18n::field_paddy_variety(lang), 120, lang)?;
        let note_clean = validation::parse_optional_text(note, 250);
        let d_name = validation::parse_optional_text(donor_name, 120);
        let d_phone = validation::parse_optional_text(donor_phone, 40);
        let d_addr = validation::parse_optional_text(donor_address, 200);
        if bags <= 0 {
            return Err(i18n::err_gt_zero(lang, i18n::field_bags(lang)));
        }
        if weight_kg <= 0.0 {
            return Err(i18n::err_gt_zero(lang, i18n::field_weight_kg(lang)));
        }
        let kg = validation::round_kg(weight_kg);

        self.conn
            .execute(
                "INSERT INTO ledger (date, commodity, delta_kg, delta_bags, kind, variety, harvest_date, destination, note, milling_id, donor_name, donor_phone, donor_address)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL, NULL, ?7, NULL, ?8, ?9, ?10)",
                params![
                    d,
                    Commodity::Paddy.db_value(),
                    kg,
                    bags,
                    LedgerKind::PaddyIn.db_value(),
                    var_clean,
                    note_clean,
                    d_name,
                    d_phone,
                    d_addr
                ],
            )
            .map_err(|e| format!("Insert paddy_in failed: {}", e))?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn add_rice_in(
        &mut self,
        date: &str,
        source: &str,
        weight_kg: f64,
        note: &str,
        lang: Lang,
    ) -> Result<i64, String> {
        let d = validation::parse_date(date, i18n::field_date(lang), lang)?;
        let src_clean =
            validation::parse_required_text(source, i18n::field_rice_source(lang), 120, lang)?;
        let note_clean = validation::parse_optional_text(note, 250);
        if weight_kg <= 0.0 {
            return Err(i18n::err_gt_zero(lang, i18n::field_weight_kg(lang)));
        }
        let kg = validation::round_kg(weight_kg);

        self.conn
            .execute(
                "INSERT INTO ledger (date, commodity, delta_kg, delta_bags, kind, variety, harvest_date, destination, note, milling_id, donor_name, donor_phone, donor_address)
                 VALUES (?1, ?2, ?3, 0, ?4, NULL, NULL, ?5, ?6, NULL, NULL, NULL, NULL)",
                params![
                    d,
                    Commodity::Rice.db_value(),
                    kg,
                    LedgerKind::RiceIn.db_value(),
                    src_clean,
                    note_clean
                ],
            )
            .map_err(|e| format!("Insert rice_in failed: {}", e))?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn add_rice_out(
        &mut self,
        date: &str,
        destination: &str,
        weight_kg: f64,
        note: &str,
        lang: Lang,
    ) -> Result<i64, String> {
        let d = validation::parse_date(date, i18n::field_date(lang), lang)?;
        let dest_clean =
            validation::parse_required_text(destination, i18n::field_destination(lang), 120, lang)?;
        let note_clean = validation::parse_optional_text(note, 250);
        if weight_kg <= 0.0 {
            return Err(i18n::err_gt_zero(lang, i18n::field_weight_kg(lang)));
        }
        let kg = validation::round_kg(weight_kg);
        let balances = self.get_balances()?;
        if kg > balances.rice_kg + validation::EPSILON {
            return Err(i18n::err_insufficient_rice(
                lang,
                &formatters::format_kg_unit(balances.rice_kg),
                &formatters::format_kg_unit(kg),
            ));
        }

        self.conn
            .execute(
                "INSERT INTO ledger (date, commodity, delta_kg, delta_bags, kind, variety, harvest_date, destination, note, milling_id, donor_name, donor_phone, donor_address)
                 VALUES (?1, ?2, ?3, 0, ?4, NULL, NULL, ?5, ?6, NULL, NULL, NULL, NULL)",
                params![
                    d,
                    Commodity::Rice.db_value(),
                    -kg,
                    LedgerKind::RiceOut.db_value(),
                    dest_clean,
                    note_clean
                ],
            )
            .map_err(|e| format!("Insert rice_out failed: {}", e))?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn add_broken_out(
        &mut self,
        date: &str,
        destination: &str,
        weight_kg: f64,
        note: &str,
        lang: Lang,
    ) -> Result<i64, String> {
        let d = validation::parse_date(date, i18n::field_date(lang), lang)?;
        let dest_clean =
            validation::parse_required_text(destination, i18n::field_reason_dest(lang), 120, lang)?;
        let note_clean = validation::parse_optional_text(note, 250);
        if weight_kg <= 0.0 {
            return Err(i18n::err_gt_zero(lang, i18n::field_weight_kg(lang)));
        }
        let kg = validation::round_kg(weight_kg);
        let balances = self.get_balances()?;
        if kg > balances.broken_kg + validation::EPSILON {
            return Err(i18n::err_insufficient_broken(
                lang,
                &formatters::format_kg_unit(balances.broken_kg),
                &formatters::format_kg_unit(kg),
            ));
        }

        self.conn
            .execute(
                "INSERT INTO ledger (date, commodity, delta_kg, delta_bags, kind, variety, harvest_date, destination, note, milling_id, donor_name, donor_phone, donor_address)
                 VALUES (?1, ?2, ?3, 0, ?4, NULL, NULL, ?5, ?6, NULL, NULL, NULL, NULL)",
                params![
                    d,
                    Commodity::Broken.db_value(),
                    -kg,
                    LedgerKind::BrokenOut.db_value(),
                    dest_clean,
                    note_clean
                ],
            )
            .map_err(|e| format!("Insert broken_out failed: {}", e))?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn add_husk_out(
        &mut self,
        date: &str,
        destination: &str,
        bags: i64,
        note: &str,
        lang: Lang,
    ) -> Result<i64, String> {
        let d = validation::parse_date(date, i18n::field_date(lang), lang)?;
        let dest_clean =
            validation::parse_required_text(destination, i18n::field_reason_dest(lang), 120, lang)?;
        let note_clean = validation::parse_optional_text(note, 250);
        if bags <= 0 {
            return Err(i18n::err_gt_zero(lang, i18n::field_bags(lang)));
        }
        let balances = self.get_balances()?;
        if bags > balances.husk_bags {
            return Err(i18n::err_insufficient_husk(
                lang,
                &formatters::format_bags(balances.husk_bags),
                &formatters::format_bags(bags),
            ));
        }

        self.conn
            .execute(
                "INSERT INTO ledger (date, commodity, delta_kg, delta_bags, kind, variety, harvest_date, destination, note, milling_id, donor_name, donor_phone, donor_address)
                 VALUES (?1, ?2, 0.0, ?3, ?4, NULL, NULL, ?5, ?6, NULL, NULL, NULL, NULL)",
                params![
                    d,
                    Commodity::Husk.db_value(),
                    -bags,
                    LedgerKind::HuskOut.db_value(),
                    dest_clean,
                    note_clean
                ],
            )
            .map_err(|e| format!("Insert husk_out failed: {}", e))?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn correct_stock(
        &mut self,
        commodity: Commodity,
        date: &str,
        new_kg: Option<f64>,
        new_bags: Option<i64>,
        note: &str,
        lang: Lang,
    ) -> Result<i64, String> {
        let d = validation::parse_date(date, i18n::field_date(lang), lang)?;
        let note_clean = validation::parse_optional_text(note, 250);
        let balances = self.get_balances()?;

        let (delta_kg, delta_bags) = match commodity {
            Commodity::Paddy => {
                let target_kg = validation::round_kg(new_kg.unwrap_or(balances.paddy_kg));
                let target_bags = new_bags.unwrap_or(balances.paddy_bags);
                if target_kg < 0.0 {
                    return Err(i18n::err_negative(lang, i18n::field_counted_kg(lang)));
                }
                if target_bags < 0 {
                    return Err(i18n::err_negative(lang, i18n::field_counted_bags(lang)));
                }
                let dk = validation::round_kg(target_kg - balances.paddy_kg);
                let dbags = target_bags - balances.paddy_bags;
                if dk.abs() <= validation::EPSILON && dbags == 0 {
                    return Err(i18n::err_correction_matches(lang).to_string());
                }
                (dk, dbags)
            }
            Commodity::Rice => {
                let target_kg = validation::round_kg(new_kg.unwrap_or(balances.rice_kg));
                if target_kg < 0.0 {
                    return Err(i18n::err_negative(lang, i18n::field_counted_kg(lang)));
                }
                let dk = validation::round_kg(target_kg - balances.rice_kg);
                if dk.abs() <= validation::EPSILON {
                    return Err(i18n::err_correction_matches(lang).to_string());
                }
                (dk, 0)
            }
            Commodity::Broken => {
                let target_kg = validation::round_kg(new_kg.unwrap_or(balances.broken_kg));
                if target_kg < 0.0 {
                    return Err(i18n::err_negative(lang, i18n::field_counted_kg(lang)));
                }
                let dk = validation::round_kg(target_kg - balances.broken_kg);
                if dk.abs() <= validation::EPSILON {
                    return Err(i18n::err_correction_matches(lang).to_string());
                }
                (dk, 0)
            }
            Commodity::Husk => {
                let target_bags = new_bags.unwrap_or(balances.husk_bags);
                if target_bags < 0 {
                    return Err(i18n::err_negative(lang, i18n::field_counted_bags(lang)));
                }
                let dbags = target_bags - balances.husk_bags;
                if dbags == 0 {
                    return Err(i18n::err_correction_matches(lang).to_string());
                }
                (0.0, dbags)
            }
        };

        self.conn
            .execute(
                "INSERT INTO ledger (date, commodity, delta_kg, delta_bags, kind, variety, harvest_date, destination, note, milling_id, donor_name, donor_phone, donor_address)
                 VALUES (?1, ?2, ?3, ?4, ?5, NULL, NULL, NULL, ?6, NULL, NULL, NULL, NULL)",
                params![
                    d,
                    commodity.db_value(),
                    delta_kg,
                    delta_bags,
                    LedgerKind::Correction.db_value(),
                    note_clean
                ],
            )
            .map_err(|e| format!("Insert correction failed: {}", e))?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn add_milling(
        &mut self,
        date: &str,
        paddy_kg: f64,
        paddy_bags: i64,
        rice_kg: f64,
        broken_kg: f64,
        husk_bags: i64,
        service_done: bool,
        note: &str,
        lang: Lang,
    ) -> Result<i64, String> {
        let d = validation::parse_date(date, i18n::field_date(lang), lang)?;
        let note_clean = validation::parse_optional_text(note, 250);
        if paddy_kg <= 0.0 {
            return Err(i18n::err_gt_zero(lang, i18n::field_paddy_taken_kg(lang)));
        }
        if paddy_bags <= 0 {
            return Err(i18n::err_gt_zero(lang, i18n::field_paddy_taken_bags(lang)));
        }
        if rice_kg <= 0.0 {
            return Err(i18n::err_gt_zero(lang, i18n::field_rice_produced_kg(lang)));
        }
        if broken_kg < 0.0 {
            return Err(i18n::err_negative(lang, i18n::field_broken_produced_kg(lang)));
        }
        if husk_bags < 0 {
            return Err(i18n::err_negative(lang, i18n::field_husk_produced_bags(lang)));
        }

        let p_kg = validation::round_kg(paddy_kg);
        let r_kg = validation::round_kg(rice_kg);
        let b_kg = validation::round_kg(broken_kg);

        let balances = self.get_balances()?;
        let mut issues = Vec::new();
        if p_kg > balances.paddy_kg + validation::EPSILON {
            issues.push(i18n::err_milling_kg_exceeds(
                lang,
                &formatters::format_kg_unit(balances.paddy_kg),
            ));
        }
        if paddy_bags > balances.paddy_bags {
            issues.push(i18n::err_milling_bags_exceeds(
                lang,
                &formatters::format_bags(balances.paddy_bags),
            ));
        }
        if !issues.is_empty() {
            return Err(i18n::err_cannot_mill(lang, &issues.join("; ")));
        }

        let tx = self
            .conn
            .transaction()
            .map_err(|e| format!("Begin milling tx failed: {}", e))?;

        tx.execute(
            "INSERT INTO milling (date, paddy_kg, paddy_bags, rice_kg, broken_kg, husk_bags, service_done)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                d,
                p_kg,
                paddy_bags,
                r_kg,
                b_kg,
                husk_bags,
                if service_done { 1 } else { 0 }
            ],
        )
        .map_err(|e| format!("Insert milling failed: {}", e))?;
        let milling_id = tx.last_insert_rowid();

        let rows: [(&str, &str, f64, i64); 4] = [
            (
                Commodity::Paddy.db_value(),
                LedgerKind::MillingPaddyOut.db_value(),
                -p_kg,
                -paddy_bags,
            ),
            (
                Commodity::Rice.db_value(),
                LedgerKind::MillingRiceIn.db_value(),
                r_kg,
                0,
            ),
            (
                Commodity::Broken.db_value(),
                LedgerKind::MillingBrokenIn.db_value(),
                b_kg,
                0,
            ),
            (
                Commodity::Husk.db_value(),
                LedgerKind::MillingHuskIn.db_value(),
                0.0,
                husk_bags,
            ),
        ];

        for (comm, kind, dk, dbags) in rows {
            tx.execute(
                "INSERT INTO ledger (date, commodity, delta_kg, delta_bags, kind, variety, harvest_date, destination, note, milling_id, donor_name, donor_phone, donor_address)
                 VALUES (?1, ?2, ?3, ?4, ?5, NULL, NULL, NULL, ?6, ?7, NULL, NULL, NULL)",
                params![d, comm, dk, dbags, kind, note_clean, milling_id],
            )
            .map_err(|e| format!("Insert milling ledger failed: {}", e))?;
        }

        tx.commit().map_err(|e| format!("Commit milling failed: {}", e))?;
        Ok(milling_id)
    }

    pub fn get_ledger_entry(&self, id: i64) -> Result<Option<LedgerEntry>, String> {
        self.conn
            .query_row(
                "SELECT id, date, commodity, delta_kg, delta_bags, kind, variety, harvest_date, destination, note, milling_id,
                        donor_name, donor_phone, donor_address
                 FROM ledger WHERE id = ?1",
                params![id],
                Self::map_ledger_row,
            )
            .optional()
            .map_err(|e| format!("Query ledger entry failed: {}", e))
    }

    pub fn get_milling_detail(&self, milling_id: i64) -> Result<Option<MillingDetail>, String> {
        let record = self
            .conn
            .query_row(
                "SELECT id, date, paddy_kg, paddy_bags, rice_kg, broken_kg, husk_bags, service_done
                 FROM milling WHERE id = ?1",
                params![milling_id],
                Self::map_milling_row,
            )
            .optional()
            .map_err(|e| format!("Query milling failed: {}", e))?;

        let Some(rec) = record else {
            return Ok(None);
        };

        let prev_service: Option<(String, i64)> = self
            .conn
            .query_row(
                "SELECT date, id FROM milling
                 WHERE service_done = 1
                   AND ((date < ?1) OR (date = ?1 AND id < ?2))
                 ORDER BY date DESC, id DESC
                 LIMIT 1",
                params![rec.date, rec.id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| format!("Query prev service failed: {}", e))?;

        let up_to_this: f64 = match prev_service {
            Some((ps_date, ps_id)) => self
                .conn
                .query_row(
                    "SELECT COALESCE(SUM(paddy_kg), 0) FROM milling
                     WHERE ((date > ?1) OR (date = ?1 AND id > ?2))
                       AND ((date < ?3) OR (date = ?3 AND id <= ?4))",
                    params![ps_date, ps_id, rec.date, rec.id],
                    |r| r.get(0),
                )
                .map_err(|e| format!("Query cycle up to milling failed: {}", e))?,
            None => self
                .conn
                .query_row(
                    "SELECT COALESCE(SUM(paddy_kg), 0) FROM milling
                     WHERE (date < ?1) OR (date = ?1 AND id <= ?2)",
                    params![rec.date, rec.id],
                    |r| r.get(0),
                )
                .map_err(|e| format!("Query cycle up to milling failed: {}", e))?,
        };

        let now_progress = self.get_machine_service_progress_kg()?;
        Ok(Some(MillingDetail {
            milling: rec,
            milled_in_cycle_up_to_this_kg: validation::round_kg(up_to_this.max(0.0)),
            milled_since_last_service_now_kg: now_progress,
        }))
    }

    pub fn get_history(&self, limit: usize) -> Result<Vec<HistoryItem>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "
                SELECT 0 AS is_milling, id AS sort_id, date,
                       commodity, delta_kg, delta_bags, kind, variety, harvest_date, destination, note, milling_id,
                       donor_name, donor_phone, donor_address,
                       0.0 AS p_kg, 0 AS p_bags, 0.0 AS r_kg, 0.0 AS b_kg, 0 AS h_bags, 0 AS s_done, id AS max_lid
                FROM ledger WHERE milling_id IS NULL
                UNION ALL
                SELECT 1 AS is_milling, m.id AS sort_id, m.date,
                       'PADDY' AS commodity, 0.0 AS delta_kg, 0 AS delta_bags, 'MILLING_PADDY_OUT' AS kind,
                       NULL AS variety, NULL AS harvest_date, NULL AS destination, NULL AS note, m.id AS milling_id,
                       NULL AS donor_name, NULL AS donor_phone, NULL AS donor_address,
                       m.paddy_kg AS p_kg, m.paddy_bags AS p_bags, m.rice_kg AS r_kg, m.broken_kg AS b_kg, m.husk_bags AS h_bags,
                       m.service_done AS s_done, COALESCE((SELECT MAX(id) FROM ledger l WHERE l.milling_id = m.id), m.id) AS max_lid
                FROM milling m
                ORDER BY date DESC, max_lid DESC, is_milling DESC, sort_id DESC
                LIMIT ?1
                ",
            )
            .map_err(|e| format!("Prepare history failed: {}", e))?;

        let rows = stmt
            .query_map(params![limit as i64], |row| {
                let is_milling: i64 = row.get(0)?;
                if is_milling == 1 {
                    Ok(HistoryItem::Milling {
                        milling: MillingRecord {
                            id: row.get(1)?,
                            date: row.get(2)?,
                            paddy_kg: row.get(15)?,
                            paddy_bags: row.get(16)?,
                            rice_kg: row.get(17)?,
                            broken_kg: row.get(18)?,
                            husk_bags: row.get(19)?,
                            service_done: row.get::<_, i64>(20)? != 0,
                        },
                        max_ledger_id: row.get(21)?,
                    })
                } else {
                    let comm_s: String = row.get(3)?;
                    let kind_s: String = row.get(6)?;
                    Ok(HistoryItem::Ledger(LedgerEntry {
                        id: row.get(1)?,
                        date: row.get(2)?,
                        commodity: Commodity::from_db(&comm_s).unwrap_or(Commodity::Paddy),
                        delta_kg: row.get(4)?,
                        delta_bags: row.get(5)?,
                        kind: LedgerKind::from_db(&kind_s).unwrap_or(LedgerKind::PaddyIn),
                        variety: row.get(7)?,
                        harvest_date: row.get(8)?,
                        destination: row.get(9)?,
                        note: row.get(10)?,
                        milling_id: row.get(11)?,
                        donor_name: row.get(12)?,
                        donor_phone: row.get(13)?,
                        donor_address: row.get(14)?,
                    }))
                }
            })
            .map_err(|e| format!("Query history failed: {}", e))?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| format!("Read history row failed: {}", e))?);
        }
        Ok(out)
    }

    pub fn delete_ledger_entry(&mut self, id: i64, lang: Lang) -> Result<(), String> {
        let entry = self
            .get_ledger_entry(id)?
            .ok_or_else(|| i18n::err_not_found(lang).to_string())?;
        if entry.milling_id.is_some() {
            return Err(i18n::err_delete_milling_linked(lang).to_string());
        }

        let balances = self.get_balances()?;
        let ok = match entry.commodity {
            Commodity::Paddy => {
                (balances.paddy_kg - entry.delta_kg >= -validation::EPSILON)
                    && (balances.paddy_bags - entry.delta_bags >= 0)
            }
            Commodity::Rice => balances.rice_kg - entry.delta_kg >= -validation::EPSILON,
            Commodity::Broken => balances.broken_kg - entry.delta_kg >= -validation::EPSILON,
            Commodity::Husk => balances.husk_bags - entry.delta_bags >= 0,
        };
        if !ok {
            return Err(i18n::err_delete_negative_stock(
                lang,
                i18n::commodity_label(lang, entry.commodity),
            ));
        }

        self.conn
            .execute("DELETE FROM ledger WHERE id = ?1", params![id])
            .map_err(|e| format!("Delete ledger entry failed: {}", e))?;
        Ok(())
    }

    pub fn delete_milling(&mut self, milling_id: i64, lang: Lang) -> Result<(), String> {
        let detail = self
            .get_milling_detail(milling_id)?
            .ok_or_else(|| i18n::err_not_found(lang).to_string())?;
        let m = detail.milling;
        let balances = self.get_balances()?;

        if (balances.rice_kg - m.rice_kg < -validation::EPSILON)
            || (balances.broken_kg - m.broken_kg < -validation::EPSILON)
            || (balances.husk_bags - m.husk_bags < 0)
        {
            return Err(i18n::err_delete_milling_negative(lang).to_string());
        }

        let tx = self
            .conn
            .transaction()
            .map_err(|e| format!("Begin delete milling tx failed: {}", e))?;
        tx.execute("DELETE FROM ledger WHERE milling_id = ?1", params![milling_id])
            .map_err(|e| format!("Delete milling ledger failed: {}", e))?;
        tx.execute("DELETE FROM milling WHERE id = ?1", params![milling_id])
            .map_err(|e| format!("Delete milling row failed: {}", e))?;
        tx.commit().map_err(|e| format!("Commit delete milling failed: {}", e))?;
        Ok(())
    }

    pub fn get_period_summary(&self, period_prefix: &str) -> Result<PeriodSummary, String> {
        let (start_date, end_date) = if period_prefix.len() == 4 {
            (format!("{}-01-01", period_prefix), format!("{}-12-31", period_prefix))
        } else {
            (format!("{}-01", period_prefix), format!("{}-31", period_prefix))
        };

        let mut s = PeriodSummary {
            start_date: start_date.clone(),
            end_date: end_date.clone(),
            balances: self.get_balances()?,
            milled_since_last_service_kg: self.get_machine_service_progress_kg()?,
            ..Default::default()
        };

        let mut stmt = self
            .conn
            .prepare(
                "SELECT kind, COALESCE(SUM(ABS(delta_kg)), 0), COALESCE(SUM(ABS(delta_bags)), 0)
                 FROM ledger WHERE date >= ?1 AND date <= ?2 GROUP BY kind",
            )
            .map_err(|e| format!("Prepare period summary failed: {}", e))?;

        let rows = stmt
            .query_map(params![start_date, end_date], |row| {
                let kind_s: String = row.get(0)?;
                let sum_kg: f64 = row.get(1)?;
                let sum_bags: i64 = row.get(2)?;
                Ok((kind_s, sum_kg, sum_bags))
            })
            .map_err(|e| format!("Query period summary failed: {}", e))?;

        for row in rows {
            let (kind_s, sum_kg, sum_bags) =
                row.map_err(|e| format!("Read summary row failed: {}", e))?;
            if let Some(kind) = LedgerKind::from_db(&kind_s) {
                match kind {
                    LedgerKind::PaddyIn => {
                        s.paddy_in_kg = validation::round_kg(sum_kg);
                        s.paddy_in_bags = sum_bags;
                    }
                    LedgerKind::MillingPaddyOut => {
                        s.milling_paddy_kg = validation::round_kg(sum_kg);
                        s.milling_paddy_bags = sum_bags;
                    }
                    LedgerKind::MillingRiceIn => {
                        s.milling_rice_kg = validation::round_kg(sum_kg);
                    }
                    LedgerKind::RiceIn => {
                        s.rice_in_kg = validation::round_kg(sum_kg);
                        s.rice_in_bags = sum_bags;
                    }
                    LedgerKind::RiceOut => s.rice_out_kg = validation::round_kg(sum_kg),
                    LedgerKind::MillingBrokenIn => {
                        s.broken_produced_kg = validation::round_kg(sum_kg);
                        s.milling_broken_kg = validation::round_kg(sum_kg);
                    }
                    LedgerKind::BrokenOut => s.broken_out_kg = validation::round_kg(sum_kg),
                    LedgerKind::MillingHuskIn => s.milling_husk_bags = sum_bags,
                    LedgerKind::HuskOut => s.husk_out_bags = sum_bags,
                    LedgerKind::Correction => {}
                }
            }
        }

        let (m_count, svc_count): (i64, i64) = self
            .conn
            .query_row(
                "SELECT COUNT(*), COALESCE(SUM(service_done), 0) FROM milling WHERE date >= ?1 AND date <= ?2",
                params![s.start_date, s.end_date],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(|e| format!("Query milling counts failed: {}", e))?;
        s.milling_count = m_count;
        s.service_count = svc_count;
        Ok(s)
    }

    pub fn export_snapshot(&self) -> Result<BackupSnapshot, String> {
        let mut m_stmt = self
            .conn
            .prepare(
                "SELECT id, date, paddy_kg, paddy_bags, rice_kg, broken_kg, husk_bags, service_done
                 FROM milling ORDER BY id ASC",
            )
            .map_err(|e| format!("Prepare milling export failed: {}", e))?;
        let m_rows = m_stmt
            .query_map([], Self::map_milling_row)
            .map_err(|e| format!("Query milling export failed: {}", e))?;
        let mut millings = Vec::new();
        for r in m_rows {
            millings.push(r.map_err(|e| format!("Read milling export failed: {}", e))?);
        }

        let mut l_stmt = self
            .conn
            .prepare(
                "SELECT id, date, commodity, delta_kg, delta_bags, kind, variety, harvest_date, destination, note, milling_id,
                        donor_name, donor_phone, donor_address
                 FROM ledger ORDER BY id ASC",
            )
            .map_err(|e| format!("Prepare ledger export failed: {}", e))?;
        let l_rows = l_stmt
            .query_map([], Self::map_ledger_row)
            .map_err(|e| format!("Query ledger export failed: {}", e))?;
        let mut ledger_entries = Vec::new();
        for r in l_rows {
            ledger_entries.push(r.map_err(|e| format!("Read ledger export failed: {}", e))?);
        }

        Ok(BackupSnapshot {
            millings,
            ledger_entries,
        })
    }

    pub fn apply_validated_backup(&mut self, snapshot: &BackupSnapshot) -> Result<(), String> {
        let tx = self
            .conn
            .transaction()
            .map_err(|e| format!("Begin restore tx failed: {}", e))?;
        tx.execute("DELETE FROM ledger", [])
            .map_err(|e| format!("Clear ledger failed: {}", e))?;
        tx.execute("DELETE FROM milling", [])
            .map_err(|e| format!("Clear milling failed: {}", e))?;

        for m in &snapshot.millings {
            tx.execute(
                "INSERT INTO milling (id, date, paddy_kg, paddy_bags, rice_kg, broken_kg, husk_bags, service_done)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    m.id,
                    m.date,
                    m.paddy_kg,
                    m.paddy_bags,
                    m.rice_kg,
                    m.broken_kg,
                    m.husk_bags,
                    if m.service_done { 1 } else { 0 }
                ],
            )
            .map_err(|e| format!("Restore milling row failed: {}", e))?;
        }

        for l in &snapshot.ledger_entries {
            tx.execute(
                "INSERT INTO ledger (id, date, commodity, delta_kg, delta_bags, kind, variety, harvest_date, destination, note, milling_id, donor_name, donor_phone, donor_address)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
                params![
                    l.id,
                    l.date,
                    l.commodity.db_value(),
                    l.delta_kg,
                    l.delta_bags,
                    l.kind.db_value(),
                    l.variety,
                    l.harvest_date,
                    l.destination,
                    l.note,
                    l.milling_id,
                    l.donor_name,
                    l.donor_phone,
                    l.donor_address
                ],
            )
            .map_err(|e| format!("Restore ledger row failed: {}", e))?;
        }

        tx.commit().map_err(|e| format!("Commit restore failed: {}", e))?;
        Ok(())
    }

    pub fn clear_all_data(&mut self) -> Result<(), String> {
        let tx = self
            .conn
            .transaction()
            .map_err(|e| format!("Begin clear tx failed: {}", e))?;
        tx.execute("DELETE FROM ledger", [])
            .map_err(|e| format!("Clear ledger failed: {}", e))?;
        tx.execute("DELETE FROM milling", [])
            .map_err(|e| format!("Clear milling failed: {}", e))?;
        let _ = tx.execute("DELETE FROM sqlite_sequence", []);
        tx.commit().map_err(|e| format!("Commit clear failed: {}", e))?;
        Ok(())
    }

    fn map_ledger_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<LedgerEntry> {
        let comm_s: String = row.get(2)?;
        let kind_s: String = row.get(5)?;
        Ok(LedgerEntry {
            id: row.get(0)?,
            date: row.get(1)?,
            commodity: Commodity::from_db(&comm_s).unwrap_or(Commodity::Paddy),
            delta_kg: row.get(3)?,
            delta_bags: row.get(4)?,
            kind: LedgerKind::from_db(&kind_s).unwrap_or(LedgerKind::PaddyIn),
            variety: row.get(6)?,
            harvest_date: row.get(7)?,
            destination: row.get(8)?,
            note: row.get(9)?,
            milling_id: row.get(10)?,
            donor_name: row.get(11)?,
            donor_phone: row.get(12)?,
            donor_address: row.get(13)?,
        })
    }

    fn map_milling_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<MillingRecord> {
        let svc: i64 = row.get(7)?;
        Ok(MillingRecord {
            id: row.get(0)?,
            date: row.get(1)?,
            paddy_kg: row.get(2)?,
            paddy_bags: row.get(3)?,
            rice_kg: row.get(4)?,
            broken_kg: row.get(5)?,
            husk_bags: row.get(6)?,
            service_done: svc != 0,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backup;

    #[test]
    fn test_paddy_in_donor_note_and_milling_flow() {
        let mut db = StoreDb::open_in_memory().unwrap();
        let entry_id = db
            .add_paddy_in(
                "2026-12-01",
                "Samba",
                20,
                1000.0,
                "K. Perera",
                "0771234567",
                "Kandy Road",
                "Harvest donation",
                Lang::En,
            )
            .unwrap();

        let saved = db.get_ledger_entry(entry_id).unwrap().unwrap();
        assert_eq!(saved.donor_name.as_deref(), Some("K. Perera"));
        assert_eq!(saved.donor_phone.as_deref(), Some("0771234567"));
        assert_eq!(saved.donor_address.as_deref(), Some("Kandy Road"));
        assert_eq!(saved.note.as_deref(), Some("Harvest donation"));

        let b1 = db.get_balances().unwrap();
        assert_eq!(b1.paddy_bags, 20);
        assert!((b1.paddy_kg - 1000.0).abs() < 1e-6);

        let mid = db
            .add_milling("2026-12-02", 400.0, 8, 260.0, 22.5, 9, false, "Batch 1", Lang::En)
            .unwrap();
        let b2 = db.get_balances().unwrap();
        assert!((b2.paddy_kg - 600.0).abs() < 1e-6);
        assert_eq!(b2.paddy_bags, 12);
        assert!((b2.rice_kg - 260.0).abs() < 1e-6);
        assert!((b2.broken_kg - 22.5).abs() < 1e-6);
        assert_eq!(b2.husk_bags, 9);
        assert!((db.get_machine_service_progress_kg().unwrap() - 400.0).abs() < 1e-6);

        let hist = db.get_history(10).unwrap();
        assert_eq!(hist.len(), 2);
        assert!(matches!(hist[0], HistoryItem::Milling { .. }));
        assert!(matches!(hist[1], HistoryItem::Ledger(_)));

        // Issue too much rice fails
        assert!(db.add_rice_out("2026-12-03", "Dana", 300.0, "", Lang::En).is_err());

        // Delete milling succeeds while rice untouched
        db.delete_milling(mid, Lang::En).unwrap();
        let b3 = db.get_balances().unwrap();
        assert!((b3.paddy_kg - 1000.0).abs() < 1e-6);
        assert!((b3.rice_kg - 0.0).abs() < 1e-6);
    }

    #[test]
    fn test_service_meter_resets_after_service_done() {
        let mut db = StoreDb::open_in_memory().unwrap();
        db.add_paddy_in("2026-12-01", "Nadu", 400, 20000.0, "", "", "", "", Lang::En)
            .unwrap();
        db.add_milling("2026-12-02", 8000.0, 160, 5200.0, 200.0, 100, true, "Serviced", Lang::En)
            .unwrap();
        assert!((db.get_machine_service_progress_kg().unwrap() - 0.0).abs() < 1e-6);

        db.add_milling("2026-12-03", 1250.5, 25, 800.0, 40.0, 20, false, "", Lang::En)
            .unwrap();
        assert!((db.get_machine_service_progress_kg().unwrap() - 1250.5).abs() < 1e-6);
    }

    #[test]
    fn test_backup_roundtrip_and_clear_all() {
        let mut db = StoreDb::open_in_memory().unwrap();
        db.add_paddy_in(
            "2026-12-05",
            "Keeri Samba",
            10,
            500.0,
            "D. Silva",
            "0710000000",
            "Matale",
            "Morning load",
            Lang::En,
        )
        .unwrap();
        db.add_rice_in("2026-12-06", "Full Moon Dana", 50.0, "", Lang::En)
            .unwrap();

        let snap = db.export_snapshot().unwrap();
        let json = backup::encode_snapshot(&snap);
        let parsed = backup::decode_and_validate(&json).unwrap();
        assert_eq!(parsed.ledger_entries.len(), 2);

        db.clear_all_data().unwrap();
        let cleared = db.get_balances().unwrap();
        assert_eq!(cleared.paddy_bags, 0);
        assert!((cleared.rice_kg - 0.0).abs() < 1e-6);

        db.apply_validated_backup(&parsed).unwrap();
        let restored = db.get_balances().unwrap();
        assert_eq!(restored.paddy_bags, 10);
        assert!((restored.rice_kg - 50.0).abs() < 1e-6);
        let restored_hist = db.get_history(10).unwrap();
        assert_eq!(restored_hist.len(), 2);
    }
}
