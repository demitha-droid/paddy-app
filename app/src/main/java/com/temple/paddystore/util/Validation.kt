package com.temple.paddystore.util

import android.content.Context
import com.temple.paddystore.R
import com.temple.paddystore.model.WeightUnit
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.time.format.DateTimeParseException
import java.time.format.ResolverStyle
import java.util.Locale
import kotlin.math.abs
import kotlin.math.roundToLong

/**
 * Input parsing and bounds validation rules shared across forms, repository, and backup restore.
 */
object Validation {
    const val MAX_KG: Double = 1_000_000.0
    const val MAX_TONS: Double = 1_000.0
    const val MAX_BAGS: Long = 100_000L
    const val MAX_KWH: Double = 10_000_000.0
    const val EPSILON: Double = 1e-6

    private val strictIsoDate: DateTimeFormatter =
        DateTimeFormatter.ofPattern("uuuu-MM-dd", Locale.US)
            .withResolverStyle(ResolverStyle.STRICT)

    fun roundKg(value: Double): Double {
        if (!value.isFinite()) return 0.0
        val rounded = (value * 1000.0).roundToLong() / 1000.0
        return if (abs(rounded) < EPSILON) 0.0 else rounded
    }

    fun isValidIsoDate(raw: String): Boolean {
        val trimmed = raw.trim()
        if (trimmed.length != 10) return false
        return try {
            LocalDate.parse(trimmed, strictIsoDate)
            true
        } catch (_: DateTimeParseException) {
            false
        }
    }

    fun parseDate(raw: String, label: String, context: Context? = null): ParseResult<String> {
        val trimmed = raw.trim()
        if (trimmed.isEmpty()) {
            return ParseResult.Err(msg(context, R.string.err_required, "$label is required.", label))
        }
        if (!isValidIsoDate(trimmed)) {
            return ParseResult.Err(
                msg(
                    context,
                    R.string.err_date_format,
                    "$label must be a valid date in yyyy-MM-dd format.",
                    label
                )
            )
        }
        return ParseResult.Ok(trimmed)
    }

    fun parsePositiveKg(raw: String, label: String, context: Context? = null): ParseResult<Double> {
        return parseWeight(raw, label, WeightUnit.KG, allowZero = false, allowEmptyAsZero = false, context = context)
    }

    fun parseNonNegativeKg(
        raw: String,
        label: String,
        allowEmptyAsZero: Boolean = false,
        context: Context? = null
    ): ParseResult<Double> {
        return parseWeight(raw, label, WeightUnit.KG, allowZero = true, allowEmptyAsZero = allowEmptyAsZero, context = context)
    }

    fun parsePositiveWeight(
        raw: String,
        label: String,
        unit: WeightUnit,
        context: Context? = null
    ): ParseResult<Double> {
        return parseWeight(raw, label, unit, allowZero = false, allowEmptyAsZero = false, context = context)
    }

    fun parseNonNegativeWeight(
        raw: String,
        label: String,
        unit: WeightUnit,
        allowEmptyAsZero: Boolean = false,
        context: Context? = null
    ): ParseResult<Double> {
        return parseWeight(raw, label, unit, allowZero = true, allowEmptyAsZero = allowEmptyAsZero, context = context)
    }

    private fun parseWeight(
        raw: String,
        label: String,
        unit: WeightUnit,
        allowZero: Boolean,
        allowEmptyAsZero: Boolean,
        context: Context?
    ): ParseResult<Double> {
        val trimmed = raw.trim()
        if (trimmed.isEmpty()) {
            return if (allowEmptyAsZero) {
                ParseResult.Ok(0.0)
            } else {
                ParseResult.Err(msg(context, R.string.err_required, "$label is required.", label))
            }
        }
        val parsed = trimmed.toDoubleOrNull()
            ?: return ParseResult.Err(msg(context, R.string.err_valid_number, "$label must be a valid number.", label))
        if (!parsed.isFinite()) {
            return ParseResult.Err(msg(context, R.string.err_valid_number, "$label must be a valid number.", label))
        }
        if (parsed < 0.0) {
            return ParseResult.Err(msg(context, R.string.err_negative, "$label cannot be negative.", label))
        }

        val maxDecimals = if (unit == WeightUnit.TONS) 6 else 3
        val dotIdx = trimmed.indexOf('.')
        if (dotIdx >= 0 && trimmed.length - dotIdx - 1 > maxDecimals) {
            val resId = if (unit == WeightUnit.TONS) R.string.err_decimal_places_tons else R.string.err_decimal_places
            val fallback = "$label can have at most $maxDecimals decimal places."
            return ParseResult.Err(msg(context, resId, fallback, label))
        }

        val kgValue = if (unit == WeightUnit.TONS) parsed * 1000.0 else parsed
        if (kgValue > MAX_KG + EPSILON) {
            return if (unit == WeightUnit.TONS) {
                val maxTonsStr = Formatters.formatTonsExact(MAX_KG)
                ParseResult.Err(
                    msg(context, R.string.err_max_tons, "$label cannot exceed $maxTonsStr tons.", label, maxTonsStr)
                )
            } else {
                val maxStr = Formatters.formatKg(MAX_KG)
                ParseResult.Err(msg(context, R.string.err_max_kg, "$label cannot exceed $maxStr kg.", label, maxStr))
            }
        }

        val roundedKg = roundKg(kgValue)
        if (!allowZero && roundedKg <= 0.0) {
            return ParseResult.Err(msg(context, R.string.err_gt_zero, "$label must be greater than 0.", label))
        }
        return ParseResult.Ok(roundedKg)
    }

    fun parsePositiveBags(raw: String, label: String, context: Context? = null): ParseResult<Long> {
        return parseBags(raw, label, allowZero = false, allowEmptyAsZero = false, context = context)
    }

    fun parseNonNegativeBags(
        raw: String,
        label: String,
        allowEmptyAsZero: Boolean = false,
        context: Context? = null
    ): ParseResult<Long> {
        return parseBags(raw, label, allowZero = true, allowEmptyAsZero = allowEmptyAsZero, context = context)
    }

    private fun parseBags(
        raw: String,
        label: String,
        allowZero: Boolean,
        allowEmptyAsZero: Boolean,
        context: Context?
    ): ParseResult<Long> {
        val trimmed = raw.trim()
        if (trimmed.isEmpty()) {
            return if (allowEmptyAsZero) {
                ParseResult.Ok(0L)
            } else {
                ParseResult.Err(msg(context, R.string.err_required, "$label is required.", label))
            }
        }
        val parsed = trimmed.toLongOrNull()
            ?: return ParseResult.Err(msg(context, R.string.err_whole_number, "$label must be a whole number.", label))
        if (parsed < 0L) {
            return ParseResult.Err(msg(context, R.string.err_negative, "$label cannot be negative.", label))
        }
        if (!allowZero && parsed == 0L) {
            return ParseResult.Err(msg(context, R.string.err_gt_zero, "$label must be greater than 0.", label))
        }
        if (parsed > MAX_BAGS) {
            val maxStr = Formatters.formatBags(MAX_BAGS)
            return ParseResult.Err(
                msg(context, R.string.err_max_bags, "$label cannot exceed $maxStr bags.", label, maxStr)
            )
        }
        return ParseResult.Ok(parsed)
    }

    fun parseRequiredText(
        raw: String,
        label: String,
        maxLen: Int = 120,
        context: Context? = null
    ): ParseResult<String> {
        val trimmed = raw.trim()
        if (trimmed.isEmpty()) {
            return ParseResult.Err(msg(context, R.string.err_required, "$label is required.", label))
        }
        if (trimmed.length > maxLen) {
            return ParseResult.Err(
                msg(context, R.string.err_max_len, "$label cannot exceed $maxLen characters.", label, maxLen.toString())
            )
        }
        return ParseResult.Ok(trimmed)
    }

    fun parseOptionalText(raw: String, maxLen: Int = 200): String? {
        val trimmed = raw.trim()
        if (trimmed.isEmpty()) return null
        return if (trimmed.length <= maxLen) trimmed else trimmed.substring(0, maxLen)
    }

    fun parseOptionalDate(raw: String, label: String, context: Context? = null): ParseResult<String?> {
        val trimmed = raw.trim()
        if (trimmed.isEmpty()) return ParseResult.Ok(null)
        return when (val r = parseDate(trimmed, label, context)) {
            is ParseResult.Ok -> ParseResult.Ok(r.value)
            is ParseResult.Err -> r
        }
    }

    fun parseOptionalNonNegativeWeight(
        raw: String,
        label: String,
        unit: WeightUnit,
        context: Context? = null
    ): ParseResult<Double?> {
        val trimmed = raw.trim()
        if (trimmed.isEmpty()) return ParseResult.Ok(null)
        return when (val r = parseNonNegativeWeight(trimmed, label, unit, allowEmptyAsZero = false, context = context)) {
            is ParseResult.Ok -> ParseResult.Ok(r.value)
            is ParseResult.Err -> r
        }
    }

    fun parseOptionalNonNegativeBags(
        raw: String,
        label: String,
        context: Context? = null
    ): ParseResult<Long?> {
        val trimmed = raw.trim()
        if (trimmed.isEmpty()) return ParseResult.Ok(null)
        return when (val r = parseNonNegativeBags(trimmed, label, allowEmptyAsZero = false, context = context)) {
            is ParseResult.Ok -> ParseResult.Ok(r.value)
            is ParseResult.Err -> r
        }
    }

    fun parseOptionalMeterReading(
        raw: String,
        label: String,
        context: Context? = null
    ): ParseResult<Double?> {
        val trimmed = raw.trim()
        if (trimmed.isEmpty()) return ParseResult.Ok(null)
        val parsed = trimmed.toDoubleOrNull()
            ?: return ParseResult.Err(msg(context, R.string.err_valid_number, "$label must be a valid number.", label))
        if (!parsed.isFinite()) {
            return ParseResult.Err(msg(context, R.string.err_valid_number, "$label must be a valid number.", label))
        }
        if (parsed < 0.0) {
            return ParseResult.Err(msg(context, R.string.err_negative, "$label cannot be negative.", label))
        }
        if (parsed > MAX_KWH + EPSILON) {
            val maxStr = Formatters.formatKg(MAX_KWH)
            return ParseResult.Err(msg(context, R.string.err_max_kwh, "$label cannot exceed $maxStr kWh.", label, maxStr))
        }
        val dotIdx = trimmed.indexOf('.')
        if (dotIdx >= 0 && trimmed.length - dotIdx - 1 > 3) {
            return ParseResult.Err(msg(context, R.string.err_decimal_places, "$label can have at most 3 decimal places.", label))
        }
        return ParseResult.Ok(roundKg(parsed))
    }

    private fun msg(context: Context?, resId: Int, fallback: String, vararg args: Any): String {
        return context?.getString(resId, *args) ?: fallback
    }
}

sealed class ParseResult<out T> {
    data class Ok<T>(val value: T) : ParseResult<T>()
    data class Err(val message: String) : ParseResult<Nothing>()
}
