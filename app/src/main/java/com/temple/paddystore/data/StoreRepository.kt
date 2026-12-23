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
import com.temple.paddystore.model.NoticePriority
import com.temple.paddystore.model.AramayaNeedStatus
import com.temple.paddystore.model.AramayaRiceMeterState
import com.temple.paddystore.model.AramayaRiceNeed
import com.temple.paddystore.model.KwhDisplayReading
import com.temple.paddystore.model.MeterReading
import com.temple.paddystore.model.NoticeStatus
import com.temple.paddystore.model.OpResult
import com.temple.paddystore.model.PeriodSummary
import com.temple.paddystore.model.StockBalances
import com.temple.paddystore.model.StoreNotice
import com.temple.paddystore.model.WeightUnit
import com.temple.paddystore.util.Formatters
import com.temple.paddystore.util.LocaleHelper
import com.temple.paddystore.util.Validation
import kotlin.math.abs

/**
 * Snapshot of all SQLite tables used for deterministic backup export and transactional restore.
 */
data class BackupSnapshot(
    val millings: List<MillingRecord>,
    val ledgerEntries: List<LedgerEntry>,
    val notices: List<StoreNotice> = emptyList(),
    val includesNotices: Boolean = false,
    val meterReadings: List<MeterReading> = emptyList(),
    val includesMeterReadings: Boolean = false,
    val aramayaNeeds: List<AramayaRiceNeed> = emptyList(),
    val includesAramayaNeeds: Boolean = false
)

data class DailyUpdateItem(
    val commodity: Commodity,
    val isAdd: Boolean,
    val weightKg: Double? = null,
    val bags: Long? = null,
    val variety: String? = null,
    val destination: String? = null,
    val note: String? = null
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
        val set = LinkedHashSet<String>()
        db.rawQuery(
            "SELECT DISTINCT variety FROM ledger WHERE variety IS NOT NULL AND TRIM(variety) != '' ORDER BY variety COLLATE NOCASE",
            null
        ).use { c ->
            while (c.moveToNext()) set.add(c.getString(0).trim())
        }
        db.rawQuery(
            "SELECT DISTINCT variety FROM milling WHERE variety IS NOT NULL AND TRIM(variety) != '' ORDER BY variety COLLATE NOCASE",
            null
        ).use { c ->
            while (c.moveToNext()) set.add(c.getString(0).trim())
        }
        return set.sortedBy { it.lowercase() }
    }

    fun getVarietyOptions(commodity: Commodity): List<String> {
        val db = dbHelper.readableDatabase
        val hiddenLower = loadHiddenVarieties(commodity).map { it.trim().lowercase() }.toSet()
        val byLower = LinkedHashMap<String, String>()
        fun putIfVisible(raw: String?) {
            val clean = raw?.trim().orEmpty()
            if (clean.isEmpty()) return
            val k = clean.lowercase()
            if (k !in hiddenLower && !byLower.containsKey(k)) {
                byLower[k] = clean
            }
        }
        db.rawQuery(
            "SELECT DISTINCT variety FROM ledger WHERE commodity = ? AND variety IS NOT NULL AND TRIM(variety) != '' ORDER BY variety COLLATE NOCASE",
            arrayOf(commodity.dbValue)
        ).use { c ->
            while (c.moveToNext()) putIfVisible(c.getString(0))
        }
        if (commodity == Commodity.PADDY) {
            db.rawQuery(
                "SELECT DISTINCT variety FROM milling WHERE variety IS NOT NULL AND TRIM(variety) != '' ORDER BY variety COLLATE NOCASE",
                null
            ).use { c ->
                while (c.moveToNext()) putIfVisible(c.getString(0))
            }
        }
        for (saved in loadCustomVarieties(commodity)) {
            putIfVisible(saved)
        }
        return byLower.values.sortedBy { it.lowercase() }
    }

    fun addCustomVariety(commodity: Commodity, name: String) {
        val clean = name.trim()
        if (clean.isEmpty()) return
        val prefs = appContext?.getSharedPreferences(VARIETY_PREFS, Context.MODE_PRIVATE) ?: return
        val key = varietyPrefKey(commodity)
        val hiddenKey = hiddenVarietyPrefKey(commodity)
        val existing = HashSet(prefs.getStringSet(key, emptySet()).orEmpty())
        existing.removeAll { it.equals(clean, ignoreCase = true) }
        existing.add(clean)
        val hidden = HashSet(prefs.getStringSet(hiddenKey, emptySet()).orEmpty())
        hidden.removeAll { it.equals(clean, ignoreCase = true) }
        prefs.edit()
            .putStringSet(key, existing)
            .putStringSet(hiddenKey, hidden)
            .apply()
    }

    fun removeVarietyOption(commodity: Commodity, name: String) {
        val clean = name.trim()
        if (clean.isEmpty()) return
        val prefs = appContext?.getSharedPreferences(VARIETY_PREFS, Context.MODE_PRIVATE) ?: return
        val key = varietyPrefKey(commodity)
        val hiddenKey = hiddenVarietyPrefKey(commodity)
        val existing = HashSet(prefs.getStringSet(key, emptySet()).orEmpty())
        existing.removeAll { it.equals(clean, ignoreCase = true) }
        val hidden = HashSet(prefs.getStringSet(hiddenKey, emptySet()).orEmpty())
        hidden.add(clean)
        prefs.edit()
            .putStringSet(key, existing)
            .putStringSet(hiddenKey, hidden)
            .apply()
    }

    fun renameVarietyOption(commodity: Commodity, oldName: String, newName: String) {
        val cleanOld = oldName.trim()
        val cleanNew = newName.trim()
        if (cleanOld.isEmpty() || cleanNew.isEmpty()) return
        if (!cleanOld.equals(cleanNew, ignoreCase = true)) {
            removeVarietyOption(commodity, cleanOld)
        }
        addCustomVariety(commodity, cleanNew)
    }

    private fun loadCustomVarieties(commodity: Commodity): Set<String> {
        val prefs = appContext?.getSharedPreferences(VARIETY_PREFS, Context.MODE_PRIVATE) ?: return emptySet()
        return prefs.getStringSet(varietyPrefKey(commodity), emptySet()).orEmpty()
    }

    private fun loadHiddenVarieties(commodity: Commodity): Set<String> {
        val prefs = appContext?.getSharedPreferences(VARIETY_PREFS, Context.MODE_PRIVATE) ?: return emptySet()
        return prefs.getStringSet(hiddenVarietyPrefKey(commodity), emptySet()).orEmpty()
    }

    private fun varietyPrefKey(commodity: Commodity): String = "varieties_${commodity.dbValue}"
    private fun hiddenVarietyPrefKey(commodity: Commodity): String = "hidden_varieties_${commodity.dbValue}"

    fun getRiceDestinationOptions(): List<String> {
        val prefs = appContext?.getSharedPreferences(VARIETY_PREFS, Context.MODE_PRIVATE)
            ?: return listOf("Aramaya", "Kitchen")
        if (!prefs.contains(RICE_DEST_CUSTOMIZED_KEY)) {
            return listOf("Aramaya", "Kitchen")
        }
        val raw = prefs.getString(RICE_DEST_LIST_KEY, "").orEmpty()
        return if (raw.isBlank()) {
            emptyList()
        } else {
            raw.split('\n').map { it.trim() }.filter { it.isNotEmpty() }
        }
    }

    private fun saveRiceDestinationOptions(list: List<String>) {
        val prefs = appContext?.getSharedPreferences(VARIETY_PREFS, Context.MODE_PRIVATE) ?: return
        val dedup = LinkedHashMap<String, String>()
        for (item in list) {
            val clean = item.trim()
            if (clean.isEmpty()) continue
            val k = clean.lowercase()
            if (!dedup.containsKey(k)) dedup[k] = clean
        }
        prefs.edit()
            .putBoolean(RICE_DEST_CUSTOMIZED_KEY, true)
            .putString(RICE_DEST_LIST_KEY, dedup.values.joinToString("\n"))
            .apply()
    }

    fun addRiceDestination(name: String) {
        val clean = name.trim()
        if (clean.isEmpty()) return
        val next = ArrayList(getRiceDestinationOptions())
        if (next.none { it.equals(clean, ignoreCase = true) }) {
            next.add(clean)
        }
        saveRiceDestinationOptions(next)
    }

    fun removeRiceDestination(name: String) {
        val clean = name.trim()
        if (clean.isEmpty()) return
        val next = getRiceDestinationOptions().filterNot { it.equals(clean, ignoreCase = true) }
        saveRiceDestinationOptions(next)
    }

    fun renameRiceDestination(oldName: String, newName: String) {
        val cleanOld = oldName.trim()
        val cleanNew = newName.trim()
        if (cleanOld.isEmpty() || cleanNew.isEmpty()) return
        val next = getRiceDestinationOptions().map {
            if (it.equals(cleanOld, ignoreCase = true)) cleanNew else it
        }
        saveRiceDestinationOptions(next)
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
        date: String?,
        harvestDate: String?,
        variety: String?,
        weightKg: Double?,
        bags: Long?,
        donorName: String? = null,
        donorPhone: String? = null,
        donorAddress: String? = null,
        note: String? = null
    ): OpResult<Long> {
        val cleanDate = date?.trim()?.ifEmpty { null }
        val cleanHarvest = harvestDate?.trim()?.ifEmpty { null }
        val cleanVariety = variety?.let { Validation.parseOptionalText(it, 120) }
        val cleanKg = weightKg?.let { Validation.roundKg(it) }
        val cleanDonorName = donorName?.let { Validation.parseOptionalText(it, 120) }
        val cleanDonorPhone = donorPhone?.let { Validation.parseOptionalText(it, 40) }
        val cleanDonorAddress = donorAddress?.let { Validation.parseOptionalText(it, 200) }
        val cleanNote = note?.let { Validation.parseOptionalText(it) }
        if (cleanVariety != null) addCustomVariety(Commodity.PADDY, cleanVariety)

        val db = dbHelper.writableDatabase
        db.beginTransaction()
        return try {
            val id = insertLedgerRow(
                db = db,
                date = cleanDate,
                commodity = Commodity.PADDY,
                deltaKg = cleanKg,
                deltaBags = bags,
                kind = LedgerKind.PADDY_IN,
                variety = cleanVariety,
                harvestDate = cleanHarvest,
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
        date: String?,
        weightKg: Double?,
        optionalBags: Long?,
        note: String?,
        variety: String? = null
    ): OpResult<Long> {
        val cleanDate = date?.trim()?.ifEmpty { null }
        val cleanKg = weightKg?.let { Validation.roundKg(it) }
        val cleanVariety = variety?.let { Validation.parseOptionalText(it, 120) }
        val cleanNote = note?.let { Validation.parseOptionalText(it) }
        if (cleanVariety != null) addCustomVariety(Commodity.RICE, cleanVariety)

        val db = dbHelper.writableDatabase
        db.beginTransaction()
        return try {
            val id = insertLedgerRow(
                db = db,
                date = cleanDate,
                commodity = Commodity.RICE,
                deltaKg = cleanKg,
                deltaBags = optionalBags,
                kind = LedgerKind.RICE_IN,
                variety = cleanVariety,
                harvestDate = null,
                destination = null,
                note = cleanNote,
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
        date: String?,
        destination: String?,
        weightKg: Double?,
        variety: String? = null
    ): OpResult<Long> {
        val cleanDate = date?.trim()?.ifEmpty { null }
        val cleanDest = destination?.let { Validation.parseOptionalText(it, 120) }
        val cleanVariety = variety?.let { Validation.parseOptionalText(it, 120) }
        val cleanKg = weightKg?.let { Validation.roundKg(it) }
        if (cleanVariety != null) addCustomVariety(Commodity.RICE, cleanVariety)

        val db = dbHelper.writableDatabase
        db.beginTransaction()
        val result: OpResult<Long> = try {
            val balances = queryBalances(db)
            if (cleanKg != null && cleanKg - balances.riceKg > Validation.EPSILON) {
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
                    date = cleanDate,
                    commodity = Commodity.RICE,
                    deltaKg = cleanKg?.let { -it },
                    deltaBags = null,
                    kind = LedgerKind.RICE_OUT,
                    variety = cleanVariety,
                    harvestDate = null,
                    destination = cleanDest,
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
        date: String?,
        destination: String?,
        weightKg: Double?
    ): OpResult<Long> {
        val cleanDate = date?.trim()?.ifEmpty { null }
        val cleanDest = destination?.let { Validation.parseOptionalText(it, 120) }
        val cleanKg = weightKg?.let { Validation.roundKg(it) }

        val db = dbHelper.writableDatabase
        db.beginTransaction()
        val result: OpResult<Long> = try {
            val balances = queryBalances(db)
            if (cleanKg != null && cleanKg - balances.brokenKg > Validation.EPSILON) {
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
                    date = cleanDate,
                    commodity = Commodity.BROKEN,
                    deltaKg = cleanKg?.let { -it },
                    deltaBags = null,
                    kind = LedgerKind.BROKEN_OUT,
                    variety = null,
                    harvestDate = null,
                    destination = cleanDest,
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
        date: String?,
        destination: String?,
        bags: Long?
    ): OpResult<Long> {
        val cleanDate = date?.trim()?.ifEmpty { null }
        val cleanDest = destination?.let { Validation.parseOptionalText(it, 120) }

        val db = dbHelper.writableDatabase
        db.beginTransaction()
        val result: OpResult<Long> = try {
            val balances = queryBalances(db)
            if (bags != null && bags > balances.huskBags) {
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
                    date = cleanDate,
                    commodity = Commodity.HUSK,
                    deltaKg = null,
                    deltaBags = bags?.let { -it },
                    kind = LedgerKind.HUSK_OUT,
                    variety = null,
                    harvestDate = null,
                    destination = cleanDest,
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
        countedKg: Double?,
        countedBags: Long?,
        date: String?,
        note: String?
    ): OpResult<Long> {
        val cleanDate = date?.trim()?.ifEmpty { null }
        val cleanCountedKg = countedKg?.let { Validation.roundKg(it) }
        val db = dbHelper.writableDatabase
        db.beginTransaction()
        val result: OpResult<Long> = try {
            val balances = queryBalances(db)
            val deltaKg: Double?
            val deltaBags: Long?
            when (commodity) {
                Commodity.PADDY -> {
                    deltaKg = cleanCountedKg?.let { Validation.roundKg(it - balances.paddyKg) }
                    deltaBags = countedBags?.let { it - balances.paddyBags }
                }
                Commodity.RICE -> {
                    deltaKg = cleanCountedKg?.let { Validation.roundKg(it - balances.riceKg) }
                    deltaBags = null
                }
                Commodity.BROKEN -> {
                    deltaKg = cleanCountedKg?.let { Validation.roundKg(it - balances.brokenKg) }
                    deltaBags = null
                }
                Commodity.HUSK -> {
                    deltaKg = null
                    deltaBags = countedBags?.let { it - balances.huskBags }
                }
            }
            val noChange = (deltaKg == null || abs(deltaKg) < Validation.EPSILON) &&
                (deltaBags == null || deltaBags == 0L)
            if (noChange && (deltaKg != null || deltaBags != null)) {
                OpResult.Error(tr(R.string.err_correction_matches, "Counted stock already matches current stock."))
            } else {
                val notCounted = tr(R.string.label_not_counted, "not counted")
                val defaultNote = when (commodity) {
                    Commodity.PADDY -> tr(
                        R.string.note_stock_count_paddy,
                        "Stock count: ${cleanCountedKg?.let { fmtW(it) } ?: notCounted}, ${countedBags?.let { Formatters.formatBags(it) } ?: notCounted} bags",
                        cleanCountedKg?.let { fmtW(it) } ?: notCounted,
                        countedBags?.let { Formatters.formatBags(it) } ?: notCounted
                    )
                    Commodity.RICE, Commodity.BROKEN -> tr(
                        R.string.note_stock_count_kg,
                        "Stock count: ${cleanCountedKg?.let { fmtW(it) } ?: notCounted}",
                        cleanCountedKg?.let { fmtW(it) } ?: notCounted
                    )
                    Commodity.HUSK -> tr(
                        R.string.note_stock_count_bags,
                        "Stock count: ${countedBags?.let { Formatters.formatBags(it) } ?: notCounted} bags",
                        countedBags?.let { Formatters.formatBags(it) } ?: notCounted
                    )
                }
                val finalNote = if (note.isNullOrBlank()) defaultNote else "$defaultNote - $note"
                val id = insertLedgerRow(
                    db = db,
                    date = cleanDate,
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
     * Saves one milling session plus its 4 linked ledger rows in ONE atomic transaction.
     * Outcome fields, bag counts, variety, dates, and kWh meter readings may all be left null
     * and filled in later via [updateMilling].
     */
    fun addMilling(
        date: String?,
        paddyKg: Double?,
        paddyBags: Long?,
        riceKg: Double?,
        brokenKg: Double?,
        huskBags: Long?,
        serviceDone: Boolean,
        endDate: String? = date,
        variety: String? = null,
        meterStart: Double? = null,
        meterEnd: Double? = null
    ): OpResult<Long> {
        val cleanStart = date?.trim()?.ifEmpty { null }
        val cleanEnd = endDate?.trim()?.ifEmpty { null }
        val cleanVariety = variety?.let { Validation.parseOptionalText(it, 120) }
        val cleanPaddyKg = paddyKg?.let { Validation.roundKg(it) }
        val cleanRiceKg = riceKg?.let { Validation.roundKg(it) }
        val cleanBrokenKg = brokenKg?.let { Validation.roundKg(it) }
        val cleanMeterStart = meterStart?.let { Validation.roundKg(it) }
        val cleanMeterEnd = meterEnd?.let { Validation.roundKg(it) }
        if (cleanVariety != null) addCustomVariety(Commodity.PADDY, cleanVariety)

        val db = dbHelper.writableDatabase
        db.beginTransaction()
        val result: OpResult<Long> = try {
            val balances = queryBalances(db)
            val errors = ArrayList<String>(2)
            if (cleanPaddyKg != null && cleanPaddyKg - balances.paddyKg > Validation.EPSILON) {
                errors.add(
                    tr(
                        R.string.err_milling_kg_exceeds,
                        "paddy weight exceeds stock (${fmtW(balances.paddyKg)} available)",
                        fmtW(balances.paddyKg)
                    )
                )
            }
            if (paddyBags != null && paddyBags > balances.paddyBags) {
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
                    putNullableString(this, "date", cleanStart)
                    putNullableString(this, "end_date", cleanEnd)
                    putNullableString(this, "variety", cleanVariety)
                    putNullableDouble(this, "paddy_kg", cleanPaddyKg)
                    putNullableLong(this, "paddy_bags", paddyBags)
                    putNullableDouble(this, "rice_kg", cleanRiceKg)
                    putNullableDouble(this, "broken_kg", cleanBrokenKg)
                    putNullableLong(this, "husk_bags", huskBags)
                    putNullableDouble(this, "meter_start", cleanMeterStart)
                    putNullableDouble(this, "meter_end", cleanMeterEnd)
                    put("service_done", if (serviceDone) 1 else 0)
                }
                val millingId = db.insertOrThrow("milling", null, millingCv)
                insertMillingLedgerRows(
                    db = db,
                    millingId = millingId,
                    date = cleanStart,
                    variety = cleanVariety,
                    paddyKg = cleanPaddyKg,
                    paddyBags = paddyBags,
                    riceKg = cleanRiceKg,
                    brokenKg = cleanBrokenKg,
                    huskBags = huskBags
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

    /**
     * Updates an existing milling session and refreshes its 4 linked ledger rows atomically
     * so partial outcomes (rice, rice dust, husk, kWh meter readings, etc.) can be added or
     * corrected later and stock balances recalculate immediately.
     */
    fun updateMilling(
        millingId: Long,
        date: String?,
        endDate: String?,
        variety: String?,
        paddyKg: Double?,
        paddyBags: Long?,
        riceKg: Double?,
        brokenKg: Double?,
        huskBags: Long?,
        meterStart: Double?,
        meterEnd: Double?,
        serviceDone: Boolean
    ): OpResult<Unit> {
        val cleanStart = date?.trim()?.ifEmpty { null }
        val cleanEnd = endDate?.trim()?.ifEmpty { null }
        val cleanVariety = variety?.let { Validation.parseOptionalText(it, 120) }
        val cleanPaddyKg = paddyKg?.let { Validation.roundKg(it) }
        val cleanRiceKg = riceKg?.let { Validation.roundKg(it) }
        val cleanBrokenKg = brokenKg?.let { Validation.roundKg(it) }
        val cleanMeterStart = meterStart?.let { Validation.roundKg(it) }
        val cleanMeterEnd = meterEnd?.let { Validation.roundKg(it) }
        if (cleanVariety != null) addCustomVariety(Commodity.PADDY, cleanVariety)

        val db = dbHelper.writableDatabase
        db.beginTransaction()
        val result: OpResult<Unit> = try {
            val existing = db.rawQuery(
                "SELECT $MILLING_COLUMNS FROM milling WHERE id = ?",
                arrayOf(millingId.toString())
            ).use { c -> if (c.moveToFirst()) readMillingCursor(c) else null }

            if (existing == null) {
                OpResult.Error(tr(R.string.err_milling_missing, "Milling record no longer exists."))
            } else {
                val balances = queryBalances(db)
                val basePaddyKg = Validation.roundKg(balances.paddyKg + (existing.paddyKg ?: 0.0))
                val basePaddyBags = balances.paddyBags + (existing.paddyBags ?: 0L)
                val baseRiceKg = Validation.roundKg(balances.riceKg - (existing.riceKg ?: 0.0))
                val baseBrokenKg = Validation.roundKg(balances.brokenKg - (existing.brokenKg ?: 0.0))
                val baseHuskBags = balances.huskBags - (existing.huskBags ?: 0L)

                val newPaddyKg = Validation.roundKg(basePaddyKg - (cleanPaddyKg ?: 0.0))
                val newPaddyBags = basePaddyBags - (paddyBags ?: 0L)
                val newRiceKg = Validation.roundKg(baseRiceKg + (cleanRiceKg ?: 0.0))
                val newBrokenKg = Validation.roundKg(baseBrokenKg + (cleanBrokenKg ?: 0.0))
                val newHuskBags = baseHuskBags + (huskBags ?: 0L)

                val ctx = localizedContext()
                val issues = ArrayList<String>()
                if (cleanPaddyKg != null && newPaddyKg < -Validation.EPSILON) {
                    issues.add(ctx?.let { Commodity.PADDY.label(it) } ?: "Paddy")
                }
                if (paddyBags != null && newPaddyBags < 0L) {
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
                    val joined = issues.distinct().joinToString(", ")
                    OpResult.Error(
                        tr(
                            R.string.err_update_milling_negative,
                            "Cannot update milling: $joined stock would become negative.",
                            joined
                        )
                    )
                } else {
                    val cv = ContentValues().apply {
                        putNullableString(this, "date", cleanStart)
                        putNullableString(this, "end_date", cleanEnd)
                        putNullableString(this, "variety", cleanVariety)
                        putNullableDouble(this, "paddy_kg", cleanPaddyKg)
                        putNullableLong(this, "paddy_bags", paddyBags)
                        putNullableDouble(this, "rice_kg", cleanRiceKg)
                        putNullableDouble(this, "broken_kg", cleanBrokenKg)
                        putNullableLong(this, "husk_bags", huskBags)
                        putNullableDouble(this, "meter_start", cleanMeterStart)
                        putNullableDouble(this, "meter_end", cleanMeterEnd)
                        put("service_done", if (serviceDone) 1 else 0)
                    }
                    db.update("milling", cv, "id = ?", arrayOf(millingId.toString()))
                    db.delete("ledger", "milling_id = ?", arrayOf(millingId.toString()))
                    insertMillingLedgerRows(
                        db = db,
                        millingId = millingId,
                        date = cleanStart,
                        variety = cleanVariety,
                        paddyKg = cleanPaddyKg,
                        paddyBags = paddyBags,
                        riceKg = cleanRiceKg,
                        brokenKg = cleanBrokenKg,
                        huskBags = huskBags
                    )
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

    private fun insertMillingLedgerRows(
        db: SQLiteDatabase,
        millingId: Long,
        date: String?,
        variety: String?,
        paddyKg: Double?,
        paddyBags: Long?,
        riceKg: Double?,
        brokenKg: Double?,
        huskBags: Long?
    ) {
        insertLedgerRow(
            db = db,
            date = date,
            commodity = Commodity.PADDY,
            deltaKg = paddyKg?.let { -it },
            deltaBags = paddyBags?.let { -it },
            kind = LedgerKind.MILLING_PADDY_OUT,
            variety = variety,
            harvestDate = null,
            destination = null,
            note = null,
            millingId = millingId
        )
        insertLedgerRow(
            db = db,
            date = date,
            commodity = Commodity.RICE,
            deltaKg = riceKg,
            deltaBags = null,
            kind = LedgerKind.MILLING_RICE_IN,
            variety = variety,
            harvestDate = null,
            destination = null,
            note = null,
            millingId = millingId
        )
        insertLedgerRow(
            db = db,
            date = date,
            commodity = Commodity.BROKEN,
            deltaKg = brokenKg,
            deltaBags = null,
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
            deltaKg = null,
            deltaBags = huskBags,
            kind = LedgerKind.MILLING_HUSK_IN,
            variety = null,
            harvestDate = null,
            destination = null,
            note = null,
            millingId = millingId
        )
    }

    fun getRecentByCommodity(commodity: Commodity, limit: Int = 50): List<LedgerEntry> {
        val db = dbHelper.readableDatabase
        val entries = ArrayList<LedgerEntry>()
        db.rawQuery(
            """
            SELECT $LEDGER_COLUMNS
            FROM ledger
            WHERE commodity = ?
            ORDER BY COALESCE(date, '') DESC, id DESC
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
            SELECT $MILLING_COLUMNS
            FROM milling
            ORDER BY COALESCE(date, '') DESC, id DESC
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

    /**
     * Milling sessions that have valid positive kWh meter usage (meter_end > meter_start),
     * ordered oldest -> newest so each new reading appends on the right in a fresh color.
     */
    fun getMillingMeterReadings(): List<MillingRecord> {
        val db = dbHelper.readableDatabase
        val list = ArrayList<MillingRecord>()
        db.rawQuery(
            """
            SELECT $MILLING_COLUMNS
            FROM milling
            WHERE meter_start IS NOT NULL
              AND meter_end IS NOT NULL
              AND meter_end > meter_start
            ORDER BY COALESCE(date, '') ASC, id ASC
            """.trimIndent(),
            null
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
            "SELECT $MILLING_COLUMNS FROM milling WHERE id = ?",
            arrayOf(millingId.toString())
        ).use { c ->
            if (c.moveToFirst()) readMillingCursor(c) else null
        } ?: return null

        val mDate = milling.date ?: ""
        var prevServiceDate: String? = null
        var prevServiceId: Long = -1L
        db.rawQuery(
            """
            SELECT COALESCE(date, ''), id
            FROM milling
            WHERE service_done = 1
              AND (COALESCE(date, '') < ? OR (COALESCE(date, '') = ? AND id < ?))
            ORDER BY COALESCE(date, '') DESC, id DESC
            LIMIT 1
            """.trimIndent(),
            arrayOf(mDate, mDate, milling.id.toString())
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
                WHERE COALESCE(date, '') < ? OR (COALESCE(date, '') = ? AND id <= ?)
                """.trimIndent(),
                arrayOf(mDate, mDate, milling.id.toString())
            ).use { c ->
                if (c.moveToFirst()) Validation.roundKg(c.getDouble(0)) else 0.0
            }
        } else {
            db.rawQuery(
                """
                SELECT COALESCE(SUM(paddy_kg), 0.0)
                FROM milling
                WHERE (COALESCE(date, '') > ? OR (COALESCE(date, '') = ? AND id > ?))
                  AND (COALESCE(date, '') < ? OR (COALESCE(date, '') = ? AND id <= ?))
                """.trimIndent(),
                arrayOf(
                    prevServiceDate!!,
                    prevServiceDate!!,
                    prevServiceId.toString(),
                    mDate,
                    mDate,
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
                   COALESCE(date, '') AS sort_date,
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
                   NULL AS m_end_date,
                   NULL AS m_variety,
                   NULL AS m_paddy_kg,
                   NULL AS m_paddy_bags,
                   NULL AS m_rice_kg,
                   NULL AS m_broken_kg,
                   NULL AS m_husk_bags,
                   NULL AS m_meter_start,
                   NULL AS m_meter_end,
                   0 AS m_service
            FROM ledger
            WHERE milling_id IS NULL
            UNION ALL
            SELECT 'MILLING' AS entry_type,
                   m.id AS item_id,
                   COALESCE((SELECT MAX(l.id) FROM ledger l WHERE l.milling_id = m.id), m.id) AS sort_seq,
                   COALESCE(m.date, '') AS sort_date,
                   m.date,
                   'PADDY' AS commodity,
                   NULL AS delta_kg,
                   NULL AS delta_bags,
                   'MILLING' AS kind,
                   m.variety AS variety,
                   NULL AS harvest_date,
                   NULL AS destination,
                   NULL AS note,
                   m.id AS milling_id,
                   NULL AS donor_name,
                   NULL AS donor_phone,
                   NULL AS donor_address,
                   m.end_date AS m_end_date,
                   m.variety AS m_variety,
                   m.paddy_kg AS m_paddy_kg,
                   m.paddy_bags AS m_paddy_bags,
                   m.rice_kg AS m_rice_kg,
                   m.broken_kg AS m_broken_kg,
                   m.husk_bags AS m_husk_bags,
                   m.meter_start AS m_meter_start,
                   m.meter_end AS m_meter_end,
                   m.service_done AS m_service
            FROM milling m
            ORDER BY sort_date DESC, sort_seq DESC
            LIMIT ? OFFSET ?
            """.trimIndent(),
            arrayOf(limit.toString(), offset.toString())
        ).use { c ->
            while (c.moveToNext()) {
                val type = c.getString(0)
                if (type == "MILLING") {
                    val milling = MillingRecord(
                        id = c.getLong(1),
                        date = if (c.isNull(4)) null else c.getString(4),
                        endDate = if (c.isNull(17)) null else c.getString(17),
                        variety = if (c.isNull(18)) null else c.getString(18),
                        paddyKg = if (c.isNull(19)) null else Validation.roundKg(c.getDouble(19)),
                        paddyBags = if (c.isNull(20)) null else c.getLong(20),
                        riceKg = if (c.isNull(21)) null else Validation.roundKg(c.getDouble(21)),
                        brokenKg = if (c.isNull(22)) null else Validation.roundKg(c.getDouble(22)),
                        huskBags = if (c.isNull(23)) null else c.getLong(23),
                        meterStart = if (c.isNull(24)) null else Validation.roundKg(c.getDouble(24)),
                        meterEnd = if (c.isNull(25)) null else Validation.roundKg(c.getDouble(25)),
                        serviceDone = c.getInt(26) != 0
                    )
                    items.add(HistoryItem.MillingItem(milling, c.getLong(2)))
                } else {
                    val entry = LedgerEntry(
                        id = c.getLong(1),
                        date = if (c.isNull(4)) null else c.getString(4),
                        commodity = Commodity.fromDb(c.getString(5)) ?: Commodity.PADDY,
                        deltaKg = if (c.isNull(6)) null else Validation.roundKg(c.getDouble(6)),
                        deltaBags = if (c.isNull(7)) null else c.getLong(7),
                        kind = LedgerKind.fromDb(c.getString(8)) ?: LedgerKind.CORRECTION,
                        variety = if (c.isNull(9)) null else c.getString(9),
                        harvestDate = if (c.isNull(10)) null else c.getString(10),
                        destination = if (c.isNull(11)) null else c.getString(11),
                        note = if (c.isNull(12)) null else c.getString(12),
                        millingId = if (c.isNull(13)) null else c.getLong(13),
                        donorName = if (c.isNull(14)) null else c.getString(14),
                        donorPhone = if (c.isNull(15)) null else c.getString(15),
                        donorAddress = if (c.isNull(16)) null else c.getString(16)
                    )
                    items.add(HistoryItem.LedgerItem(entry))
                }
            }
        }
        return items
    }

    fun checkDailyUpdatesShortfall(items: List<DailyUpdateItem>): List<String> {
        val bal = getBalances()
        var paddyKgDelta = 0.0
        var paddyBagsDelta = 0L
        var riceKgDelta = 0.0
        var brokenKgDelta = 0.0
        var huskBagsDelta = 0L
        for (it in items) {
            val sign = if (it.isAdd) 1.0 else -1.0
            val bSign = if (it.isAdd) 1L else -1L
            when (it.commodity) {
                Commodity.PADDY -> {
                    paddyKgDelta += sign * (it.weightKg ?: 0.0)
                    paddyBagsDelta += bSign * (it.bags ?: 0L)
                }
                Commodity.RICE -> riceKgDelta += sign * (it.weightKg ?: 0.0)
                Commodity.BROKEN -> brokenKgDelta += sign * (it.weightKg ?: 0.0)
                Commodity.HUSK -> huskBagsDelta += bSign * (it.bags ?: 0L)
            }
        }
        val issues = ArrayList<String>(4)
        if (bal.paddyKg + paddyKgDelta < -Validation.EPSILON) {
            issues.add("Paddy (${fmtW(bal.paddyKg)} → ${fmtW(Validation.roundKg(bal.paddyKg + paddyKgDelta))})")
        }
        if (bal.paddyBags + paddyBagsDelta < 0L) {
            issues.add("Paddy bags (${bal.paddyBags} → ${bal.paddyBags + paddyBagsDelta})")
        }
        if (bal.riceKg + riceKgDelta < -Validation.EPSILON) {
            issues.add("Rice (${fmtW(bal.riceKg)} → ${fmtW(Validation.roundKg(bal.riceKg + riceKgDelta))})")
        }
        if (bal.brokenKg + brokenKgDelta < -Validation.EPSILON) {
            issues.add("Rice Dust (${fmtW(bal.brokenKg)} → ${fmtW(Validation.roundKg(bal.brokenKg + brokenKgDelta))})")
        }
        if (bal.huskBags + huskBagsDelta < 0L) {
            issues.add("Husk bags (${bal.huskBags} → ${bal.huskBags + huskBagsDelta})")
        }
        return issues
    }

    /**
     * Records one or more Daily Update stock movements in a single atomic transaction
     * against the existing single-source-of-truth `ledger` table.
     */
    fun addDailyUpdates(date: String?, items: List<DailyUpdateItem>): OpResult<List<Long>> {
        if (items.isEmpty()) return OpResult.Error("Add at least one item.")
        val cleanDate = date?.trim()?.ifEmpty { null }
        val db = dbHelper.writableDatabase
        val ids = ArrayList<Long>(items.size)
        db.beginTransaction()
        try {
            for (item in items) {
                val cleanVariety = item.variety?.let { Validation.parseOptionalText(it, 120) }
                val cleanDest = item.destination?.let { Validation.parseOptionalText(it, 120) }
                val cleanNote = item.note?.let { Validation.parseOptionalText(it, 300) }
                val cleanKg = item.weightKg?.let { Validation.roundKg(it) }
                val cleanBags = item.bags

                val kind: LedgerKind
                val deltaKg: Double?
                val deltaBags: Long?
                when (item.commodity) {
                    Commodity.PADDY -> {
                        if (item.isAdd) {
                            kind = LedgerKind.PADDY_IN
                            deltaKg = cleanKg
                            deltaBags = cleanBags
                            if (cleanVariety != null) addCustomVariety(Commodity.PADDY, cleanVariety)
                        } else {
                            kind = LedgerKind.CORRECTION
                            deltaKg = cleanKg?.let { -it }
                            deltaBags = cleanBags?.let { -it }
                        }
                    }
                    Commodity.RICE -> {
                        if (item.isAdd) {
                            kind = LedgerKind.RICE_IN
                            deltaKg = cleanKg
                            deltaBags = cleanBags
                            if (cleanVariety != null) addCustomVariety(Commodity.RICE, cleanVariety)
                        } else {
                            kind = LedgerKind.RICE_OUT
                            deltaKg = cleanKg?.let { -it }
                            deltaBags = null
                            if (cleanVariety != null) addCustomVariety(Commodity.RICE, cleanVariety)
                        }
                    }
                    Commodity.BROKEN -> {
                        if (item.isAdd) {
                            kind = LedgerKind.CORRECTION
                            deltaKg = cleanKg
                            deltaBags = null
                        } else {
                            kind = LedgerKind.BROKEN_OUT
                            deltaKg = cleanKg?.let { -it }
                            deltaBags = null
                        }
                    }
                    Commodity.HUSK -> {
                        if (item.isAdd) {
                            kind = LedgerKind.CORRECTION
                            deltaKg = null
                            deltaBags = cleanBags
                        } else {
                            kind = LedgerKind.HUSK_OUT
                            deltaKg = null
                            deltaBags = cleanBags?.let { -it }
                        }
                    }
                }
                val id = insertLedgerRow(
                    db = db,
                    date = cleanDate,
                    commodity = item.commodity,
                    deltaKg = deltaKg,
                    deltaBags = deltaBags,
                    kind = kind,
                    variety = cleanVariety,
                    harvestDate = null,
                    destination = if (item.isAdd) null else cleanDest,
                    note = cleanNote,
                    millingId = null
                )
                ids.add(id)
            }
            db.setTransactionSuccessful()
        } finally {
            db.endTransaction()
        }
        onDataChanged()
        return OpResult.Success(ids)
    }

    fun getDailyNetDeltas(date: String): StockBalances {
        val db = dbHelper.readableDatabase
        var paddyKg = 0.0
        var paddyBags = 0L
        var riceKg = 0.0
        var brokenKg = 0.0
        var huskBags = 0L
        db.rawQuery(
            """
            SELECT commodity, COALESCE(SUM(delta_kg), 0.0), COALESCE(SUM(delta_bags), 0)
            FROM ledger
            WHERE date = ?
            GROUP BY commodity
            """.trimIndent(),
            arrayOf(date)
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
        return StockBalances(paddyKg, paddyBags, riceKg, brokenKg, huskBags)
    }

    fun getDailyActivity(date: String): List<HistoryItem> {
        val db = dbHelper.readableDatabase
        val items = ArrayList<HistoryItem>()
        db.rawQuery(
            """
            SELECT 'LEDGER' AS entry_type,
                   id AS item_id,
                   id AS sort_seq,
                   COALESCE(date, '') AS sort_date,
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
                   NULL AS m_end_date,
                   NULL AS m_variety,
                   NULL AS m_paddy_kg,
                   NULL AS m_paddy_bags,
                   NULL AS m_rice_kg,
                   NULL AS m_broken_kg,
                   NULL AS m_husk_bags,
                   NULL AS m_meter_start,
                   NULL AS m_meter_end,
                   0 AS m_service
            FROM ledger
            WHERE milling_id IS NULL AND date = ?
            UNION ALL
            SELECT 'MILLING' AS entry_type,
                   m.id AS item_id,
                   COALESCE((SELECT MAX(l.id) FROM ledger l WHERE l.milling_id = m.id), m.id) AS sort_seq,
                   COALESCE(m.date, '') AS sort_date,
                   m.date,
                   'PADDY' AS commodity,
                   NULL AS delta_kg,
                   NULL AS delta_bags,
                   'MILLING' AS kind,
                   m.variety AS variety,
                   NULL AS harvest_date,
                   NULL AS destination,
                   NULL AS note,
                   m.id AS milling_id,
                   NULL AS donor_name,
                   NULL AS donor_phone,
                   NULL AS donor_address,
                   m.end_date AS m_end_date,
                   m.variety AS m_variety,
                   m.paddy_kg AS m_paddy_kg,
                   m.paddy_bags AS m_paddy_bags,
                   m.rice_kg AS m_rice_kg,
                   m.broken_kg AS m_broken_kg,
                   m.husk_bags AS m_husk_bags,
                   m.meter_start AS m_meter_start,
                   m.meter_end AS m_meter_end,
                   m.service_done AS m_service
            FROM milling m
            WHERE m.date = ?
            ORDER BY sort_seq DESC
            """.trimIndent(),
            arrayOf(date, date)
        ).use { c ->
            while (c.moveToNext()) {
                val type = c.getString(0)
                if (type == "MILLING") {
                    val milling = MillingRecord(
                        id = c.getLong(1),
                        date = if (c.isNull(4)) null else c.getString(4),
                        endDate = if (c.isNull(17)) null else c.getString(17),
                        variety = if (c.isNull(18)) null else c.getString(18),
                        paddyKg = if (c.isNull(19)) null else Validation.roundKg(c.getDouble(19)),
                        paddyBags = if (c.isNull(20)) null else c.getLong(20),
                        riceKg = if (c.isNull(21)) null else Validation.roundKg(c.getDouble(21)),
                        brokenKg = if (c.isNull(22)) null else Validation.roundKg(c.getDouble(22)),
                        huskBags = if (c.isNull(23)) null else c.getLong(23),
                        meterStart = if (c.isNull(24)) null else Validation.roundKg(c.getDouble(24)),
                        meterEnd = if (c.isNull(25)) null else Validation.roundKg(c.getDouble(25)),
                        serviceDone = c.getInt(26) != 0
                    )
                    items.add(HistoryItem.MillingItem(milling, c.getLong(2)))
                } else {
                    val entry = LedgerEntry(
                        id = c.getLong(1),
                        date = if (c.isNull(4)) null else c.getString(4),
                        commodity = Commodity.fromDb(c.getString(5)) ?: Commodity.PADDY,
                        deltaKg = if (c.isNull(6)) null else Validation.roundKg(c.getDouble(6)),
                        deltaBags = if (c.isNull(7)) null else c.getLong(7),
                        kind = LedgerKind.fromDb(c.getString(8)) ?: LedgerKind.CORRECTION,
                        variety = if (c.isNull(9)) null else c.getString(9),
                        harvestDate = if (c.isNull(10)) null else c.getString(10),
                        destination = if (c.isNull(11)) null else c.getString(11),
                        note = if (c.isNull(12)) null else c.getString(12),
                        millingId = if (c.isNull(13)) null else c.getLong(13),
                        donorName = if (c.isNull(14)) null else c.getString(14),
                        donorPhone = if (c.isNull(15)) null else c.getString(15),
                        donorAddress = if (c.isNull(16)) null else c.getString(16)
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
                "SELECT $LEDGER_COLUMNS FROM ledger WHERE id = ?",
                arrayOf(ledgerId.toString())
            ).use { c -> if (c.moveToFirst()) readLedgerCursor(c) else null }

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
            "SELECT $LEDGER_COLUMNS FROM ledger WHERE milling_id = ?",
            arrayOf(millingId.toString())
        ).use { c ->
            while (c.moveToNext()) linkedRows.add(readLedgerCursor(c))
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
                    newPaddyKg = Validation.roundKg(newPaddyKg - (row.deltaKg ?: 0.0))
                    newPaddyBags -= (row.deltaBags ?: 0L)
                }
                Commodity.RICE -> newRiceKg = Validation.roundKg(newRiceKg - (row.deltaKg ?: 0.0))
                Commodity.BROKEN -> newBrokenKg = Validation.roundKg(newBrokenKg - (row.deltaKg ?: 0.0))
                Commodity.HUSK -> newHuskBags -= (row.deltaBags ?: 0L)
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
                val newKg = Validation.roundKg(balances.paddyKg - (target.deltaKg ?: 0.0))
                val newBags = balances.paddyBags - (target.deltaBags ?: 0L)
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
                val newKg = Validation.roundKg(balances.riceKg - (target.deltaKg ?: 0.0))
                if (newKg < -Validation.EPSILON) {
                    tr(
                        R.string.err_delete_rice_negative,
                        "Cannot delete entry: Rice stock would become negative (${fmtW(newKg)}). Delete newer Rice Out entries first.",
                        fmtW(newKg)
                    )
                } else null
            }
            Commodity.BROKEN -> {
                val newKg = Validation.roundKg(balances.brokenKg - (target.deltaKg ?: 0.0))
                if (newKg < -Validation.EPSILON) {
                    tr(
                        R.string.err_delete_broken_negative,
                        "Cannot delete entry: Rice Dust stock would become negative (${fmtW(newKg)}). Delete newer out entries first.",
                        fmtW(newKg)
                    )
                } else null
            }
            Commodity.HUSK -> {
                val newBags = balances.huskBags - (target.deltaBags ?: 0L)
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
        var paddyInKg: Double? = null
        var paddyInBags: Long? = null
        var riceInKg: Double? = null
        var riceInBags: Long? = null
        var riceOutKg: Double? = null
        var brokenProducedKg: Double? = null
        var brokenOutKg: Double? = null
        var huskOutBags: Long? = null

        db.rawQuery(
            """
            SELECT
                SUM(CASE WHEN kind = 'PADDY_IN' THEN delta_kg END),
                SUM(CASE WHEN kind = 'PADDY_IN' THEN delta_bags END),
                SUM(CASE WHEN kind = 'RICE_IN' THEN delta_kg END),
                SUM(CASE WHEN kind = 'RICE_IN' THEN delta_bags END),
                SUM(CASE WHEN kind = 'RICE_OUT' THEN -delta_kg END),
                SUM(CASE WHEN kind = 'MILLING_BROKEN_IN' THEN delta_kg END),
                SUM(CASE WHEN kind = 'BROKEN_OUT' THEN -delta_kg END),
                SUM(CASE WHEN kind = 'HUSK_OUT' THEN -delta_bags END)
            FROM ledger
            WHERE date >= ? AND date <= ?
            """.trimIndent(),
            arrayOf(startDate, endDate)
        ).use { c ->
            if (c.moveToFirst()) {
                paddyInKg = if (c.isNull(0)) null else Validation.roundKg(c.getDouble(0))
                paddyInBags = if (c.isNull(1)) null else c.getLong(1)
                riceInKg = if (c.isNull(2)) null else Validation.roundKg(c.getDouble(2))
                riceInBags = if (c.isNull(3)) null else c.getLong(3)
                riceOutKg = if (c.isNull(4)) null else Validation.roundKg(c.getDouble(4))
                brokenProducedKg = if (c.isNull(5)) null else Validation.roundKg(c.getDouble(5))
                brokenOutKg = if (c.isNull(6)) null else Validation.roundKg(c.getDouble(6))
                huskOutBags = if (c.isNull(7)) null else c.getLong(7)
            }
        }

        val sessions = ArrayList<MillingRecord>()
        var millingPaddyKg: Double? = null
        var millingPaddyBags: Long? = null
        var millingRiceKg: Double? = null
        var millingBrokenKg: Double? = null
        var millingHuskBags: Long? = null
        var millingUnitsUsed: Double? = null
        var serviceCount = 0L

        db.rawQuery(
            """
            SELECT $MILLING_COLUMNS
            FROM milling
            WHERE date >= ? AND date <= ?
            ORDER BY date ASC, id ASC
            """.trimIndent(),
            arrayOf(startDate, endDate)
        ).use { c ->
            while (c.moveToNext()) {
                val m = readMillingCursor(c)
                sessions.add(m)
                if (m.paddyKg != null) millingPaddyKg = Validation.roundKg((millingPaddyKg ?: 0.0) + m.paddyKg)
                if (m.paddyBags != null) millingPaddyBags = (millingPaddyBags ?: 0L) + m.paddyBags
                if (m.riceKg != null) millingRiceKg = Validation.roundKg((millingRiceKg ?: 0.0) + m.riceKg)
                if (m.brokenKg != null) millingBrokenKg = Validation.roundKg((millingBrokenKg ?: 0.0) + m.brokenKg)
                if (m.huskBags != null) millingHuskBags = (millingHuskBags ?: 0L) + m.huskBags
                val u = m.unitsUsed
                if (u != null) millingUnitsUsed = Validation.roundKg((millingUnitsUsed ?: 0.0) + u)
                if (m.serviceDone) serviceCount++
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
            millingCount = sessions.size.toLong(),
            millingPaddyKg = millingPaddyKg,
            millingPaddyBags = millingPaddyBags,
            millingRiceKg = millingRiceKg,
            millingBrokenKg = millingBrokenKg,
            millingHuskBags = millingHuskBags,
            millingUnitsUsed = millingUnitsUsed,
            serviceCount = serviceCount,
            balances = balances,
            milledSinceLastServiceKg = milledSinceLast,
            millingSessions = sessions
        )
    }

    fun exportSnapshot(): BackupSnapshot {
        val db = dbHelper.readableDatabase
        db.beginTransaction()
        return try {
            val millings = ArrayList<MillingRecord>()
            db.rawQuery(
                "SELECT $MILLING_COLUMNS FROM milling ORDER BY id ASC",
                null
            ).use { c ->
                while (c.moveToNext()) millings.add(readMillingCursor(c))
            }

            val ledger = ArrayList<LedgerEntry>()
            db.rawQuery(
                "SELECT $LEDGER_COLUMNS FROM ledger ORDER BY id ASC",
                null
            ).use { c ->
                while (c.moveToNext()) ledger.add(readLedgerCursor(c))
            }

            val notices = ArrayList<StoreNotice>()
            db.rawQuery(
                "SELECT $NOTICE_COLUMNS FROM notices ORDER BY id ASC",
                null
            ).use { c ->
                while (c.moveToNext()) notices.add(readNoticeCursor(c))
            }

            val meterReadings = ArrayList<MeterReading>()
            db.rawQuery(
                "SELECT $METER_READING_COLUMNS FROM meter_readings ORDER BY id ASC",
                null
            ).use { c ->
                while (c.moveToNext()) meterReadings.add(readMeterReadingCursor(c))
            }

            val aramayaNeeds = ArrayList<AramayaRiceNeed>()
            db.rawQuery(
                "SELECT $ARAMAYA_NEED_COLUMNS FROM aramaya_rice_needs ORDER BY id ASC",
                null
            ).use { c ->
                while (c.moveToNext()) aramayaNeeds.add(readAramayaNeedCursor(c))
            }

            db.setTransactionSuccessful()
            BackupSnapshot(
                millings = millings,
                ledgerEntries = ledger,
                notices = notices,
                includesNotices = true,
                meterReadings = meterReadings,
                includesMeterReadings = true,
                aramayaNeeds = aramayaNeeds,
                includesAramayaNeeds = true
            )
        } finally {
            db.endTransaction()
        }
    }

    fun applyValidatedBackup(snapshot: BackupSnapshot): OpResult<Unit> {
        val result = replaceSnapshotInternal(
            snapshot,
            includeNotices = snapshot.includesNotices,
            includeMeterReadings = snapshot.includesMeterReadings,
            includeAramayaNeeds = snapshot.includesAramayaNeeds
        )
        if (result is OpResult.Success) onDataChanged()
        return result
    }

    fun applyCloudSnapshot(snapshot: BackupSnapshot): Boolean {
        val current = exportSnapshot()
        if (current.millings == snapshot.millings && current.ledgerEntries == snapshot.ledgerEntries) {
            return false
        }
        isApplyingCloudSnapshot = true
        return try {
            val res = replaceSnapshotInternal(
                snapshot,
                includeNotices = false,
                includeMeterReadings = false,
                includeAramayaNeeds = false
            )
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

    private fun replaceSnapshotInternal(
        snapshot: BackupSnapshot,
        includeNotices: Boolean,
        includeMeterReadings: Boolean,
        includeAramayaNeeds: Boolean
    ): OpResult<Unit> {
        val db = dbHelper.writableDatabase
        db.beginTransaction()
        return try {
            db.delete("ledger", null, null)
            db.delete("milling", null, null)
            if (includeNotices) {
                db.delete("notices", null, null)
            }
            if (includeMeterReadings) {
                db.delete("meter_readings", null, null)
            }
            if (includeAramayaNeeds) {
                db.delete("aramaya_rice_needs", null, null)
            }

            for (m in snapshot.millings) {
                val cv = ContentValues().apply {
                    put("id", m.id)
                    putNullableString(this, "date", m.date)
                    putNullableString(this, "end_date", m.endDate)
                    putNullableString(this, "variety", m.variety)
                    putNullableDouble(this, "paddy_kg", m.paddyKg?.let { Validation.roundKg(it) })
                    putNullableLong(this, "paddy_bags", m.paddyBags)
                    putNullableDouble(this, "rice_kg", m.riceKg?.let { Validation.roundKg(it) })
                    putNullableDouble(this, "broken_kg", m.brokenKg?.let { Validation.roundKg(it) })
                    putNullableLong(this, "husk_bags", m.huskBags)
                    putNullableDouble(this, "meter_start", m.meterStart?.let { Validation.roundKg(it) })
                    putNullableDouble(this, "meter_end", m.meterEnd?.let { Validation.roundKg(it) })
                    put("service_done", if (m.serviceDone) 1 else 0)
                }
                db.insertOrThrow("milling", null, cv)
            }

            for (e in snapshot.ledgerEntries) {
                val cv = ContentValues().apply {
                    put("id", e.id)
                    putNullableString(this, "date", e.date)
                    put("commodity", e.commodity.dbValue)
                    putNullableDouble(this, "delta_kg", e.deltaKg?.let { Validation.roundKg(it) })
                    putNullableLong(this, "delta_bags", e.deltaBags)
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

            if (includeNotices) {
                for (n in snapshot.notices) {
                    db.insertOrThrow("notices", null, noticeContentValues(n))
                }
            }

            if (includeMeterReadings) {
                for (mr in snapshot.meterReadings) {
                    db.insertOrThrow("meter_readings", null, meterReadingContentValues(mr))
                }
            }

            if (includeAramayaNeeds) {
                for (an in snapshot.aramayaNeeds) {
                    db.insertOrThrow("aramaya_rice_needs", null, aramayaNeedContentValues(an))
                }
            }

            db.setTransactionSuccessful()
            OpResult.Success(Unit)
        } catch (_: Exception) {
            OpResult.Error(tr(R.string.err_restore_db, "Restore failed: database write error."))
        } finally {
            db.endTransaction()
        }
    }

    fun getNotices(limit: Int = 50): List<StoreNotice> {
        val db = dbHelper.readableDatabase
        val out = ArrayList<StoreNotice>()
        db.rawQuery(
            """
            SELECT $NOTICE_COLUMNS FROM notices
            ORDER BY CASE status WHEN 'OPEN' THEN 0 ELSE 1 END,
                     CASE priority WHEN 'URGENT' THEN 0 ELSE 1 END,
                     updated_at DESC
            LIMIT ?
            """.trimIndent(),
            arrayOf(limit.toString())
        ).use { c ->
            while (c.moveToNext()) out.add(readNoticeCursor(c))
        }
        return out
    }

    fun getOpenNotices(): List<StoreNotice> {
        val db = dbHelper.readableDatabase
        val out = ArrayList<StoreNotice>()
        db.rawQuery(
            """
            SELECT $NOTICE_COLUMNS FROM notices
            WHERE status = 'OPEN'
            ORDER BY CASE priority WHEN 'URGENT' THEN 0 ELSE 1 END,
                     updated_at DESC
            """.trimIndent(),
            null
        ).use { c ->
            while (c.moveToNext()) out.add(readNoticeCursor(c))
        }
        return out
    }

    fun upsertNoticeLocal(notice: StoreNotice) {
        val db = dbHelper.writableDatabase
        db.insertWithOnConflict("notices", null, noticeContentValues(notice), SQLiteDatabase.CONFLICT_REPLACE)
    }

    fun deleteNoticeLocal(id: String) {
        val db = dbHelper.writableDatabase
        db.delete("notices", "id = ?", arrayOf(id))
    }

    fun replaceNoticesFromCloud(notices: List<StoreNotice>): Boolean {
        val sortedNew = notices.sortedBy { it.id }
        val db = dbHelper.writableDatabase
        val current = ArrayList<StoreNotice>()
        db.rawQuery("SELECT $NOTICE_COLUMNS FROM notices ORDER BY id ASC", null).use { c ->
            while (c.moveToNext()) current.add(readNoticeCursor(c))
        }
        if (current == sortedNew) return false
        db.beginTransaction()
        try {
            db.delete("notices", null, null)
            for (n in sortedNew) {
                db.insertOrThrow("notices", null, noticeContentValues(n))
            }
            db.setTransactionSuccessful()
        } finally {
            db.endTransaction()
        }
        return true
    }

    fun getLastSeenNoticesAt(): Long {
        val prefs = appContext?.getSharedPreferences(VARIETY_PREFS, Context.MODE_PRIVATE) ?: return 0L
        return prefs.getLong(LAST_SEEN_NOTICES_KEY, 0L)
    }

    fun setLastSeenNoticesAt(tsMillis: Long) {
        val prefs = appContext?.getSharedPreferences(VARIETY_PREFS, Context.MODE_PRIVATE) ?: return
        prefs.edit().putLong(LAST_SEEN_NOTICES_KEY, tsMillis).apply()
    }

    private fun noticeContentValues(n: StoreNotice): ContentValues = ContentValues().apply {
        put("id", n.id)
        put("title", n.title)
        putNullableString(this, "note", n.note)
        put("priority", n.priority.dbValue)
        put("status", n.status.dbValue)
        putNullableString(this, "created_by", n.createdBy)
        put("created_at", n.createdAt)
        put("updated_at", n.updatedAt)
        putNullableString(this, "resolved_by", n.resolvedBy)
        putNullableLong(this, "resolved_at", n.resolvedAt)
        putNullableString(this, "resolved_note", n.resolvedNote)
    }

    private fun readNoticeCursor(c: Cursor): StoreNotice = StoreNotice(
        id = c.getString(0),
        title = c.getString(1),
        note = if (c.isNull(2)) null else c.getString(2),
        priority = NoticePriority.fromDb(c.getString(3)),
        status = NoticeStatus.fromDb(c.getString(4)),
        createdBy = if (c.isNull(5)) null else c.getString(5),
        createdAt = c.getLong(6),
        updatedAt = c.getLong(7),
        resolvedBy = if (c.isNull(8)) null else c.getString(8),
        resolvedAt = if (c.isNull(9)) null else c.getLong(9),
        resolvedNote = if (c.isNull(10)) null else c.getString(10)
    )

    fun getStandaloneMeterReadings(): List<MeterReading> {
        val db = dbHelper.readableDatabase
        val out = ArrayList<MeterReading>()
        db.rawQuery(
            "SELECT $METER_READING_COLUMNS FROM meter_readings ORDER BY start_date ASC, updated_at ASC, id ASC",
            null
        ).use { c ->
            while (c.moveToNext()) out.add(readMeterReadingCursor(c))
        }
        return out
    }

    /**
     * Unified kWh readings from both milling sessions and standalone meter readings,
     * ordered oldest -> newest so each new reading extends the bar with a new color.
     */
    fun getAllKwhMeterReadings(): List<KwhDisplayReading> {
        val combined = ArrayList<KwhDisplayReading>()
        for (m in getMillingMeterReadings()) {
            val u = m.unitsUsed ?: continue
            if (u <= 0.0) continue
            combined.add(
                KwhDisplayReading(
                    key = "milling:${m.id}",
                    isFromMilling = true,
                    millingId = m.id,
                    startDate = m.date,
                    endDate = m.endDate,
                    meterStart = m.meterStart,
                    meterEnd = m.meterEnd,
                    kwh = Validation.roundKg(u),
                    riceKg = m.riceKg?.let { Validation.roundKg(it) },
                    note = m.variety,
                    updatedAt = m.id
                )
            )
        }
        for (mr in getStandaloneMeterReadings()) {
            if (mr.kwh <= 0.0) continue
            combined.add(
                KwhDisplayReading(
                    key = "standalone:${mr.id}",
                    isFromMilling = false,
                    standaloneId = mr.id,
                    startDate = mr.startDate,
                    endDate = mr.endDate,
                    meterStart = mr.meterStart,
                    meterEnd = mr.meterEnd,
                    kwh = Validation.roundKg(mr.kwh),
                    riceKg = mr.riceKg?.let { Validation.roundKg(it) },
                    note = mr.note,
                    updatedAt = mr.updatedAt
                )
            )
        }
        return combined.sortedWith(
            compareBy<KwhDisplayReading>({ it.startDate ?: "" }, { if (it.isFromMilling) 0 else 1 }, { it.updatedAt }, { it.key })
        )
    }

    fun upsertMeterReadingLocal(reading: MeterReading) {
        val db = dbHelper.writableDatabase
        db.insertWithOnConflict(
            "meter_readings",
            null,
            meterReadingContentValues(reading),
            SQLiteDatabase.CONFLICT_REPLACE
        )
    }

    fun deleteMeterReadingLocal(id: String) {
        val db = dbHelper.writableDatabase
        db.delete("meter_readings", "id = ?", arrayOf(id))
    }

    fun replaceMeterReadingsFromCloud(readings: List<MeterReading>): Boolean {
        val sortedNew = readings.sortedBy { it.id }
        val db = dbHelper.writableDatabase
        val current = ArrayList<MeterReading>()
        db.rawQuery("SELECT $METER_READING_COLUMNS FROM meter_readings ORDER BY id ASC", null).use { c ->
            while (c.moveToNext()) current.add(readMeterReadingCursor(c))
        }
        if (current == sortedNew) return false
        db.beginTransaction()
        try {
            db.delete("meter_readings", null, null)
            for (mr in sortedNew) {
                db.insertOrThrow("meter_readings", null, meterReadingContentValues(mr))
            }
            db.setTransactionSuccessful()
        } finally {
            db.endTransaction()
        }
        return true
    }

    private fun meterReadingContentValues(mr: MeterReading): ContentValues = ContentValues().apply {
        put("id", mr.id)
        put("start_date", mr.startDate)
        putNullableString(this, "end_date", mr.endDate)
        putNullableDouble(this, "meter_start", mr.meterStart?.let { Validation.roundKg(it) })
        putNullableDouble(this, "meter_end", mr.meterEnd?.let { Validation.roundKg(it) })
        put("kwh", Validation.roundKg(mr.kwh))
        putNullableDouble(this, "rice_kg", mr.riceKg?.let { Validation.roundKg(it) })
        putNullableString(this, "note", mr.note)
        put("updated_at", mr.updatedAt)
    }

    private fun readMeterReadingCursor(c: Cursor): MeterReading = MeterReading(
        id = c.getString(0),
        startDate = c.getString(1),
        endDate = if (c.isNull(2)) null else c.getString(2),
        meterStart = if (c.isNull(3)) null else Validation.roundKg(c.getDouble(3)),
        meterEnd = if (c.isNull(4)) null else Validation.roundKg(c.getDouble(4)),
        kwh = Validation.roundKg(c.getDouble(5)),
        riceKg = if (c.isNull(6)) null else Validation.roundKg(c.getDouble(6)),
        note = if (c.isNull(7)) null else c.getString(7),
        updatedAt = c.getLong(8)
    )

    fun getAramayaRiceNeeds(): List<AramayaRiceNeed> {
        val db = dbHelper.readableDatabase
        val out = ArrayList<AramayaRiceNeed>()
        db.rawQuery(
            """
            SELECT $ARAMAYA_NEED_COLUMNS
            FROM aramaya_rice_needs
            ORDER BY
                CASE status WHEN 'OPEN' THEN 0 ELSE 1 END,
                CASE priority WHEN 'URGENT' THEN 0 ELSE 1 END,
                CASE WHEN status = 'OPEN' THEN COALESCE(due_date, date, '9999-12-31') ELSE '' END ASC,
                COALESCE(fulfilled_date, date, '') DESC,
                updated_at DESC,
                id ASC
            """.trimIndent(),
            null
        ).use { c ->
            while (c.moveToNext()) out.add(readAramayaNeedCursor(c))
        }
        return out
    }

    /** All-time kg of rice shipped out to Aramaya, computed directly from ledger rows. */
    fun getAramayaRiceSentKg(): Double {
        val db = dbHelper.readableDatabase
        return db.rawQuery(
            """
            SELECT COALESCE(SUM(-delta_kg), 0.0)
            FROM ledger
            WHERE kind = 'RICE_OUT'
              AND delta_kg IS NOT NULL
              AND LOWER(TRIM(COALESCE(destination, ''))) IN ('aramaya', 'arama', 'ආරාමය')
            """.trimIndent(),
            null
        ).use { c ->
            if (c.moveToFirst()) Validation.roundKg(c.getDouble(0).coerceAtLeast(0.0)) else 0.0
        }
    }

    fun getAramayaRiceMeterState(): AramayaRiceMeterState {
        val needs = getAramayaRiceNeeds()
        val totalNeeded = Validation.roundKg(needs.sumOf { it.kg })
        val totalSent = getAramayaRiceSentKg()
        val todayIso = Formatters.todayIso()
        val monthPrefix = todayIso.take(7)

        var pendingCount = 0
        var pendingRemainingKg = 0.0
        var fulfilledCount = 0
        var fulfilledThisMonthKg = 0.0
        var hasUrgentOpen = false
        var overdueCount = 0

        for (n in needs) {
            if (n.status == AramayaNeedStatus.FULFILLED) {
                fulfilledCount++
                val periodDate = n.fulfilledDate ?: n.date
                if (periodDate != null && periodDate.startsWith(monthPrefix)) {
                    fulfilledThisMonthKg += n.fulfilledKg ?: n.kg
                }
            } else {
                pendingCount++
                pendingRemainingKg += n.remainingKg
                if (n.priority == NoticePriority.URGENT) hasUrgentOpen = true
                if (!n.dueDate.isNullOrBlank() && n.dueDate < todayIso) overdueCount++
                val partial = n.fulfilledKg ?: 0.0
                if (partial > 0.0) {
                    val periodDate = n.fulfilledDate ?: n.date
                    if (periodDate != null && periodDate.startsWith(monthPrefix)) {
                        fulfilledThisMonthKg += partial
                    }
                }
            }
        }
        val storeRiceKg = queryBalances(dbHelper.readableDatabase).riceKg
        return AramayaRiceMeterState(
            needs = needs,
            totalNeededKg = totalNeeded,
            totalSentKg = totalSent,
            pendingCount = pendingCount,
            pendingRemainingKg = Validation.roundKg(pendingRemainingKg),
            fulfilledCount = fulfilledCount,
            fulfilledThisMonthKg = Validation.roundKg(fulfilledThisMonthKg),
            storeRiceKg = Validation.roundKg(storeRiceKg),
            hasUrgentOpen = hasUrgentOpen,
            overdueCount = overdueCount
        )
    }

    fun upsertAramayaNeedLocal(need: AramayaRiceNeed) {
        val db = dbHelper.writableDatabase
        db.insertWithOnConflict(
            "aramaya_rice_needs",
            null,
            aramayaNeedContentValues(need),
            SQLiteDatabase.CONFLICT_REPLACE
        )
    }

    fun deleteAramayaNeedLocal(id: String) {
        val db = dbHelper.writableDatabase
        db.delete("aramaya_rice_needs", "id = ?", arrayOf(id))
    }

    fun replaceAramayaNeedsFromCloud(needs: List<AramayaRiceNeed>): Boolean {
        val sortedNew = needs.sortedBy { it.id }
        val db = dbHelper.writableDatabase
        val current = ArrayList<AramayaRiceNeed>()
        db.rawQuery("SELECT $ARAMAYA_NEED_COLUMNS FROM aramaya_rice_needs ORDER BY id ASC", null).use { c ->
            while (c.moveToNext()) current.add(readAramayaNeedCursor(c))
        }
        if (current == sortedNew) return false
        db.beginTransaction()
        try {
            db.delete("aramaya_rice_needs", null, null)
            for (an in sortedNew) {
                db.insertOrThrow("aramaya_rice_needs", null, aramayaNeedContentValues(an))
            }
            db.setTransactionSuccessful()
        } finally {
            db.endTransaction()
        }
        return true
    }

    private fun aramayaNeedContentValues(an: AramayaRiceNeed): ContentValues = ContentValues().apply {
        put("id", an.id)
        put("kg", Validation.roundKg(an.kg))
        putNullableString(this, "date", an.date)
        putNullableString(this, "note", an.note)
        put("updated_at", an.updatedAt)
        put("status", an.status.dbValue)
        put("priority", an.priority.dbValue)
        putNullableString(this, "due_date", an.dueDate)
        putNullableString(this, "variety", an.variety)
        putNullableString(this, "requested_by", an.requestedBy)
        putNullableDouble(this, "fulfilled_kg", an.fulfilledKg?.let { Validation.roundKg(it) })
        putNullableString(this, "fulfilled_date", an.fulfilledDate)
        putNullableString(this, "fulfilled_by", an.fulfilledBy)
        putNullableLong(this, "fulfilled_at", an.fulfilledAt)
        putNullableString(this, "fulfilled_note", an.fulfilledNote)
    }

    private fun readAramayaNeedCursor(c: Cursor): AramayaRiceNeed = AramayaRiceNeed(
        id = c.getString(0),
        kg = Validation.roundKg(c.getDouble(1)),
        date = if (c.isNull(2)) null else c.getString(2),
        note = if (c.isNull(3)) null else c.getString(3),
        updatedAt = c.getLong(4),
        status = AramayaNeedStatus.fromDb(if (c.isNull(5)) null else c.getString(5)),
        priority = NoticePriority.fromDb(if (c.isNull(6)) null else c.getString(6)),
        dueDate = if (c.isNull(7)) null else c.getString(7),
        variety = if (c.isNull(8)) null else c.getString(8),
        requestedBy = if (c.isNull(9)) null else c.getString(9),
        fulfilledKg = if (c.isNull(10)) null else Validation.roundKg(c.getDouble(10)),
        fulfilledDate = if (c.isNull(11)) null else c.getString(11),
        fulfilledBy = if (c.isNull(12)) null else c.getString(12),
        fulfilledAt = if (c.isNull(13)) null else c.getLong(13),
        fulfilledNote = if (c.isNull(14)) null else c.getString(14)
    )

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
               OR COALESCE(date, '') > (SELECT COALESCE(date, '') FROM milling WHERE service_done = 1 ORDER BY COALESCE(date, '') DESC, id DESC LIMIT 1)
               OR (
                   COALESCE(date, '') = (SELECT COALESCE(date, '') FROM milling WHERE service_done = 1 ORDER BY COALESCE(date, '') DESC, id DESC LIMIT 1)
                   AND id > (SELECT id FROM milling WHERE service_done = 1 ORDER BY COALESCE(date, '') DESC, id DESC LIMIT 1)
               )
            """.trimIndent(),
            null
        ).use { c ->
            if (c.moveToFirst()) Validation.roundKg(c.getDouble(0)) else 0.0
        }
    }

    private fun insertLedgerRow(
        db: SQLiteDatabase,
        date: String?,
        commodity: Commodity,
        deltaKg: Double?,
        deltaBags: Long?,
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
            putNullableString(this, "date", date)
            put("commodity", commodity.dbValue)
            putNullableDouble(this, "delta_kg", deltaKg)
            putNullableLong(this, "delta_bags", deltaBags)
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

    private fun putNullableDouble(cv: ContentValues, key: String, value: Double?) {
        if (value == null) cv.putNull(key) else cv.put(key, value)
    }

    private fun putNullableLong(cv: ContentValues, key: String, value: Long?) {
        if (value == null) cv.putNull(key) else cv.put(key, value)
    }

    private fun readLedgerCursor(c: Cursor): LedgerEntry {
        return LedgerEntry(
            id = c.getLong(0),
            date = if (c.isNull(1)) null else c.getString(1),
            commodity = Commodity.fromDb(c.getString(2)) ?: Commodity.PADDY,
            deltaKg = if (c.isNull(3)) null else Validation.roundKg(c.getDouble(3)),
            deltaBags = if (c.isNull(4)) null else c.getLong(4),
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
            date = if (c.isNull(1)) null else c.getString(1),
            endDate = if (c.isNull(2)) null else c.getString(2),
            variety = if (c.isNull(3)) null else c.getString(3),
            paddyKg = if (c.isNull(4)) null else Validation.roundKg(c.getDouble(4)),
            paddyBags = if (c.isNull(5)) null else c.getLong(5),
            riceKg = if (c.isNull(6)) null else Validation.roundKg(c.getDouble(6)),
            brokenKg = if (c.isNull(7)) null else Validation.roundKg(c.getDouble(7)),
            huskBags = if (c.isNull(8)) null else c.getLong(8),
            meterStart = if (c.isNull(9)) null else Validation.roundKg(c.getDouble(9)),
            meterEnd = if (c.isNull(10)) null else Validation.roundKg(c.getDouble(10)),
            serviceDone = c.getInt(11) != 0
        )
    }

    companion object {
        const val MACHINE_SERVICE_INTERVAL_KG = 15_000.0
        private const val VARIETY_PREFS = "paddy_store_varieties"
        private const val RICE_DEST_CUSTOMIZED_KEY = "rice_dest_customized"
        private const val RICE_DEST_LIST_KEY = "rice_dest_list"
        private const val LAST_SEEN_NOTICES_KEY = "last_seen_notices_at"
        private const val MILLING_COLUMNS =
            "id, date, end_date, variety, paddy_kg, paddy_bags, rice_kg, broken_kg, husk_bags, meter_start, meter_end, service_done"
        private const val LEDGER_COLUMNS =
            "id, date, commodity, delta_kg, delta_bags, kind, variety, harvest_date, destination, note, milling_id, donor_name, donor_phone, donor_address"
        private const val NOTICE_COLUMNS =
            "id, title, note, priority, status, created_by, created_at, updated_at, resolved_by, resolved_at, resolved_note"
        private const val METER_READING_COLUMNS =
            "id, start_date, end_date, meter_start, meter_end, kwh, rice_kg, note, updated_at"
        private const val ARAMAYA_NEED_COLUMNS =
            "id, kg, date, note, updated_at, status, priority, due_date, variety, requested_by, fulfilled_kg, fulfilled_date, fulfilled_by, fulfilled_at, fulfilled_note"
    }
}
