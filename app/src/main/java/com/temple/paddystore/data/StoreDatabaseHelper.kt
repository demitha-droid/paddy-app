package com.temple.paddystore.data

import android.content.Context
import android.database.sqlite.SQLiteDatabase
import android.database.sqlite.SQLiteOpenHelper

/**
 * SQLite database helper managing the single-source-of-truth `ledger` table and `milling` table.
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
        db.execSQL(
            """
            CREATE TABLE milling (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                date TEXT NOT NULL,
                paddy_kg REAL NOT NULL,
                paddy_bags INTEGER NOT NULL,
                rice_kg REAL NOT NULL,
                broken_kg REAL NOT NULL,
                husk_bags INTEGER NOT NULL,
                service_done INTEGER NOT NULL DEFAULT 0
            )
            """.trimIndent()
        )
        db.execSQL(
            """
            CREATE TABLE ledger (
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
                milling_id INTEGER REFERENCES milling(id),
                donor_name TEXT,
                donor_phone TEXT,
                donor_address TEXT
            )
            """.trimIndent()
        )
        db.execSQL("CREATE INDEX idx_ledger_date ON ledger(date)")
        db.execSQL("CREATE INDEX idx_ledger_commodity ON ledger(commodity)")
        db.execSQL("CREATE INDEX idx_ledger_milling_id ON ledger(milling_id)")
        db.execSQL("CREATE INDEX idx_milling_date ON milling(date)")
    }

    override fun onUpgrade(db: SQLiteDatabase, oldVersion: Int, newVersion: Int) {
        if (oldVersion < 2) {
            db.execSQL("ALTER TABLE ledger ADD COLUMN donor_name TEXT")
            db.execSQL("ALTER TABLE ledger ADD COLUMN donor_phone TEXT")
            db.execSQL("ALTER TABLE ledger ADD COLUMN donor_address TEXT")
        }
    }

    companion object {
        const val DB_NAME = "paddy_store.db"
        const val DB_VERSION = 2
    }
}
