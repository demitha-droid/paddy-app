package com.temple.paddystore.model

import android.content.Context
import com.temple.paddystore.R

enum class WeightUnit(val prefValue: String) {
    KG("kg"),
    TONS("tons");

    companion object {
        fun fromPref(value: String?): WeightUnit =
            if (value == TONS.prefValue) TONS else KG
    }
}

/**
 * Stock commodities tracked by the temple store ledger.
 */
enum class Commodity(val dbValue: String, val displayName: String, private val labelResId: Int) {
    PADDY("PADDY", "Paddy", R.string.commodity_paddy),
    RICE("RICE", "Rice", R.string.commodity_rice),
    BROKEN("BROKEN", "Rice Dust", R.string.commodity_broken),
    HUSK("HUSK", "Husk", R.string.commodity_husk);

    fun label(context: Context): String = context.getString(labelResId)

    companion object {
        fun fromDb(value: String): Commodity? =
            entries.firstOrNull { it.dbValue == value }
    }
}

/**
 * Ledger entry classifications stored in the single-source-of-truth ledger table.
 */
enum class LedgerKind(val dbValue: String, val displayName: String, private val labelResId: Int) {
    PADDY_IN("PADDY_IN", "Paddy In", R.string.kind_paddy_in),
    RICE_IN("RICE_IN", "Rice In (Offering)", R.string.kind_rice_in),
    RICE_OUT("RICE_OUT", "Rice Out", R.string.kind_rice_out),
    BROKEN_OUT("BROKEN_OUT", "Rice Dust Out", R.string.kind_broken_out),
    HUSK_OUT("HUSK_OUT", "Husk Out", R.string.kind_husk_out),
    MILLING_PADDY_OUT("MILLING_PADDY_OUT", "Milling (Paddy Out)", R.string.kind_milling_paddy_out),
    MILLING_RICE_IN("MILLING_RICE_IN", "Milling (Rice In)", R.string.kind_milling_rice_in),
    MILLING_BROKEN_IN("MILLING_BROKEN_IN", "Milling (Rice Dust In)", R.string.kind_milling_broken_in),
    MILLING_HUSK_IN("MILLING_HUSK_IN", "Milling (Husk In)", R.string.kind_milling_husk_in),
    CORRECTION("CORRECTION", "Stock Correction", R.string.kind_correction);

    fun label(context: Context): String = context.getString(labelResId)

    val isMilling: Boolean
        get() = dbValue.startsWith("MILLING_")

    companion object {
        fun fromDb(value: String): LedgerKind? =
            entries.firstOrNull { it.dbValue == value }
    }
}

/**
 * Current store balances computed strictly as SUM of ledger deltas per commodity.
 */
data class StockBalances(
    val paddyKg: Double = 0.0,
    val paddyBags: Long = 0L,
    val riceKg: Double = 0.0,
    val brokenKg: Double = 0.0,
    val huskBags: Long = 0L
)

/**
 * One row from the SQLite `ledger` table.
 */
data class LedgerEntry(
    val id: Long,
    val date: String,
    val commodity: Commodity,
    val deltaKg: Double,
    val deltaBags: Long,
    val kind: LedgerKind,
    val variety: String?,
    val harvestDate: String?,
    val destination: String?,
    val note: String?,
    val millingId: Long?,
    val donorName: String? = null,
    val donorPhone: String? = null,
    val donorAddress: String? = null
)

/**
 * One row from the SQLite `milling` table.
 */
data class MillingRecord(
    val id: Long,
    val date: String,
    val paddyKg: Double,
    val paddyBags: Long,
    val riceKg: Double,
    val brokenKg: Double,
    val huskBags: Long,
    val serviceDone: Boolean
)

/**
 * Detailed view model for a single milling event including service counter context.
 */
data class MillingDetail(
    val milling: MillingRecord,
    val milledInCycleUpToThisKg: Double,
    val milledSinceLastServiceNowKg: Double
)

/**
 * Unified chronological item displayed in the History section.
 * Milling events combine their 4 ledger rows into one single readable entry.
 */
sealed class HistoryItem {
    abstract val sortDate: String
    abstract val sortSeq: Long

    data class LedgerItem(
        val entry: LedgerEntry
    ) : HistoryItem() {
        override val sortDate: String get() = entry.date
        override val sortSeq: Long get() = entry.id
    }

    data class MillingItem(
        val milling: MillingRecord,
        val maxLedgerId: Long
    ) : HistoryItem() {
        override val sortDate: String get() = milling.date
        override val sortSeq: Long get() = maxLedgerId
    }
}

/**
 * Aggregated monthly or yearly figures for Summary and plain-text Report.
 */
data class PeriodSummary(
    val startDate: String,
    val endDate: String,
    val paddyInKg: Double,
    val paddyInBags: Long,
    val riceInKg: Double,
    val riceInBags: Long,
    val riceOutKg: Double,
    val brokenProducedKg: Double,
    val brokenOutKg: Double,
    val huskOutBags: Long,
    val millingCount: Long,
    val millingPaddyKg: Double,
    val millingPaddyBags: Long,
    val millingRiceKg: Double,
    val millingBrokenKg: Double,
    val millingHuskBags: Long,
    val serviceCount: Long,
    val balances: StockBalances,
    val milledSinceLastServiceKg: Double
)

/**
 * Outcome wrapper for repository writes and validations.
 */
sealed class OpResult<out T> {
    data class Success<T>(val data: T) : OpResult<T>()
    data class Error(val message: String) : OpResult<Nothing>()
}
