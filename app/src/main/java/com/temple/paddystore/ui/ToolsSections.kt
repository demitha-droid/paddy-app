package com.temple.paddystore.ui

import android.content.Context
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.widget.Button
import android.widget.TextView
import androidx.core.content.ContextCompat
import androidx.recyclerview.widget.LinearLayoutManager
import androidx.recyclerview.widget.RecyclerView
import com.temple.paddystore.R
import com.temple.paddystore.backup.AutoBackupManager
import com.temple.paddystore.data.StoreRepository
import com.temple.paddystore.model.HistoryItem
import com.temple.paddystore.model.LedgerKind
import com.temple.paddystore.model.WeightUnit
import com.temple.paddystore.report.ReportGenerator
import com.temple.paddystore.util.Formatters
import com.temple.paddystore.util.LocaleHelper
import java.time.Year
import java.time.YearMonth
import java.time.format.DateTimeFormatter

class SummarySection(
    private val context: Context,
    parent: ViewGroup,
    private val repo: StoreRepository
) : SectionController {

    override val rootView: View =
        LayoutInflater.from(context).inflate(R.layout.section_summary, parent, false)

    private var isYearly = false
    private var selectedMonth: YearMonth = YearMonth.now()
    private var selectedYear: Year = Year.now()
    private val monthFmt = DateTimeFormatter.ofPattern("MMMM yyyy", LocaleHelper.getAppLocale(context))

    private val btnMonthly: TextView = rootView.findViewById(R.id.btn_summary_monthly)
    private val btnYearly: TextView = rootView.findViewById(R.id.btn_summary_yearly)
    private val btnPrev: Button = rootView.findViewById(R.id.btn_summary_prev)
    private val btnNext: Button = rootView.findViewById(R.id.btn_summary_next)
    private val periodLabel: TextView = rootView.findViewById(R.id.summary_period_label)

    private val paddyInText: TextView = rootView.findViewById(R.id.sum_paddy_in)
    private val riceInText: TextView = rootView.findViewById(R.id.sum_rice_in)
    private val riceOutText: TextView = rootView.findViewById(R.id.sum_rice_out)
    private val brokenTotalsText: TextView = rootView.findViewById(R.id.sum_broken_totals)
    private val huskOutText: TextView = rootView.findViewById(R.id.sum_husk_out)

    private val millingRunsText: TextView = rootView.findViewById(R.id.sum_milling_runs)
    private val millingPaddyText: TextView = rootView.findViewById(R.id.sum_milling_paddy)
    private val millingOutputsText: TextView = rootView.findViewById(R.id.sum_milling_outputs)

    private val balPaddyText: TextView = rootView.findViewById(R.id.sum_bal_paddy)
    private val balRiceText: TextView = rootView.findViewById(R.id.sum_bal_rice)
    private val balBrokenText: TextView = rootView.findViewById(R.id.sum_bal_broken)
    private val balHuskText: TextView = rootView.findViewById(R.id.sum_bal_husk)
    private val serviceMeterText: TextView = rootView.findViewById(R.id.sum_service_meter)

    init {
        btnMonthly.setOnClickListener {
            if (isYearly) {
                isYearly = false
                refresh()
            }
        }
        btnYearly.setOnClickListener {
            if (!isYearly) {
                isYearly = true
                refresh()
            }
        }
        btnPrev.setOnClickListener {
            if (isYearly) {
                selectedYear = selectedYear.minusYears(1)
            } else {
                selectedMonth = selectedMonth.minusMonths(1)
            }
            refresh()
        }
        btnNext.setOnClickListener {
            if (isYearly) {
                selectedYear = selectedYear.plusYears(1)
            } else {
                selectedMonth = selectedMonth.plusMonths(1)
            }
            refresh()
        }
    }

    private fun updateToggleStyle() {
        val activeBg = R.drawable.bg_tab_active
        val inactiveBg = R.drawable.bg_tab_inactive
        val activeFg = ContextCompat.getColor(context, R.color.text_on_primary)
        val inactiveFg = ContextCompat.getColor(context, R.color.text_primary)

        btnMonthly.setBackgroundResource(if (!isYearly) activeBg else inactiveBg)
        btnMonthly.setTextColor(if (!isYearly) activeFg else inactiveFg)
        btnYearly.setBackgroundResource(if (isYearly) activeBg else inactiveBg)
        btnYearly.setTextColor(if (isYearly) activeFg else inactiveFg)
    }

    override fun refresh() {
        updateToggleStyle()

        val unit = LocaleHelper.getWeightUnit(context)
        fun fmtW(kg: Double): String = Formatters.formatWeightWithUnit(kg, unit, context)

        val start: String
        val end: String
        if (isYearly) {
            periodLabel.text = selectedYear.value.toString()
            start = selectedYear.atDay(1).toString()
            end = selectedYear.atMonth(12).atEndOfMonth().toString()
        } else {
            periodLabel.text = selectedMonth.format(monthFmt)
            start = selectedMonth.atDay(1).toString()
            end = selectedMonth.atEndOfMonth().toString()
        }

        val s = repo.getPeriodSummary(start, end)
        paddyInText.text = context.getString(
            R.string.summary_paddy_in,
            fmtW(s.paddyInKg),
            Formatters.formatBags(s.paddyInBags)
        )
        val riceInBags = if (s.riceInBags > 0L) {
            " (${context.getString(R.string.stock_bags_fmt, Formatters.formatBags(s.riceInBags))})"
        } else ""
        riceInText.text = context.getString(
            R.string.summary_rice_in,
            fmtW(s.riceInKg),
            riceInBags
        )
        riceOutText.text = context.getString(R.string.summary_rice_out, fmtW(s.riceOutKg))
        brokenTotalsText.text = context.getString(
            R.string.summary_broken_totals,
            fmtW(s.brokenProducedKg),
            fmtW(s.brokenOutKg)
        )
        huskOutText.text = context.getString(R.string.summary_husk_out, Formatters.formatBags(s.huskOutBags))

        val svcNote = if (s.serviceCount > 0L) {
            context.getString(R.string.summary_services_suffix, s.serviceCount.toString())
        } else ""
        millingRunsText.text = context.getString(
            R.string.summary_millings_count,
            s.millingCount.toString(),
            svcNote
        )
        millingPaddyText.text = context.getString(
            R.string.summary_paddy_milled,
            fmtW(s.millingPaddyKg),
            Formatters.formatBags(s.millingPaddyBags)
        )
        millingOutputsText.text = context.getString(
            R.string.summary_milling_produced,
            fmtW(s.millingRiceKg),
            fmtW(s.millingBrokenKg),
            Formatters.formatBags(s.millingHuskBags)
        )

        val b = s.balances
        balPaddyText.text = context.getString(
            R.string.summary_bal_paddy,
            fmtW(b.paddyKg),
            Formatters.formatBags(b.paddyBags)
        )
        balRiceText.text = context.getString(R.string.summary_bal_rice, fmtW(b.riceKg))
        balBrokenText.text = context.getString(R.string.summary_bal_broken, fmtW(b.brokenKg))
        balHuskText.text = context.getString(R.string.summary_bal_husk, Formatters.formatBags(b.huskBags))
        serviceMeterText.text = if (unit == WeightUnit.TONS) {
            context.getString(
                R.string.milled_since_service_tons_only,
                Formatters.formatTonsExact(s.milledSinceLastServiceKg)
            )
        } else {
            context.getString(
                R.string.milled_since_service,
                Formatters.formatKg(s.milledSinceLastServiceKg),
                Formatters.formatTons(s.milledSinceLastServiceKg)
            )
        }
    }
}

class HistorySection(
    private val context: Context,
    parent: ViewGroup,
    private val repo: StoreRepository
) : SectionController {

    override val rootView: View =
        LayoutInflater.from(context).inflate(R.layout.section_history, parent, false)

    private val recycler: RecyclerView = rootView.findViewById(R.id.history_recycler)
    private val emptyHint: TextView = rootView.findViewById(R.id.history_empty_hint)
    private var renderedUnit: WeightUnit? = null

    private val loadedItems = ArrayList<HistoryItem>()
    private var hasMore = true
    private var isLoading = false

    private val adapter = HistoryAdapter(
        onClick = { item ->
            when (item) {
                is HistoryItem.MillingItem -> UiHelpers.openMillingDetail(context, item.milling.id)
                is HistoryItem.LedgerItem -> showLedgerDetailsDialog(item)
            }
        },
        onLongClick = { item ->
            when (item) {
                is HistoryItem.MillingItem ->
                    UiHelpers.confirmDeleteMilling(context, repo, item.milling) { refresh() }
                is HistoryItem.LedgerItem ->
                    UiHelpers.confirmDeleteLedgerEntry(context, repo, item.entry) { refresh() }
            }
        },
        onNearEnd = { loadNextPage() }
    )

    init {
        recycler.layoutManager = LinearLayoutManager(context)
        recycler.adapter = adapter
    }

    private fun showLedgerDetailsDialog(item: HistoryItem.LedgerItem) {
        val e = item.entry
        val lines = ArrayList<String>()
        lines.add(context.getString(R.string.detail_row_date, e.date))
        lines.add(context.getString(R.string.detail_row_type, e.kind.label(context)))
        lines.add(context.getString(R.string.detail_row_commodity, e.commodity.label(context)))
        lines.add(
            context.getString(
                R.string.detail_row_change,
                LedgerEntryAdapter.formatLedgerDelta(context, e)
            )
        )
        if (e.kind == LedgerKind.PADDY_IN) {
            if (!e.variety.isNullOrBlank()) {
                lines.add(context.getString(R.string.detail_row_variety, e.variety))
            }
            if (!e.harvestDate.isNullOrBlank()) {
                lines.add(context.getString(R.string.detail_row_harvest, e.harvestDate))
            }
        }
        if (!e.destination.isNullOrBlank()) {
            lines.add(context.getString(R.string.detail_row_dest, e.destination))
        }
        if (!e.note.isNullOrBlank()) {
            lines.add(context.getString(R.string.detail_row_note, e.note))
        }
        UiHelpers.showInfoDialog(
            context,
            context.getString(R.string.history_entry_details_title),
            lines.joinToString("\n")
        )
    }

    private fun loadNextPage() {
        if (!hasMore || isLoading) return
        isLoading = true
        val page = repo.getHistoryPage(PAGE_SIZE, loadedItems.size)
        if (page.size < PAGE_SIZE) {
            hasMore = false
        }
        if (page.isNotEmpty()) {
            loadedItems.addAll(page)
            adapter.submitList(loadedItems.toList())
        }
        isLoading = false
    }

    override fun refresh() {
        val unit = LocaleHelper.getWeightUnit(context)
        val targetCount = maxOf(PAGE_SIZE, loadedItems.size)
        loadedItems.clear()
        val firstBatch = repo.getHistoryPage(targetCount, 0)
        loadedItems.addAll(firstBatch)
        hasMore = firstBatch.size >= targetCount
        adapter.submitList(loadedItems.toList())
        if (renderedUnit != null && renderedUnit != unit) {
            adapter.notifyDataSetChanged()
        }
        renderedUnit = unit
        emptyHint.visibility = if (loadedItems.isEmpty()) View.VISIBLE else View.GONE
    }

    companion object {
        private const val PAGE_SIZE = 100
    }
}

class ReportSection(
    private val context: Context,
    parent: ViewGroup,
    private val repo: StoreRepository,
    private val onDownloadReport: (String) -> Unit,
    private val onSendWhatsApp: (String) -> Unit
) : SectionController {

    override val rootView: View =
        LayoutInflater.from(context).inflate(R.layout.section_report, parent, false)

    private val previewText: TextView = rootView.findViewById(R.id.report_preview_text)
    private val btnDownload: Button = rootView.findViewById(R.id.btn_download_report)
    private val btnWhatsApp: Button = rootView.findViewById(R.id.btn_send_whatsapp)
    private var currentReport: String = ""

    init {
        btnDownload.setOnClickListener {
            currentReport = ReportGenerator.generateCurrentReport(repo, context)
            previewText.text = currentReport
            onDownloadReport(currentReport)
        }
        btnWhatsApp.setOnClickListener {
            currentReport = ReportGenerator.generateCurrentReport(repo, context)
            previewText.text = currentReport
            onSendWhatsApp(currentReport)
        }
    }

    override fun refresh() {
        currentReport = ReportGenerator.generateCurrentReport(repo, context)
        previewText.text = currentReport
    }
}

class BackupSection(
    private val context: Context,
    parent: ViewGroup,
    private val autoBackupManager: AutoBackupManager,
    private val onExportSave: () -> Unit,
    private val onExportShare: () -> Unit,
    private val onRestorePick: () -> Unit
) : SectionController {

    override val rootView: View =
        LayoutInflater.from(context).inflate(R.layout.section_backup, parent, false)

    private val lastAutoText: TextView = rootView.findViewById(R.id.backup_last_auto_text)
    private val autoPathText: TextView = rootView.findViewById(R.id.backup_auto_path_text)
    private val btnSave: Button = rootView.findViewById(R.id.btn_export_save)
    private val btnShare: Button = rootView.findViewById(R.id.btn_export_share)
    private val btnRestore: Button = rootView.findViewById(R.id.btn_restore_backup)

    init {
        btnSave.setOnClickListener { onExportSave() }
        btnShare.setOnClickListener { onExportShare() }
        btnRestore.setOnClickListener { onRestorePick() }
    }

    override fun refresh() {
        lastAutoText.text = autoBackupManager.getLastAutoBackupText(context)
        autoPathText.text = context.getString(
            R.string.backup_location,
            autoBackupManager.getAutoBackupFile().absolutePath
        )
    }
}

class SettingsSection(
    private val context: Context,
    parent: ViewGroup,
    private val onLanguageSelected: (String) -> Unit,
    private val onUnitSelected: (WeightUnit) -> Unit
) : SectionController {

    override val rootView: View =
        LayoutInflater.from(context).inflate(R.layout.section_settings, parent, false)

    private val btnLangEn: TextView = rootView.findViewById(R.id.btn_settings_lang_en)
    private val btnLangSi: TextView = rootView.findViewById(R.id.btn_settings_lang_si)
    private val btnUnitKg: TextView = rootView.findViewById(R.id.btn_settings_unit_kg)
    private val btnUnitTons: TextView = rootView.findViewById(R.id.btn_settings_unit_tons)

    init {
        btnLangEn.setOnClickListener {
            if (LocaleHelper.getLanguage(context) != LocaleHelper.LANG_EN) {
                onLanguageSelected(LocaleHelper.LANG_EN)
            }
        }
        btnLangSi.setOnClickListener {
            if (LocaleHelper.getLanguage(context) != LocaleHelper.LANG_SI) {
                onLanguageSelected(LocaleHelper.LANG_SI)
            }
        }
        btnUnitKg.setOnClickListener {
            if (LocaleHelper.getWeightUnit(context) != WeightUnit.KG) {
                onUnitSelected(WeightUnit.KG)
                refresh()
            }
        }
        btnUnitTons.setOnClickListener {
            if (LocaleHelper.getWeightUnit(context) != WeightUnit.TONS) {
                onUnitSelected(WeightUnit.TONS)
                refresh()
            }
        }
    }

    private fun stylePill(view: TextView, active: Boolean) {
        val activeBg = R.drawable.bg_tab_active
        val inactiveBg = R.drawable.bg_tab_inactive
        val activeFg = ContextCompat.getColor(context, R.color.text_on_primary)
        val inactiveFg = ContextCompat.getColor(context, R.color.text_primary)
        view.setBackgroundResource(if (active) activeBg else inactiveBg)
        view.setTextColor(if (active) activeFg else inactiveFg)
    }

    override fun refresh() {
        val isSi = LocaleHelper.getLanguage(context) == LocaleHelper.LANG_SI
        stylePill(btnLangEn, !isSi)
        stylePill(btnLangSi, isSi)

        val isTons = LocaleHelper.getWeightUnit(context) == WeightUnit.TONS
        stylePill(btnUnitKg, !isTons)
        stylePill(btnUnitTons, isTons)
    }
}
