package com.temple.paddystore.util

import android.content.Context
import com.temple.paddystore.R
import com.temple.paddystore.model.WeightUnit
import java.math.BigDecimal
import java.text.DecimalFormat
import java.text.DecimalFormatSymbols
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale
import kotlin.math.abs

/**
 * Formatting helpers for weights (kg and metric tons), bag counts, dates, and timestamps.
 */
object Formatters {
    private val kgFormat = DecimalFormat("#,##0.###", DecimalFormatSymbols(Locale.US))
    private val tonsFormat = DecimalFormat("#,##0.00", DecimalFormatSymbols(Locale.US))
    private val tonsExactFormat = DecimalFormat("#,##0.######", DecimalFormatSymbols(Locale.US))
    private val intFormat = DecimalFormat("#,##0", DecimalFormatSymbols(Locale.US))
    private val dateFormatter = DateTimeFormatter.ofPattern("uuuu-MM-dd", Locale.US)
    private val timestampFormatter = DateTimeFormatter.ofPattern("yyyy-MM-dd HH:mm:ss", Locale.US)

    fun todayIso(): String = LocalDate.now().format(dateFormatter)

    fun formatHeaderDate(locale: Locale, date: LocalDate = LocalDate.now()): String {
        val fmt = DateTimeFormatter.ofPattern("EEE, d MMM yyyy", locale)
        return date.format(fmt)
    }

    fun formatKg(kg: Double): String {
        val clean = Validation.roundKg(kg)
        return kgFormat.format(clean)
    }

    fun formatSignedKg(kg: Double): String {
        val clean = Validation.roundKg(kg)
        return when {
            clean > 0.0 -> "+${kgFormat.format(clean)}"
            clean < 0.0 -> "-${kgFormat.format(abs(clean))}"
            else -> "0"
        }
    }

    fun formatTons(kg: Double): String {
        val tons = Validation.roundKg(kg) / 1000.0
        return tonsFormat.format(tons)
    }

    fun formatTonsExact(kg: Double): String {
        val clean = Validation.roundKg(kg)
        return tonsExactFormat.format(clean / 1000.0)
    }

    fun unitLabel(unit: WeightUnit, context: Context? = null): String {
        return when (unit) {
            WeightUnit.KG -> context?.getString(R.string.unit_kg) ?: "kg"
            WeightUnit.TONS -> context?.getString(R.string.unit_tons) ?: "tons"
        }
    }

    fun formatWeightValue(kg: Double, unit: WeightUnit): String {
        return when (unit) {
            WeightUnit.KG -> formatKg(kg)
            WeightUnit.TONS -> formatTonsExact(kg)
        }
    }

    fun formatWeightWithUnit(kg: Double, unit: WeightUnit, context: Context? = null): String {
        return "${formatWeightValue(kg, unit)} ${unitLabel(unit, context)}"
    }

    fun formatSignedWeightWithUnit(kg: Double, unit: WeightUnit, context: Context? = null): String {
        val clean = Validation.roundKg(kg)
        val num = when (unit) {
            WeightUnit.KG -> formatSignedKg(clean)
            WeightUnit.TONS -> {
                val tons = clean / 1000.0
                when {
                    tons > 0.0 -> "+${tonsExactFormat.format(tons)}"
                    tons < 0.0 -> "-${tonsExactFormat.format(abs(tons))}"
                    else -> "0"
                }
            }
        }
        return "$num ${unitLabel(unit, context)}"
    }

    fun formatBags(bags: Long): String = intFormat.format(bags)

    fun formatSignedBags(bags: Long): String {
        return when {
            bags > 0L -> "+${intFormat.format(bags)}"
            bags < 0L -> "-${intFormat.format(abs(bags))}"
            else -> "0"
        }
    }

    fun formatPlainKgForInput(kg: Double): String {
        val clean = Validation.roundKg(kg)
        return if (clean == clean.toLong().toDouble()) {
            clean.toLong().toString()
        } else {
            clean.toString()
        }
    }

    fun formatPlainWeightForInput(kg: Double, unit: WeightUnit): String {
        val clean = Validation.roundKg(kg)
        return when (unit) {
            WeightUnit.KG -> formatPlainKgForInput(clean)
            WeightUnit.TONS -> {
                if (clean == 0.0) "0"
                else BigDecimal.valueOf(clean).divide(BigDecimal(1000)).stripTrailingZeros().toPlainString()
            }
        }
    }

    fun formatEpochMillis(epochMillis: Long): String {
        return Instant.ofEpochMilli(epochMillis)
            .atZone(ZoneId.systemDefault())
            .format(timestampFormatter)
    }

    fun formatDateRange(startDate: String?, endDate: String?): String {
        val s = startDate?.trim().orEmpty()
        val e = endDate?.trim().orEmpty()
        return when {
            s.isEmpty() && e.isEmpty() -> "—"
            s.isEmpty() -> e
            e.isEmpty() || s == e -> s
            else -> "$s – $e"
        }
    }

    fun formatApproxBags(kg: Double): Long {
        val clean = Validation.roundKg(kg)
        return if (clean <= 0.0) 0L else kotlin.math.round(clean / 50.0).toLong()
    }

    fun formatKwh(kwh: Double): String = "${formatKg(kwh)} kWh"
}
