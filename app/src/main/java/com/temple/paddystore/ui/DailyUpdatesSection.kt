package com.temple.paddystore.ui

import android.app.AlertDialog
import android.app.DatePickerDialog
import android.content.Context
import android.graphics.drawable.GradientDrawable
import android.view.Gravity
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.widget.AutoCompleteTextView
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.TextView
import android.widget.Toast
import com.temple.paddystore.R
import com.temple.paddystore.data.DailyUpdateItem
import com.temple.paddystore.data.StoreRepository
import com.temple.paddystore.model.Commodity
import com.temple.paddystore.model.HistoryItem
import com.temple.paddystore.model.OpResult
import com.temple.paddystore.util.AutoTranslator
import com.temple.paddystore.util.Formatters
import com.temple.paddystore.util.LocaleHelper
import com.temple.paddystore.util.ThemeHelper
import com.temple.paddystore.util.Validation
import java.time.LocalDate
import kotlin.math.abs

/**
 * Daily Updates tab: record one or multiple store happenings that directly add to or remove from
 * Paddy, Rice, Rice Dust, and Husk via the single-source-of-truth ledger table.
 * View-Only users can browse the daily timeline; editing controls are editor-only.
 */
class DailyUpdatesSection(
    private val context: Context,
    parent: ViewGroup,
    private val repo: StoreRepository,
    private val onDataChanged: () -> Unit = {}
) : SectionController {

    override val rootView: View =
        LayoutInflater.from(context).inflate(R.layout.section_daily_updates, parent, false)

    private val btnPrevDay: Button = rootView.findViewById(R.id.btn_daily_prev_day)
    private val dateLabel: TextView = rootView.findViewById(R.id.daily_date_label)
    private val btnToday: Button = rootView.findViewById(R.id.btn_daily_today)
    private val btnNextDay: Button = rootView.findViewById(R.id.btn_daily_next_day)

    private val sumPaddy: TextView = rootView.findViewById(R.id.daily_sum_paddy)
    private val sumRice: TextView = rootView.findViewById(R.id.daily_sum_rice)
    private val sumBroken: TextView = rootView.findViewById(R.id.daily_sum_broken)
    private val sumHusk: TextView = rootView.findViewById(R.id.daily_sum_husk)

    private val editorCard: View = rootView.findViewById(R.id.daily_editor_card)
    private val commButtons = mapOf(
        Commodity.PADDY to rootView.findViewById<Button>(R.id.btn_daily_comm_paddy),
        Commodity.RICE to rootView.findViewById<Button>(R.id.btn_daily_comm_rice),
        Commodity.BROKEN to rootView.findViewById<Button>(R.id.btn_daily_comm_broken),
        Commodity.HUSK to rootView.findViewById<Button>(R.id.btn_daily_comm_husk)
    )
    private val btnActionAdd: Button = rootView.findViewById(R.id.btn_daily_action_add)
    private val btnActionRemove: Button = rootView.findViewById(R.id.btn_daily_action_remove)

    private val kgGroup: View = rootView.findViewById(R.id.daily_kg_group)
    private val kgInput: EditText = rootView.findViewById(R.id.daily_input_kg)
    private val bagsGroup: View = rootView.findViewById(R.id.daily_bags_group)
    private val bagsInput: EditText = rootView.findViewById(R.id.daily_input_bags)
    private val approxView: TextView = rootView.findViewById(R.id.daily_approx_bags)

    private val varietyGroup: View = rootView.findViewById(R.id.daily_variety_group)
    private val varietyInput: AutoCompleteTextView = rootView.findViewById(R.id.daily_input_variety)
    private val btnVarietyPick: Button = rootView.findViewById(R.id.btn_daily_variety_pick)

    private val destGroup: View = rootView.findViewById(R.id.daily_dest_group)
    private val destInput: AutoCompleteTextView = rootView.findViewById(R.id.daily_input_dest)
    private val btnDestPick: Button = rootView.findViewById(R.id.btn_daily_dest_pick)

    private val presetsRow: LinearLayout = rootView.findViewById(R.id.daily_presets_row)
    private val noteInput: EditText = rootView.findViewById(R.id.daily_input_note)

    private val queueSection: View = rootView.findViewById(R.id.daily_queue_section)
    private val queueList: LinearLayout = rootView.findViewById(R.id.daily_queue_list)
    private val btnQueueAdd: Button = rootView.findViewById(R.id.btn_daily_queue_add)
    private val btnSave: Button = rootView.findViewById(R.id.btn_daily_save)

    private val activityEmpty: TextView = rootView.findViewById(R.id.daily_activity_empty)
    private val activityList: LinearLayout = rootView.findViewById(R.id.daily_activity_list)

    private var selectedDate: LocalDate = LocalDate.now()
    private var selectedCommodity: Commodity = Commodity.PADDY
    private var isAdd: Boolean = true
    private var isEditorMode: Boolean = false
    private val pendingQueue = ArrayList<DailyUpdateItem>()

    init {
        btnPrevDay.setOnClickListener {
            selectedDate = selectedDate.minusDays(1)
            refresh()
        }
        btnNextDay.setOnClickListener {
            selectedDate = selectedDate.plusDays(1)
            refresh()
        }
        btnToday.setOnClickListener {
            selectedDate = LocalDate.now()
            refresh()
        }
        dateLabel.setOnClickListener {
            DatePickerDialog(
                context,
                { _, y, m, day ->
                    selectedDate = LocalDate.of(y, m + 1, day)
                    refresh()
                },
                selectedDate.year,
                selectedDate.monthValue - 1,
                selectedDate.dayOfMonth
            ).show()
        }

        for ((comm, btn) in commButtons) {
            btn.setOnClickListener {
                selectedCommodity = comm
                applyFormState()
            }
        }
        btnActionAdd.setOnClickListener {
            isAdd = true
            applyFormState()
        }
        btnActionRemove.setOnClickListener {
            isAdd = false
            applyFormState()
        }

        UiHelpers.bindApproxBagsHint(context, kgInput, bagsInput, approxView)
        UiHelpers.bindRiceDestinationDropdown(context, repo, destInput, btnDestPick)
        buildPresetChips()

        btnQueueAdd.setOnClickListener {
            val item = parseCurrentInput() ?: return@setOnClickListener
            pendingQueue.add(item)
            clearDraftFields()
            renderQueue()
            Toast.makeText(context, R.string.daily_toast_queued, Toast.LENGTH_SHORT).show()
        }

        btnSave.setOnClickListener {
            val toSave = ArrayList<DailyUpdateItem>(pendingQueue)
            val draftHasAny = hasAnyDraftInput()
            if (draftHasAny || toSave.isEmpty()) {
                val parsed = parseCurrentInput() ?: return@setOnClickListener
                toSave.add(parsed)
            }
            val shortfalls = repo.checkDailyUpdatesShortfall(toSave)
            if (shortfalls.isNotEmpty()) {
                AlertDialog.Builder(context)
                    .setTitle(R.string.daily_warn_short_title)
                    .setMessage(
                        context.getString(
                            R.string.daily_warn_short_msg,
                            shortfalls.joinToString("\n• ", prefix = "• ")
                        )
                    )
                    .setNegativeButton(R.string.btn_cancel, null)
                    .setPositiveButton(R.string.daily_btn_save_anyway) { _, _ ->
                        commitItems(toSave)
                    }
                    .show()
            } else {
                commitItems(toSave)
            }
        }

        setEditorMode(false)
        applyFormState()
    }

    fun setEditorMode(enabled: Boolean) {
        isEditorMode = enabled
        editorCard.visibility = if (enabled) View.VISIBLE else View.GONE
    }

    private fun buildPresetChips() {
        presetsRow.removeAllViews()
        val d = context.resources.displayMetrics.density
        val presets = listOf(
            R.string.daily_preset_offering,
            R.string.daily_preset_aramaya,
            R.string.daily_preset_kitchen,
            R.string.daily_preset_damaged,
            R.string.daily_preset_given
        )
        for (resId in presets) {
            val label = context.getString(resId)
            val chip = Button(context).apply {
                text = label
                isAllCaps = false
                textSize = 11.5f
                minWidth = 0
                minimumWidth = 0
                minHeight = (32f * d).toInt()
                minimumHeight = (32f * d).toInt()
                elevation = 0f
                stateListAnimator = null
                setBackgroundResource(R.drawable.bg_notice_btn_neutral)
                setPadding((10f * d).toInt(), (4f * d).toInt(), (10f * d).toInt(), (4f * d).toInt())
                setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextPrimary))
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.WRAP_CONTENT,
                    ViewGroup.LayoutParams.WRAP_CONTENT
                ).apply { marginEnd = (6f * d).toInt() }
                setOnClickListener {
                    noteInput.setText(label)
                    noteInput.setSelection(label.length)
                }
            }
            presetsRow.addView(chip)
        }
    }

    private fun applyFormState() {
        val d = context.resources.displayMetrics.density
        val onPrimary = ThemeHelper.resolveColor(context, R.attr.psTextOnPrimary)
        val primary = ThemeHelper.resolveColor(context, R.attr.psTextPrimary)
        val pH = (4f * d).toInt()
        val pV = (6f * d).toInt()

        for ((comm, btn) in commButtons) {
            val active = comm == selectedCommodity
            btn.setBackgroundResource(if (active) R.drawable.bg_btn_primary else R.drawable.bg_notice_btn_neutral)
            btn.setTextColor(if (active) onPrimary else primary)
            btn.setPadding(pH, pV, pH, pV)
        }

        val addBg = if (isAdd) ThemeHelper.resolveColor(context, R.attr.psDeltaPositive) else ThemeHelper.resolveColor(context, R.attr.psBgBtnSecondary)
        btnActionAdd.background = GradientDrawable().apply {
            shape = GradientDrawable.RECTANGLE
            cornerRadius = 10f * d
            setColor(addBg)
            if (!isAdd) setStroke((1f * d).toInt().coerceAtLeast(1), ThemeHelper.resolveColor(context, R.attr.psBorderBtnSecondary))
        }
        btnActionAdd.setTextColor(if (isAdd) 0xFFFFFFFF.toInt() else primary)

        val remBg = if (!isAdd) ThemeHelper.resolveColor(context, R.attr.psDeltaNegative) else ThemeHelper.resolveColor(context, R.attr.psBgBtnSecondary)
        btnActionRemove.background = GradientDrawable().apply {
            shape = GradientDrawable.RECTANGLE
            cornerRadius = 10f * d
            setColor(remBg)
            if (isAdd) setStroke((1f * d).toInt().coerceAtLeast(1), ThemeHelper.resolveColor(context, R.attr.psBorderBtnSecondary))
        }
        btnActionRemove.setTextColor(if (!isAdd) 0xFFFFFFFF.toInt() else primary)

        when (selectedCommodity) {
            Commodity.PADDY -> {
                kgGroup.visibility = View.VISIBLE
                bagsGroup.visibility = View.VISIBLE
                varietyGroup.visibility = View.VISIBLE
                UiHelpers.bindVarietyDropdown(context, repo, Commodity.PADDY, varietyInput, btnVarietyPick)
            }
            Commodity.RICE -> {
                kgGroup.visibility = View.VISIBLE
                bagsGroup.visibility = if (isAdd) View.VISIBLE else View.GONE
                varietyGroup.visibility = View.VISIBLE
                UiHelpers.bindVarietyDropdown(context, repo, Commodity.RICE, varietyInput, btnVarietyPick)
            }
            Commodity.BROKEN -> {
                kgGroup.visibility = View.VISIBLE
                bagsGroup.visibility = View.GONE
                varietyGroup.visibility = View.GONE
            }
            Commodity.HUSK -> {
                kgGroup.visibility = View.GONE
                bagsGroup.visibility = View.VISIBLE
                varietyGroup.visibility = View.GONE
            }
        }
        destGroup.visibility = if (!isAdd) View.VISIBLE else View.GONE
        approxView.visibility = if (selectedCommodity == Commodity.PADDY && bagsInput.text.isNullOrBlank()) {
            val v = kgInput.text.toString().trim().toDoubleOrNull()
            if (v != null && v > 0.0) View.VISIBLE else View.GONE
        } else {
            View.GONE
        }
    }

    private fun hasAnyDraftInput(): Boolean {
        return !kgInput.text.isNullOrBlank() ||
            !bagsInput.text.isNullOrBlank() ||
            !noteInput.text.isNullOrBlank() ||
            !varietyInput.text.isNullOrBlank() ||
            !destInput.text.isNullOrBlank()
    }

    private fun parseCurrentInput(): DailyUpdateItem? {
        val kgRaw = if (kgGroup.visibility == View.VISIBLE) kgInput.text.toString().trim() else ""
        val bagsRaw = if (bagsGroup.visibility == View.VISIBLE) bagsInput.text.toString().trim() else ""
        val kg = if (kgRaw.isEmpty()) null else kgRaw.toDoubleOrNull()
        val bags = if (bagsRaw.isEmpty()) null else bagsRaw.toLongOrNull()

        if (kgRaw.isNotEmpty() && (kg == null || !kg.isFinite() || kg < 0.0 || kg > Validation.MAX_KG)) {
            Toast.makeText(context, R.string.daily_err_invalid_number, Toast.LENGTH_SHORT).show()
            return null
        }
        if (bagsRaw.isNotEmpty() && (bags == null || bags < 0L || bags > Validation.MAX_BAGS)) {
            Toast.makeText(context, R.string.daily_err_invalid_number, Toast.LENGTH_SHORT).show()
            return null
        }
        val variety = if (varietyGroup.visibility == View.VISIBLE) {
            varietyInput.text.toString().trim().ifEmpty { null }
        } else null
        val dest = if (destGroup.visibility == View.VISIBLE) {
            UiHelpers.canonicalDestination(destInput.text.toString())
        } else null
        val note = noteInput.text.toString().trim().take(300).ifEmpty { null }

        return DailyUpdateItem(
            commodity = selectedCommodity,
            isAdd = isAdd,
            weightKg = kg?.let { Validation.roundKg(it) },
            bags = bags,
            variety = variety,
            destination = dest,
            note = note
        )
    }

    private fun clearDraftFields() {
        kgInput.setText("")
        bagsInput.setText("")
        varietyInput.setText("")
        destInput.setText("")
        noteInput.setText("")
    }

    private fun commitItems(items: List<DailyUpdateItem>) {
        when (val res = repo.addDailyUpdates(selectedDate.toString(), items)) {
            is OpResult.Success -> {
                pendingQueue.clear()
                clearDraftFields()
                renderQueue()
                refresh()
                onDataChanged()
                Toast.makeText(context, R.string.daily_toast_saved, Toast.LENGTH_SHORT).show()
            }
            is OpResult.Error -> {
                Toast.makeText(context, res.message, Toast.LENGTH_SHORT).show()
            }
        }
    }

    private fun renderQueue() {
        queueList.removeAllViews()
        if (pendingQueue.isEmpty()) {
            queueSection.visibility = View.GONE
            return
        }
        queueSection.visibility = View.VISIBLE
        val d = context.resources.displayMetrics.density
        val unit = LocaleHelper.getWeightUnit(context)
        val bagsWord = context.getString(R.string.unit_bags)
        val posCol = ThemeHelper.resolveColor(context, R.attr.psDeltaPositive)
        val negCol = ThemeHelper.resolveColor(context, R.attr.psDeltaNegative)

        pendingQueue.forEachIndexed { idx, it ->
            val row = LinearLayout(context).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
                setPadding((9f * d).toInt(), (6f * d).toInt(), (6f * d).toInt(), (6f * d).toInt())
                background = GradientDrawable().apply {
                    shape = GradientDrawable.RECTANGLE
                    cornerRadius = 8f * d
                    val c = if (it.isAdd) posCol else negCol
                    setColor((c and 0x00FFFFFF) or 0x16000000)
                }
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT,
                    ViewGroup.LayoutParams.WRAP_CONTENT
                ).apply { bottomMargin = (4f * d).toInt() }
            }
            val sign = if (it.isAdd) "+" else "−"
            val qty = listOfNotNull(
                it.weightKg?.let { kg -> Formatters.formatWeightWithUnit(kg, unit, context) },
                it.bags?.let { b -> "${Formatters.formatBags(b)} $bagsWord" }
            ).joinToString(", ").ifEmpty { context.getString(R.string.label_not_counted) }
            val extra = listOfNotNull(
                it.destination?.let { dest -> "→ ${UiHelpers.displayDestination(context, dest)}" },
                it.variety,
                it.note
            ).joinToString(" · ")
            val label = TextView(context).apply {
                text = "$sign ${it.commodity.label(context)} · $qty" + if (extra.isNotEmpty()) " ($extra)" else ""
                textSize = 12f
                setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextPrimary))
                layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
            }
            val rm = Button(context).apply {
                text = "×"
                textSize = 14f
                minWidth = 0
                minimumWidth = 0
                minHeight = 0
                minimumHeight = 0
                elevation = 0f
                stateListAnimator = null
                setBackgroundResource(R.drawable.bg_notice_btn_danger)
                setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextError))
                setPadding((8f * d).toInt(), (3f * d).toInt(), (8f * d).toInt(), (3f * d).toInt())
                setOnClickListener {
                    pendingQueue.removeAt(idx)
                    renderQueue()
                }
            }
            row.addView(label)
            row.addView(rm)
            queueList.addView(row)
        }
    }

    override fun refresh() {
        val dateStr = selectedDate.toString()
        dateLabel.text = dateStr
        val unit = LocaleHelper.getWeightUnit(context)
        val deltas = repo.getDailyNetDeltas(dateStr)

        fun fmtSignedKg(v: Double): String =
            if (abs(v) < Validation.EPSILON) "0 kg" else Formatters.formatSignedWeightWithUnit(v, unit, context)
        fun fmtSignedBags(v: Long): String =
            if (v == 0L) "0" else Formatters.formatSignedBags(v)

        sumPaddy.text = fmtSignedKg(deltas.paddyKg)
        sumRice.text = fmtSignedKg(deltas.riceKg)
        sumBroken.text = fmtSignedKg(deltas.brokenKg)
        sumHusk.text = fmtSignedBags(deltas.huskBags)

        val items = repo.getDailyActivity(dateStr)
        activityList.removeAllViews()
        if (items.isEmpty()) {
            activityEmpty.visibility = View.VISIBLE
            return
        }
        activityEmpty.visibility = View.GONE
        val d = context.resources.displayMetrics.density
        val posCol = ThemeHelper.resolveColor(context, R.attr.psDeltaPositive)
        val negCol = ThemeHelper.resolveColor(context, R.attr.psDeltaNegative)

        for (item in items) {
            val card = LinearLayout(context).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
                setPadding((10f * d).toInt(), (8f * d).toInt(), (10f * d).toInt(), (8f * d).toInt())
                background = GradientDrawable().apply {
                    shape = GradientDrawable.RECTANGLE
                    cornerRadius = 10f * d
                    setColor(ThemeHelper.resolveColor(context, R.attr.psBgTile))
                    setStroke((1f * d).toInt().coerceAtLeast(1), ThemeHelper.resolveColor(context, R.attr.psBorderSubtle))
                }
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT,
                    ViewGroup.LayoutParams.WRAP_CONTENT
                ).apply { bottomMargin = (6f * d).toInt() }
            }
            val tv = TextView(context).apply {
                text = HistoryAdapter.formatSingleLine(context, item)
                textSize = 12.5f
                setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextPrimary))
                layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
            }
            card.addView(tv)

            if (item is HistoryItem.LedgerItem) {
                val e = item.entry
                val isPos = (e.deltaKg ?: 0.0) > 0.0 || ((e.deltaKg ?: 0.0) == 0.0 && (e.deltaBags ?: 0L) > 0L)
                val badge = TextView(context).apply {
                    text = LedgerEntryAdapter.formatLedgerDelta(context, e)
                    textSize = 11.5f
                    setTypeface(typeface, android.graphics.Typeface.BOLD)
                    setTextColor(if (isPos) posCol else negCol)
                    layoutParams = LinearLayout.LayoutParams(
                        ViewGroup.LayoutParams.WRAP_CONTENT,
                        ViewGroup.LayoutParams.WRAP_CONTENT
                    ).apply { marginStart = (8f * d).toInt() }
                }
                card.addView(badge)
                if (isEditorMode) {
                    card.setOnLongClickListener {
                        UiHelpers.confirmDeleteLedgerEntry(context, repo, e) {
                            refresh()
                            onDataChanged()
                        }
                        true
                    }
                }
            } else if (item is HistoryItem.MillingItem) {
                card.setOnClickListener {
                    UiHelpers.openMillingDetail(context, item.milling.id)
                }
            }

            activityList.addView(card)
        }
    }
}
