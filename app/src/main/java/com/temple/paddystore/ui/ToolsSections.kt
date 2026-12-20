package com.temple.paddystore.ui

import android.content.Context
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.widget.Button
import android.widget.TextView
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
import com.temple.paddystore.util.ThemeHelper
import java.time.DayOfWeek
import java.time.LocalDate
import java.time.Year
import java.time.YearMonth
import java.time.format.DateTimeFormatter
import java.time.temporal.TemporalAdjusters

class SummarySection(
    private val context: Context,
    parent: ViewGroup,
    private val repo: StoreRepository
) : SectionController {

    private enum class PeriodMode { TODAY, WEEK, MONTH, YEAR }

    override val rootView: View =
        LayoutInflater.from(context).inflate(R.layout.section_summary, parent, false)

    private var mode: PeriodMode = PeriodMode.MONTH
    private var selectedDate: LocalDate = LocalDate.now()
    private var selectedMonth: YearMonth = YearMonth.now()
    private var selectedYear: Year = Year.now()
    private val monthFmt = DateTimeFormatter.ofPattern("MMMM yyyy", LocaleHelper.getAppLocale(context))

    private val btnToday: TextView = rootView.findViewById(R.id.btn_summary_today)
    private val btnWeek: TextView = rootView.findViewById(R.id.btn_summary_week)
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
    private val meterUnitsText: TextView = rootView.findViewById(R.id.sum_meter_units)

    private val balPaddyText: TextView = rootView.findViewById(R.id.sum_bal_paddy)
    private val balRiceText: TextView = rootView.findViewById(R.id.sum_bal_rice)
    private val balBrokenText: TextView = rootView.findViewById(R.id.sum_bal_broken)
    private val balHuskText: TextView = rootView.findViewById(R.id.sum_bal_husk)
    private val serviceMeterText: TextView = rootView.findViewById(R.id.sum_service_meter)

    init {
        btnToday.setOnClickListener { mode = PeriodMode.TODAY; refresh() }
        btnWeek.setOnClickListener { mode = PeriodMode.WEEK; refresh() }
        btnMonthly.setOnClickListener { mode = PeriodMode.MONTH; refresh() }
        btnYearly.setOnClickListener { mode = PeriodMode.YEAR; refresh() }
        btnPrev.setOnClickListener {
            when (mode) {
                PeriodMode.TODAY -> selectedDate = selectedDate.minusDays(1)
                PeriodMode.WEEK -> selectedDate = selectedDate.minusWeeks(1)
                PeriodMode.MONTH -> selectedMonth = selectedMonth.minusMonths(1)
                PeriodMode.YEAR -> selectedYear = selectedYear.minusYears(1)
            }
            refresh()
        }
        btnNext.setOnClickListener {
            when (mode) {
                PeriodMode.TODAY -> selectedDate = selectedDate.plusDays(1)
                PeriodMode.WEEK -> selectedDate = selectedDate.plusWeeks(1)
                PeriodMode.MONTH -> selectedMonth = selectedMonth.plusMonths(1)
                PeriodMode.YEAR -> selectedYear = selectedYear.plusYears(1)
            }
            refresh()
        }
    }

    private fun updateToggleStyle() {
        val activeBg = R.drawable.bg_tab_active
        val inactiveBg = R.drawable.bg_tab_inactive
        val activeFg = ThemeHelper.resolveColor(context, R.attr.psTextOnPrimary)
        val inactiveFg = ThemeHelper.resolveColor(context, R.attr.psTextPrimary)

        fun style(tv: TextView, active: Boolean) {
            tv.setBackgroundResource(if (active) activeBg else inactiveBg)
            tv.setTextColor(if (active) activeFg else inactiveFg)
        }
        style(btnToday, mode == PeriodMode.TODAY)
        style(btnWeek, mode == PeriodMode.WEEK)
        style(btnMonthly, mode == PeriodMode.MONTH)
        style(btnYearly, mode == PeriodMode.YEAR)
    }

    override fun refresh() {
        updateToggleStyle()

        val unit = LocaleHelper.getWeightUnit(context)
        val notCounted = context.getString(R.string.label_not_counted)
        val bagsWord = context.getString(R.string.unit_bags)
        fun fmtW(kg: Double): String = Formatters.formatWeightWithUnit(kg, unit, context)
        fun fmtWOpt(kg: Double?): String = kg?.let { Formatters.formatWeightWithUnit(it, unit, context) } ?: notCounted
        fun fmtBOpt(bags: Long?): String = bags?.let { "${Formatters.formatBags(it)} $bagsWord" } ?: notCounted

        val start: String
        val end: String
        when (mode) {
            PeriodMode.TODAY -> {
                start = selectedDate.toString()
                end = start
                periodLabel.text = start
            }
            PeriodMode.WEEK -> {
                val wkStart = selectedDate.with(TemporalAdjusters.previousOrSame(DayOfWeek.MONDAY))
                val wkEnd = wkStart.plusDays(6)
                start = wkStart.toString()
                end = wkEnd.toString()
                periodLabel.text = Formatters.formatDateRange(start, end)
            }
            PeriodMode.MONTH -> {
                periodLabel.text = selectedMonth.format(monthFmt)
                start = selectedMonth.atDay(1).toString()
                end = selectedMonth.atEndOfMonth().toString()
            }
            PeriodMode.YEAR -> {
                periodLabel.text = selectedYear.value.toString()
                start = selectedYear.atDay(1).toString()
                end = selectedYear.atMonth(12).atEndOfMonth().toString()
            }
        }

        val s = repo.getPeriodSummary(start, end)
        paddyInText.text = context.getString(
            R.string.report_paddy_in_opt,
            fmtWOpt(s.paddyInKg),
            fmtBOpt(s.paddyInBags)
        )
        val riceInBags = if (s.riceInBags != null) " (${fmtBOpt(s.riceInBags)})" else ""
        riceInText.text = context.getString(
            R.string.summary_rice_in,
            fmtWOpt(s.riceInKg),
            riceInBags
        )
        riceOutText.text = context.getString(R.string.summary_rice_out, fmtWOpt(s.riceOutKg))
        brokenTotalsText.text = context.getString(
            R.string.summary_broken_totals,
            fmtWOpt(s.brokenProducedKg),
            fmtWOpt(s.brokenOutKg)
        )
        huskOutText.text = context.getString(
            R.string.summary_husk_produced_out,
            fmtBOpt(s.millingHuskBags),
            fmtBOpt(s.huskOutBags)
        )

        val svcNote = if (s.serviceCount > 0L) {
            context.getString(R.string.summary_services_suffix, s.serviceCount.toString())
        } else ""
        millingRunsText.text = context.getString(
            R.string.summary_millings_count,
            s.millingCount.toString(),
            svcNote
        )
        millingPaddyText.text = context.getString(
            R.string.report_paddy_in_opt,
            fmtWOpt(s.millingPaddyKg),
            fmtBOpt(s.millingPaddyBags)
        )
        millingOutputsText.text = context.getString(
            R.string.report_milling_totals_opt,
            s.millingCount.toString(),
            fmtWOpt(s.millingPaddyKg),
            fmtBOpt(s.millingPaddyBags),
            fmtWOpt(s.millingRiceKg),
            fmtWOpt(s.millingBrokenKg),
            fmtBOpt(s.millingHuskBags)
        )
        meterUnitsText.text = context.getString(
            R.string.summary_meter_units,
            s.millingUnitsUsed?.let { Formatters.formatKwh(it) } ?: notCounted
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

    private var isEditorMode: Boolean = false

    private val loadedItems = ArrayList<HistoryItem>()
    private var hasMore = true
    private var isLoading = false

    private val adapter = HistoryAdapter(
        onClick = { item -> UiHelpers.handleHistoryItemClick(context, item) },
        onLongClick = { item ->
            if (isEditorMode) {
                UiHelpers.handleHistoryItemLongClick(context, repo, item) { refresh() }
            }
        },
        onNearEnd = { loadNextPage() }
    )

    fun setEditorMode(enabled: Boolean) {
        isEditorMode = enabled
    }

    init {
        recycler.layoutManager = LinearLayoutManager(context)
        recycler.adapter = adapter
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
    private val restoreCard: View = rootView.findViewById(R.id.backup_restore_card)

    init {
        btnSave.setOnClickListener { onExportSave() }
        btnShare.setOnClickListener { onExportShare() }
        btnRestore.setOnClickListener { onRestorePick() }
        setEditorMode(false)
    }

    fun setEditorMode(enabled: Boolean) {
        restoreCard.visibility = if (enabled) View.VISIBLE else View.GONE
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
    private val onThemeSelected: (String) -> Unit,
    private val onEditorAuthRequested: () -> Unit,
    private val onResetDataRequested: () -> Unit
) : SectionController {

    override val rootView: View =
        LayoutInflater.from(context).inflate(R.layout.section_settings, parent, false)

    private val btnLangEn: TextView = rootView.findViewById(R.id.btn_settings_lang_en)
    private val btnLangSi: TextView = rootView.findViewById(R.id.btn_settings_lang_si)
    private val btnThemeDefault: TextView = rootView.findViewById(R.id.btn_settings_theme_default)
    private val btnThemeLight: TextView = rootView.findViewById(R.id.btn_settings_theme_light)
    private val btnThemeAmoled: TextView = rootView.findViewById(R.id.btn_settings_theme_amoled)
    private val editorDescText: TextView = rootView.findViewById(R.id.settings_editor_desc)
    private val btnEditorAuth: Button = rootView.findViewById(R.id.btn_settings_editor_auth)
    private val resetCard: View = rootView.findViewById(R.id.settings_reset_card)
    private val btnResetData: Button = rootView.findViewById(R.id.btn_settings_reset_data)

    private var isEditorMode: Boolean = false
    private var editorEmail: String? = null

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
        btnThemeDefault.setOnClickListener {
            if (ThemeHelper.getTheme(context) != ThemeHelper.THEME_DEFAULT) {
                onThemeSelected(ThemeHelper.THEME_DEFAULT)
            }
        }
        btnThemeLight.setOnClickListener {
            if (ThemeHelper.getTheme(context) != ThemeHelper.THEME_LIGHT) {
                onThemeSelected(ThemeHelper.THEME_LIGHT)
            }
        }
        btnThemeAmoled.setOnClickListener {
            if (ThemeHelper.getTheme(context) != ThemeHelper.THEME_AMOLED) {
                onThemeSelected(ThemeHelper.THEME_AMOLED)
            }
        }
        btnEditorAuth.setOnClickListener {
            onEditorAuthRequested()
        }
        btnResetData.setOnClickListener {
            if (isEditorMode) onResetDataRequested()
        }
        setEditorMode(false, null)
    }

    fun setEditorMode(enabled: Boolean, email: String?) {
        isEditorMode = enabled
        editorEmail = email
        resetCard.visibility = if (enabled) View.VISIBLE else View.GONE
        if (enabled) {
            editorDescText.text = context.getString(R.string.settings_editor_desc_unlocked, email ?: "")
            btnEditorAuth.setText(R.string.editor_sign_out_btn)
        } else {
            editorDescText.text = context.getString(R.string.settings_editor_desc_locked)
            btnEditorAuth.setText(R.string.editor_login_btn)
        }
    }

    private fun stylePill(view: TextView, active: Boolean) {
        val activeBg = R.drawable.bg_tab_active
        val inactiveBg = R.drawable.bg_tab_inactive
        val activeFg = ThemeHelper.resolveColor(context, R.attr.psTextOnPrimary)
        val inactiveFg = ThemeHelper.resolveColor(context, R.attr.psTextPrimary)
        view.setBackgroundResource(if (active) activeBg else inactiveBg)
        view.setTextColor(if (active) activeFg else inactiveFg)
    }

    override fun refresh() {
        val isSi = LocaleHelper.getLanguage(context) == LocaleHelper.LANG_SI
        stylePill(btnLangEn, !isSi)
        stylePill(btnLangSi, isSi)

        val currentTheme = ThemeHelper.getTheme(context)
        stylePill(btnThemeDefault, currentTheme == ThemeHelper.THEME_DEFAULT)
        stylePill(btnThemeLight, currentTheme == ThemeHelper.THEME_LIGHT)
        stylePill(btnThemeAmoled, currentTheme == ThemeHelper.THEME_AMOLED)
    }
}
