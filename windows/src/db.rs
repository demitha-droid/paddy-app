use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension};

use crate::formatters;
use crate::i18n;
use crate::models::{
    AramayaNeedStatus, AramayaRiceMeterState, AramayaRiceNeed, BackupSnapshot, Commodity,
    HistoryItem, KwhDisplayReading, Lang, LedgerEntry, LedgerKind, MeterReading, MillingDetail,
    MillingRecord, NoticePriority, NoticeStatus, PeriodSummary, StockBalances, StoreNotice,
};
use crate::validation;

#[allow(dead_code)]
pub const DB_VERSION: i32 = 9;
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
                ",
            )
            .map_err(|e| format!("Configure DB failed: {}", e))?;

        let user_version: i32 = self
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(|e| format!("Read user_version failed: {}", e))?;

        let has_milling: bool = self
            .conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='milling')",
                [],
                |r| r.get(0),
            )
            .map_err(|e| format!("Check milling table failed: {}", e))?;

        if !has_milling {
            self.conn
                .execute_batch(
                    "
                    CREATE TABLE milling (
                        id INTEGER PRIMARY KEY AUTOINCREMENT,
                        date TEXT,
                        end_date TEXT,
                        variety TEXT,
                        paddy_kg REAL,
                        paddy_bags INTEGER,
                        rice_kg REAL,
                        broken_kg REAL,
                        husk_bags INTEGER,
                        meter_start REAL,
                        meter_end REAL,
                        service_done INTEGER NOT NULL DEFAULT 0
                    );
                    CREATE TABLE ledger (
                        id INTEGER PRIMARY KEY AUTOINCREMENT,
                        date TEXT,
                        commodity TEXT NOT NULL,
                        delta_kg REAL,
                        delta_bags INTEGER,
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
                    CREATE TABLE IF NOT EXISTS notices (
                        id TEXT PRIMARY KEY,
                        title TEXT NOT NULL,
                        note TEXT,
                        priority TEXT NOT NULL DEFAULT 'NORMAL',
                        status TEXT NOT NULL DEFAULT 'OPEN',
                        created_by TEXT,
                        created_at INTEGER NOT NULL,
                        updated_at INTEGER NOT NULL,
                        resolved_by TEXT,
                        resolved_at INTEGER,
                        resolved_note TEXT
                    );
                    CREATE INDEX IF NOT EXISTS idx_notices_status_time ON notices(status, updated_at DESC);
                    CREATE TABLE IF NOT EXISTS meter_readings (
                        id TEXT PRIMARY KEY,
                        start_date TEXT NOT NULL,
                        end_date TEXT,
                        meter_start REAL,
                        meter_end REAL,
                        kwh REAL NOT NULL,
                        rice_kg REAL,
                        note TEXT,
                        updated_at INTEGER NOT NULL DEFAULT 0
                    );
                    CREATE INDEX IF NOT EXISTS idx_meter_readings_date ON meter_readings(start_date ASC, updated_at ASC);
                    CREATE TABLE IF NOT EXISTS aramaya_rice_needs (
                        id TEXT PRIMARY KEY,
                        kg REAL NOT NULL,
                        date TEXT,
                        note TEXT,
                        updated_at INTEGER NOT NULL DEFAULT 0,
                        status TEXT NOT NULL DEFAULT 'OPEN',
                        priority TEXT NOT NULL DEFAULT 'NORMAL',
                        due_date TEXT,
                        variety TEXT,
                        requested_by TEXT,
                        fulfilled_kg REAL,
                        fulfilled_date TEXT,
                        fulfilled_by TEXT,
                        fulfilled_at INTEGER,
                        fulfilled_note TEXT
                    );
                    CREATE INDEX IF NOT EXISTS idx_aramaya_needs_time ON aramaya_rice_needs(updated_at DESC);
                    PRAGMA user_version = 9;
                    ",
                )
                .map_err(|e| format!("Init v3 schema failed: {}", e))?;
            return Ok(());
        }

        if user_version < 2 {
            for col in ["donor_name", "donor_phone", "donor_address"] {
                if !self.has_column("ledger", col)? {
                    self.conn
                        .execute(&format!("ALTER TABLE ledger ADD COLUMN {} TEXT", col), [])
                        .map_err(|e| format!("Migrate column {} failed: {}", col, e))?;
                }
            }
        }

        if user_version < 3 {
            let tx = self
                .conn
                .transaction()
                .map_err(|e| format!("Begin v3 migrate tx failed: {}", e))?;
            tx.execute_batch(
                "
                CREATE TABLE milling_v3 (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    date TEXT,
                    end_date TEXT,
                    variety TEXT,
                    paddy_kg REAL,
                    paddy_bags INTEGER,
                    rice_kg REAL,
                    broken_kg REAL,
                    husk_bags INTEGER,
                    meter_start REAL,
                    meter_end REAL,
                    service_done INTEGER NOT NULL DEFAULT 0
                );
                CREATE TABLE ledger_v3 (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    date TEXT,
                    commodity TEXT NOT NULL,
                    delta_kg REAL,
                    delta_bags INTEGER,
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
                INSERT INTO milling_v3 (id, date, end_date, variety, paddy_kg, paddy_bags, rice_kg, broken_kg, husk_bags, meter_start, meter_end, service_done)
                SELECT id, date, date, NULL, paddy_kg, paddy_bags, rice_kg, broken_kg, husk_bags, NULL, NULL, service_done
                FROM milling;
                INSERT INTO ledger_v3 (id, date, commodity, delta_kg, delta_bags, kind, variety, harvest_date, destination, note, milling_id, donor_name, donor_phone, donor_address)
                SELECT id, date, commodity, delta_kg, delta_bags, kind, variety, harvest_date, destination, note, milling_id, donor_name, donor_phone, donor_address
                FROM ledger;
                DROP TABLE ledger;
                DROP TABLE milling;
                ALTER TABLE milling_v3 RENAME TO milling;
                ALTER TABLE ledger_v3 RENAME TO ledger;
                CREATE INDEX IF NOT EXISTS idx_ledger_date ON ledger(date);
                CREATE INDEX IF NOT EXISTS idx_ledger_commodity ON ledger(commodity);
                CREATE INDEX IF NOT EXISTS idx_ledger_milling_id ON ledger(milling_id);
                CREATE INDEX IF NOT EXISTS idx_milling_date ON milling(date);
                PRAGMA user_version = 3;
                ",
            )
            .map_err(|e| format!("Migrate v3 schema failed: {}", e))?;
            tx.commit().map_err(|e| format!("Commit v3 migrate failed: {}", e))?;
        }
        if user_version < 4 {
            self.conn
                .execute_batch(
                    "
                    CREATE TABLE IF NOT EXISTS notices (
                        id TEXT PRIMARY KEY,
                        title TEXT NOT NULL,
                        note TEXT,
                        priority TEXT NOT NULL DEFAULT 'NORMAL',
                        status TEXT NOT NULL DEFAULT 'OPEN',
                        created_by TEXT,
                        created_at INTEGER NOT NULL,
                        updated_at INTEGER NOT NULL,
                        resolved_by TEXT,
                        resolved_at INTEGER
                    );
                    CREATE INDEX IF NOT EXISTS idx_notices_status_time ON notices(status, updated_at DESC);
                    PRAGMA user_version = 4;
                    ",
                )
                .map_err(|e| format!("Migrate v4 schema failed: {}", e))?;
        }
        if user_version < 5 {
            self.conn
                .execute_batch(
                    "
                    CREATE TABLE IF NOT EXISTS meter_readings (
                        id TEXT PRIMARY KEY,
                        start_date TEXT NOT NULL,
                        end_date TEXT,
                        meter_start REAL,
                        meter_end REAL,
                        kwh REAL NOT NULL,
                        note TEXT,
                        updated_at INTEGER NOT NULL DEFAULT 0
                    );
                    CREATE INDEX IF NOT EXISTS idx_meter_readings_date ON meter_readings(start_date ASC, updated_at ASC);
                    PRAGMA user_version = 5;
                    ",
                )
                .map_err(|e| format!("Migrate v5 schema failed: {}", e))?;
        }
        if user_version < 6 {
            self.conn
                .execute_batch(
                    "
                    CREATE TABLE IF NOT EXISTS aramaya_rice_needs (
                        id TEXT PRIMARY KEY,
                        kg REAL NOT NULL,
                        date TEXT,
                        note TEXT,
                        updated_at INTEGER NOT NULL DEFAULT 0
                    );
                    CREATE INDEX IF NOT EXISTS idx_aramaya_needs_time ON aramaya_rice_needs(updated_at DESC);
                    PRAGMA user_version = 6;
                    ",
                )
                .map_err(|e| format!("Migrate v6 schema failed: {}", e))?;
        }
        if user_version < 7 {
            if !self.has_column("meter_readings", "rice_kg")? {
                self.conn
                    .execute("ALTER TABLE meter_readings ADD COLUMN rice_kg REAL", [])
                    .map_err(|e| format!("Migrate v7 add meter_readings.rice_kg failed: {}", e))?;
            }
            self.conn
                .execute_batch("PRAGMA user_version = 7;")
                .map_err(|e| format!("Migrate v7 schema version failed: {}", e))?;
        }
        if user_version < 8 {
            if !self.has_column("notices", "resolved_note")? {
                self.conn
                    .execute("ALTER TABLE notices ADD COLUMN resolved_note TEXT", [])
                    .map_err(|e| format!("Migrate v8 add notices.resolved_note failed: {}", e))?;
            }
            self.conn
                .execute_batch("PRAGMA user_version = 8;")
                .map_err(|e| format!("Migrate v8 schema version failed: {}", e))?;
        }
        if user_version < 9 {
            let cols = [
                ("status", "TEXT NOT NULL DEFAULT 'OPEN'"),
                ("priority", "TEXT NOT NULL DEFAULT 'NORMAL'"),
                ("due_date", "TEXT"),
                ("variety", "TEXT"),
                ("requested_by", "TEXT"),
                ("fulfilled_kg", "REAL"),
                ("fulfilled_date", "TEXT"),
                ("fulfilled_by", "TEXT"),
                ("fulfilled_at", "INTEGER"),
                ("fulfilled_note", "TEXT"),
            ];
            for (col, decl) in cols {
                if !self.has_column("aramaya_rice_needs", col)? {
                    self.conn
                        .execute(
                            &format!("ALTER TABLE aramaya_rice_needs ADD COLUMN {} {}", col, decl),
                            [],
                        )
                        .map_err(|e| format!("Migrate v9 add aramaya_rice_needs.{} failed: {}", col, e))?;
                }
            }
            self.conn
                .execute_batch("PRAGMA user_version = 9;")
                .map_err(|e| format!("Migrate v9 schema version failed: {}", e))?;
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
                "SELECT COALESCE(date, ''), id FROM milling
                 WHERE service_done = 1
                 ORDER BY COALESCE(date, '') DESC, id DESC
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
                     WHERE (COALESCE(date, '') > ?1) OR (COALESCE(date, '') = ?1 AND id > ?2)",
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

    #[allow(dead_code)]
    pub fn get_distinct_varieties(&self) -> Result<Vec<String>, String> {
        self.get_distinct_varieties_for(Commodity::Paddy)
    }

    pub fn get_distinct_varieties_for(&self, commodity: Commodity) -> Result<Vec<String>, String> {
        let mut out: Vec<String> = Vec::new();
        let mut stmt = self
            .conn
            .prepare(
                "SELECT DISTINCT TRIM(variety) FROM ledger
                 WHERE commodity = ?1 AND variety IS NOT NULL AND TRIM(variety) != ''
                 ORDER BY TRIM(variety) COLLATE NOCASE",
            )
            .map_err(|e| format!("Prepare varieties failed: {}", e))?;
        let rows = stmt
            .query_map(params![commodity.db_value()], |r| r.get::<_, String>(0))
            .map_err(|e| format!("Query varieties failed: {}", e))?;
        for r in rows {
            let v = r.map_err(|e| format!("Read variety failed: {}", e))?;
            if !out.iter().any(|x| x.eq_ignore_ascii_case(&v)) {
                out.push(v);
            }
        }
        if commodity == Commodity::Paddy {
            let mut mstmt = self
                .conn
                .prepare(
                    "SELECT DISTINCT TRIM(variety) FROM milling
                     WHERE variety IS NOT NULL AND TRIM(variety) != ''
                     ORDER BY TRIM(variety) COLLATE NOCASE",
                )
                .map_err(|e| format!("Prepare milling varieties failed: {}", e))?;
            let mrows = mstmt
                .query_map([], |r| r.get::<_, String>(0))
                .map_err(|e| format!("Query milling varieties failed: {}", e))?;
            for r in mrows {
                let v = r.map_err(|e| format!("Read milling variety failed: {}", e))?;
                if !out.iter().any(|x| x.eq_ignore_ascii_case(&v)) {
                    out.push(v);
                }
            }
        }
        out.sort_by_key(|a| a.to_lowercase());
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

    #[allow(clippy::too_many_arguments)]
    pub fn add_paddy_in(
        &mut self,
        date: Option<&str>,
        variety: Option<&str>,
        bags: Option<i64>,
        weight_kg: Option<f64>,
        donor_name: &str,
        donor_phone: &str,
        donor_address: &str,
        note: &str,
        lang: Lang,
    ) -> Result<i64, String> {
        let d = match date {
            Some(s) => validation::parse_optional_date(s, i18n::field_date(lang), lang)?,
            None => None,
        };
        let var_clean = variety.and_then(|v| validation::parse_optional_text(v, 120));
        let note_clean = validation::parse_optional_text(note, 250);
        let d_name = validation::parse_optional_text(donor_name, 120);
        let d_phone = validation::parse_optional_text(donor_phone, 40);
        let d_addr = validation::parse_optional_text(donor_address, 200);
        let kg = weight_kg.map(validation::round_kg);
        if let Some(b) = bags {
            if b < 0 {
                return Err(i18n::err_negative(lang, i18n::field_bags(lang)));
            }
        }
        if let Some(k) = kg {
            if k < 0.0 {
                return Err(i18n::err_negative(lang, i18n::field_weight_kg(lang)));
            }
        }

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
        date: Option<&str>,
        source: Option<&str>,
        variety: Option<&str>,
        weight_kg: Option<f64>,
        bags: Option<i64>,
        note: &str,
        lang: Lang,
    ) -> Result<i64, String> {
        let d = match date {
            Some(s) => validation::parse_optional_date(s, i18n::field_date(lang), lang)?,
            None => None,
        };
        let src_clean = source.and_then(|s| validation::parse_optional_text(s, 120));
        let var_clean = variety.and_then(|s| validation::parse_optional_text(s, 120));
        let note_clean = validation::parse_optional_text(note, 250);
        let kg = weight_kg.map(validation::round_kg);
        if let Some(k) = kg {
            if k < 0.0 {
                return Err(i18n::err_negative(lang, i18n::field_weight_kg(lang)));
            }
        }
        if let Some(b) = bags {
            if b < 0 {
                return Err(i18n::err_negative(lang, i18n::field_bags(lang)));
            }
        }

        self.conn
            .execute(
                "INSERT INTO ledger (date, commodity, delta_kg, delta_bags, kind, variety, harvest_date, destination, note, milling_id, donor_name, donor_phone, donor_address)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL, ?7, ?8, NULL, NULL, NULL, NULL)",
                params![
                    d,
                    Commodity::Rice.db_value(),
                    kg,
                    bags,
                    LedgerKind::RiceIn.db_value(),
                    var_clean,
                    src_clean,
                    note_clean
                ],
            )
            .map_err(|e| format!("Insert rice_in failed: {}", e))?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn add_rice_out(
        &mut self,
        date: Option<&str>,
        destination: Option<&str>,
        weight_kg: Option<f64>,
        note: &str,
        lang: Lang,
    ) -> Result<i64, String> {
        let d = match date {
            Some(s) => validation::parse_optional_date(s, i18n::field_date(lang), lang)?,
            None => None,
        };
        let dest_clean = destination.and_then(|s| validation::parse_optional_text(s, 120));
        let note_clean = validation::parse_optional_text(note, 250);
        let kg = weight_kg.map(validation::round_kg);
        if let Some(k) = kg {
            if k < 0.0 {
                return Err(i18n::err_negative(lang, i18n::field_weight_kg(lang)));
            }
            let balances = self.get_balances()?;
            if k > balances.rice_kg + validation::EPSILON {
                return Err(i18n::err_insufficient_rice(
                    lang,
                    &formatters::format_kg_unit(balances.rice_kg),
                    &formatters::format_kg_unit(k),
                ));
            }
        }

        self.conn
            .execute(
                "INSERT INTO ledger (date, commodity, delta_kg, delta_bags, kind, variety, harvest_date, destination, note, milling_id, donor_name, donor_phone, donor_address)
                 VALUES (?1, ?2, ?3, NULL, ?4, NULL, NULL, ?5, ?6, NULL, NULL, NULL, NULL)",
                params![
                    d,
                    Commodity::Rice.db_value(),
                    kg.map(|v| -v),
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
        date: Option<&str>,
        destination: Option<&str>,
        weight_kg: Option<f64>,
        note: &str,
        lang: Lang,
    ) -> Result<i64, String> {
        let d = match date {
            Some(s) => validation::parse_optional_date(s, i18n::field_date(lang), lang)?,
            None => None,
        };
        let dest_clean = destination.and_then(|s| validation::parse_optional_text(s, 120));
        let note_clean = validation::parse_optional_text(note, 250);
        let kg = weight_kg.map(validation::round_kg);
        if let Some(k) = kg {
            if k < 0.0 {
                return Err(i18n::err_negative(lang, i18n::field_weight_kg(lang)));
            }
            let balances = self.get_balances()?;
            if k > balances.broken_kg + validation::EPSILON {
                return Err(i18n::err_insufficient_broken(
                    lang,
                    &formatters::format_kg_unit(balances.broken_kg),
                    &formatters::format_kg_unit(k),
                ));
            }
        }

        self.conn
            .execute(
                "INSERT INTO ledger (date, commodity, delta_kg, delta_bags, kind, variety, harvest_date, destination, note, milling_id, donor_name, donor_phone, donor_address)
                 VALUES (?1, ?2, ?3, NULL, ?4, NULL, NULL, ?5, ?6, NULL, NULL, NULL, NULL)",
                params![
                    d,
                    Commodity::Broken.db_value(),
                    kg.map(|v| -v),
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
        date: Option<&str>,
        destination: Option<&str>,
        bags: Option<i64>,
        note: &str,
        lang: Lang,
    ) -> Result<i64, String> {
        let d = match date {
            Some(s) => validation::parse_optional_date(s, i18n::field_date(lang), lang)?,
            None => None,
        };
        let dest_clean = destination.and_then(|s| validation::parse_optional_text(s, 120));
        let note_clean = validation::parse_optional_text(note, 250);
        if let Some(b) = bags {
            if b < 0 {
                return Err(i18n::err_negative(lang, i18n::field_bags(lang)));
            }
            let balances = self.get_balances()?;
            if b > balances.husk_bags {
                return Err(i18n::err_insufficient_husk(
                    lang,
                    &formatters::format_bags(balances.husk_bags),
                    &formatters::format_bags(b),
                ));
            }
        }

        self.conn
            .execute(
                "INSERT INTO ledger (date, commodity, delta_kg, delta_bags, kind, variety, harvest_date, destination, note, milling_id, donor_name, donor_phone, donor_address)
                 VALUES (?1, ?2, NULL, ?3, ?4, NULL, NULL, ?5, ?6, NULL, NULL, NULL, NULL)",
                params![
                    d,
                    Commodity::Husk.db_value(),
                    bags.map(|v| -v),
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
        date: Option<&str>,
        new_kg: Option<f64>,
        new_bags: Option<i64>,
        note: &str,
        lang: Lang,
    ) -> Result<i64, String> {
        let d = match date {
            Some(s) => validation::parse_optional_date(s, i18n::field_date(lang), lang)?,
            None => None,
        };
        let note_clean = validation::parse_optional_text(note, 250);
        let balances = self.get_balances()?;

        let (delta_kg, delta_bags) = match commodity {
            Commodity::Paddy => {
                let dk = new_kg.map(|k| {
                    let r = validation::round_kg(k);
                    validation::round_kg(r - balances.paddy_kg)
                });
                let dbags = new_bags.map(|b| b - balances.paddy_bags);
                if let Some(k) = new_kg {
                    if k < 0.0 {
                        return Err(i18n::err_negative(lang, i18n::field_counted_kg(lang)));
                    }
                }
                if let Some(b) = new_bags {
                    if b < 0 {
                        return Err(i18n::err_negative(lang, i18n::field_counted_bags(lang)));
                    }
                }
                if (dk.is_some() || dbags.is_some())
                    && dk.map(|v| v.abs() <= validation::EPSILON).unwrap_or(true)
                    && dbags.map(|v| v == 0).unwrap_or(true)
                {
                    return Err(i18n::err_correction_matches(lang).to_string());
                }
                (dk, dbags)
            }
            Commodity::Rice => {
                let dk = new_kg.map(|k| validation::round_kg(validation::round_kg(k) - balances.rice_kg));
                if let Some(k) = new_kg {
                    if k < 0.0 {
                        return Err(i18n::err_negative(lang, i18n::field_counted_kg(lang)));
                    }
                }
                if dk.map(|v| v.abs() <= validation::EPSILON).unwrap_or(false) {
                    return Err(i18n::err_correction_matches(lang).to_string());
                }
                (dk, None)
            }
            Commodity::Broken => {
                let dk = new_kg.map(|k| validation::round_kg(validation::round_kg(k) - balances.broken_kg));
                if let Some(k) = new_kg {
                    if k < 0.0 {
                        return Err(i18n::err_negative(lang, i18n::field_counted_kg(lang)));
                    }
                }
                if dk.map(|v| v.abs() <= validation::EPSILON).unwrap_or(false) {
                    return Err(i18n::err_correction_matches(lang).to_string());
                }
                (dk, None)
            }
            Commodity::Husk => {
                let dbags = new_bags.map(|b| b - balances.husk_bags);
                if let Some(b) = new_bags {
                    if b < 0 {
                        return Err(i18n::err_negative(lang, i18n::field_counted_bags(lang)));
                    }
                }
                if dbags == Some(0) {
                    return Err(i18n::err_correction_matches(lang).to_string());
                }
                (None, dbags)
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

    #[allow(clippy::too_many_arguments)]
    pub fn add_milling(
        &mut self,
        start_date: Option<&str>,
        end_date: Option<&str>,
        variety: Option<&str>,
        paddy_kg: Option<f64>,
        paddy_bags: Option<i64>,
        rice_kg: Option<f64>,
        broken_kg: Option<f64>,
        husk_bags: Option<i64>,
        meter_start: Option<f64>,
        meter_end: Option<f64>,
        service_done: bool,
        note: &str,
        lang: Lang,
    ) -> Result<i64, String> {
        let s_date = match start_date {
            Some(s) => validation::parse_optional_date(s, i18n::label_start_date(lang), lang)?,
            None => None,
        };
        let e_date = match end_date {
            Some(s) => validation::parse_optional_date(s, i18n::label_end_date(lang), lang)?,
            None => None,
        };
        if let (Some(sd), Some(ed)) = (&s_date, &e_date) {
            if ed < sd {
                return Err(i18n::err_end_before_start(lang).to_string());
            }
        }
        if let (Some(ms), Some(me)) = (meter_start, meter_end) {
            if me < ms {
                return Err(i18n::err_meter_end_before_start(lang).to_string());
            }
        }

        let var_clean = variety.and_then(|s| validation::parse_optional_text(s, 120));
        let note_clean = validation::parse_optional_text(note, 250);
        let p_kg = paddy_kg.map(validation::round_kg);
        let r_kg = rice_kg.map(validation::round_kg);
        let b_kg = broken_kg.map(validation::round_kg);
        let m_start = meter_start.map(validation::round_kg);
        let m_end = meter_end.map(validation::round_kg);

        let balances = self.get_balances()?;
        let mut issues = Vec::new();
        if let Some(pk) = p_kg {
            if pk < 0.0 {
                return Err(i18n::err_negative(lang, i18n::field_paddy_taken_kg(lang)));
            }
            if pk > balances.paddy_kg + validation::EPSILON {
                issues.push(i18n::err_milling_kg_exceeds(
                    lang,
                    &formatters::format_kg_unit(balances.paddy_kg),
                ));
            }
        }
        if let Some(pb) = paddy_bags {
            if pb < 0 {
                return Err(i18n::err_negative(lang, i18n::field_paddy_taken_bags(lang)));
            }
            if pb > balances.paddy_bags {
                issues.push(i18n::err_milling_bags_exceeds(
                    lang,
                    &formatters::format_bags(balances.paddy_bags),
                ));
            }
        }
        if !issues.is_empty() {
            return Err(i18n::err_cannot_mill(lang, &issues.join("; ")));
        }

        let tx = self
            .conn
            .transaction()
            .map_err(|e| format!("Begin milling tx failed: {}", e))?;

        tx.execute(
            "INSERT INTO milling (date, end_date, variety, paddy_kg, paddy_bags, rice_kg, broken_kg, husk_bags, meter_start, meter_end, service_done)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                s_date,
                e_date,
                var_clean,
                p_kg,
                paddy_bags,
                r_kg,
                b_kg,
                husk_bags,
                m_start,
                m_end,
                if service_done { 1 } else { 0 }
            ],
        )
        .map_err(|e| format!("Insert milling failed: {}", e))?;
        let milling_id = tx.last_insert_rowid();

        Self::insert_milling_ledger_rows(
            &tx,
            milling_id,
            s_date.as_deref(),
            var_clean.as_deref(),
            note_clean.as_deref(),
            p_kg,
            paddy_bags,
            r_kg,
            b_kg,
            husk_bags,
        )?;

        tx.commit().map_err(|e| format!("Commit milling failed: {}", e))?;
        Ok(milling_id)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_milling(
        &mut self,
        milling_id: i64,
        start_date: Option<&str>,
        end_date: Option<&str>,
        variety: Option<&str>,
        paddy_kg: Option<f64>,
        paddy_bags: Option<i64>,
        rice_kg: Option<f64>,
        broken_kg: Option<f64>,
        husk_bags: Option<i64>,
        meter_start: Option<f64>,
        meter_end: Option<f64>,
        service_done: bool,
        lang: Lang,
    ) -> Result<(), String> {
        let existing = self
            .get_milling_detail(milling_id)?
            .ok_or_else(|| i18n::err_not_found(lang).to_string())?
            .milling;

        let s_date = match start_date {
            Some(s) => validation::parse_optional_date(s, i18n::label_start_date(lang), lang)?,
            None => None,
        };
        let e_date = match end_date {
            Some(s) => validation::parse_optional_date(s, i18n::label_end_date(lang), lang)?,
            None => None,
        };
        if let (Some(sd), Some(ed)) = (&s_date, &e_date) {
            if ed < sd {
                return Err(i18n::err_end_before_start(lang).to_string());
            }
        }
        if let (Some(ms), Some(me)) = (meter_start, meter_end) {
            if me < ms {
                return Err(i18n::err_meter_end_before_start(lang).to_string());
            }
        }

        let var_clean = variety.and_then(|s| validation::parse_optional_text(s, 120));
        let p_kg = paddy_kg.map(validation::round_kg);
        let r_kg = rice_kg.map(validation::round_kg);
        let b_kg = broken_kg.map(validation::round_kg);
        let m_start = meter_start.map(validation::round_kg);
        let m_end = meter_end.map(validation::round_kg);

        let balances = self.get_balances()?;
        let base_paddy_kg = validation::round_kg(balances.paddy_kg + existing.paddy_kg.unwrap_or(0.0));
        let base_paddy_bags = balances.paddy_bags + existing.paddy_bags.unwrap_or(0);
        let base_rice_kg = validation::round_kg(balances.rice_kg - existing.rice_kg.unwrap_or(0.0));
        let base_broken_kg = validation::round_kg(balances.broken_kg - existing.broken_kg.unwrap_or(0.0));
        let base_husk_bags = balances.husk_bags - existing.husk_bags.unwrap_or(0);

        let mut bad = Vec::new();
        if let Some(pk) = p_kg {
            if base_paddy_kg - pk < -validation::EPSILON {
                bad.push(i18n::commodity_label(lang, Commodity::Paddy));
            }
        }
        if let Some(pb) = paddy_bags {
            if base_paddy_bags - pb < 0 {
                bad.push(i18n::commodity_label(lang, Commodity::Paddy));
            }
        }
        if base_rice_kg + r_kg.unwrap_or(0.0) < -validation::EPSILON {
            bad.push(i18n::commodity_label(lang, Commodity::Rice));
        }
        if base_broken_kg + b_kg.unwrap_or(0.0) < -validation::EPSILON {
            bad.push(i18n::commodity_label(lang, Commodity::Broken));
        }
        if base_husk_bags + husk_bags.unwrap_or(0) < 0 {
            bad.push(i18n::commodity_label(lang, Commodity::Husk));
        }
        if !bad.is_empty() {
            bad.dedup();
            return Err(i18n::err_update_milling_negative(lang, &bad.join(", ")));
        }

        let tx = self
            .conn
            .transaction()
            .map_err(|e| format!("Begin update milling tx failed: {}", e))?;

        tx.execute(
            "UPDATE milling SET date=?1, end_date=?2, variety=?3, paddy_kg=?4, paddy_bags=?5,
                                rice_kg=?6, broken_kg=?7, husk_bags=?8, meter_start=?9, meter_end=?10, service_done=?11
             WHERE id=?12",
            params![
                s_date,
                e_date,
                var_clean,
                p_kg,
                paddy_bags,
                r_kg,
                b_kg,
                husk_bags,
                m_start,
                m_end,
                if service_done { 1 } else { 0 },
                milling_id
            ],
        )
        .map_err(|e| format!("Update milling failed: {}", e))?;

        tx.execute("DELETE FROM ledger WHERE milling_id = ?1", params![milling_id])
            .map_err(|e| format!("Clear old milling ledger failed: {}", e))?;

        Self::insert_milling_ledger_rows(
            &tx,
            milling_id,
            s_date.as_deref(),
            var_clean.as_deref(),
            None,
            p_kg,
            paddy_bags,
            r_kg,
            b_kg,
            husk_bags,
        )?;

        tx.commit().map_err(|e| format!("Commit update milling failed: {}", e))?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn insert_milling_ledger_rows(
        tx: &rusqlite::Transaction<'_>,
        milling_id: i64,
        date: Option<&str>,
        variety: Option<&str>,
        note: Option<&str>,
        p_kg: Option<f64>,
        p_bags: Option<i64>,
        r_kg: Option<f64>,
        b_kg: Option<f64>,
        h_bags: Option<i64>,
    ) -> Result<(), String> {
        let rows: [(&str, &str, Option<f64>, Option<i64>, Option<&str>); 4] = [
            (
                Commodity::Paddy.db_value(),
                LedgerKind::MillingPaddyOut.db_value(),
                p_kg.map(|v| -v),
                p_bags.map(|v| -v),
                variety,
            ),
            (
                Commodity::Rice.db_value(),
                LedgerKind::MillingRiceIn.db_value(),
                r_kg,
                None,
                variety,
            ),
            (
                Commodity::Broken.db_value(),
                LedgerKind::MillingBrokenIn.db_value(),
                b_kg,
                None,
                None,
            ),
            (
                Commodity::Husk.db_value(),
                LedgerKind::MillingHuskIn.db_value(),
                None,
                h_bags,
                None,
            ),
        ];

        for (comm, kind, dk, dbags, var) in rows {
            tx.execute(
                "INSERT INTO ledger (date, commodity, delta_kg, delta_bags, kind, variety, harvest_date, destination, note, milling_id, donor_name, donor_phone, donor_address)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL, NULL, ?7, ?8, NULL, NULL, NULL)",
                params![date, comm, dk, dbags, kind, var, note, milling_id],
            )
            .map_err(|e| format!("Insert milling ledger failed: {}", e))?;
        }
        Ok(())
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

    /// Milling sessions with valid positive kWh meter usage (meter_end > meter_start),
    /// ordered oldest -> newest so each new reading appends on the right in a new color.
    pub fn get_milling_meter_readings(&self) -> Result<Vec<MillingRecord>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, date, end_date, variety, paddy_kg, paddy_bags, rice_kg, broken_kg, husk_bags, meter_start, meter_end, service_done
                 FROM milling
                 WHERE meter_start IS NOT NULL
                   AND meter_end IS NOT NULL
                   AND meter_end > meter_start
                 ORDER BY COALESCE(date, '') ASC, id ASC",
            )
            .map_err(|e| format!("Prepare meter readings failed: {}", e))?;
        let rows = stmt
            .query_map([], Self::map_milling_row)
            .map_err(|e| format!("Query meter readings failed: {}", e))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| format!("Read meter reading row failed: {}", e))?);
        }
        Ok(out)
    }

    pub fn get_milling_detail(&self, milling_id: i64) -> Result<Option<MillingDetail>, String> {
        let record = self
            .conn
            .query_row(
                "SELECT id, date, end_date, variety, paddy_kg, paddy_bags, rice_kg, broken_kg, husk_bags, meter_start, meter_end, service_done
                 FROM milling WHERE id = ?1",
                params![milling_id],
                Self::map_milling_row,
            )
            .optional()
            .map_err(|e| format!("Query milling failed: {}", e))?;

        let Some(rec) = record else {
            return Ok(None);
        };
        let rec_date = rec.date.clone().unwrap_or_default();

        let prev_service: Option<(String, i64)> = self
            .conn
            .query_row(
                "SELECT COALESCE(date, ''), id FROM milling
                 WHERE service_done = 1
                   AND ((COALESCE(date, '') < ?1) OR (COALESCE(date, '') = ?1 AND id < ?2))
                 ORDER BY COALESCE(date, '') DESC, id DESC
                 LIMIT 1",
                params![rec_date, rec.id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| format!("Query prev service failed: {}", e))?;

        let up_to_this: f64 = match prev_service {
            Some((ps_date, ps_id)) => self
                .conn
                .query_row(
                    "SELECT COALESCE(SUM(paddy_kg), 0) FROM milling
                     WHERE ((COALESCE(date, '') > ?1) OR (COALESCE(date, '') = ?1 AND id > ?2))
                       AND ((COALESCE(date, '') < ?3) OR (COALESCE(date, '') = ?3 AND id <= ?4))",
                    params![ps_date, ps_id, rec_date, rec.id],
                    |r| r.get(0),
                )
                .map_err(|e| format!("Query cycle up to milling failed: {}", e))?,
            None => self
                .conn
                .query_row(
                    "SELECT COALESCE(SUM(paddy_kg), 0) FROM milling
                     WHERE (COALESCE(date, '') < ?1) OR (COALESCE(date, '') = ?1 AND id <= ?2)",
                    params![rec_date, rec.id],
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
                SELECT 0 AS is_milling, id AS sort_id, COALESCE(date, '') AS sort_date, date,
                       commodity, delta_kg, delta_bags, kind, variety, harvest_date, destination, note, milling_id,
                       donor_name, donor_phone, donor_address,
                       NULL AS end_date, NULL AS m_variety,
                       NULL AS p_kg, NULL AS p_bags, NULL AS r_kg, NULL AS b_kg, NULL AS h_bags,
                       NULL AS meter_start, NULL AS meter_end, 0 AS s_done, id AS max_lid
                FROM ledger WHERE milling_id IS NULL
                UNION ALL
                SELECT 1 AS is_milling, m.id AS sort_id, COALESCE(m.date, '') AS sort_date, m.date,
                       'PADDY' AS commodity, NULL AS delta_kg, NULL AS delta_bags, 'MILLING_PADDY_OUT' AS kind,
                       m.variety AS variety, NULL AS harvest_date, NULL AS destination, NULL AS note, m.id AS milling_id,
                       NULL AS donor_name, NULL AS donor_phone, NULL AS donor_address,
                       m.end_date AS end_date, m.variety AS m_variety,
                       m.paddy_kg AS p_kg, m.paddy_bags AS p_bags, m.rice_kg AS r_kg, m.broken_kg AS b_kg, m.husk_bags AS h_bags,
                       m.meter_start AS meter_start, m.meter_end AS meter_end,
                       m.service_done AS s_done, COALESCE((SELECT MAX(id) FROM ledger l WHERE l.milling_id = m.id), m.id) AS max_lid
                FROM milling m
                ORDER BY sort_date DESC, max_lid DESC, is_milling DESC, sort_id DESC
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
                            date: row.get(3)?,
                            end_date: row.get(16)?,
                            variety: row.get(17)?,
                            paddy_kg: row.get(18)?,
                            paddy_bags: row.get(19)?,
                            rice_kg: row.get(20)?,
                            broken_kg: row.get(21)?,
                            husk_bags: row.get(22)?,
                            meter_start: row.get(23)?,
                            meter_end: row.get(24)?,
                            service_done: row.get::<_, i64>(25)? != 0,
                        },
                        max_ledger_id: row.get(26)?,
                    })
                } else {
                    let comm_s: String = row.get(4)?;
                    let kind_s: String = row.get(7)?;
                    Ok(HistoryItem::Ledger(LedgerEntry {
                        id: row.get(1)?,
                        date: row.get(3)?,
                        commodity: Commodity::from_db(&comm_s).unwrap_or(Commodity::Paddy),
                        delta_kg: row.get(5)?,
                        delta_bags: row.get(6)?,
                        kind: LedgerKind::from_db(&kind_s).unwrap_or(LedgerKind::PaddyIn),
                        variety: row.get(8)?,
                        harvest_date: row.get(9)?,
                        destination: row.get(10)?,
                        note: row.get(11)?,
                        milling_id: row.get(12)?,
                        donor_name: row.get(13)?,
                        donor_phone: row.get(14)?,
                        donor_address: row.get(15)?,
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

    pub fn check_daily_updates_shortfall(
        &self,
        items: &[crate::models::DailyUpdateItem],
        lang: Lang,
    ) -> Result<Vec<String>, String> {
        let bal = self.get_balances()?;
        let mut p_kg = 0.0;
        let mut p_bags = 0i64;
        let mut r_kg = 0.0;
        let mut b_kg = 0.0;
        let mut h_bags = 0i64;
        for it in items {
            let s = if it.is_add { 1.0 } else { -1.0 };
            let bs = if it.is_add { 1i64 } else { -1i64 };
            match it.commodity {
                Commodity::Paddy => {
                    p_kg += s * it.weight_kg.unwrap_or(0.0);
                    p_bags += bs * it.bags.unwrap_or(0);
                }
                Commodity::Rice => r_kg += s * it.weight_kg.unwrap_or(0.0),
                Commodity::Broken => b_kg += s * it.weight_kg.unwrap_or(0.0),
                Commodity::Husk => h_bags += bs * it.bags.unwrap_or(0),
            }
        }
        let mut issues = Vec::new();
        if bal.paddy_kg + p_kg < -validation::EPSILON {
            issues.push(format!(
                "{} ({} → {})",
                i18n::commodity_label(lang, Commodity::Paddy),
                formatters::format_kg_unit(bal.paddy_kg),
                formatters::format_kg_unit(validation::round_kg(bal.paddy_kg + p_kg))
            ));
        }
        if bal.paddy_bags + p_bags < 0 {
            issues.push(format!(
                "{} ({} → {})",
                i18n::bags_fmt(lang, &formatters::format_bags(bal.paddy_bags)),
                formatters::format_bags(bal.paddy_bags),
                formatters::format_bags(bal.paddy_bags + p_bags)
            ));
        }
        if bal.rice_kg + r_kg < -validation::EPSILON {
            issues.push(format!(
                "{} ({} → {})",
                i18n::commodity_label(lang, Commodity::Rice),
                formatters::format_kg_unit(bal.rice_kg),
                formatters::format_kg_unit(validation::round_kg(bal.rice_kg + r_kg))
            ));
        }
        if bal.broken_kg + b_kg < -validation::EPSILON {
            issues.push(format!(
                "{} ({} → {})",
                i18n::commodity_label(lang, Commodity::Broken),
                formatters::format_kg_unit(bal.broken_kg),
                formatters::format_kg_unit(validation::round_kg(bal.broken_kg + b_kg))
            ));
        }
        if bal.husk_bags + h_bags < 0 {
            issues.push(format!(
                "{} ({} → {})",
                i18n::commodity_label(lang, Commodity::Husk),
                formatters::format_bags(bal.husk_bags),
                formatters::format_bags(bal.husk_bags + h_bags)
            ));
        }
        Ok(issues)
    }

    pub fn add_daily_updates(
        &mut self,
        date: Option<&str>,
        items: &[crate::models::DailyUpdateItem],
    ) -> Result<Vec<i64>, String> {
        if items.is_empty() {
            return Err("Add at least one item.".to_string());
        }
        let clean_date = date.map(|s| s.trim()).filter(|s| !s.is_empty());
        let tx = self
            .conn
            .transaction()
            .map_err(|e| format!("Begin daily updates tx failed: {}", e))?;
        let mut ids = Vec::with_capacity(items.len());
        for item in items {
            let clean_var = item
                .variety
                .as_deref()
                .and_then(|s| validation::parse_optional_text(s, 120));
            let clean_dest = item
                .destination
                .as_deref()
                .and_then(|s| validation::parse_optional_text(s, 120));
            let clean_note = item
                .note
                .as_deref()
                .and_then(|s| validation::parse_optional_text(s, 300));
            let clean_kg = item.weight_kg.map(validation::round_kg);
            let clean_bags = item.bags;

            let (kind, delta_kg, delta_bags) = match (item.commodity, item.is_add) {
                (Commodity::Paddy, true) => (LedgerKind::PaddyIn, clean_kg, clean_bags),
                (Commodity::Paddy, false) => (
                    LedgerKind::Correction,
                    clean_kg.map(|v| -v),
                    clean_bags.map(|v| -v),
                ),
                (Commodity::Rice, true) => (LedgerKind::RiceIn, clean_kg, clean_bags),
                (Commodity::Rice, false) => (LedgerKind::RiceOut, clean_kg.map(|v| -v), None),
                (Commodity::Broken, true) => (LedgerKind::Correction, clean_kg, None),
                (Commodity::Broken, false) => (LedgerKind::BrokenOut, clean_kg.map(|v| -v), None),
                (Commodity::Husk, true) => (LedgerKind::Correction, None, clean_bags),
                (Commodity::Husk, false) => (LedgerKind::HuskOut, None, clean_bags.map(|v| -v)),
            };
            let dest_val = if item.is_add { None } else { clean_dest };
            tx.execute(
                "INSERT INTO ledger (date, commodity, delta_kg, delta_bags, kind, variety, harvest_date, destination, note, milling_id, donor_name, donor_phone, donor_address)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL, ?7, ?8, NULL, NULL, NULL, NULL)",
                params![
                    clean_date,
                    item.commodity.db_value(),
                    delta_kg,
                    delta_bags,
                    kind.db_value(),
                    clean_var,
                    dest_val,
                    clean_note
                ],
            )
            .map_err(|e| format!("Insert daily update failed: {}", e))?;
            ids.push(tx.last_insert_rowid());
        }
        tx.commit()
            .map_err(|e| format!("Commit daily updates failed: {}", e))?;
        Ok(ids)
    }

    pub fn get_daily_net_deltas(&self, date: &str) -> Result<StockBalances, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT commodity, COALESCE(SUM(delta_kg), 0.0), COALESCE(SUM(delta_bags), 0)
                 FROM ledger
                 WHERE date = ?1
                 GROUP BY commodity",
            )
            .map_err(|e| format!("Prepare daily deltas failed: {}", e))?;
        let mut bal = StockBalances::default();
        let rows = stmt
            .query_map(params![date], |row| {
                let c: String = row.get(0)?;
                let kg: f64 = row.get(1)?;
                let bags: i64 = row.get(2)?;
                Ok((c, kg, bags))
            })
            .map_err(|e| format!("Query daily deltas failed: {}", e))?;
        for r in rows {
            let (c, kg, bags) = r.map_err(|e| format!("Read daily delta failed: {}", e))?;
            match Commodity::from_db(&c) {
                Some(Commodity::Paddy) => {
                    bal.paddy_kg = validation::round_kg(kg);
                    bal.paddy_bags = bags;
                }
                Some(Commodity::Rice) => bal.rice_kg = validation::round_kg(kg),
                Some(Commodity::Broken) => bal.broken_kg = validation::round_kg(kg),
                Some(Commodity::Husk) => bal.husk_bags = bags,
                None => {}
            }
        }
        Ok(bal)
    }

    pub fn get_daily_activity(&self, date: &str) -> Result<Vec<HistoryItem>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "
                SELECT 0 AS is_milling, id AS sort_id, COALESCE(date, '') AS sort_date, date,
                       commodity, delta_kg, delta_bags, kind, variety, harvest_date, destination, note, milling_id,
                       donor_name, donor_phone, donor_address,
                       NULL AS end_date, NULL AS m_variety,
                       NULL AS p_kg, NULL AS p_bags, NULL AS r_kg, NULL AS b_kg, NULL AS h_bags,
                       NULL AS meter_start, NULL AS meter_end, 0 AS s_done, id AS max_lid
                FROM ledger WHERE milling_id IS NULL AND date = ?1
                UNION ALL
                SELECT 1 AS is_milling, m.id AS sort_id, COALESCE(m.date, '') AS sort_date, m.date,
                       'PADDY' AS commodity, NULL AS delta_kg, NULL AS delta_bags, 'MILLING_PADDY_OUT' AS kind,
                       m.variety AS variety, NULL AS harvest_date, NULL AS destination, NULL AS note, m.id AS milling_id,
                       NULL AS donor_name, NULL AS donor_phone, NULL AS donor_address,
                       m.end_date AS end_date, m.variety AS m_variety,
                       m.paddy_kg AS p_kg, m.paddy_bags AS p_bags, m.rice_kg AS r_kg, m.broken_kg AS b_kg, m.husk_bags AS h_bags,
                       m.meter_start AS meter_start, m.meter_end AS meter_end,
                       m.service_done AS s_done, COALESCE((SELECT MAX(id) FROM ledger l WHERE l.milling_id = m.id), m.id) AS max_lid
                FROM milling m WHERE m.date = ?1
                ORDER BY max_lid DESC, is_milling DESC, sort_id DESC
                ",
            )
            .map_err(|e| format!("Prepare daily activity failed: {}", e))?;

        let rows = stmt
            .query_map(params![date], |row| {
                let is_milling: i64 = row.get(0)?;
                if is_milling == 1 {
                    Ok(HistoryItem::Milling {
                        milling: MillingRecord {
                            id: row.get(1)?,
                            date: row.get(3)?,
                            end_date: row.get(16)?,
                            variety: row.get(17)?,
                            paddy_kg: row.get(18)?,
                            paddy_bags: row.get(19)?,
                            rice_kg: row.get(20)?,
                            broken_kg: row.get(21)?,
                            husk_bags: row.get(22)?,
                            meter_start: row.get(23)?,
                            meter_end: row.get(24)?,
                            service_done: row.get::<_, i64>(25)? != 0,
                        },
                        max_ledger_id: row.get(26)?,
                    })
                } else {
                    let comm_s: String = row.get(4)?;
                    let kind_s: String = row.get(7)?;
                    Ok(HistoryItem::Ledger(LedgerEntry {
                        id: row.get(1)?,
                        date: row.get(3)?,
                        commodity: Commodity::from_db(&comm_s).unwrap_or(Commodity::Paddy),
                        delta_kg: row.get(5)?,
                        delta_bags: row.get(6)?,
                        kind: LedgerKind::from_db(&kind_s).unwrap_or(LedgerKind::PaddyIn),
                        variety: row.get(8)?,
                        harvest_date: row.get(9)?,
                        destination: row.get(10)?,
                        note: row.get(11)?,
                        milling_id: row.get(12)?,
                        donor_name: row.get(13)?,
                        donor_phone: row.get(14)?,
                        donor_address: row.get(15)?,
                    }))
                }
            })
            .map_err(|e| format!("Query daily activity failed: {}", e))?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| format!("Read daily activity row failed: {}", e))?);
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
                (balances.paddy_kg - entry.delta_kg.unwrap_or(0.0) >= -validation::EPSILON)
                    && (balances.paddy_bags - entry.delta_bags.unwrap_or(0) >= 0)
            }
            Commodity::Rice => balances.rice_kg - entry.delta_kg.unwrap_or(0.0) >= -validation::EPSILON,
            Commodity::Broken => balances.broken_kg - entry.delta_kg.unwrap_or(0.0) >= -validation::EPSILON,
            Commodity::Husk => balances.husk_bags - entry.delta_bags.unwrap_or(0) >= 0,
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

        if (balances.rice_kg - m.rice_kg.unwrap_or(0.0) < -validation::EPSILON)
            || (balances.broken_kg - m.broken_kg.unwrap_or(0.0) < -validation::EPSILON)
            || (balances.husk_bags - m.husk_bags.unwrap_or(0) < 0)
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

    #[allow(dead_code)]
    pub fn get_period_summary(&self, period_prefix: &str) -> Result<PeriodSummary, String> {
        let (start_date, end_date) = if period_prefix.len() == 4 {
            (format!("{}-01-01", period_prefix), format!("{}-12-31", period_prefix))
        } else {
            (format!("{}-01", period_prefix), format!("{}-31", period_prefix))
        };
        self.get_period_summary_range(&start_date, &end_date)
    }

    pub fn get_period_summary_range(
        &self,
        start_date: &str,
        end_date: &str,
    ) -> Result<PeriodSummary, String> {
        let mut s = PeriodSummary {
            start_date: start_date.to_string(),
            end_date: end_date.to_string(),
            balances: self.get_balances()?,
            milled_since_last_service_kg: self.get_machine_service_progress_kg()?,
            ..Default::default()
        };

        let mut stmt = self
            .conn
            .prepare(
                "SELECT kind, SUM(ABS(delta_kg)), SUM(ABS(delta_bags))
                 FROM ledger WHERE date >= ?1 AND date <= ?2 GROUP BY kind",
            )
            .map_err(|e| format!("Prepare period summary failed: {}", e))?;

        let rows = stmt
            .query_map(params![start_date, end_date], |row| {
                let kind_s: String = row.get(0)?;
                let sum_kg: Option<f64> = row.get(1)?;
                let sum_bags: Option<i64> = row.get(2)?;
                Ok((kind_s, sum_kg, sum_bags))
            })
            .map_err(|e| format!("Query period summary failed: {}", e))?;

        for row in rows {
            let (kind_s, sum_kg, sum_bags) =
                row.map_err(|e| format!("Read summary row failed: {}", e))?;
            if let Some(kind) = LedgerKind::from_db(&kind_s) {
                match kind {
                    LedgerKind::PaddyIn => {
                        s.paddy_in_kg = sum_kg.map(validation::round_kg);
                        s.paddy_in_bags = sum_bags;
                    }
                    LedgerKind::RiceIn => {
                        s.rice_in_kg = sum_kg.map(validation::round_kg);
                        s.rice_in_bags = sum_bags;
                    }
                    LedgerKind::RiceOut => s.rice_out_kg = sum_kg.map(validation::round_kg),
                    LedgerKind::MillingBrokenIn => {
                        s.broken_produced_kg = sum_kg.map(validation::round_kg);
                    }
                    LedgerKind::BrokenOut => s.broken_out_kg = sum_kg.map(validation::round_kg),
                    LedgerKind::HuskOut => s.husk_out_bags = sum_bags,
                    _ => {}
                }
            }
        }

        let mut m_stmt = self
            .conn
            .prepare(
                "SELECT id, date, end_date, variety, paddy_kg, paddy_bags, rice_kg, broken_kg, husk_bags, meter_start, meter_end, service_done
                 FROM milling WHERE date >= ?1 AND date <= ?2 ORDER BY date ASC, id ASC",
            )
            .map_err(|e| format!("Prepare milling summary failed: {}", e))?;
        let m_rows = m_stmt
            .query_map(params![start_date, end_date], Self::map_milling_row)
            .map_err(|e| format!("Query milling summary failed: {}", e))?;
        for r in m_rows {
            let m = r.map_err(|e| format!("Read milling summary row failed: {}", e))?;
            if let Some(v) = m.paddy_kg {
                s.milling_paddy_kg = Some(validation::round_kg(s.milling_paddy_kg.unwrap_or(0.0) + v));
            }
            if let Some(v) = m.paddy_bags {
                s.milling_paddy_bags = Some(s.milling_paddy_bags.unwrap_or(0) + v);
            }
            if let Some(v) = m.rice_kg {
                s.milling_rice_kg = Some(validation::round_kg(s.milling_rice_kg.unwrap_or(0.0) + v));
            }
            if let Some(v) = m.broken_kg {
                s.milling_broken_kg = Some(validation::round_kg(s.milling_broken_kg.unwrap_or(0.0) + v));
            }
            if let Some(v) = m.husk_bags {
                s.milling_husk_bags = Some(s.milling_husk_bags.unwrap_or(0) + v);
            }
            if let Some(u) = m.units_used() {
                s.milling_units_used = Some(validation::round_kg(s.milling_units_used.unwrap_or(0.0) + u));
            }
            if m.service_done {
                s.service_count += 1;
            }
            s.milling_sessions.push(m);
        }
        s.milling_count = s.milling_sessions.len() as i64;
        Ok(s)
    }

    pub fn export_snapshot(&self) -> Result<BackupSnapshot, String> {
        let mut m_stmt = self
            .conn
            .prepare(
                "SELECT id, date, end_date, variety, paddy_kg, paddy_bags, rice_kg, broken_kg, husk_bags, meter_start, meter_end, service_done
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

        let mut n_stmt = self
            .conn
            .prepare(
                "SELECT id, title, note, priority, status, created_by, created_at, updated_at, resolved_by, resolved_at, resolved_note
                 FROM notices ORDER BY id ASC",
            )
            .map_err(|e| format!("Prepare notices export failed: {}", e))?;
        let n_rows = n_stmt
            .query_map([], Self::map_notice_row)
            .map_err(|e| format!("Query notices export failed: {}", e))?;
        let mut notices = Vec::new();
        for r in n_rows {
            notices.push(r.map_err(|e| format!("Read notice export failed: {}", e))?);
        }

        let mut mr_stmt = self
            .conn
            .prepare(
                "SELECT id, start_date, end_date, meter_start, meter_end, kwh, rice_kg, note, updated_at
                 FROM meter_readings ORDER BY id ASC",
            )
            .map_err(|e| format!("Prepare meter_readings export failed: {}", e))?;
        let mr_rows = mr_stmt
            .query_map([], Self::map_meter_reading_row)
            .map_err(|e| format!("Query meter_readings export failed: {}", e))?;
        let mut meter_readings = Vec::new();
        for r in mr_rows {
            meter_readings.push(r.map_err(|e| format!("Read meter_reading export failed: {}", e))?);
        }

        let mut an_stmt = self
            .conn
            .prepare(
                "SELECT id, kg, date, note, updated_at, status, priority, due_date, variety, requested_by, fulfilled_kg, fulfilled_date, fulfilled_by, fulfilled_at, fulfilled_note
                 FROM aramaya_rice_needs ORDER BY id ASC",
            )
            .map_err(|e| format!("Prepare aramaya_rice_needs export failed: {}", e))?;
        let an_rows = an_stmt
            .query_map([], Self::map_aramaya_need_row)
            .map_err(|e| format!("Query aramaya_rice_needs export failed: {}", e))?;
        let mut aramaya_needs = Vec::new();
        for r in an_rows {
            aramaya_needs.push(r.map_err(|e| format!("Read aramaya_rice_need export failed: {}", e))?);
        }

        Ok(BackupSnapshot {
            millings,
            ledger_entries,
            notices,
            includes_notices: true,
            meter_readings,
            includes_meter_readings: true,
            aramaya_needs,
            includes_aramaya_needs: true,
        })
    }

    pub fn apply_validated_backup(&mut self, snapshot: &BackupSnapshot) -> Result<(), String> {
        self.apply_snapshot_inner(
            snapshot,
            snapshot.includes_notices,
            snapshot.includes_meter_readings,
            snapshot.includes_aramaya_needs,
        )
    }

    pub fn apply_cloud_stock_snapshot(&mut self, snapshot: &BackupSnapshot) -> Result<(), String> {
        self.apply_snapshot_inner(snapshot, false, false, false)
    }

    fn apply_snapshot_inner(
        &mut self,
        snapshot: &BackupSnapshot,
        include_notices: bool,
        include_meter_readings: bool,
        include_aramaya_needs: bool,
    ) -> Result<(), String> {
        let tx = self
            .conn
            .transaction()
            .map_err(|e| format!("Begin restore tx failed: {}", e))?;
        tx.execute("DELETE FROM ledger", [])
            .map_err(|e| format!("Clear ledger failed: {}", e))?;
        tx.execute("DELETE FROM milling", [])
            .map_err(|e| format!("Clear milling failed: {}", e))?;
        if include_notices {
            tx.execute("DELETE FROM notices", [])
                .map_err(|e| format!("Clear notices failed: {}", e))?;
        }
        if include_meter_readings {
            tx.execute("DELETE FROM meter_readings", [])
                .map_err(|e| format!("Clear meter_readings failed: {}", e))?;
        }
        if include_aramaya_needs {
            tx.execute("DELETE FROM aramaya_rice_needs", [])
                .map_err(|e| format!("Clear aramaya_rice_needs failed: {}", e))?;
        }

        for m in &snapshot.millings {
            tx.execute(
                "INSERT INTO milling (id, date, end_date, variety, paddy_kg, paddy_bags, rice_kg, broken_kg, husk_bags, meter_start, meter_end, service_done)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    m.id,
                    m.date,
                    m.end_date,
                    m.variety,
                    m.paddy_kg,
                    m.paddy_bags,
                    m.rice_kg,
                    m.broken_kg,
                    m.husk_bags,
                    m.meter_start,
                    m.meter_end,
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

        if include_notices {
            for n in &snapshot.notices {
                tx.execute(
                    "INSERT INTO notices (id, title, note, priority, status, created_by, created_at, updated_at, resolved_by, resolved_at, resolved_note)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                    params![
                        n.id,
                        n.title,
                        n.note,
                        n.priority.db_value(),
                        n.status.db_value(),
                        n.created_by,
                        n.created_at,
                        n.updated_at,
                        n.resolved_by,
                        n.resolved_at,
                        n.resolved_note
                    ],
                )
                .map_err(|e| format!("Restore notice row failed: {}", e))?;
            }
        }
        if include_meter_readings {
            for mr in &snapshot.meter_readings {
                tx.execute(
                    "INSERT INTO meter_readings (id, start_date, end_date, meter_start, meter_end, kwh, rice_kg, note, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                    params![
                        mr.id,
                        mr.start_date,
                        mr.end_date,
                        mr.meter_start.map(validation::round_kg),
                        mr.meter_end.map(validation::round_kg),
                        validation::round_kg(mr.kwh),
                        mr.rice_kg.map(validation::round_kg),
                        mr.note,
                        mr.updated_at
                    ],
                )
                .map_err(|e| format!("Restore meter_reading row failed: {}", e))?;
            }
        }
        if include_aramaya_needs {
            for an in &snapshot.aramaya_needs {
                tx.execute(
                    "INSERT INTO aramaya_rice_needs (id, kg, date, note, updated_at, status, priority, due_date, variety, requested_by, fulfilled_kg, fulfilled_date, fulfilled_by, fulfilled_at, fulfilled_note)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
                    params![
                        an.id,
                        validation::round_kg(an.kg),
                        an.date,
                        an.note,
                        an.updated_at,
                        an.status.db_value(),
                        an.priority.db_value(),
                        an.due_date,
                        an.variety,
                        an.requested_by,
                        an.fulfilled_kg.map(validation::round_kg),
                        an.fulfilled_date,
                        an.fulfilled_by,
                        an.fulfilled_at,
                        an.fulfilled_note
                    ],
                )
                .map_err(|e| format!("Restore aramaya_rice_need row failed: {}", e))?;
            }
        }

        tx.commit().map_err(|e| format!("Commit restore failed: {}", e))?;
        Ok(())
    }

    pub fn get_notices(&self, limit: i64) -> Result<Vec<StoreNotice>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, title, note, priority, status, created_by, created_at, updated_at, resolved_by, resolved_at, resolved_note
                 FROM notices
                 ORDER BY CASE status WHEN 'OPEN' THEN 0 ELSE 1 END,
                          CASE priority WHEN 'URGENT' THEN 0 ELSE 1 END,
                          updated_at DESC
                 LIMIT ?1",
            )
            .map_err(|e| format!("Prepare get_notices failed: {}", e))?;
        let rows = stmt
            .query_map(params![limit], Self::map_notice_row)
            .map_err(|e| format!("Query get_notices failed: {}", e))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| format!("Read notice failed: {}", e))?);
        }
        Ok(out)
    }

    pub fn upsert_notice(&mut self, n: &StoreNotice) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO notices (id, title, note, priority, status, created_by, created_at, updated_at, resolved_by, resolved_at, resolved_note)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                 ON CONFLICT(id) DO UPDATE SET
                    title = excluded.title,
                    note = excluded.note,
                    priority = excluded.priority,
                    status = excluded.status,
                    created_by = excluded.created_by,
                    created_at = excluded.created_at,
                    updated_at = excluded.updated_at,
                    resolved_by = excluded.resolved_by,
                    resolved_at = excluded.resolved_at,
                    resolved_note = excluded.resolved_note",
                params![
                    n.id,
                    n.title,
                    n.note,
                    n.priority.db_value(),
                    n.status.db_value(),
                    n.created_by,
                    n.created_at,
                    n.updated_at,
                    n.resolved_by,
                    n.resolved_at,
                    n.resolved_note
                ],
            )
            .map_err(|e| format!("Upsert notice failed: {}", e))?;
        Ok(())
    }

    pub fn delete_notice(&mut self, id: &str) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM notices WHERE id = ?1", params![id])
            .map_err(|e| format!("Delete notice failed: {}", e))?;
        Ok(())
    }

    pub fn get_standalone_meter_readings(&self) -> Result<Vec<MeterReading>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, start_date, end_date, meter_start, meter_end, kwh, rice_kg, note, updated_at
                 FROM meter_readings ORDER BY start_date ASC, updated_at ASC, id ASC",
            )
            .map_err(|e| format!("Prepare standalone meter_readings failed: {}", e))?;
        let rows = stmt
            .query_map([], Self::map_meter_reading_row)
            .map_err(|e| format!("Query standalone meter_readings failed: {}", e))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| format!("Read standalone meter_reading failed: {}", e))?);
        }
        Ok(out)
    }

    pub fn get_all_kwh_meter_readings(&self) -> Result<Vec<KwhDisplayReading>, String> {
        let mut combined = Vec::new();
        for m in self.get_milling_meter_readings()? {
            if let Some(u) = m.units_used() {
                if u > 0.0 {
                    combined.push(KwhDisplayReading {
                        key: format!("milling:{}", m.id),
                        is_from_milling: true,
                        milling_id: Some(m.id),
                        standalone_id: None,
                        start_date: m.date.clone(),
                        end_date: m.end_date.clone(),
                        meter_start: m.meter_start,
                        meter_end: m.meter_end,
                        kwh: validation::round_kg(u),
                        rice_kg: m.rice_kg.map(validation::round_kg),
                        note: m.variety.clone(),
                        updated_at: m.id,
                    });
                }
            }
        }
        for mr in self.get_standalone_meter_readings()? {
            if mr.kwh > 0.0 {
                combined.push(KwhDisplayReading {
                    key: format!("standalone:{}", mr.id),
                    is_from_milling: false,
                    milling_id: None,
                    standalone_id: Some(mr.id.clone()),
                    start_date: Some(mr.start_date.clone()),
                    end_date: mr.end_date.clone(),
                    meter_start: mr.meter_start,
                    meter_end: mr.meter_end,
                    kwh: validation::round_kg(mr.kwh),
                    rice_kg: mr.rice_kg.map(validation::round_kg),
                    note: mr.note.clone(),
                    updated_at: mr.updated_at,
                });
            }
        }
        combined.sort_by(|a, b| {
            let da = a.start_date.as_deref().unwrap_or("");
            let db = b.start_date.as_deref().unwrap_or("");
            da.cmp(db)
                .then_with(|| (if a.is_from_milling { 0 } else { 1 }).cmp(&(if b.is_from_milling { 0 } else { 1 })))
                .then_with(|| a.updated_at.cmp(&b.updated_at))
                .then_with(|| a.key.cmp(&b.key))
        });
        Ok(combined)
    }

    pub fn upsert_meter_reading(&mut self, mr: &MeterReading) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO meter_readings (id, start_date, end_date, meter_start, meter_end, kwh, rice_kg, note, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                 ON CONFLICT(id) DO UPDATE SET
                    start_date = excluded.start_date,
                    end_date = excluded.end_date,
                    meter_start = excluded.meter_start,
                    meter_end = excluded.meter_end,
                    kwh = excluded.kwh,
                    rice_kg = excluded.rice_kg,
                    note = excluded.note,
                    updated_at = excluded.updated_at",
                params![
                    mr.id,
                    mr.start_date,
                    mr.end_date,
                    mr.meter_start.map(validation::round_kg),
                    mr.meter_end.map(validation::round_kg),
                    validation::round_kg(mr.kwh),
                    mr.rice_kg.map(validation::round_kg),
                    mr.note,
                    mr.updated_at
                ],
            )
            .map_err(|e| format!("Upsert meter_reading failed: {}", e))?;
        Ok(())
    }

    pub fn delete_meter_reading(&mut self, id: &str) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM meter_readings WHERE id = ?1", params![id])
            .map_err(|e| format!("Delete meter_reading failed: {}", e))?;
        Ok(())
    }

    pub fn replace_meter_readings_from_cloud(
        &mut self,
        readings: &[MeterReading],
    ) -> Result<bool, String> {
        let mut sorted_new = readings.to_vec();
        sorted_new.sort_by(|a, b| a.id.cmp(&b.id));
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, start_date, end_date, meter_start, meter_end, kwh, rice_kg, note, updated_at
                 FROM meter_readings ORDER BY id ASC",
            )
            .map_err(|e| format!("Prepare meter_readings compare failed: {}", e))?;
        let mut current = Vec::new();
        let rows = stmt
            .query_map([], Self::map_meter_reading_row)
            .map_err(|e| format!("Query meter_readings compare failed: {}", e))?;
        for r in rows {
            current.push(r.map_err(|e| format!("Read meter_reading compare failed: {}", e))?);
        }
        drop(stmt);
        if current == sorted_new {
            return Ok(false);
        }
        let tx = self
            .conn
            .transaction()
            .map_err(|e| format!("Begin meter_readings sync tx failed: {}", e))?;
        tx.execute("DELETE FROM meter_readings", [])
            .map_err(|e| format!("Clear meter_readings failed: {}", e))?;
        for mr in &sorted_new {
            tx.execute(
                "INSERT INTO meter_readings (id, start_date, end_date, meter_start, meter_end, kwh, rice_kg, note, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    mr.id,
                    mr.start_date,
                    mr.end_date,
                    mr.meter_start.map(validation::round_kg),
                    mr.meter_end.map(validation::round_kg),
                    validation::round_kg(mr.kwh),
                    mr.rice_kg.map(validation::round_kg),
                    mr.note,
                    mr.updated_at
                ],
            )
            .map_err(|e| format!("Insert synced meter_reading failed: {}", e))?;
        }
        tx.commit()
            .map_err(|e| format!("Commit meter_readings sync failed: {}", e))?;
        Ok(true)
    }

    fn map_meter_reading_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<MeterReading> {
        Ok(MeterReading {
            id: row.get(0)?,
            start_date: row.get(1)?,
            end_date: row.get(2)?,
            meter_start: row.get(3)?,
            meter_end: row.get(4)?,
            kwh: row.get(5)?,
            rice_kg: row.get(6)?,
            note: row.get(7)?,
            updated_at: row.get(8)?,
        })
    }

    pub fn get_aramaya_rice_needs(&self) -> Result<Vec<AramayaRiceNeed>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, kg, date, note, updated_at, status, priority, due_date, variety, requested_by, fulfilled_kg, fulfilled_date, fulfilled_by, fulfilled_at, fulfilled_note
                 FROM aramaya_rice_needs
                 ORDER BY
                    CASE status WHEN 'OPEN' THEN 0 ELSE 1 END,
                    CASE priority WHEN 'URGENT' THEN 0 ELSE 1 END,
                    CASE WHEN status = 'OPEN' THEN COALESCE(due_date, date, '9999-12-31') ELSE '' END ASC,
                    COALESCE(fulfilled_date, date, '') DESC,
                    updated_at DESC,
                    id ASC",
            )
            .map_err(|e| format!("Prepare aramaya_rice_needs failed: {}", e))?;
        let rows = stmt
            .query_map([], Self::map_aramaya_need_row)
            .map_err(|e| format!("Query aramaya_rice_needs failed: {}", e))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| format!("Read aramaya_rice_need failed: {}", e))?);
        }
        Ok(out)
    }

    /// All-time kg of rice shipped out to Aramaya, computed directly from `ledger`.
    pub fn get_aramaya_rice_sent_kg(&self) -> Result<f64, String> {
        let sent: f64 = self
            .conn
            .query_row(
                "SELECT COALESCE(SUM(-delta_kg), 0.0)
                 FROM ledger
                 WHERE kind = 'RICE_OUT'
                   AND delta_kg IS NOT NULL
                   AND LOWER(TRIM(COALESCE(destination, ''))) IN ('aramaya', 'arama', 'ආරාමය')",
                [],
                |r| r.get(0),
            )
            .map_err(|e| format!("Query aramaya sent rice failed: {}", e))?;
        Ok(validation::round_kg(sent.max(0.0)))
    }

    pub fn get_aramaya_rice_meter_state(&self) -> Result<AramayaRiceMeterState, String> {
        let needs = self.get_aramaya_rice_needs()?;
        let total_needed_kg = validation::round_kg(needs.iter().map(|n| n.kg).sum());
        let total_sent_kg = self.get_aramaya_rice_sent_kg()?;
        let today_iso = formatters::today_iso();
        let month_prefix = &today_iso[..7];

        let mut pending_count = 0usize;
        let mut pending_remaining_kg = 0.0_f64;
        let mut fulfilled_count = 0usize;
        let mut fulfilled_this_month_kg = 0.0_f64;
        let mut has_urgent_open = false;
        let mut overdue_count = 0usize;

        for n in &needs {
            if n.status == AramayaNeedStatus::Fulfilled {
                fulfilled_count += 1;
                if let Some(pd) = n.fulfilled_date.as_deref().or(n.date.as_deref()) {
                    if pd.starts_with(month_prefix) {
                        fulfilled_this_month_kg += n.fulfilled_kg.unwrap_or(n.kg);
                    }
                }
            } else {
                pending_count += 1;
                pending_remaining_kg += n.remaining_kg();
                if n.priority == NoticePriority::Urgent {
                    has_urgent_open = true;
                }
                if let Some(ref dd) = n.due_date {
                    if !dd.is_empty() && dd.as_str() < today_iso.as_str() {
                        overdue_count += 1;
                    }
                }
                if let Some(partial) = n.fulfilled_kg {
                    if partial > 0.0 {
                        if let Some(pd) = n.fulfilled_date.as_deref().or(n.date.as_deref()) {
                            if pd.starts_with(month_prefix) {
                                fulfilled_this_month_kg += partial;
                            }
                        }
                    }
                }
            }
        }
        let store_rice_kg = validation::round_kg(self.get_balances()?.rice_kg);
        Ok(AramayaRiceMeterState {
            needs,
            total_needed_kg,
            total_sent_kg,
            pending_count,
            pending_remaining_kg: validation::round_kg(pending_remaining_kg),
            fulfilled_count,
            fulfilled_this_month_kg: validation::round_kg(fulfilled_this_month_kg),
            store_rice_kg,
            has_urgent_open,
            overdue_count,
        })
    }

    pub fn upsert_aramaya_need(&mut self, an: &AramayaRiceNeed) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO aramaya_rice_needs (id, kg, date, note, updated_at, status, priority, due_date, variety, requested_by, fulfilled_kg, fulfilled_date, fulfilled_by, fulfilled_at, fulfilled_note)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
                 ON CONFLICT(id) DO UPDATE SET
                    kg = excluded.kg,
                    date = excluded.date,
                    note = excluded.note,
                    updated_at = excluded.updated_at,
                    status = excluded.status,
                    priority = excluded.priority,
                    due_date = excluded.due_date,
                    variety = excluded.variety,
                    requested_by = excluded.requested_by,
                    fulfilled_kg = excluded.fulfilled_kg,
                    fulfilled_date = excluded.fulfilled_date,
                    fulfilled_by = excluded.fulfilled_by,
                    fulfilled_at = excluded.fulfilled_at,
                    fulfilled_note = excluded.fulfilled_note",
                params![
                    an.id,
                    validation::round_kg(an.kg),
                    an.date,
                    an.note,
                    an.updated_at,
                    an.status.db_value(),
                    an.priority.db_value(),
                    an.due_date,
                    an.variety,
                    an.requested_by,
                    an.fulfilled_kg.map(validation::round_kg),
                    an.fulfilled_date,
                    an.fulfilled_by,
                    an.fulfilled_at,
                    an.fulfilled_note
                ],
            )
            .map_err(|e| format!("Upsert aramaya_rice_need failed: {}", e))?;
        Ok(())
    }

    pub fn delete_aramaya_need(&mut self, id: &str) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM aramaya_rice_needs WHERE id = ?1", params![id])
            .map_err(|e| format!("Delete aramaya_rice_need failed: {}", e))?;
        Ok(())
    }

    pub fn replace_aramaya_needs_from_cloud(
        &mut self,
        needs: &[AramayaRiceNeed],
    ) -> Result<bool, String> {
        let mut sorted_new = needs.to_vec();
        sorted_new.sort_by(|a, b| a.id.cmp(&b.id));
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, kg, date, note, updated_at, status, priority, due_date, variety, requested_by, fulfilled_kg, fulfilled_date, fulfilled_by, fulfilled_at, fulfilled_note
                 FROM aramaya_rice_needs ORDER BY id ASC",
            )
            .map_err(|e| format!("Prepare aramaya compare failed: {}", e))?;
        let mut current = Vec::new();
        let rows = stmt
            .query_map([], Self::map_aramaya_need_row)
            .map_err(|e| format!("Query aramaya compare failed: {}", e))?;
        for r in rows {
            current.push(r.map_err(|e| format!("Read aramaya compare failed: {}", e))?);
        }
        drop(stmt);
        if current == sorted_new {
            return Ok(false);
        }
        let tx = self
            .conn
            .transaction()
            .map_err(|e| format!("Begin aramaya sync tx failed: {}", e))?;
        tx.execute("DELETE FROM aramaya_rice_needs", [])
            .map_err(|e| format!("Clear aramaya_rice_needs failed: {}", e))?;
        for an in &sorted_new {
            tx.execute(
                "INSERT INTO aramaya_rice_needs (id, kg, date, note, updated_at, status, priority, due_date, variety, requested_by, fulfilled_kg, fulfilled_date, fulfilled_by, fulfilled_at, fulfilled_note)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
                params![
                    an.id,
                    validation::round_kg(an.kg),
                    an.date,
                    an.note,
                    an.updated_at,
                    an.status.db_value(),
                    an.priority.db_value(),
                    an.due_date,
                    an.variety,
                    an.requested_by,
                    an.fulfilled_kg.map(validation::round_kg),
                    an.fulfilled_date,
                    an.fulfilled_by,
                    an.fulfilled_at,
                    an.fulfilled_note
                ],
            )
            .map_err(|e| format!("Insert synced aramaya_rice_need failed: {}", e))?;
        }
        tx.commit()
            .map_err(|e| format!("Commit aramaya sync failed: {}", e))?;
        Ok(true)
    }

    fn map_aramaya_need_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<AramayaRiceNeed> {
        let status_s: Option<String> = row.get(5)?;
        let prio_s: Option<String> = row.get(6)?;
        Ok(AramayaRiceNeed {
            id: row.get(0)?,
            kg: row.get(1)?,
            date: row.get(2)?,
            note: row.get(3)?,
            updated_at: row.get(4)?,
            status: AramayaNeedStatus::from_db(status_s.as_deref().unwrap_or("OPEN")),
            priority: NoticePriority::from_db(prio_s.as_deref().unwrap_or("NORMAL")),
            due_date: row.get(7)?,
            variety: row.get(8)?,
            requested_by: row.get(9)?,
            fulfilled_kg: row.get(10)?,
            fulfilled_date: row.get(11)?,
            fulfilled_by: row.get(12)?,
            fulfilled_at: row.get(13)?,
            fulfilled_note: row.get(14)?,
        })
    }

    pub fn replace_notices_from_cloud(&mut self, notices: &[StoreNotice]) -> Result<bool, String> {
        let mut sorted_new = notices.to_vec();
        sorted_new.sort_by(|a, b| a.id.cmp(&b.id));
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, title, note, priority, status, created_by, created_at, updated_at, resolved_by, resolved_at, resolved_note
                 FROM notices ORDER BY id ASC",
            )
            .map_err(|e| format!("Prepare notices compare failed: {}", e))?;
        let mut current = Vec::new();
        let rows = stmt
            .query_map([], Self::map_notice_row)
            .map_err(|e| format!("Query notices compare failed: {}", e))?;
        for r in rows {
            current.push(r.map_err(|e| format!("Read notice compare failed: {}", e))?);
        }
        drop(stmt);
        if current == sorted_new {
            return Ok(false);
        }
        let tx = self
            .conn
            .transaction()
            .map_err(|e| format!("Begin notices sync tx failed: {}", e))?;
        tx.execute("DELETE FROM notices", [])
            .map_err(|e| format!("Clear notices failed: {}", e))?;
        for n in &sorted_new {
            tx.execute(
                "INSERT INTO notices (id, title, note, priority, status, created_by, created_at, updated_at, resolved_by, resolved_at, resolved_note)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    n.id,
                    n.title,
                    n.note,
                    n.priority.db_value(),
                    n.status.db_value(),
                    n.created_by,
                    n.created_at,
                    n.updated_at,
                    n.resolved_by,
                    n.resolved_at,
                    n.resolved_note
                ],
            )
            .map_err(|e| format!("Insert synced notice failed: {}", e))?;
        }
        tx.commit().map_err(|e| format!("Commit notices sync failed: {}", e))?;
        Ok(true)
    }

    fn map_notice_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<StoreNotice> {
        let prio_s: String = row.get(3)?;
        let stat_s: String = row.get(4)?;
        Ok(StoreNotice {
            id: row.get(0)?,
            title: row.get(1)?,
            note: row.get(2)?,
            priority: NoticePriority::from_db(&prio_s),
            status: NoticeStatus::from_db(&stat_s),
            created_by: row.get(5)?,
            created_at: row.get(6)?,
            updated_at: row.get(7)?,
            resolved_by: row.get(8)?,
            resolved_at: row.get(9)?,
            resolved_note: row.get(10)?,
        })
    }

    pub fn conn_exec(&self, sql: &str) -> Result<(), String> {
        self.conn
            .execute_batch(sql)
            .map_err(|e| format!("DB exec failed: {}", e))
    }

    pub fn load_translation_cache(&self) -> Result<Vec<(String, String, String)>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT src_text, target_lang, translated_text FROM translation_cache")
            .map_err(|e| format!("Prepare load_translation_cache failed: {}", e))?;
        let rows = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map_err(|e| format!("Query load_translation_cache failed: {}", e))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| format!("Read translation_cache row failed: {}", e))?);
        }
        Ok(out)
    }

    pub fn save_translation_cache(
        &mut self,
        src_text: &str,
        target_lang: &str,
        translated_text: &str,
        updated_at: i64,
    ) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO translation_cache (src_text, target_lang, translated_text, updated_at)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(src_text, target_lang) DO UPDATE SET
                    translated_text = excluded.translated_text,
                    updated_at = excluded.updated_at",
                params![src_text, target_lang, translated_text, updated_at],
            )
            .map_err(|e| format!("Save translation_cache failed: {}", e))?;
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
        let svc: i64 = row.get(11)?;
        Ok(MillingRecord {
            id: row.get(0)?,
            date: row.get(1)?,
            end_date: row.get(2)?,
            variety: row.get(3)?,
            paddy_kg: row.get(4)?,
            paddy_bags: row.get(5)?,
            rice_kg: row.get(6)?,
            broken_kg: row.get(7)?,
            husk_bags: row.get(8)?,
            meter_start: row.get(9)?,
            meter_end: row.get(10)?,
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
                Some("2026-12-01"),
                Some("Samba"),
                Some(20),
                Some(1000.0),
                "K. Perera",
                "0771234567",
                "Kandy Road",
                "Harvest donation",
                Lang::En,
            )
            .unwrap();

        let saved = db.get_ledger_entry(entry_id).unwrap().unwrap();
        assert_eq!(saved.donor_name.as_deref(), Some("K. Perera"));
        assert_eq!(saved.note.as_deref(), Some("Harvest donation"));

        let b1 = db.get_balances().unwrap();
        assert_eq!(b1.paddy_bags, 20);
        assert!((b1.paddy_kg - 1000.0).abs() < 1e-6);

        // Save milling first with partial outcomes (no rice/dust/husk/meter yet)
        let mid = db
            .add_milling(
                Some("2026-12-02"),
                Some("2026-12-06"),
                Some("Samba"),
                Some(400.0),
                None,
                None,
                None,
                None,
                None,
                None,
                false,
                "Batch 1",
                Lang::En,
            )
            .unwrap();
        let b_mid = db.get_balances().unwrap();
        assert!((b_mid.paddy_kg - 600.0).abs() < 1e-6);
        assert_eq!(b_mid.paddy_bags, 20);

        // Edit milling later to add outcomes and kWh meter readings
        db.update_milling(
            mid,
            Some("2026-12-02"),
            Some("2026-12-06"),
            Some("Samba"),
            Some(400.0),
            Some(8),
            Some(260.0),
            Some(22.5),
            Some(9),
            Some(100.5),
            Some(118.0),
            false,
            Lang::En,
        )
        .unwrap();

        let b2 = db.get_balances().unwrap();
        assert!((b2.paddy_kg - 600.0).abs() < 1e-6);
        assert_eq!(b2.paddy_bags, 12);
        assert!((b2.rice_kg - 260.0).abs() < 1e-6);
        assert!((b2.broken_kg - 22.5).abs() < 1e-6);
        assert_eq!(b2.husk_bags, 9);

        let detail = db.get_milling_detail(mid).unwrap().unwrap();
        assert_eq!(detail.milling.units_used(), Some(17.5));
        assert_eq!(detail.milling.end_date.as_deref(), Some("2026-12-06"));

        let hist = db.get_history(10).unwrap();
        assert_eq!(hist.len(), 2);
        assert!(matches!(hist[0], HistoryItem::Milling { .. }));

        assert!(db.add_rice_out(Some("2026-12-03"), Some("Aramaya"), Some(300.0), "", Lang::En).is_err());

        db.delete_milling(mid, Lang::En).unwrap();
        let b3 = db.get_balances().unwrap();
        assert!((b3.paddy_kg - 1000.0).abs() < 1e-6);
        assert!((b3.rice_kg - 0.0).abs() < 1e-6);
    }

    #[test]
    fn test_service_meter_resets_after_service_done() {
        let mut db = StoreDb::open_in_memory().unwrap();
        db.add_paddy_in(Some("2026-12-01"), Some("Nadu"), Some(400), Some(20000.0), "", "", "", "", Lang::En)
            .unwrap();
        db.add_milling(Some("2026-12-02"), None, None, Some(8000.0), Some(160), Some(5200.0), Some(200.0), Some(100), None, None, true, "Serviced", Lang::En)
            .unwrap();
        assert!((db.get_machine_service_progress_kg().unwrap() - 0.0).abs() < 1e-6);

        db.add_milling(Some("2026-12-03"), None, None, Some(1250.5), Some(25), Some(800.0), Some(40.0), Some(20), None, None, false, "", Lang::En)
            .unwrap();
        assert!((db.get_machine_service_progress_kg().unwrap() - 1250.5).abs() < 1e-6);
    }

    #[test]
    fn test_backup_roundtrip_and_clear_all() {
        let mut db = StoreDb::open_in_memory().unwrap();
        db.add_paddy_in(
            Some("2026-12-05"),
            Some("Keeri Samba"),
            Some(10),
            Some(500.0),
            "D. Silva",
            "0710000000",
            "Matale",
            "Morning load",
            Lang::En,
        )
        .unwrap();
        db.add_rice_in(Some("2026-12-06"), Some("Full Moon Dana"), Some("Samba"), Some(50.0), None, "", Lang::En)
            .unwrap();

        let snap = db.export_snapshot().unwrap();
        let json = backup::encode_snapshot(&snap);
        let parsed = backup::decode_and_validate(&json).unwrap();
        assert_eq!(parsed.ledger_entries.len(), 2);

        db.clear_all_data().unwrap();
        let cleared = db.get_balances().unwrap();
        assert_eq!(cleared.paddy_bags, 0);

        db.apply_validated_backup(&parsed).unwrap();
        let restored = db.get_balances().unwrap();
        assert_eq!(restored.paddy_bags, 10);
        assert!((restored.rice_kg - 50.0).abs() < 1e-6);
    }

    #[test]
    fn test_notices_crud_ordering_and_backup_v4_roundtrip() {
        let mut db = StoreDb::open_in_memory().unwrap();
        let n_normal = StoreNotice {
            id: "n_1".to_string(),
            title: "Need paddy bags".to_string(),
            note: None,
            priority: NoticePriority::Normal,
            status: NoticeStatus::Open,
            created_by: Some("a@temple.org".to_string()),
            created_at: 100,
            updated_at: 100,
            resolved_by: None,
            resolved_at: None,
            resolved_note: None,
        };
        let n_urgent = StoreNotice {
            id: "n_2".to_string(),
            title: "Store needs masks".to_string(),
            note: Some("2 boxes".to_string()),
            priority: NoticePriority::Urgent,
            status: NoticeStatus::Open,
            created_by: Some("b@temple.org".to_string()),
            created_at: 90,
            updated_at: 90,
            resolved_by: None,
            resolved_at: None,
            resolved_note: None,
        };
        let n_done = StoreNotice {
            id: "n_3".to_string(),
            title: "Need thread".to_string(),
            note: None,
            priority: NoticePriority::Urgent,
            status: NoticeStatus::Fulfilled,
            created_by: Some("a@temple.org".to_string()),
            created_at: 110,
            updated_at: 200,
            resolved_by: Some("b@temple.org".to_string()),
            resolved_at: Some(200),
            resolved_note: Some("Placed 2 spools in cupboard".to_string()),
        };
        db.upsert_notice(&n_normal).unwrap();
        db.upsert_notice(&n_done).unwrap();
        db.upsert_notice(&n_urgent).unwrap();

        let list = db.get_notices(50).unwrap();
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].id, "n_2"); // OPEN + URGENT first
        assert_eq!(list[1].id, "n_1"); // OPEN + NORMAL second
        assert_eq!(list[2].id, "n_3"); // FULFILLED last
        assert_eq!(list[2].resolved_note.as_deref(), Some("Placed 2 spools in cupboard"));

        // Backup v8 includes notices + resolved_note
        let snap = db.export_snapshot().unwrap();
        assert_eq!(snap.notices.len(), 3);
        let encoded = backup::encode_snapshot(&snap);
        let decoded = backup::decode_and_validate(&encoded).unwrap();
        assert!(decoded.includes_notices);
        assert_eq!(decoded.notices.len(), 3);
        assert_eq!(
            decoded.notices.iter().find(|n| n.id == "n_3").and_then(|n| n.resolved_note.as_deref()),
            Some("Placed 2 spools in cupboard")
        );
        // Tampering with resolved_note must fail checksum check
        let tampered = encoded.replace("Placed 2 spools in cupboard", "Tampered note");
        assert!(backup::decode_and_validate(&tampered).is_err());

        // Idempotent cloud replace
        assert!(!db.replace_notices_from_cloud(&[n_normal.clone(), n_urgent.clone(), n_done.clone()]).unwrap());
        // Cloud stock sync leaves notices untouched
        let empty_stock = BackupSnapshot {
            millings: vec![],
            ledger_entries: vec![],
            notices: vec![],
            includes_notices: false,
            meter_readings: vec![],
            includes_meter_readings: false,
            aramaya_needs: vec![],
            includes_aramaya_needs: false,
        };
        db.apply_cloud_stock_snapshot(&empty_stock).unwrap();
        assert_eq!(db.get_notices(50).unwrap().len(), 3);

        // Delete removes cleanly
        db.delete_notice("n_1").unwrap();
        assert_eq!(db.get_notices(50).unwrap().len(), 2);
    }

    #[test]
    fn test_get_milling_meter_readings_chronological_and_positive() {
        let mut db = StoreDb::open_in_memory().unwrap();
        db.add_paddy_in(
            Some("2026-11-30"),
            Some("Samba"),
            Some(40),
            Some(2000.0),
            "",
            "",
            "",
            "Seed stock",
            Lang::En,
        )
        .unwrap();
        // Later session added first
        db.add_milling(
            Some("2026-12-10"),
            Some("2026-12-14"),
            Some("Nadu"),
            Some(500.0),
            None,
            None,
            None,
            None,
            Some(1200.0),
            Some(1345.5),
            false,
            "",
            Lang::En,
        )
        .unwrap();
        // Earlier session added second
        db.add_milling(
            Some("2026-12-01"),
            Some("2026-12-04"),
            Some("Samba"),
            Some(300.0),
            None,
            None,
            None,
            None,
            Some(1000.0),
            Some(1120.0),
            false,
            "",
            Lang::En,
        )
        .unwrap();
        // Session with no meter reading (excluded)
        db.add_milling(
            Some("2026-12-05"),
            None,
            None,
            Some(100.0),
            None,
            None,
            None,
            None,
            None,
            None,
            false,
            "",
            Lang::En,
        )
        .unwrap();
        // Session with zero delta (excluded)
        db.add_milling(
            Some("2026-12-06"),
            None,
            None,
            Some(100.0),
            None,
            None,
            None,
            None,
            Some(1150.0),
            Some(1150.0),
            false,
            "",
            Lang::En,
        )
        .unwrap();

        let readings = db.get_milling_meter_readings().unwrap();
        assert_eq!(readings.len(), 2);
        assert_eq!(readings[0].date.as_deref(), Some("2026-12-01"));
        assert_eq!(readings[0].units_used(), Some(120.0));
        assert_eq!(readings[1].date.as_deref(), Some("2026-12-10"));
        assert_eq!(readings[1].units_used(), Some(145.5));

        // Standalone meter reading merges chronologically and roundtrips through backup v7
        let mr = MeterReading {
            id: "mr_1".to_string(),
            start_date: "2026-12-07".to_string(),
            end_date: Some("2026-12-09".to_string()),
            meter_start: Some(1150.0),
            meter_end: Some(1200.0),
            kwh: 50.0,
            rice_kg: Some(320.5),
            note: Some("Manual check".to_string()),
            updated_at: 1000,
        };
        db.upsert_meter_reading(&mr).unwrap();
        let all = db.get_all_kwh_meter_readings().unwrap();
        assert_eq!(all.len(), 3);
        assert_eq!(all[0].start_date.as_deref(), Some("2026-12-01"));
        assert_eq!(all[1].start_date.as_deref(), Some("2026-12-07"));
        assert_eq!(all[1].rice_kg, Some(320.5));
        assert!(!all[1].is_from_milling);
        assert_eq!(all[2].start_date.as_deref(), Some("2026-12-10"));

        let snap = db.export_snapshot().unwrap();
        let encoded = backup::encode_snapshot(&snap);
        let decoded = backup::decode_and_validate(&encoded).unwrap();
        assert!(decoded.includes_meter_readings);
        assert_eq!(decoded.meter_readings.len(), 1);
        assert_eq!(decoded.meter_readings[0].kwh, 50.0);
        assert_eq!(decoded.meter_readings[0].rice_kg, Some(320.5));

        assert!(!db.replace_meter_readings_from_cloud(&[mr]).unwrap());
        db.delete_meter_reading("mr_1").unwrap();
        assert_eq!(db.get_all_kwh_meter_readings().unwrap().len(), 2);
    }

    #[test]
    fn test_daily_updates_add_remove_all_commodities_and_aramaya_meter() {
        let mut db = StoreDb::open_in_memory().unwrap();
        let items = vec![
            crate::models::DailyUpdateItem {
                commodity: Commodity::Paddy,
                is_add: true,
                weight_kg: Some(200.0),
                bags: Some(4),
                variety: Some("Nadu".to_string()),
                destination: None,
                note: Some("Morning delivery".to_string()),
            },
            crate::models::DailyUpdateItem {
                commodity: Commodity::Rice,
                is_add: true,
                weight_kg: Some(100.0),
                bags: None,
                variety: None,
                destination: None,
                note: Some("Dana offering".to_string()),
            },
            crate::models::DailyUpdateItem {
                commodity: Commodity::Rice,
                is_add: false,
                weight_kg: Some(30.0),
                bags: None,
                variety: None,
                destination: Some("Aramaya".to_string()),
                note: Some("Sent for lunch".to_string()),
            },
            crate::models::DailyUpdateItem {
                commodity: Commodity::Broken,
                is_add: true,
                weight_kg: Some(15.0),
                bags: None,
                variety: None,
                destination: None,
                note: None,
            },
            crate::models::DailyUpdateItem {
                commodity: Commodity::Husk,
                is_add: true,
                weight_kg: None,
                bags: Some(5),
                variety: None,
                destination: None,
                note: None,
            },
            crate::models::DailyUpdateItem {
                commodity: Commodity::Paddy,
                is_add: false,
                weight_kg: Some(20.0),
                bags: Some(1),
                variety: None,
                destination: None,
                note: Some("Damaged bags".to_string()),
            },
        ];
        let ids = db.add_daily_updates(Some("2026-12-22"), &items).unwrap();
        assert_eq!(ids.len(), 6);

        let bal = db.get_balances().unwrap();
        assert!((bal.paddy_kg - 180.0).abs() < 1e-6);
        assert_eq!(bal.paddy_bags, 3);
        assert!((bal.rice_kg - 70.0).abs() < 1e-6);
        assert!((bal.broken_kg - 15.0).abs() < 1e-6);
        assert_eq!(bal.husk_bags, 5);

        let ar = db.get_aramaya_rice_meter_state().unwrap();
        assert!((ar.total_sent_kg - 30.0).abs() < 1e-6);

        let deltas = db.get_daily_net_deltas("2026-12-22").unwrap();
        assert!((deltas.paddy_kg - 180.0).abs() < 1e-6);
        assert!((deltas.rice_kg - 70.0).abs() < 1e-6);
        assert_eq!(db.get_daily_activity("2026-12-22").unwrap().len(), 6);
        assert_eq!(db.get_daily_activity("2026-12-21").unwrap().len(), 0);

        let excess = vec![crate::models::DailyUpdateItem {
            commodity: Commodity::Husk,
            is_add: false,
            weight_kg: None,
            bags: Some(10),
            variety: None,
            destination: None,
            note: None,
        }];
        let warnings = db.check_daily_updates_shortfall(&excess, Lang::En).unwrap();
        assert!(!warnings.is_empty());

        // Safe undo deletes the rice out row
        db.delete_ledger_entry(ids[2], Lang::En).unwrap();
        assert!((db.get_balances().unwrap().rice_kg - 100.0).abs() < 1e-6);
    }

    #[test]
    fn test_aramaya_rice_meter_shipments_surplus_and_backup_v6() {
        let mut db = StoreDb::open_in_memory().unwrap();
        // Seed rice via Rice In
        db.add_rice_in(Some("2026-12-01"), None, None, Some(1000.0), None, "Seed", Lang::En)
            .unwrap();

        // Add two rice-need entries totaling 400 kg
        let a1 = AramayaRiceNeed {
            id: "ar_1".to_string(),
            kg: 250.0,
            date: Some("2026-12-02".to_string()),
            note: Some("Monthly alms".to_string()),
            updated_at: 100,
            status: AramayaNeedStatus::Open,
            priority: NoticePriority::Urgent,
            due_date: Some("2026-12-20".to_string()),
            variety: Some("Samba".to_string()),
            requested_by: Some("editor@example.com".to_string()),
            fulfilled_kg: None,
            fulfilled_date: None,
            fulfilled_by: None,
            fulfilled_at: None,
            fulfilled_note: None,
        };
        let a2 = AramayaRiceNeed {
            id: "ar_2".to_string(),
            kg: 150.0,
            date: Some("2026-12-03".to_string()),
            note: Some("Katina".to_string()),
            updated_at: 200,
            status: AramayaNeedStatus::Open,
            priority: NoticePriority::Normal,
            due_date: None,
            variety: None,
            requested_by: None,
            fulfilled_kg: None,
            fulfilled_date: None,
            fulfilled_by: None,
            fulfilled_at: None,
            fulfilled_note: None,
        };
        db.upsert_aramaya_need(&a1).unwrap();
        db.upsert_aramaya_need(&a2).unwrap();

        // Ship 120 kg to Aramaya, 80 kg to Arama, 50 kg to Sinhala ආරාමය, and 200 kg to Kitchen (excluded!)
        db.add_rice_out(Some("2026-12-04"), Some("Aramaya"), Some(120.0), "", Lang::En).unwrap();
        db.add_rice_out(Some("2026-12-05"), Some("Arama"), Some(80.0), "", Lang::En).unwrap();
        db.add_rice_out(Some("2026-12-06"), Some("ආරාමය"), Some(50.0), "", Lang::En).unwrap();
        db.add_rice_out(Some("2026-12-07"), Some("Kitchen"), Some(200.0), "", Lang::En).unwrap();

        let st1 = db.get_aramaya_rice_meter_state().unwrap();
        assert!((st1.total_needed_kg - 400.0).abs() < 1e-6);
        assert!((st1.total_sent_kg - 250.0).abs() < 1e-6);
        assert!((st1.balance_kg() - (-150.0)).abs() < 1e-6);
        assert_eq!(st1.pending_count, 2);
        assert!(st1.has_urgent_open);
        assert!((st1.store_rice_kg - 550.0).abs() < 1e-6);

        // Partial delivery of 100 kg on a1
        let mut a1_partial = a1.clone();
        a1_partial.fulfilled_kg = Some(100.0);
        a1_partial.fulfilled_date = Some(formatters::today_iso());
        a1_partial.fulfilled_note = Some("First batch".to_string());
        db.upsert_aramaya_need(&a1_partial).unwrap();
        let st_p = db.get_aramaya_rice_meter_state().unwrap();
        assert_eq!(st_p.pending_count, 2);
        assert!((st_p.pending_remaining_kg - 300.0).abs() < 1e-6);
        assert!((st_p.fulfilled_this_month_kg - 100.0).abs() < 1e-6);

        // Complete a1 -> now fulfilled
        a1_partial.fulfilled_kg = Some(250.0);
        a1_partial.status = AramayaNeedStatus::Fulfilled;
        a1_partial.fulfilled_by = Some("editor@example.com".to_string());
        a1_partial.fulfilled_at = Some(1700000000000);
        db.upsert_aramaya_need(&a1_partial).unwrap();
        let st_f = db.get_aramaya_rice_meter_state().unwrap();
        assert_eq!(st_f.pending_count, 1);
        assert_eq!(st_f.fulfilled_count, 1);
        assert!((st_f.pending_remaining_kg - 150.0).abs() < 1e-6);
        assert!(!st_f.has_urgent_open);

        // Backup v9 roundtrip & tamper rejection
        let snap = db.export_snapshot().unwrap();
        let encoded = backup::encode_snapshot(&snap);
        let decoded = backup::decode_and_validate(&encoded).unwrap();
        assert!(decoded.includes_aramaya_needs);
        assert_eq!(decoded.aramaya_needs.len(), 2);
        let dec_a1 = decoded.aramaya_needs.iter().find(|n| n.id == "ar_1").unwrap();
        assert_eq!(dec_a1.status, AramayaNeedStatus::Fulfilled);
        assert_eq!(dec_a1.priority, NoticePriority::Urgent);
        assert_eq!(dec_a1.fulfilled_note.as_deref(), Some("First batch"));
        assert_eq!(dec_a1.variety.as_deref(), Some("Samba"));
        assert!((dec_a1.fulfilled_kg.unwrap() - 250.0).abs() < 1e-6);

        let tampered = encoded.replace("First batch", "Tampered note");
        assert!(backup::decode_and_validate(&tampered).is_err());

        // Restore original a1 and test reopen/idempotent cloud replace + delete
        db.upsert_aramaya_need(&a1).unwrap();
        assert!(!db.replace_aramaya_needs_from_cloud(&[a1, a2]).unwrap());
        db.delete_aramaya_need("ar_2").unwrap();
        let st3 = db.get_aramaya_rice_meter_state().unwrap();
        assert!((st3.total_needed_kg - 250.0).abs() < 1e-6);
        assert!((st3.balance_kg() - 0.0).abs() < 1e-6);
    }
}
