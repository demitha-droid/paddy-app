package com.temple.paddystore.report

import android.content.Context
import com.temple.paddystore.R
import com.temple.paddystore.data.StoreRepository
import com.temple.paddystore.model.PeriodSummary
import com.temple.paddystore.model.WeightUnit
import com.temple.paddystore.util.Formatters
import com.temple.paddystore.util.LocaleHelper
import java.time.LocalDate
import java.time.Year
import java.time.YearMonth
import java.time.format.DateTimeFormatter
import java.util.Locale

/**
 * Builds the plain-text stock report for the current month and current year plus store stock.
 */
object ReportGenerator {

    fun generateCurrentReport(repository: StoreRepository, context: Context? = null): String {
        val locale = context?.let { LocaleHelper.getAppLocale(it) } ?: Locale.US
        val unit = context?.let { LocaleHelper.getWeightUnit(it) } ?: WeightUnit.KG
        val monthTitleFormat = DateTimeFormatter.ofPattern("MMMM yyyy", locale)

        fun fmtW(kg: Double): String = Formatters.formatWeightWithUnit(kg, unit, context)

        val nowMonth = YearMonth.now()
        val nowYear = Year.now()

        val monthStart = nowMonth.atDay(1).toString()
        val monthEnd = nowMonth.atEndOfMonth().toString()
        val yearStart = nowYear.atDay(1).toString()
        val yearEnd = nowYear.atMonth(12).atEndOfMonth().toString()

        val monthSummary = repository.getPeriodSummary(monthStart, monthEnd)
        val yearSummary = repository.getPeriodSummary(yearStart, yearEnd)
        val balances = yearSummary.balances

        val sb = StringBuilder(1024)
        sb.appendLine(
            context?.getString(R.string.report_header_title) ?: "PADDY STORE - STOCK REPORT"
        )
        sb.appendLine(
            context?.getString(R.string.report_generated, LocalDate.now().toString())
                ?: "Generated: ${LocalDate.now()}"
        )
        sb.appendLine("========================================")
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
        fun fmtW(kg: Double): String = Formatters.formatWeightWithUnit(kg, unit, context)

        sb.appendLine(title)
        sb.appendLine("----------------------------------------")
        sb.appendLine(
            context?.getString(
                R.string.report_paddy_in,
                fmtW(s.paddyInKg),
                Formatters.formatBags(s.paddyInBags)
            ) ?: "Paddy In: ${fmtW(s.paddyInKg)} (${Formatters.formatBags(s.paddyInBags)} bags)"
        )
        val riceInBagsSuffix = if (s.riceInBags > 0L) {
            if (context != null) {
                " (${context.getString(R.string.stock_bags_fmt, Formatters.formatBags(s.riceInBags))})"
            } else {
                " (${Formatters.formatBags(s.riceInBags)} bags)"
            }
        } else ""
        sb.appendLine(
            context?.getString(R.string.report_rice_in, fmtW(s.riceInKg), riceInBagsSuffix)
                ?: "Rice In (Offering): ${fmtW(s.riceInKg)}$riceInBagsSuffix"
        )
        sb.appendLine(
            context?.getString(R.string.report_rice_out, fmtW(s.riceOutKg))
                ?: "Rice Out: ${fmtW(s.riceOutKg)}"
        )
        sb.appendLine(
            context?.getString(
                R.string.report_broken_totals,
                fmtW(s.brokenProducedKg),
                fmtW(s.brokenOutKg)
            ) ?: "Rice Dust Totals: Produced ${fmtW(s.brokenProducedKg)} | Out ${fmtW(s.brokenOutKg)}"
        )
        sb.appendLine(
            context?.getString(R.string.report_husk_out, Formatters.formatBags(s.huskOutBags))
                ?: "Husk Out: ${Formatters.formatBags(s.huskOutBags)} bags"
        )
        sb.appendLine(
            context?.getString(
                R.string.report_milling_totals,
                s.millingCount.toString(),
                fmtW(s.millingPaddyKg),
                Formatters.formatBags(s.millingPaddyBags),
                fmtW(s.millingRiceKg),
                fmtW(s.millingBrokenKg),
                Formatters.formatBags(s.millingHuskBags)
            ) ?: "Milling Totals (${s.millingCount} runs): " +
                "Paddy ${fmtW(s.millingPaddyKg)} (${Formatters.formatBags(s.millingPaddyBags)} bags) -> " +
                "Rice ${fmtW(s.millingRiceKg)}, " +
                "Rice Dust ${fmtW(s.millingBrokenKg)}, " +
                "Husk ${Formatters.formatBags(s.millingHuskBags)} bags"
        )
        if (s.serviceCount > 0L) {
            sb.appendLine(
                context?.getString(R.string.report_services_done, s.serviceCount.toString())
                    ?: "Machine Services Performed: ${s.serviceCount}"
            )
        }
    }
}
