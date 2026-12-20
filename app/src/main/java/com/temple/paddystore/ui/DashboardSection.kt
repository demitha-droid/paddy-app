package com.temple.paddystore.ui

import android.content.Context
import android.graphics.PorterDuff
import android.graphics.drawable.LayerDrawable
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.widget.Button
import android.widget.ProgressBar
import android.widget.TextView
import androidx.recyclerview.widget.LinearLayoutManager
import androidx.recyclerview.widget.RecyclerView
import com.temple.paddystore.R
import com.temple.paddystore.data.StoreRepository
import com.temple.paddystore.model.Commodity
import com.temple.paddystore.model.NoticePriority
import com.temple.paddystore.util.Formatters
import com.temple.paddystore.util.LocaleHelper
import com.temple.paddystore.util.ThemeHelper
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
    private val onOpenNotices: () -> Unit = {}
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
    private val actionsRow: View = rootView.findViewById(R.id.dash_actions_row)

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
        noticeBanner.setOnClickListener { onOpenNotices() }

        rootView.findViewById<Button>(R.id.btn_dash_add_paddy).setOnClickListener {
            if (isEditorMode) onNavigate(Section.PADDY)
        }
        rootView.findViewById<Button>(R.id.btn_dash_new_milling).setOnClickListener {
            if (isEditorMode) onNavigate(Section.MILLING)
        }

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
        actionsRow.visibility = vis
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

        paddyKgText.text = Formatters.formatWeightWithUnit(balances.paddyKg, unit, context)
        paddyBagsText.text = context.getString(R.string.stock_bags_fmt, Formatters.formatBags(balances.paddyBags))
        riceKgText.text = Formatters.formatWeightWithUnit(balances.riceKg, unit, context)
        brokenKgText.text = Formatters.formatWeightWithUnit(balances.brokenKg, unit, context)
        huskBagsText.text = context.getString(R.string.stock_bags_fmt, Formatters.formatBags(balances.huskBags))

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
        serviceCard.setBackgroundResource(cardBg)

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
