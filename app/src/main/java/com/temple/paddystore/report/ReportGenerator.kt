package com.temple.paddystore.report

import android.content.Context
import com.temple.paddystore.R
import com.temple.paddystore.data.StoreRepository
import com.temple.paddystore.model.PeriodSummary
import com.temple.paddystore.model.WeightUnit
import com.temple.paddystore.util.Formatters
import com.temple.paddystore.util.LocaleHelper
import java.time.DayOfWeek
import java.time.LocalDate
import java.time.Year
import java.time.YearMonth
import java.time.format.DateTimeFormatter
import java.time.temporal.TemporalAdjusters
import java.util.Locale

/**
 * Builds the plain-text stock report for Today, This Week (with date range),
 * This Month, and This Year, plus current store balances and milling session date ranges.
 */
object ReportGenerator {

    fun currentWeekRange(today: LocalDate = LocalDate.now()): Pair<LocalDate, LocalDate> {
        val start = today.with(TemporalAdjusters.previousOrSame(DayOfWeek.MONDAY))
        val end = start.plusDays(6)
        return start to end
    }

    fun generateCurrentReport(repository: StoreRepository, context: Context? = null): String {
        val locale = context?.let { LocaleHelper.getAppLocale(it) } ?: Locale.US
        val unit = context?.let { LocaleHelper.getWeightUnit(it) } ?: WeightUnit.KG
        val monthTitleFormat = DateTimeFormatter.ofPattern("MMMM yyyy", locale)

        fun fmtW(kg: Double): String = Formatters.formatWeightWithUnit(kg, unit, context)

        val today = LocalDate.now()
        val (weekStart, weekEnd) = currentWeekRange(today)
        val nowMonth = YearMonth.from(today)
        val nowYear = Year.from(today)

        val todaySummary = repository.getPeriodSummary(today.toString(), today.toString())
        val weekSummary = repository.getPeriodSummary(weekStart.toString(), weekEnd.toString())
        val monthSummary = repository.getPeriodSummary(
            nowMonth.atDay(1).toString(),
            nowMonth.atEndOfMonth().toString()
        )
        val yearSummary = repository.getPeriodSummary(
            nowYear.atDay(1).toString(),
            nowYear.atMonth(12).atEndOfMonth().toString()
        )
        val balances = yearSummary.balances

        val sb = StringBuilder(2048)
        sb.appendLine(
            context?.getString(R.string.report_header_title) ?: "PADDY STORE - STOCK REPORT"
        )
        sb.appendLine(
            context?.getString(R.string.report_generated, today.toString())
                ?: "Generated: $today"
        )
        sb.appendLine("========================================")
        sb.appendLine()

        appendPeriodBlock(
            sb,
            context?.getString(R.string.report_today, today.toString()) ?: "TODAY ($today)",
            todaySummary,
            unit,
            context
        )
        sb.appendLine()

        val weekRangeText = Formatters.formatDateRange(weekStart.toString(), weekEnd.toString())
        appendPeriodBlock(
            sb,
            context?.getString(R.string.report_this_week, weekRangeText)
                ?: "THIS WEEK ($weekRangeText)",
            weekSummary,
            unit,
            context
        )
        sb.appendLine()

        val monthLabel = nowMonth.format(monthTitleFormat)
        appendPeriodBlock(
            sb,
            context?.getString(R.string.report_current_month, monthLabel)
                ?: "CURRENT MONTH ($monthLabel)",
            monthSummary,
            unit,
            context
        )
        sb.appendLine()

        val yearLabel = nowYear.value.toString()
        appendPeriodBlock(
            sb,
            context?.getString(R.string.report_current_year, yearLabel)
                ?: "CURRENT YEAR ($yearLabel)",
            yearSummary,
            unit,
            context
        )
        sb.appendLine()

        sb.appendLine(
            context?.getString(R.string.report_current_stock) ?: "CURRENT STORE STOCK"
        )
        sb.appendLine("----------------------------------------")
        sb.appendLine(
            context?.getString(
                R.string.report_bal_paddy,
                fmtW(balances.paddyKg),
                Formatters.formatBags(balances.paddyBags)
            ) ?: "Paddy: ${fmtW(balances.paddyKg)} (${Formatters.formatBags(balances.paddyBags)} bags)"
        )
        sb.appendLine(
            context?.getString(R.string.report_bal_rice, fmtW(balances.riceKg))
                ?: "Rice: ${fmtW(balances.riceKg)}"
        )
        sb.appendLine(
            context?.getString(R.string.report_bal_broken, fmtW(balances.brokenKg))
                ?: "Rice Dust: ${fmtW(balances.brokenKg)}"
        )
        sb.appendLine(
            context?.getString(R.string.report_bal_husk, Formatters.formatBags(balances.huskBags))
                ?: "Husk: ${Formatters.formatBags(balances.huskBags)} bags"
        )
        val serviceLine = if (unit == WeightUnit.TONS) {
            context?.getString(
                R.string.milled_since_service_tons_only,
                Formatters.formatTonsExact(yearSummary.milledSinceLastServiceKg)
            ) ?: "Milled since last machine service: ${Formatters.formatTonsExact(yearSummary.milledSinceLastServiceKg)} tons"
        } else {
            context?.getString(
                R.string.milled_since_service,
                Formatters.formatKg(yearSummary.milledSinceLastServiceKg),
                Formatters.formatTons(yearSummary.milledSinceLastServiceKg)
            ) ?: "Milled since last machine service: ${Formatters.formatKg(yearSummary.milledSinceLastServiceKg)} kg (${Formatters.formatTons(yearSummary.milledSinceLastServiceKg)} tons)"
        }
        sb.appendLine(serviceLine)

        return sb.toString().trimEnd()
    }

    private fun appendPeriodBlock(
        sb: StringBuilder,
        title: String,
        s: PeriodSummary,
        unit: WeightUnit,
        context: Context?
    ) {
        val notCounted = context?.getString(R.string.label_not_counted) ?: "not counted"
        val bagsWord = context?.getString(R.string.unit_bags) ?: "bags"
        fun fmtWOpt(kg: Double?): String = kg?.let { Formatters.formatWeightWithUnit(it, unit, context) } ?: notCounted
        fun fmtBOpt(bags: Long?): String = bags?.let { "${Formatters.formatBags(it)} $bagsWord" } ?: notCounted
        fun fmtKwhOpt(u: Double?): String = u?.let { Formatters.formatKwh(it) } ?: notCounted

        sb.appendLine(title)
        sb.appendLine("----------------------------------------")
        sb.appendLine(
            context?.getString(
                R.string.report_paddy_in_opt,
                fmtWOpt(s.paddyInKg),
                fmtBOpt(s.paddyInBags)
            ) ?: "Paddy In: ${fmtWOpt(s.paddyInKg)} (${fmtBOpt(s.paddyInBags)})"
        )
        val riceInBagsSuffix = if (s.riceInBags != null) " (${fmtBOpt(s.riceInBags)})" else ""
        sb.appendLine(
            context?.getString(R.string.report_rice_in, fmtWOpt(s.riceInKg), riceInBagsSuffix)
                ?: "Rice In (Offering): ${fmtWOpt(s.riceInKg)}$riceInBagsSuffix"
        )
        sb.appendLine(
            context?.getString(R.string.report_rice_out, fmtWOpt(s.riceOutKg))
                ?: "Rice Out: ${fmtWOpt(s.riceOutKg)}"
        )
        sb.appendLine(
            context?.getString(
                R.string.report_broken_totals,
                fmtWOpt(s.brokenProducedKg),
                fmtWOpt(s.brokenOutKg)
            ) ?: "Rice Dust Totals: Produced ${fmtWOpt(s.brokenProducedKg)} | Out ${fmtWOpt(s.brokenOutKg)}"
        )
        sb.appendLine(
            context?.getString(R.string.report_husk_totals_opt, fmtBOpt(s.millingHuskBags), fmtBOpt(s.huskOutBags))
                ?: "Husk: Produced ${fmtBOpt(s.millingHuskBags)} | Out ${fmtBOpt(s.huskOutBags)}"
        )
        sb.appendLine(
            context?.getString(
                R.string.report_milling_totals_opt,
                s.millingCount.toString(),
                fmtWOpt(s.millingPaddyKg),
                fmtBOpt(s.millingPaddyBags),
                fmtWOpt(s.millingRiceKg),
                fmtWOpt(s.millingBrokenKg),
                fmtBOpt(s.millingHuskBags)
            ) ?: "Milling Totals (${s.millingCount} sessions): Paddy ${fmtWOpt(s.millingPaddyKg)} (${fmtBOpt(s.millingPaddyBags)}) -> Rice ${fmtWOpt(s.millingRiceKg)}, Rice Dust ${fmtWOpt(s.millingBrokenKg)}, Husk ${fmtBOpt(s.millingHuskBags)}"
        )
        sb.appendLine(
            context?.getString(R.string.report_meter_units, fmtKwhOpt(s.millingUnitsUsed))
                ?: "Electricity Meter Units Used: ${fmtKwhOpt(s.millingUnitsUsed)}"
        )
        for (m in s.millingSessions) {
            val range = Formatters.formatDateRange(m.date, m.endDate)
            val varTag = if (!m.variety.isNullOrBlank()) " [${m.variety}]" else ""
            val unitsTag = m.unitsUsed?.let { " | ${Formatters.formatKwh(it)}" } ?: ""
            sb.appendLine(
                "  • $range$varTag: ${fmtWOpt(m.paddyKg)} -> Rice ${fmtWOpt(m.riceKg)}, Dust ${fmtWOpt(m.brokenKg)}, Husk ${fmtBOpt(m.huskBags)}$unitsTag"
            )
        }
        if (s.serviceCount > 0L) {
            sb.appendLine(
                context?.getString(R.string.report_services_done, s.serviceCount.toString())
                    ?: "Machine Services Performed: ${s.serviceCount}"
            )
        }
    }
}
