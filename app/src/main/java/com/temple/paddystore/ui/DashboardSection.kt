package com.temple.paddystore.ui

import android.app.AlertDialog
import android.content.Context
import android.graphics.PorterDuff
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.LayerDrawable
import android.view.Gravity
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.ScrollView
import android.widget.TextView
import androidx.recyclerview.widget.LinearLayoutManager
import androidx.recyclerview.widget.RecyclerView
import com.temple.paddystore.R
import com.temple.paddystore.data.StoreRepository
import com.temple.paddystore.model.Commodity
import com.temple.paddystore.model.KwhDisplayReading
import com.temple.paddystore.model.NoticePriority
import com.temple.paddystore.util.Formatters
import com.temple.paddystore.util.LocaleHelper
import com.temple.paddystore.util.ThemeHelper
import com.temple.paddystore.util.Validation
import kotlin.math.roundToInt

/**
 * Shadvarna Ceremonial Bento Dashboard (#1) showing full-size Paddy, Rice, Rice Dust, Husk cards,
 * a flexible Recent History feed filling available height, and the 15,000 kg machine service meter.
 */
class DashboardSection(
    private val context: Context,
    parent: ViewGroup,
    private val repo: StoreRepository,
    private val onNavigate: (Section) -> Unit,
    private val onOpenNotices: () -> Unit = {},
    private val onOpenKwhMeter: () -> Unit = {},
    private val onOpenAramayaMeter: () -> Unit = {}
) : SectionController {

    override val rootView: View =
        LayoutInflater.from(context).inflate(R.layout.section_dashboard, parent, false)

    private val paddyKgText: TextView = rootView.findViewById(R.id.dash_paddy_kg)
    private val paddyBagsText: TextView = rootView.findViewById(R.id.dash_paddy_bags)
    private val riceKgText: TextView = rootView.findViewById(R.id.dash_rice_kg)
    private val brokenKgText: TextView = rootView.findViewById(R.id.dash_broken_kg)
    private val huskBagsText: TextView = rootView.findViewById(R.id.dash_husk_bags)

    private val serviceCard: View = rootView.findViewById(R.id.dash_service_card)
    private val serviceTitle: TextView = rootView.findViewById(R.id.dash_service_title)
    private val serviceRatioText: TextView = rootView.findViewById(R.id.dash_service_ratio)
    private val serviceProgress: ProgressBar = rootView.findViewById(R.id.dash_service_progress)
    private val serviceStatusText: TextView = rootView.findViewById(R.id.dash_service_status)

    private val noticeBanner: View = rootView.findViewById(R.id.dash_notice_banner)
    private val noticePill: TextView = rootView.findViewById(R.id.dash_notice_pill)
    private val noticeText: TextView = rootView.findViewById(R.id.dash_notice_text)
    private val noticeMore: TextView = rootView.findViewById(R.id.dash_notice_more)

    private val btnPaddyCorrect: View = rootView.findViewById(R.id.btn_dash_paddy_correct)
    private val btnRiceCorrect: View = rootView.findViewById(R.id.btn_dash_rice_correct)
    private val btnBrokenCorrect: View = rootView.findViewById(R.id.btn_dash_broken_correct)
    private val btnHuskCorrect: View = rootView.findViewById(R.id.btn_dash_husk_correct)

    private val kwhCard: View = rootView.findViewById(R.id.dash_kwh_card)
    private val kwhTotalText: TextView = rootView.findViewById(R.id.dash_kwh_total)
    private val kwhBar: KwhMeterBarView = rootView.findViewById(R.id.dash_kwh_bar)
    private val kwhLatestDot: View = rootView.findViewById(R.id.dash_kwh_latest_dot)
    private val kwhLatestText: TextView = rootView.findViewById(R.id.dash_kwh_latest)
    private val kwhChipsScroll: View = rootView.findViewById(R.id.dash_kwh_chips_scroll)
    private val kwhChipsContainer: LinearLayout = rootView.findViewById(R.id.dash_kwh_chips)
    private var lastMeterReadings: List<KwhDisplayReading> = emptyList()

    private val aramayaCard: View = rootView.findViewById(R.id.dash_aramaya_card)
    private val aramayaTitle: TextView = rootView.findViewById(R.id.dash_aramaya_title)
    private val aramayaBadge: TextView = rootView.findViewById(R.id.dash_aramaya_badge)
    private val aramayaProgress: ProgressBar = rootView.findViewById(R.id.dash_aramaya_progress)
    private val aramayaStatus: TextView = rootView.findViewById(R.id.dash_aramaya_status)

    private var isEditorMode: Boolean = false

    private val historyEmptyText: TextView = rootView.findViewById(R.id.dash_history_empty)
    private val historyRecycler: RecyclerView = rootView.findViewById(R.id.dash_history_recycler)
    private val historyAdapter = HistoryAdapter(
        onClick = { item -> UiHelpers.handleHistoryItemClick(context, item) },
        onLongClick = { item ->
            if (isEditorMode) {
                UiHelpers.handleHistoryItemLongClick(context, repo, item) { refresh() }
            }
        },
        onNearEnd = {},
        rowLayoutResId = R.layout.item_dash_history_row
    )

    init {
        historyRecycler.layoutManager = LinearLayoutManager(context)
        historyRecycler.adapter = historyAdapter

        rootView.findViewById<View>(R.id.dash_card_paddy).setOnClickListener {
            if (isEditorMode) onNavigate(Section.PADDY)
        }
        rootView.findViewById<View>(R.id.dash_card_rice).setOnClickListener {
            if (isEditorMode) onNavigate(Section.RICE)
        }
        rootView.findViewById<View>(R.id.dash_card_broken).setOnClickListener {
            if (isEditorMode) onNavigate(Section.BROKEN)
        }
        rootView.findViewById<View>(R.id.dash_card_husk).setOnClickListener {
            if (isEditorMode) onNavigate(Section.HUSK)
        }
        rootView.findViewById<View>(R.id.btn_dash_history_all).setOnClickListener { onNavigate(Section.HISTORY) }
        serviceCard.setOnClickListener {
            if (isEditorMode) onNavigate(Section.MILLING)
        }
        kwhCard.setOnClickListener { onOpenKwhMeter() }
        aramayaCard.setOnClickListener { onOpenAramayaMeter() }
        noticeBanner.setOnClickListener { onOpenNotices() }

        btnPaddyCorrect.setOnClickListener {
            if (isEditorMode) UiHelpers.showCorrectStockDialog(context, repo, Commodity.PADDY) { refresh() }
        }
        btnRiceCorrect.setOnClickListener {
            if (isEditorMode) UiHelpers.showCorrectStockDialog(context, repo, Commodity.RICE) { refresh() }
        }
        btnBrokenCorrect.setOnClickListener {
            if (isEditorMode) UiHelpers.showCorrectStockDialog(context, repo, Commodity.BROKEN) { refresh() }
        }
        btnHuskCorrect.setOnClickListener {
            if (isEditorMode) UiHelpers.showCorrectStockDialog(context, repo, Commodity.HUSK) { refresh() }
        }

        setEditorMode(false)
    }

    fun setEditorMode(enabled: Boolean) {
        isEditorMode = enabled
        val vis = if (enabled) View.VISIBLE else View.GONE
        btnPaddyCorrect.visibility = vis
        btnRiceCorrect.visibility = vis
        btnBrokenCorrect.visibility = vis
        btnHuskCorrect.visibility = vis
    }

    override fun refresh() {
        val unit = LocaleHelper.getWeightUnit(context)
        val balances = repo.getBalances()
        val sinceKg = repo.getMilledSinceLastServiceKg()
        val limitKg = StoreRepository.MACHINE_SERVICE_INTERVAL_KG

        val openNotices = repo.getOpenNotices()
        if (openNotices.isEmpty()) {
            noticeBanner.visibility = View.GONE
        } else {
            val top = openNotices.first()
            val isUrgent = top.priority == NoticePriority.URGENT
            val d = context.resources.displayMetrics.density
            val bPadH = (12 * d).toInt()
            val bPadV = (8 * d).toInt()
            val pPadH = (8 * d).toInt()
            val pPadV = (2 * d).toInt()
            noticeBanner.setBackgroundResource(
                if (isUrgent) R.drawable.bg_card_milling else R.drawable.bg_card_broken
            )
            noticeBanner.setPadding(bPadH, bPadV, bPadH, bPadV)
            noticePill.setText(
                if (isUrgent) R.string.notices_priority_urgent else R.string.notices_priority_normal
            )
            noticePill.setBackgroundResource(
                if (isUrgent) R.drawable.bg_notice_badge else R.drawable.bg_btn_secondary
            )
            noticePill.setPadding(pPadH, pPadV, pPadH, pPadV)
            noticePill.setTextColor(
                if (isUrgent) 0xFFFFFFFF.toInt()
                else ThemeHelper.resolveColor(context, R.attr.psTextPrimary)
            )
            noticeText.text = top.title
            if (openNotices.size > 1) {
                noticeMore.text = context.getString(R.string.notices_banner_more, openNotices.size - 1)
                noticeMore.visibility = View.VISIBLE
            } else {
                noticeMore.visibility = View.GONE
            }
            noticeBanner.visibility = View.VISIBLE
        }

        refreshAramayaMeter()

        paddyKgText.text = Formatters.formatWeightWithUnit(balances.paddyKg, unit, context)
        paddyBagsText.text = context.getString(R.string.stock_bags_fmt, Formatters.formatBags(balances.paddyBags))
        riceKgText.text = Formatters.formatWeightWithUnit(balances.riceKg, unit, context)
        brokenKgText.text = Formatters.formatWeightWithUnit(balances.brokenKg, unit, context)
        huskBagsText.text = context.getString(R.string.stock_bags_fmt, Formatters.formatBags(balances.huskBags))

        refreshKwhMeter()

        val recentHistory = repo.getHistoryPage(HOME_HISTORY_LIMIT, 0)
        historyAdapter.submitList(recentHistory)
        if (recentHistory.isEmpty()) {
            historyEmptyText.visibility = View.VISIBLE
            historyRecycler.visibility = View.GONE
        } else {
            historyEmptyText.visibility = View.GONE
            historyRecycler.visibility = View.VISIBLE
        }

        serviceRatioText.text = context.getString(
            R.string.dash_service_ratio_fmt,
            Formatters.formatKg(sinceKg),
            Formatters.formatKg(limitKg)
        )

        val clampedProgress = sinceKg.coerceIn(0.0, limitKg).toInt()
        serviceProgress.max = limitKg.toInt()
        serviceProgress.progress = clampedProgress

        val percent = ((sinceKg / limitKg) * 100.0).roundToInt().coerceAtLeast(0)
        val remainingKg = (limitKg - sinceKg).coerceAtLeast(0.0)
        val isDue = sinceKg >= limitKg
        val isSoon = !isDue && sinceKg >= limitKg * 0.85

        val cardBg = when {
            isDue -> R.drawable.bg_card_milling
            isSoon -> R.drawable.bg_card_broken
            else -> R.drawable.bg_card
        }
        val sd = context.resources.displayMetrics.density
        serviceCard.setBackgroundResource(cardBg)
        serviceCard.setPadding((11f * sd).toInt(), (7f * sd).toInt(), (11f * sd).toInt(), (7f * sd).toInt())

        val barColorAttr = when {
            isDue -> R.attr.psAccentCrimson
            isSoon -> R.attr.psAccentOrange
            else -> R.attr.psAccentGold
        }
        tintProgressBar(ThemeHelper.resolveColor(context, barColorAttr))

        when {
            isDue -> {
                val overKg = (sinceKg - limitKg).coerceAtLeast(0.0)
                val dueColor = ThemeHelper.resolveColor(context, R.attr.psTextError)
                serviceTitle.setTextColor(dueColor)
                serviceRatioText.setTextColor(dueColor)
                serviceStatusText.setTextColor(dueColor)
                serviceStatusText.text = context.getString(
                    R.string.dash_service_due_fmt,
                    Formatters.formatKg(overKg)
                )
            }
            isSoon -> {
                val soonColor = ThemeHelper.resolveColor(context, R.attr.psTextOrange)
                serviceTitle.setTextColor(soonColor)
                serviceRatioText.setTextColor(soonColor)
                serviceStatusText.setTextColor(soonColor)
                serviceStatusText.text = context.getString(
                    R.string.dash_service_soon_fmt,
                    Formatters.formatKg(remainingKg),
                    percent.toString()
                )
            }
            else -> {
                serviceTitle.setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextPrimary))
                serviceRatioText.setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextGold))
                serviceStatusText.setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextSecondary))
                serviceStatusText.text = context.getString(
                    R.string.dash_service_remaining_fmt,
                    Formatters.formatKg(remainingKg),
                    percent.toString()
                )
            }
        }
    }

    private fun refreshAramayaMeter() {
        val unit = LocaleHelper.getWeightUnit(context)
        val state = repo.getAramayaRiceMeterState()
        val d = context.resources.displayMetrics.density
        val padH = (11f * d).toInt()
        val padV = (7f * d).toInt()
        val badgePadH = (8f * d).toInt()
        val badgePadV = (2f * d).toInt()

        val needed = state.totalNeededKg
        val sent = state.totalSentKg
        val bal = state.balanceKg
        val sentFmt = Formatters.formatWeightWithUnit(sent, unit, context)
        val neededFmt = Formatters.formatWeightWithUnit(needed, unit, context)

        fun setCardBg(bgRes: Int) {
            aramayaCard.setBackgroundResource(bgRes)
            aramayaCard.setPadding(padH, padV, padH, padV)
        }

        fun setBadge(text: String, bgColor: Int, fgColor: Int) {
            aramayaBadge.text = text
            aramayaBadge.setTextColor(fgColor)
            aramayaBadge.background = GradientDrawable().apply {
                shape = GradientDrawable.RECTANGLE
                cornerRadius = 99f * d
                setColor(bgColor)
            }
            aramayaBadge.setPadding(badgePadH, badgePadV, badgePadH, badgePadV)
        }

        when {
            needed <= 0.0 && sent <= 0.0 -> {
                setCardBg(R.drawable.bg_card)
                aramayaTitle.setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextPrimary))
                aramayaProgress.progress = 0
                tintSpecificProgressBar(aramayaProgress, ThemeHelper.resolveColor(context, R.attr.psAccentGold))
                setBadge("—", ThemeHelper.resolveColor(context, R.attr.psBgTabBar), ThemeHelper.resolveColor(context, R.attr.psTextSecondary))
                aramayaStatus.text = context.getString(R.string.aramaya_no_target)
                aramayaStatus.setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextSecondary))
            }
            needed <= 0.0 && sent > 0.0 -> {
                setCardBg(R.drawable.bg_card)
                aramayaTitle.setTextColor(AramayaMeterUi.COLOR_GREEN)
                aramayaProgress.progress = 1000
                tintSpecificProgressBar(aramayaProgress, AramayaMeterUi.COLOR_GREEN)
                setBadge(
                    context.getString(R.string.aramaya_badge_surplus_fmt, sentFmt),
                    (AramayaMeterUi.COLOR_GREEN and 0x00FFFFFF) or 0x26000000,
                    AramayaMeterUi.COLOR_GREEN
                )
                aramayaStatus.text = context.getString(R.string.aramaya_surplus_notarget_fmt, sentFmt)
                aramayaStatus.setTextColor(AramayaMeterUi.COLOR_GREEN)
            }
            bal > Validation.EPSILON -> {
                val surplusFmt = Formatters.formatWeightWithUnit(bal, unit, context)
                setCardBg(R.drawable.bg_card)
                aramayaTitle.setTextColor(AramayaMeterUi.COLOR_GREEN)
                aramayaProgress.progress = 1000
                tintSpecificProgressBar(aramayaProgress, AramayaMeterUi.COLOR_GREEN)
                setBadge(
                    context.getString(R.string.aramaya_badge_surplus_fmt, surplusFmt),
                    (AramayaMeterUi.COLOR_GREEN and 0x00FFFFFF) or 0x26000000,
                    AramayaMeterUi.COLOR_GREEN
                )
                aramayaStatus.text = context.getString(R.string.aramaya_status_surplus_fmt, surplusFmt, sentFmt, neededFmt)
                aramayaStatus.setTextColor(AramayaMeterUi.COLOR_GREEN)
            }
            bal < -Validation.EPSILON -> {
                val remFmt = Formatters.formatWeightWithUnit(-bal, unit, context)
                val pct = ((sent / needed) * 100.0).roundToInt().coerceIn(0, 100)
                val ratio = ((sent / needed) * 1000.0).roundToInt().coerceIn(0, 1000)
                val barColor = if (pct < 25) {
                    ThemeHelper.resolveColor(context, R.attr.psAccentOrange)
                } else {
                    ThemeHelper.resolveColor(context, R.attr.psAccentBlue)
                }
                setCardBg(if (pct < 25) R.drawable.bg_card_broken else R.drawable.bg_card_rice)
                aramayaTitle.setTextColor(barColor)
                aramayaProgress.progress = ratio
                tintSpecificProgressBar(aramayaProgress, barColor)
                setBadge(
                    context.getString(R.string.aramaya_badge_left_fmt, remFmt),
                    (barColor and 0x00FFFFFF) or 0x24000000,
                    barColor
                )
                aramayaStatus.text = context.getString(R.string.aramaya_status_needed_fmt, remFmt, sentFmt, neededFmt, pct.toString())
                aramayaStatus.setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextSecondary))
            }
            else -> {
                setCardBg(R.drawable.bg_card)
                aramayaTitle.setTextColor(AramayaMeterUi.COLOR_GREEN)
                aramayaProgress.progress = 1000
                tintSpecificProgressBar(aramayaProgress, AramayaMeterUi.COLOR_GREEN)
                setBadge(
                    context.getString(R.string.aramaya_goal_met_short),
                    (AramayaMeterUi.COLOR_GREEN and 0x00FFFFFF) or 0x26000000,
                    AramayaMeterUi.COLOR_GREEN
                )
                aramayaStatus.text = context.getString(R.string.aramaya_status_met_fmt, sentFmt, neededFmt)
                aramayaStatus.setTextColor(AramayaMeterUi.COLOR_GREEN)
            }
        }
    }

    @Suppress("DEPRECATION")
    private fun tintSpecificProgressBar(bar: ProgressBar, color: Int) {
        val layerDrawable = bar.progressDrawable?.mutate() as? LayerDrawable ?: return
        layerDrawable.findDrawableByLayerId(android.R.id.progress)
            ?.setColorFilter(color, PorterDuff.Mode.SRC_IN)
        bar.progressDrawable = layerDrawable
    }

    private fun refreshKwhMeter() {
        val readings = repo.getAllKwhMeterReadings()
        lastMeterReadings = readings
        val d = context.resources.displayMetrics.density

        if (readings.isEmpty()) {
            kwhTotalText.text = context.getString(R.string.dash_kwh_total_fmt, "0")
            kwhTotalText.setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextSecondary))
            kwhBar.setSegments(emptyList())
            kwhLatestDot.visibility = View.GONE
            kwhLatestText.text = context.getString(R.string.dash_kwh_empty)
            kwhLatestText.setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextSecondary))
            kwhChipsScroll.visibility = View.GONE
            kwhChipsContainer.removeAllViews()
            return
        }

        val segments = ArrayList<KwhMeterBarView.Segment>(readings.size)
        var total = 0.0
        for (i in readings.indices) {
            val units = readings[i].kwh
            if (units > 0.0) {
                segments.add(KwhMeterBarView.Segment(units, KwhMeterBarView.colorForIndex(i)))
                total += units
            }
        }
        kwhBar.setSegments(segments)
        kwhTotalText.text = context.getString(R.string.dash_kwh_total_fmt, Formatters.formatKg(total))
        kwhTotalText.setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextPrimary))

        val latestIndex = readings.lastIndex
        val latest = readings[latestIndex]
        val latestUnits = latest.kwh
        val latestColor = KwhMeterBarView.colorForIndex(latestIndex)
        val dotBg = GradientDrawable().apply {
            shape = GradientDrawable.OVAL
            setColor(latestColor)
        }
        kwhLatestDot.background = dotBg
        kwhLatestDot.visibility = View.VISIBLE

        val rangeLabel = MeterReadingsUi.formatDateRange(latest).takeIf { it != "—" }
        kwhLatestText.text = if (rangeLabel != null) {
            context.getString(R.string.dash_kwh_latest_fmt, Formatters.formatKg(latestUnits), rangeLabel)
        } else {
            context.getString(R.string.dash_kwh_latest_nodate_fmt, Formatters.formatKg(latestUnits))
        }
        kwhLatestText.setTextColor(latestColor)

        kwhChipsContainer.removeAllViews()
        val startIdx = (readings.size - 8).coerceAtLeast(0)
        for (i in readings.lastIndex downTo startIdx) {
            val units = readings[i].kwh
            if (units <= 0.0) continue
            val color = KwhMeterBarView.colorForIndex(i)
            val chip = LinearLayout(context).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
                background = GradientDrawable().apply {
                    shape = GradientDrawable.RECTANGLE
                    cornerRadius = 99f * d
                    setColor((color and 0x00FFFFFF) or 0x1F000000)
                    setStroke((1f * d).toInt().coerceAtLeast(1), (color and 0x00FFFFFF) or 0x66000000)
                }
                setPadding((7f * d).toInt(), (2f * d).toInt(), (7f * d).toInt(), (2f * d).toInt())
                val lp = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.WRAP_CONTENT,
                    ViewGroup.LayoutParams.WRAP_CONTENT
                ).apply {
                    marginEnd = (5f * d).toInt()
                }
                layoutParams = lp
            }
            val dot = View(context).apply {
                background = GradientDrawable().apply {
                    shape = GradientDrawable.OVAL
                    setColor(color)
                }
                layoutParams = LinearLayout.LayoutParams((7f * d).toInt(), (7f * d).toInt()).apply {
                    marginEnd = (4f * d).toInt()
                }
            }
            val label = TextView(context).apply {
                text = "${Formatters.formatKg(units)} kWh"
                textSize = 10.5f
                includeFontPadding = false
                setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextPrimary))
                setTypeface(typeface, android.graphics.Typeface.BOLD)
            }
            chip.addView(dot)
            chip.addView(label)
            kwhChipsContainer.addView(chip)
        }
        kwhChipsScroll.visibility = if (kwhChipsContainer.childCount > 0) View.VISIBLE else View.GONE
    }

    @Suppress("DEPRECATION")
    private fun tintProgressBar(color: Int) {
        val layerDrawable = serviceProgress.progressDrawable?.mutate() as? LayerDrawable ?: return
        layerDrawable.findDrawableByLayerId(android.R.id.progress)
            ?.setColorFilter(color, PorterDuff.Mode.SRC_IN)
        serviceProgress.progressDrawable = layerDrawable
    }

    companion object {
        private const val HOME_HISTORY_LIMIT = 30
    }
}
