package com.temple.paddystore.data

import android.content.Context
import android.database.sqlite.SQLiteDatabase
import android.database.sqlite.SQLiteOpenHelper

/**
 * SQLite database helper managing the single-source-of-truth `ledger` table and `milling` table.
 *
 * Schema v3:
 * - Nullable date, quantity, and bag columns so blank/uncounted entries stay NULL (never coerced to 0).
 * - Milling date range (`date` = start date, `end_date`), `variety`, and kWh `meter_start`/`meter_end`.
 */
class StoreDatabaseHelper(context: Context) : SQLiteOpenHelper(
    context.applicationContext,
    DB_NAME,
    null,
    DB_VERSION
) {
    override fun onConfigure(db: SQLiteDatabase) {
        super.onConfigure(db)
        db.setForeignKeyConstraintsEnabled(true)
    }

    override fun onCreate(db: SQLiteDatabase) {
        createTablesV3(db)
        createNoticesTable(db)
        createMeterReadingsTable(db)
        createAramayaNeedsTable(db)
        createIndexes(db)
    }

    override fun onUpgrade(db: SQLiteDatabase, oldVersion: Int, newVersion: Int) {
        if (oldVersion < 2) {
            db.execSQL("ALTER TABLE ledger ADD COLUMN donor_name TEXT")
            db.execSQL("ALTER TABLE ledger ADD COLUMN donor_phone TEXT")
            db.execSQL("ALTER TABLE ledger ADD COLUMN donor_address TEXT")
        }
        if (oldVersion < 3) {
            db.execSQL(
                """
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
                )
                """.trimIndent()
            )
            db.execSQL(
                """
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
                    milling_id INTEGER REFERENCES milling_v3(id),
                    donor_name TEXT,
                    donor_phone TEXT,
                    donor_address TEXT
                )
                """.trimIndent()
            )
            db.execSQL(
                """
                INSERT INTO milling_v3 (id, date, end_date, variety, paddy_kg, paddy_bags, rice_kg, broken_kg, husk_bags, meter_start, meter_end, service_done)
                SELECT id, date, date, NULL, paddy_kg, paddy_bags, rice_kg, broken_kg, husk_bags, NULL, NULL, service_done
                FROM milling
                """.trimIndent()
            )
            db.execSQL(
                """
                INSERT INTO ledger_v3 (id, date, commodity, delta_kg, delta_bags, kind, variety, harvest_date, destination, note, milling_id, donor_name, donor_phone, donor_address)
                SELECT id, date, commodity, delta_kg, delta_bags, kind, variety, harvest_date, destination, note, milling_id, donor_name, donor_phone, donor_address
                FROM ledger
                """.trimIndent()
            )
            db.execSQL("DROP TABLE ledger")
            db.execSQL("DROP TABLE milling")
            db.execSQL("ALTER TABLE milling_v3 RENAME TO milling")
            db.execSQL("ALTER TABLE ledger_v3 RENAME TO ledger")
            createIndexes(db)
        }
        if (oldVersion < 4) {
            createNoticesTable(db)
            createIndexes(db)
        }
        if (oldVersion < 5) {
            createMeterReadingsTable(db)
            createIndexes(db)
        }
        if (oldVersion < 6) {
            createAramayaNeedsTable(db)
            createIndexes(db)
        }
        if (oldVersion < 7) {
            db.execSQL("ALTER TABLE meter_readings ADD COLUMN rice_kg REAL")
        }
        if (oldVersion < 8) {
            db.execSQL("ALTER TABLE notices ADD COLUMN resolved_note TEXT")
        }
        if (oldVersion < 9) {
            db.execSQL("ALTER TABLE aramaya_rice_needs ADD COLUMN status TEXT NOT NULL DEFAULT 'OPEN'")
            db.execSQL("ALTER TABLE aramaya_rice_needs ADD COLUMN priority TEXT NOT NULL DEFAULT 'NORMAL'")
            db.execSQL("ALTER TABLE aramaya_rice_needs ADD COLUMN due_date TEXT")
            db.execSQL("ALTER TABLE aramaya_rice_needs ADD COLUMN variety TEXT")
            db.execSQL("ALTER TABLE aramaya_rice_needs ADD COLUMN requested_by TEXT")
            db.execSQL("ALTER TABLE aramaya_rice_needs ADD COLUMN fulfilled_kg REAL")
            db.execSQL("ALTER TABLE aramaya_rice_needs ADD COLUMN fulfilled_date TEXT")
            db.execSQL("ALTER TABLE aramaya_rice_needs ADD COLUMN fulfilled_by TEXT")
            db.execSQL("ALTER TABLE aramaya_rice_needs ADD COLUMN fulfilled_at INTEGER")
            db.execSQL("ALTER TABLE aramaya_rice_needs ADD COLUMN fulfilled_note TEXT")
        }
    }

    private fun createAramayaNeedsTable(db: SQLiteDatabase) {
        db.execSQL(
            """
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
            )
            """.trimIndent()
        )
    }

    private fun createMeterReadingsTable(db: SQLiteDatabase) {
        db.execSQL(
            """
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
            )
            """.trimIndent()
        )
    }

    private fun createNoticesTable(db: SQLiteDatabase) {
        db.execSQL(
            """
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
            )
            """.trimIndent()
        )
    }

    private fun createTablesV3(db: SQLiteDatabase) {
        db.execSQL(
            """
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
            )
            """.trimIndent()
        )
        db.execSQL(
            """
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
                milling_id INTEGER REFERENCES milling(id),
                donor_name TEXT,
                donor_phone TEXT,
                donor_address TEXT
            )
            """.trimIndent()
        )
    }

    private fun createIndexes(db: SQLiteDatabase) {
        db.execSQL("CREATE INDEX IF NOT EXISTS idx_ledger_date ON ledger(date)")
        db.execSQL("CREATE INDEX IF NOT EXISTS idx_ledger_commodity ON ledger(commodity)")
        db.execSQL("CREATE INDEX IF NOT EXISTS idx_ledger_milling_id ON ledger(milling_id)")
        db.execSQL("CREATE INDEX IF NOT EXISTS idx_milling_date ON milling(date)")
        db.execSQL("CREATE INDEX IF NOT EXISTS idx_notices_status_time ON notices(status, updated_at DESC)")
        db.execSQL("CREATE INDEX IF NOT EXISTS idx_meter_readings_date ON meter_readings(start_date ASC, updated_at ASC)")
        db.execSQL("CREATE INDEX IF NOT EXISTS idx_aramaya_needs_time ON aramaya_rice_needs(updated_at DESC)")
    }

    companion object {
        const val DB_NAME = "paddy_store.db"
        const val DB_VERSION = 9
    }
}
