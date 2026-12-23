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
 * Numeric and date fields are nullable so uncounted/blank entries stay blank rather than 0.
 */
data class LedgerEntry(
    val id: Long,
    val date: String?,
    val commodity: Commodity,
    val deltaKg: Double?,
    val deltaBags: Long?,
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
 * A milling session spans start date (`date`) through optional `endDate`.
 * All quantity, variety, and kWh meter reading fields are nullable so outcomes can be entered in parts.
 */
data class MillingRecord(
    val id: Long,
    val date: String?,
    val paddyKg: Double?,
    val paddyBags: Long?,
    val riceKg: Double?,
    val brokenKg: Double?,
    val huskBags: Long?,
    val serviceDone: Boolean,
    val endDate: String? = null,
    val variety: String? = null,
    val meterStart: Double? = null,
    val meterEnd: Double? = null
) {
    /**
     * Computed kWh units used (end - start) when both readings are entered and valid.
     */
    val unitsUsed: Double?
        get() {
            val s = meterStart ?: return null
            val e = meterEnd ?: return null
            return if (e >= s) {
                ((e - s) * 1000.0).toLong().let { Math.round((e - s) * 1000.0) / 1000.0 }
            } else {
                null
            }
        }
}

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
        override val sortDate: String get() = entry.date ?: ""
        override val sortSeq: Long get() = entry.id
    }

    data class MillingItem(
        val milling: MillingRecord,
        val maxLedgerId: Long
    ) : HistoryItem() {
        override val sortDate: String get() = milling.date ?: ""
        override val sortSeq: Long get() = maxLedgerId
    }
}

/**
 * Aggregated period figures for Summary and plain-text Report.
 * Nullable totals preserve the distinction between 0 and "not counted" (no counted entries).
 */
data class PeriodSummary(
    val startDate: String,
    val endDate: String,
    val paddyInKg: Double?,
    val paddyInBags: Long?,
    val riceInKg: Double?,
    val riceInBags: Long?,
    val riceOutKg: Double?,
    val brokenProducedKg: Double?,
    val brokenOutKg: Double?,
    val huskOutBags: Long?,
    val millingCount: Long,
    val millingPaddyKg: Double?,
    val millingPaddyBags: Long?,
    val millingRiceKg: Double?,
    val millingBrokenKg: Double?,
    val millingHuskBags: Long?,
    val millingUnitsUsed: Double?,
    val serviceCount: Long,
    val balances: StockBalances,
    val milledSinceLastServiceKg: Double,
    val millingSessions: List<MillingRecord> = emptyList()
)

/**
 * Outcome wrapper for repository writes and validations.
 */
sealed class OpResult<out T> {
    data class Success<T>(val data: T) : OpResult<T>()
    data class Error(val message: String) : OpResult<Nothing>()
}

enum class NoticePriority(val dbValue: String) {
    NORMAL("NORMAL"),
    URGENT("URGENT");

    companion object {
        fun fromDb(value: String?): NoticePriority =
            if (value == URGENT.dbValue) URGENT else NORMAL
    }
}

enum class NoticeStatus(val dbValue: String) {
    OPEN("OPEN"),
    FULFILLED("FULFILLED");

    companion object {
        fun fromDb(value: String?): NoticeStatus =
            if (value == FULFILLED.dbValue) FULFILLED else OPEN
    }
}

data class StoreNotice(
    val id: String,
    val title: String,
    val note: String? = null,
    val priority: NoticePriority = NoticePriority.NORMAL,
    val status: NoticeStatus = NoticeStatus.OPEN,
    val createdBy: String? = null,
    val createdAt: Long = 0L,
    val updatedAt: Long = 0L,
    val resolvedBy: String? = null,
    val resolvedAt: Long? = null,
    val resolvedNote: String? = null
)

/**
 * Standalone kWh electricity meter reading (separate from milling-session meter readings).
 * Supports a single date (endDate == null) or a date range (startDate..endDate).
 */
data class MeterReading(
    val id: String,
    val startDate: String,
    val endDate: String? = null,
    val meterStart: Double? = null,
    val meterEnd: Double? = null,
    val kwh: Double,
    val riceKg: Double? = null,
    val note: String? = null,
    val updatedAt: Long = 0L
)

/**
 * Unified reading displayed in the kWh Meter bar and Meter Reading screen,
 * combining milling-session meter readings and standalone meter readings.
 */
data class KwhDisplayReading(
    val key: String,
    val isFromMilling: Boolean,
    val millingId: Long? = null,
    val standaloneId: String? = null,
    val startDate: String?,
    val endDate: String?,
    val meterStart: Double?,
    val meterEnd: Double?,
    val kwh: Double,
    val riceKg: Double? = null,
    val note: String? = null,
    val updatedAt: Long = 0L
)

enum class AramayaNeedStatus(val dbValue: String) {
    OPEN("OPEN"),
    FULFILLED("FULFILLED");

    companion object {
        fun fromDb(value: String?): AramayaNeedStatus =
            if (value == FULFILLED.dbValue) FULFILLED else OPEN
    }
}

/**
 * One rice-needed request entry for the Aramaya Rice Needs Dashboard.
 */
data class AramayaRiceNeed(
    val id: String,
    val kg: Double,
    val date: String? = null,
    val note: String? = null,
    val updatedAt: Long = 0L,
    val status: AramayaNeedStatus = AramayaNeedStatus.OPEN,
    val priority: NoticePriority = NoticePriority.NORMAL,
    val dueDate: String? = null,
    val variety: String? = null,
    val requestedBy: String? = null,
    val fulfilledKg: Double? = null,
    val fulfilledDate: String? = null,
    val fulfilledBy: String? = null,
    val fulfilledAt: Long? = null,
    val fulfilledNote: String? = null
) {
    val remainingKg: Double
        get() = if (status == AramayaNeedStatus.FULFILLED) 0.0
        else (kg - (fulfilledKg ?: 0.0)).coerceAtLeast(0.0)
}

data class AramayaRiceMeterState(
    val needs: List<AramayaRiceNeed>,
    val totalNeededKg: Double,
    val totalSentKg: Double,
    val pendingCount: Int = 0,
    val pendingRemainingKg: Double = 0.0,
    val fulfilledCount: Int = 0,
    val fulfilledThisMonthKg: Double = 0.0,
    val storeRiceKg: Double = 0.0,
    val hasUrgentOpen: Boolean = false,
    val overdueCount: Int = 0
) {
    /** Positive = surplus shipped beyond target; negative = still needed. */
    val balanceKg: Double get() = totalSentKg - totalNeededKg
}
