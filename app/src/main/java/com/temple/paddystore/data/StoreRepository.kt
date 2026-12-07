package com.temple.paddystore.data

import android.content.ContentValues
import android.content.Context
import android.database.Cursor
import android.database.sqlite.SQLiteDatabase
import com.temple.paddystore.R
import com.temple.paddystore.model.Commodity
import com.temple.paddystore.model.HistoryItem
import com.temple.paddystore.model.LedgerEntry
import com.temple.paddystore.model.LedgerKind
import com.temple.paddystore.model.MillingDetail
import com.temple.paddystore.model.MillingRecord
import com.temple.paddystore.model.OpResult
import com.temple.paddystore.model.PeriodSummary
import com.temple.paddystore.model.StockBalances
import com.temple.paddystore.model.WeightUnit
import com.temple.paddystore.util.Formatters
import com.temple.paddystore.util.LocaleHelper
import com.temple.paddystore.util.Validation

/**
 * Snapshot of both SQLite tables used for deterministic backup export and transactional restore.
 */
data class BackupSnapshot(
    val millings: List<MillingRecord>,
    val ledgerEntries: List<LedgerEntry>
)

/**
 * Repository encapsulating all database reads and atomic writes using bound SQL parameters only.
 */
class StoreRepository(
    private val dbHelper: StoreDatabaseHelper,
    private val appContext: Context? = null,
    private val onDataChanged: () -> Unit = {}
) {
    @Volatile
    internal var isApplyingCloudSnapshot: Boolean = false
        private set

    private fun localizedContext(): Context? = appContext?.let { LocaleHelper.wrap(it) }

    private fun currentUnit(): WeightUnit =
        appContext?.let { LocaleHelper.getWeightUnit(it) } ?: WeightUnit.KG

    private fun fmtW(kg: Double): String {
        val ctx = localizedContext()
        return Formatters.formatWeightWithUnit(kg, currentUnit(), ctx)
    }

    private fun tr(resId: Int, fallback: String, vararg args: Any): String {
        return localizedContext()?.getString(resId, *args) ?: fallback
    }
    fun getBalances(): StockBalances {
        val db = dbHelper.readableDatabase
        return queryBalances(db)
    }

    fun getMilledSinceLastServiceKg(): Double {
        val db = dbHelper.readableDatabase
        return queryMilledSinceLastServiceKg(db)
    }

    fun getDistinctVarieties(): List<String> {
        val db = dbHelper.readableDatabase
        val list = ArrayList<String>()
        db.rawQuery(
            "SELECT DISTINCT variety FROM ledger WHERE variety IS NOT NULL AND TRIM(variety) != '' ORDER BY variety COLLATE NOCASE",
            null
        ).use { c ->
            while (c.moveToNext()) {
                list.add(c.getString(0))
            }
        }
        return list
    }

    fun getDistinctDestinations(): List<String> {
        val db = dbHelper.readableDatabase
        val list = ArrayList<String>()
        db.rawQuery(
            "SELECT DISTINCT destination FROM ledger WHERE destination IS NOT NULL AND TRIM(destination) != '' ORDER BY destination COLLATE NOCASE",
            null
        ).use { c ->
            while (c.moveToNext()) {
                list.add(c.getString(0))
            }
        }
        return list
    }

    fun getDistinctDonorNames(): List<String> {
        val db = dbHelper.readableDatabase
        val list = ArrayList<String>()
        db.rawQuery(
            "SELECT DISTINCT donor_name FROM ledger WHERE donor_name IS NOT NULL AND TRIM(donor_name) != '' ORDER BY donor_name COLLATE NOCASE",
            null
        ).use { c ->
            while (c.moveToNext()) {
                list.add(c.getString(0))
            }
        }
        return list
    }

    fun addPaddyIn(
        date: String,
        harvestDate: String,
        variety: String,
        weightKg: Double,
        bags: Long,
        donorName: String? = null,
        donorPhone: String? = null,
        donorAddress: String? = null,
        note: String? = null
    ): OpResult<Long> {
        val cleanDonorName = donorName?.let { Validation.parseOptionalText(it, 120) }
        val cleanDonorPhone = donorPhone?.let { Validation.parseOptionalText(it, 40) }
        val cleanDonorAddress = donorAddress?.let { Validation.parseOptionalText(it, 200) }
        val cleanNote = note?.let { Validation.parseOptionalText(it) }
        val db = dbHelper.writableDatabase
        db.beginTransaction()
        return try {
            val id = insertLedgerRow(
                db = db,
                date = date,
                commodity = Commodity.PADDY,
                deltaKg = Validation.roundKg(weightKg),
                deltaBags = bags,
                kind = LedgerKind.PADDY_IN,
                variety = variety,
                harvestDate = harvestDate,
                destination = null,
                note = cleanNote,
                millingId = null,
                donorName = cleanDonorName,
                donorPhone = cleanDonorPhone,
                donorAddress = cleanDonorAddress
            )
            db.setTransactionSuccessful()
            OpResult.Success(id)
        } finally {
            db.endTransaction()
        }.also {
            onDataChanged()
        }
    }

    fun addRiceIn(
        date: String,
        weightKg: Double,
        optionalBags: Long,
        note: String?
    ): OpResult<Long> {
        val db = dbHelper.writableDatabase
        db.beginTransaction()
        return try {
            val id = insertLedgerRow(
                db = db,
                date = date,
                commodity = Commodity.RICE,
                deltaKg = Validation.roundKg(weightKg),
                deltaBags = optionalBags,
                kind = LedgerKind.RICE_IN,
                variety = null,
                harvestDate = null,
                destination = null,
                note = note,
                millingId = null
            )
            db.setTransactionSuccessful()
            OpResult.Success(id)
        } finally {
            db.endTransaction()
        }.also {
            onDataChanged()
        }
    }

    fun addRiceOut(
        date: String,
        destination: String,
        weightKg: Double
    ): OpResult<Long> {
        val cleanKg = Validation.roundKg(weightKg)
        val db = dbHelper.writableDatabase
        db.beginTransaction()
        val result: OpResult<Long> = try {
            val balances = queryBalances(db)
            if (cleanKg - balances.riceKg > Validation.EPSILON) {
                OpResult.Error(
                    tr(
                        R.string.err_insufficient_rice,
                        "Insufficient Rice stock. Available: ${fmtW(balances.riceKg)}, requested: ${fmtW(cleanKg)}.",
                        fmtW(balances.riceKg),
                        fmtW(cleanKg)
                    )
                )
            } else {
                val id = insertLedgerRow(
                    db = db,
                    date = date,
                    commodity = Commodity.RICE,
                    deltaKg = -cleanKg,
                    deltaBags = 0L,
                    kind = LedgerKind.RICE_OUT,
                    variety = null,
                    harvestDate = null,
                    destination = destination,
                    note = null,
                    millingId = null
                )
                db.setTransactionSuccessful()
                OpResult.Success(id)
            }
        } finally {
            db.endTransaction()
        }
        if (result is OpResult.Success) onDataChanged()
        return result
    }


    fun addBrokenOut(
        date: String,
        destination: String,
        weightKg: Double
    ): OpResult<Long> {
        val cleanKg = Validation.roundKg(weightKg)
        val db = dbHelper.writableDatabase
        db.beginTransaction()
        val result: OpResult<Long> = try {
            val balances = queryBalances(db)
            if (cleanKg - balances.brokenKg > Validation.EPSILON) {
                OpResult.Error(
                    tr(
                        R.string.err_insufficient_broken,
                        "Insufficient Rice Dust stock. Available: ${fmtW(balances.brokenKg)}, requested: ${fmtW(cleanKg)}.",
                        fmtW(balances.brokenKg),
                        fmtW(cleanKg)
                    )
                )
            } else {
                val id = insertLedgerRow(
                    db = db,
                    date = date,
                    commodity = Commodity.BROKEN,
                    deltaKg = -cleanKg,
                    deltaBags = 0L,
                    kind = LedgerKind.BROKEN_OUT,
                    variety = null,
                    harvestDate = null,
                    destination = destination,
                    note = null,
                    millingId = null
                )
                db.setTransactionSuccessful()
                OpResult.Success(id)
            }
        } finally {
            db.endTransaction()
        }
        if (result is OpResult.Success) onDataChanged()
        return result
    }


    fun addHuskOut(
        date: String,
        destination: String,
        bags: Long
    ): OpResult<Long> {
        val db = dbHelper.writableDatabase
        db.beginTransaction()
        val result: OpResult<Long> = try {
            val balances = queryBalances(db)
            if (bags > balances.huskBags) {
                OpResult.Error(
                    tr(
                        R.string.err_insufficient_husk,
                        "Insufficient Husk stock. Available: ${Formatters.formatBags(balances.huskBags)} bags, requested: ${Formatters.formatBags(bags)} bags.",
                        Formatters.formatBags(balances.huskBags),
                        Formatters.formatBags(bags)
                    )
                )
            } else {
                val id = insertLedgerRow(
                    db = db,
                    date = date,
                    commodity = Commodity.HUSK,
                    deltaKg = 0.0,
                    deltaBags = -bags,
                    kind = LedgerKind.HUSK_OUT,
                    variety = null,
                    harvestDate = null,
                    destination = destination,
                    note = null,
                    millingId = null
                )
                db.setTransactionSuccessful()
                OpResult.Success(id)
            }
        } finally {
            db.endTransaction()
        }
        if (result is OpResult.Success) onDataChanged()
        return result
    }


    fun correctStock(
        commodity: Commodity,
        countedKg: Double,
        countedBags: Long,
        date: String,
        note: String?
    ): OpResult<Long> {
        val cleanCountedKg = Validation.roundKg(countedKg)
        val db = dbHelper.writableDatabase
        db.beginTransaction()
        val result: OpResult<Long> = try {
            val balances = queryBalances(db)
            val deltaKg: Double
            val deltaBags: Long
            when (commodity) {
                Commodity.PADDY -> {
                    deltaKg = Validation.roundKg(cleanCountedKg - balances.paddyKg)
                    deltaBags = countedBags - balances.paddyBags
                }
                Commodity.RICE -> {
                    deltaKg = Validation.roundKg(cleanCountedKg - balances.riceKg)
                    deltaBags = 0L
                }
                Commodity.BROKEN -> {
                    deltaKg = Validation.roundKg(cleanCountedKg - balances.brokenKg)
                    deltaBags = 0L
                }
                Commodity.HUSK -> {
                    deltaKg = 0.0
                    deltaBags = countedBags - balances.huskBags
                }
            }
            if (kotlin.math.abs(deltaKg) < Validation.EPSILON && deltaBags == 0L) {
                OpResult.Error(tr(R.string.err_correction_matches, "Counted stock already matches current stock."))
            } else {
                val defaultNote = when (commodity) {
                    Commodity.PADDY -> tr(
                        R.string.note_stock_count_paddy,
                        "Stock count: ${fmtW(cleanCountedKg)}, ${Formatters.formatBags(countedBags)} bags",
                        fmtW(cleanCountedKg),
                        Formatters.formatBags(countedBags)
                    )
                    Commodity.RICE, Commodity.BROKEN -> tr(
                        R.string.note_stock_count_kg,
                        "Stock count: ${fmtW(cleanCountedKg)}",
                        fmtW(cleanCountedKg)
                    )
                    Commodity.HUSK -> tr(
                        R.string.note_stock_count_bags,
                        "Stock count: ${Formatters.formatBags(countedBags)} bags",
                        Formatters.formatBags(countedBags)
                    )
                }
                val finalNote = if (note.isNullOrBlank()) defaultNote else "$defaultNote - $note"
                val id = insertLedgerRow(
                    db = db,
                    date = date,
                    commodity = commodity,
                    deltaKg = deltaKg,
                    deltaBags = deltaBags,
                    kind = LedgerKind.CORRECTION,
                    variety = null,
                    harvestDate = null,
                    destination = null,
                    note = finalNote,
                    millingId = null
                )
                db.setTransactionSuccessful()
                OpResult.Success(id)
            }
        } finally {
            db.endTransaction()
        }
        if (result is OpResult.Success) onDataChanged()
        return result
    }


    /**
     * Saves one milling row plus its 4 ledger rows in ONE atomic transaction.
     */
    fun addMilling(
        date: String,
        paddyKg: Double,
        paddyBags: Long,
        riceKg: Double,
        brokenKg: Double,
        huskBags: Long,
        serviceDone: Boolean
    ): OpResult<Long> {
        val cleanPaddyKg = Validation.roundKg(paddyKg)
        val cleanRiceKg = Validation.roundKg(riceKg)
        val cleanBrokenKg = Validation.roundKg(brokenKg)

        val db = dbHelper.writableDatabase
        db.beginTransaction()
        val result: OpResult<Long> = try {
            val balances = queryBalances(db)
            val errors = ArrayList<String>(2)
            if (cleanPaddyKg - balances.paddyKg > Validation.EPSILON) {
                errors.add(
                    tr(
                        R.string.err_milling_kg_exceeds,
                        "paddy weight exceeds stock (${fmtW(balances.paddyKg)} available)",
                        fmtW(balances.paddyKg)
                    )
                )
            }
            if (paddyBags > balances.paddyBags) {
                errors.add(
                    tr(
                        R.string.err_milling_bags_exceeds,
                        "paddy bags exceed stock (${Formatters.formatBags(balances.paddyBags)} bags available)",
                        Formatters.formatBags(balances.paddyBags)
                    )
                )
            }
            if (errors.isNotEmpty()) {
                val joined = errors.joinToString(", ")
                OpResult.Error(tr(R.string.err_cannot_mill, "Cannot mill: $joined.", joined))
            } else {
                val millingCv = ContentValues().apply {
                    put("date", date)
                    put("paddy_kg", cleanPaddyKg)
                    put("paddy_bags", paddyBags)
                    put("rice_kg", cleanRiceKg)
                    put("broken_kg", cleanBrokenKg)
                    put("husk_bags", huskBags)
                    put("service_done", if (serviceDone) 1 else 0)
                }
                val millingId = db.insertOrThrow("milling", null, millingCv)

                insertLedgerRow(
                    db = db,
                    date = date,
                    commodity = Commodity.PADDY,
                    deltaKg = -cleanPaddyKg,
                    deltaBags = -paddyBags,
                    kind = LedgerKind.MILLING_PADDY_OUT,
                    variety = null,
                    harvestDate = null,
                    destination = null,
                    note = null,
                    millingId = millingId
                )
                insertLedgerRow(
                    db = db,
                    date = date,
                    commodity = Commodity.RICE,
                    deltaKg = cleanRiceKg,
                    deltaBags = 0L,
                    kind = LedgerKind.MILLING_RICE_IN,
                    variety = null,
                    harvestDate = null,
                    destination = null,
                    note = null,
                    millingId = millingId
                )
                insertLedgerRow(
                    db = db,
                    date = date,
                    commodity = Commodity.BROKEN,
                    deltaKg = cleanBrokenKg,
                    deltaBags = 0L,
                    kind = LedgerKind.MILLING_BROKEN_IN,
                    variety = null,
                    harvestDate = null,
                    destination = null,
                    note = null,
                    millingId = millingId
                )
                insertLedgerRow(
                    db = db,
                    date = date,
                    commodity = Commodity.HUSK,
                    deltaKg = 0.0,
                    deltaBags = huskBags,
                    kind = LedgerKind.MILLING_HUSK_IN,
                    variety = null,
                    harvestDate = null,
                    destination = null,
                    note = null,
                    millingId = millingId
                )

                db.setTransactionSuccessful()
                OpResult.Success(millingId)
            }
        } finally {
            db.endTransaction()
        }
        if (result is OpResult.Success) onDataChanged()
        return result
    }


    fun getRecentByCommodity(commodity: Commodity, limit: Int = 50): List<LedgerEntry> {
        val db = dbHelper.readableDatabase
        val entries = ArrayList<LedgerEntry>()
        db.rawQuery(
            """
            SELECT $LEDGER_COLUMNS
            FROM ledger
            WHERE commodity = ?
            ORDER BY date DESC, id DESC
            LIMIT ?
            """.trimIndent(),
            arrayOf(commodity.dbValue, limit.toString())
        ).use { c ->
            while (c.moveToNext()) {
                entries.add(readLedgerCursor(c))
            }
        }
        return entries
    }

    fun getRecentMillings(limit: Int = 50): List<MillingRecord> {
        val db = dbHelper.readableDatabase
        val list = ArrayList<MillingRecord>()
        db.rawQuery(
            """
            SELECT id, date, paddy_kg, paddy_bags, rice_kg, broken_kg, husk_bags, service_done
            FROM milling
            ORDER BY date DESC, id DESC
            LIMIT ?
            """.trimIndent(),
            arrayOf(limit.toString())
        ).use { c ->
            while (c.moveToNext()) {
                list.add(readMillingCursor(c))
            }
        }
        return list
    }

    fun getMillingDetail(millingId: Long): MillingDetail? {
        val db = dbHelper.readableDatabase
        val milling = db.rawQuery(
            """
            SELECT id, date, paddy_kg, paddy_bags, rice_kg, broken_kg, husk_bags, service_done
            FROM milling
            WHERE id = ?
            """.trimIndent(),
            arrayOf(millingId.toString())
        ).use { c ->
            if (c.moveToFirst()) readMillingCursor(c) else null
        } ?: return null

        var prevServiceDate: String? = null
        var prevServiceId: Long = -1L
        db.rawQuery(
            """
            SELECT date, id
            FROM milling
            WHERE service_done = 1
              AND (date < ? OR (date = ? AND id < ?))
            ORDER BY date DESC, id DESC
            LIMIT 1
            """.trimIndent(),
            arrayOf(milling.date, milling.date, milling.id.toString())
        ).use { c ->
            if (c.moveToFirst()) {
                prevServiceDate = c.getString(0)
                prevServiceId = c.getLong(1)
            }
        }

        val cycleKg = if (prevServiceDate == null) {
            db.rawQuery(
                """
                SELECT COALESCE(SUM(paddy_kg), 0.0)
                FROM milling
                WHERE date < ? OR (date = ? AND id <= ?)
                """.trimIndent(),
                arrayOf(milling.date, milling.date, milling.id.toString())
            ).use { c ->
                if (c.moveToFirst()) Validation.roundKg(c.getDouble(0)) else 0.0
            }
        } else {
            db.rawQuery(
                """
                SELECT COALESCE(SUM(paddy_kg), 0.0)
                FROM milling
                WHERE (date > ? OR (date = ? AND id > ?))
                  AND (date < ? OR (date = ? AND id <= ?))
                """.trimIndent(),
                arrayOf(
                    prevServiceDate!!,
                    prevServiceDate!!,
                    prevServiceId.toString(),
                    milling.date,
                    milling.date,
                    milling.id.toString()
                )
            ).use { c ->
                if (c.moveToFirst()) Validation.roundKg(c.getDouble(0)) else 0.0
            }
        }

        val currentSinceLast = queryMilledSinceLastServiceKg(db)
        return MillingDetail(
            milling = milling,
            milledInCycleUpToThisKg = cycleKg,
            milledSinceLastServiceNowKg = currentSinceLast
        )
    }

    fun getHistoryPage(limit: Int, offset: Int): List<HistoryItem> {
        val db = dbHelper.readableDatabase
        val items = ArrayList<HistoryItem>()
        db.rawQuery(
            """
            SELECT 'LEDGER' AS entry_type,
                   id AS item_id,
                   id AS sort_seq,
                   date,
                   commodity,
                   delta_kg,
                   delta_bags,
                   kind,
                   variety,
                   harvest_date,
                   destination,
                   note,
                   milling_id,
                   donor_name,
                   donor_phone,
                   donor_address,
                   0.0 AS m_paddy_kg,
                   0 AS m_paddy_bags,
                   0.0 AS m_rice_kg,
                   0.0 AS m_broken_kg,
                   0 AS m_husk_bags,
                   0 AS m_service
            FROM ledger
            WHERE milling_id IS NULL
            UNION ALL
            SELECT 'MILLING' AS entry_type,
                   m.id AS item_id,
                   COALESCE((SELECT MAX(l.id) FROM ledger l WHERE l.milling_id = m.id), m.id) AS sort_seq,
                   m.date,
                   'PADDY' AS commodity,
                   0.0 AS delta_kg,
                   0 AS delta_bags,
                   'MILLING' AS kind,
                   NULL AS variety,
                   NULL AS harvest_date,
                   NULL AS destination,
                   NULL AS note,
                   m.id AS milling_id,
                   NULL AS donor_name,
                   NULL AS donor_phone,
                   NULL AS donor_address,
                   m.paddy_kg AS m_paddy_kg,
                   m.paddy_bags AS m_paddy_bags,
                   m.rice_kg AS m_rice_kg,
                   m.broken_kg AS m_broken_kg,
                   m.husk_bags AS m_husk_bags,
                   m.service_done AS m_service
            FROM milling m
            ORDER BY date DESC, sort_seq DESC
            LIMIT ? OFFSET ?
            """.trimIndent(),
            arrayOf(limit.toString(), offset.toString())
        ).use { c ->
            while (c.moveToNext()) {
                val type = c.getString(0)
                if (type == "MILLING") {
                    val milling = MillingRecord(
                        id = c.getLong(1),
                        date = c.getString(3),
                        paddyKg = Validation.roundKg(c.getDouble(16)),
                        paddyBags = c.getLong(17),
                        riceKg = Validation.roundKg(c.getDouble(18)),
                        brokenKg = Validation.roundKg(c.getDouble(19)),
                        huskBags = c.getLong(20),
                        serviceDone = c.getInt(21) != 0
                    )
                    items.add(HistoryItem.MillingItem(milling, c.getLong(2)))
                } else {
                    val entry = LedgerEntry(
                        id = c.getLong(1),
                        date = c.getString(3),
                        commodity = Commodity.fromDb(c.getString(4)) ?: Commodity.PADDY,
                        deltaKg = Validation.roundKg(c.getDouble(5)),
                        deltaBags = c.getLong(6),
                        kind = LedgerKind.fromDb(c.getString(7)) ?: LedgerKind.CORRECTION,
                        variety = c.getString(8),
                        harvestDate = c.getString(9),
                        destination = c.getString(10),
                        note = c.getString(11),
                        millingId = if (c.isNull(12)) null else c.getLong(12),
                        donorName = if (c.isNull(13)) null else c.getString(13),
                        donorPhone = if (c.isNull(14)) null else c.getString(14),
                        donorAddress = if (c.isNull(15)) null else c.getString(15)
                    )
                    items.add(HistoryItem.LedgerItem(entry))
                }
            }
        }
        return items
    }

    fun deleteLedgerEntry(ledgerId: Long): OpResult<Unit> {
        val db = dbHelper.writableDatabase
        db.beginTransaction()
        val result: OpResult<Unit> = try {
            val target = db.rawQuery(
                """
                SELECT $LEDGER_COLUMNS
                FROM ledger
                WHERE id = ?
                """.trimIndent(),
                arrayOf(ledgerId.toString())
            ).use { c ->
                if (c.moveToFirst()) readLedgerCursor(c) else null
            }

            if (target == null) {
                OpResult.Error(tr(R.string.err_entry_missing, "Entry no longer exists."))
            } else if (target.millingId != null) {
                deleteMillingInternal(db, target.millingId)
            } else {
                val balances = queryBalances(db)
                val refusal = checkSingleDeleteNonNegative(balances, target)
                if (refusal != null) {
                    OpResult.Error(refusal)
                } else {
                    db.delete("ledger", "id = ?", arrayOf(ledgerId.toString()))
                    db.setTransactionSuccessful()
                    OpResult.Success(Unit)
                }
            }
        } finally {
            db.endTransaction()
        }
        if (result is OpResult.Success) onDataChanged()
        return result
    }


    fun deleteMilling(millingId: Long): OpResult<Unit> {
        val db = dbHelper.writableDatabase
        db.beginTransaction()
        val result: OpResult<Unit> = try {
            deleteMillingInternal(db, millingId)
        } finally {
            db.endTransaction()
        }
        if (result is OpResult.Success) onDataChanged()
        return result
    }


    private fun deleteMillingInternal(db: SQLiteDatabase, millingId: Long): OpResult<Unit> {
        val linkedRows = ArrayList<LedgerEntry>(4)
        db.rawQuery(
            """
            SELECT $LEDGER_COLUMNS
            FROM ledger
            WHERE milling_id = ?
            """.trimIndent(),
            arrayOf(millingId.toString())
        ).use { c ->
            while (c.moveToNext()) {
                linkedRows.add(readLedgerCursor(c))
            }
        }

        val millingExists = db.rawQuery(
            "SELECT 1 FROM milling WHERE id = ?",
            arrayOf(millingId.toString())
        ).use { it.moveToFirst() }

        if (!millingExists && linkedRows.isEmpty()) {
            return OpResult.Error(tr(R.string.err_milling_missing, "Milling record no longer exists."))
        }

        val balances = queryBalances(db)
        var newPaddyKg = balances.paddyKg
        var newPaddyBags = balances.paddyBags
        var newRiceKg = balances.riceKg
        var newBrokenKg = balances.brokenKg
        var newHuskBags = balances.huskBags

        for (row in linkedRows) {
            when (row.commodity) {
                Commodity.PADDY -> {
                    newPaddyKg = Validation.roundKg(newPaddyKg - row.deltaKg)
                    newPaddyBags -= row.deltaBags
                }
                Commodity.RICE -> newRiceKg = Validation.roundKg(newRiceKg - row.deltaKg)
                Commodity.BROKEN -> newBrokenKg = Validation.roundKg(newBrokenKg - row.deltaKg)
                Commodity.HUSK -> newHuskBags -= row.deltaBags
            }
        }

        val ctx = localizedContext()
        val issues = ArrayList<String>()
        if (newPaddyKg < -Validation.EPSILON || newPaddyBags < 0L) {
            issues.add(ctx?.let { Commodity.PADDY.label(it) } ?: "Paddy")
        }
        if (newRiceKg < -Validation.EPSILON) {
            issues.add(ctx?.let { Commodity.RICE.label(it) } ?: "Rice")
        }
        if (newBrokenKg < -Validation.EPSILON) {
            issues.add(ctx?.let { Commodity.BROKEN.label(it) } ?: "Rice Dust")
        }
        if (newHuskBags < 0L) {
            issues.add(ctx?.let { Commodity.HUSK.label(it) } ?: "Husk")
        }

        if (issues.isNotEmpty()) {
            val joined = issues.joinToString(", ")
            return OpResult.Error(
                tr(
                    R.string.err_delete_milling_negative,
                    "Cannot delete this milling because $joined stock would become negative. Delete newer out entries first.",
                    joined
                )
            )
        }

        db.delete("ledger", "milling_id = ?", arrayOf(millingId.toString()))
        db.delete("milling", "id = ?", arrayOf(millingId.toString()))
        db.setTransactionSuccessful()
        return OpResult.Success(Unit)
    }

    private fun checkSingleDeleteNonNegative(
        balances: StockBalances,
        target: LedgerEntry
    ): String? {
        return when (target.commodity) {
            Commodity.PADDY -> {
                val newKg = Validation.roundKg(balances.paddyKg - target.deltaKg)
                val newBags = balances.paddyBags - target.deltaBags
                if (newKg < -Validation.EPSILON || newBags < 0L) {
                    tr(
                        R.string.err_delete_paddy_negative,
                        "Cannot delete entry: Paddy stock would become negative (${fmtW(newKg)}, ${Formatters.formatBags(newBags)} bags). Delete newer out/milling entries first.",
                        fmtW(newKg),
                        Formatters.formatBags(newBags)
                    )
                } else null
            }
            Commodity.RICE -> {
                val newKg = Validation.roundKg(balances.riceKg - target.deltaKg)
                if (newKg < -Validation.EPSILON) {
                    tr(
                        R.string.err_delete_rice_negative,
                        "Cannot delete entry: Rice stock would become negative (${fmtW(newKg)}). Delete newer Rice Out entries first.",
                        fmtW(newKg)
                    )
                } else null
            }
            Commodity.BROKEN -> {
                val newKg = Validation.roundKg(balances.brokenKg - target.deltaKg)
                if (newKg < -Validation.EPSILON) {
                    tr(
                        R.string.err_delete_broken_negative,
                        "Cannot delete entry: Rice Dust stock would become negative (${fmtW(newKg)}). Delete newer out entries first.",
                        fmtW(newKg)
                    )
                } else null
            }
            Commodity.HUSK -> {
                val newBags = balances.huskBags - target.deltaBags
                if (newBags < 0L) {
                    tr(
                        R.string.err_delete_husk_negative,
                        "Cannot delete entry: Husk stock would become negative (${Formatters.formatBags(newBags)} bags). Delete newer out entries first.",
                        Formatters.formatBags(newBags)
                    )
                } else null
            }
        }
    }

    fun getPeriodSummary(startDate: String, endDate: String): PeriodSummary {
        val db = dbHelper.readableDatabase
        var paddyInKg = 0.0
        var paddyInBags = 0L
        var riceInKg = 0.0
        var riceInBags = 0L
        var riceOutKg = 0.0
        var brokenProducedKg = 0.0
        var brokenOutKg = 0.0
        var huskOutBags = 0L

        db.rawQuery(
            """
            SELECT
                COALESCE(SUM(CASE WHEN kind = 'PADDY_IN' THEN delta_kg ELSE 0.0 END), 0.0),
                COALESCE(SUM(CASE WHEN kind = 'PADDY_IN' THEN delta_bags ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN kind = 'RICE_IN' THEN delta_kg ELSE 0.0 END), 0.0),
                COALESCE(SUM(CASE WHEN kind = 'RICE_IN' THEN delta_bags ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN kind = 'RICE_OUT' THEN -delta_kg ELSE 0.0 END), 0.0),
                COALESCE(SUM(CASE WHEN kind = 'MILLING_BROKEN_IN' THEN delta_kg ELSE 0.0 END), 0.0),
                COALESCE(SUM(CASE WHEN kind = 'BROKEN_OUT' THEN -delta_kg ELSE 0.0 END), 0.0),
                COALESCE(SUM(CASE WHEN kind = 'HUSK_OUT' THEN -delta_bags ELSE 0 END), 0)
            FROM ledger
            WHERE date >= ? AND date <= ?
            """.trimIndent(),
            arrayOf(startDate, endDate)
        ).use { c ->
            if (c.moveToFirst()) {
                paddyInKg = Validation.roundKg(c.getDouble(0))
                paddyInBags = c.getLong(1)
                riceInKg = Validation.roundKg(c.getDouble(2))
                riceInBags = c.getLong(3)
                riceOutKg = Validation.roundKg(c.getDouble(4))
                brokenProducedKg = Validation.roundKg(c.getDouble(5))
                brokenOutKg = Validation.roundKg(c.getDouble(6))
                huskOutBags = c.getLong(7)
            }
        }

        var millingCount = 0L
        var millingPaddyKg = 0.0
        var millingPaddyBags = 0L
        var millingRiceKg = 0.0
        var millingBrokenKg = 0.0
        var millingHuskBags = 0L
        var serviceCount = 0L

        db.rawQuery(
            """
            SELECT
                COUNT(*),
                COALESCE(SUM(paddy_kg), 0.0),
                COALESCE(SUM(paddy_bags), 0),
                COALESCE(SUM(rice_kg), 0.0),
                COALESCE(SUM(broken_kg), 0.0),
                COALESCE(SUM(husk_bags), 0),
                COALESCE(SUM(CASE WHEN service_done = 1 THEN 1 ELSE 0 END), 0)
            FROM milling
            WHERE date >= ? AND date <= ?
            """.trimIndent(),
            arrayOf(startDate, endDate)
        ).use { c ->
            if (c.moveToFirst()) {
                millingCount = c.getLong(0)
                millingPaddyKg = Validation.roundKg(c.getDouble(1))
                millingPaddyBags = c.getLong(2)
                millingRiceKg = Validation.roundKg(c.getDouble(3))
                millingBrokenKg = Validation.roundKg(c.getDouble(4))
                millingHuskBags = c.getLong(5)
                serviceCount = c.getLong(6)
            }
        }

        val balances = queryBalances(db)
        val milledSinceLast = queryMilledSinceLastServiceKg(db)

        return PeriodSummary(
            startDate = startDate,
            endDate = endDate,
            paddyInKg = paddyInKg,
            paddyInBags = paddyInBags,
            riceInKg = riceInKg,
            riceInBags = riceInBags,
            riceOutKg = riceOutKg,
            brokenProducedKg = brokenProducedKg,
            brokenOutKg = brokenOutKg,
            huskOutBags = huskOutBags,
            millingCount = millingCount,
            millingPaddyKg = millingPaddyKg,
            millingPaddyBags = millingPaddyBags,
            millingRiceKg = millingRiceKg,
            millingBrokenKg = millingBrokenKg,
            millingHuskBags = millingHuskBags,
            serviceCount = serviceCount,
            balances = balances,
            milledSinceLastServiceKg = milledSinceLast
        )
    }

    fun exportSnapshot(): BackupSnapshot {
        val db = dbHelper.readableDatabase
        db.beginTransaction()
        return try {
            val millings = ArrayList<MillingRecord>()
            db.rawQuery(
                "SELECT id, date, paddy_kg, paddy_bags, rice_kg, broken_kg, husk_bags, service_done FROM milling ORDER BY id ASC",
                null
            ).use { c ->
                while (c.moveToNext()) {
                    millings.add(readMillingCursor(c))
                }
            }

            val ledger = ArrayList<LedgerEntry>()
            db.rawQuery(
                "SELECT $LEDGER_COLUMNS FROM ledger ORDER BY id ASC",
                null
            ).use { c ->
                while (c.moveToNext()) {
                    ledger.add(readLedgerCursor(c))
                }
            }

            db.setTransactionSuccessful()
            BackupSnapshot(millings = millings, ledgerEntries = ledger)
        } finally {
            db.endTransaction()
        }
    }

    /**
     * Replaces all store records with a pre-validated backup snapshot in a single atomic transaction.
     */
    fun applyValidatedBackup(snapshot: BackupSnapshot): OpResult<Unit> {
        val result = replaceSnapshotInternal(snapshot)
        if (result is OpResult.Success) onDataChanged()
        return result
    }

    /**
     * Applies an incoming real-time Cloud Firestore snapshot without re-triggering an upload loop.
     * Returns true if local rows changed.
     */
    fun applyCloudSnapshot(snapshot: BackupSnapshot): Boolean {
        val current = exportSnapshot()
        if (current == snapshot) return false
        isApplyingCloudSnapshot = true
        return try {
            val res = replaceSnapshotInternal(snapshot)
            if (res is OpResult.Success) {
                onDataChanged()
                true
            } else {
                false
            }
        } finally {
            isApplyingCloudSnapshot = false
        }
    }

    private fun replaceSnapshotInternal(snapshot: BackupSnapshot): OpResult<Unit> {
        val db = dbHelper.writableDatabase
        db.beginTransaction()
        return try {
            db.delete("ledger", null, null)
            db.delete("milling", null, null)

            for (m in snapshot.millings) {
                val cv = ContentValues().apply {
                    put("id", m.id)
                    put("date", m.date)
                    put("paddy_kg", Validation.roundKg(m.paddyKg))
                    put("paddy_bags", m.paddyBags)
                    put("rice_kg", Validation.roundKg(m.riceKg))
                    put("broken_kg", Validation.roundKg(m.brokenKg))
                    put("husk_bags", m.huskBags)
                    put("service_done", if (m.serviceDone) 1 else 0)
                }
                db.insertOrThrow("milling", null, cv)
            }

            for (e in snapshot.ledgerEntries) {
                val cv = ContentValues().apply {
                    put("id", e.id)
                    put("date", e.date)
                    put("commodity", e.commodity.dbValue)
                    put("delta_kg", Validation.roundKg(e.deltaKg))
                    put("delta_bags", e.deltaBags)
                    put("kind", e.kind.dbValue)
                    putNullableString(this, "variety", e.variety)
                    putNullableString(this, "harvest_date", e.harvestDate)
                    putNullableString(this, "destination", e.destination)
                    putNullableString(this, "note", e.note)
                    if (e.millingId != null) put("milling_id", e.millingId) else putNull("milling_id")
                    putNullableString(this, "donor_name", e.donorName)
                    putNullableString(this, "donor_phone", e.donorPhone)
                    putNullableString(this, "donor_address", e.donorAddress)
                }
                db.insertOrThrow("ledger", null, cv)
            }

            db.setTransactionSuccessful()
            OpResult.Success(Unit)
        } catch (ex: Exception) {
            OpResult.Error(tr(R.string.err_restore_db, "Restore failed: database write error."))
        } finally {
            db.endTransaction()
        }
    }


    /**
     * Erases all ledger entries and milling records in one atomic transaction.
     */
    fun clearAllData(): OpResult<Unit> {
        val db = dbHelper.writableDatabase
        db.beginTransaction()
        val result: OpResult<Unit> = try {
            db.delete("ledger", null, null)
            db.delete("milling", null, null)
            try {
                db.delete("sqlite_sequence", "name IN (?, ?)", arrayOf("ledger", "milling"))
            } catch (_: Exception) {
                // sqlite_sequence exists only after the first autoincrement insert.
            }
            db.setTransactionSuccessful()
            OpResult.Success(Unit)
        } catch (_: Exception) {
            OpResult.Error(tr(R.string.err_reset_db, "Reset failed: database error."))
        } finally {
            db.endTransaction()
        }
        if (result is OpResult.Success) onDataChanged()
        return result
    }

    private fun queryBalances(db: SQLiteDatabase): StockBalances {
        var paddyKg = 0.0
        var paddyBags = 0L
        var riceKg = 0.0
        var brokenKg = 0.0
        var huskBags = 0L

        db.rawQuery(
            "SELECT commodity, COALESCE(SUM(delta_kg), 0.0), COALESCE(SUM(delta_bags), 0) FROM ledger GROUP BY commodity",
            null
        ).use { c ->
            while (c.moveToNext()) {
                when (Commodity.fromDb(c.getString(0))) {
                    Commodity.PADDY -> {
                        paddyKg = Validation.roundKg(c.getDouble(1))
                        paddyBags = c.getLong(2)
                    }
                    Commodity.RICE -> riceKg = Validation.roundKg(c.getDouble(1))
                    Commodity.BROKEN -> brokenKg = Validation.roundKg(c.getDouble(1))
                    Commodity.HUSK -> huskBags = c.getLong(2)
                    null -> Unit
                }
            }
        }
        return StockBalances(
            paddyKg = paddyKg,
            paddyBags = paddyBags,
            riceKg = riceKg,
            brokenKg = brokenKg,
            huskBags = huskBags
        )
    }

    private fun queryMilledSinceLastServiceKg(db: SQLiteDatabase): Double {
        return db.rawQuery(
            """
            SELECT COALESCE(SUM(paddy_kg), 0.0)
            FROM milling
            WHERE (SELECT COUNT(*) FROM milling WHERE service_done = 1) = 0
               OR date > (SELECT date FROM milling WHERE service_done = 1 ORDER BY date DESC, id DESC LIMIT 1)
               OR (
                   date = (SELECT date FROM milling WHERE service_done = 1 ORDER BY date DESC, id DESC LIMIT 1)
                   AND id > (SELECT id FROM milling WHERE service_done = 1 ORDER BY date DESC, id DESC LIMIT 1)
               )
            """.trimIndent(),
            null
        ).use { c ->
            if (c.moveToFirst()) Validation.roundKg(c.getDouble(0)) else 0.0
        }
    }

    private fun insertLedgerRow(
        db: SQLiteDatabase,
        date: String,
        commodity: Commodity,
        deltaKg: Double,
        deltaBags: Long,
        kind: LedgerKind,
        variety: String?,
        harvestDate: String?,
        destination: String?,
        note: String?,
        millingId: Long?,
        donorName: String? = null,
        donorPhone: String? = null,
        donorAddress: String? = null
    ): Long {
        val cv = ContentValues().apply {
            put("date", date)
            put("commodity", commodity.dbValue)
            put("delta_kg", deltaKg)
            put("delta_bags", deltaBags)
            put("kind", kind.dbValue)
            putNullableString(this, "variety", variety)
            putNullableString(this, "harvest_date", harvestDate)
            putNullableString(this, "destination", destination)
            putNullableString(this, "note", note)
            if (millingId != null) put("milling_id", millingId) else putNull("milling_id")
            putNullableString(this, "donor_name", donorName)
            putNullableString(this, "donor_phone", donorPhone)
            putNullableString(this, "donor_address", donorAddress)
        }
        return db.insertOrThrow("ledger", null, cv)
    }

    private fun putNullableString(cv: ContentValues, key: String, value: String?) {
        if (value == null) cv.putNull(key) else cv.put(key, value)
    }

    private fun readLedgerCursor(c: Cursor): LedgerEntry {
        return LedgerEntry(
            id = c.getLong(0),
            date = c.getString(1),
            commodity = Commodity.fromDb(c.getString(2)) ?: Commodity.PADDY,
            deltaKg = Validation.roundKg(c.getDouble(3)),
            deltaBags = c.getLong(4),
            kind = LedgerKind.fromDb(c.getString(5)) ?: LedgerKind.CORRECTION,
            variety = if (c.isNull(6)) null else c.getString(6),
            harvestDate = if (c.isNull(7)) null else c.getString(7),
            destination = if (c.isNull(8)) null else c.getString(8),
            note = if (c.isNull(9)) null else c.getString(9),
            millingId = if (c.isNull(10)) null else c.getLong(10),
            donorName = if (c.isNull(11)) null else c.getString(11),
            donorPhone = if (c.isNull(12)) null else c.getString(12),
            donorAddress = if (c.isNull(13)) null else c.getString(13)
        )
    }

    private fun readMillingCursor(c: Cursor): MillingRecord {
        return MillingRecord(
            id = c.getLong(0),
            date = c.getString(1),
            paddyKg = Validation.roundKg(c.getDouble(2)),
            paddyBags = c.getLong(3),
            riceKg = Validation.roundKg(c.getDouble(4)),
            brokenKg = Validation.roundKg(c.getDouble(5)),
            huskBags = c.getLong(6),
            serviceDone = c.getInt(7) != 0
        )
    }

    companion object {
        const val MACHINE_SERVICE_INTERVAL_KG = 15_000.0
        private const val LEDGER_COLUMNS =
            "id, date, commodity, delta_kg, delta_bags, kind, variety, harvest_date, destination, note, milling_id, donor_name, donor_phone, donor_address"
    }
}
