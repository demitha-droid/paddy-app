package com.temple.paddystore.ui

import android.app.AlertDialog
import android.content.Context
import android.graphics.drawable.GradientDrawable
import android.text.InputFilter
import android.text.InputType
import android.view.Gravity
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.widget.AutoCompleteTextView
import android.widget.Button
import android.widget.CheckBox
import android.widget.EditText
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.ScrollView
import android.widget.TextView
import android.widget.Toast
import com.temple.paddystore.R
import com.temple.paddystore.cloud.FirebaseSyncManager
import com.temple.paddystore.data.DailyUpdateItem
import com.temple.paddystore.data.StoreRepository
import com.temple.paddystore.model.AramayaNeedStatus
import com.temple.paddystore.model.AramayaRiceNeed
import com.temple.paddystore.model.Commodity
import com.temple.paddystore.model.NoticePriority
import com.temple.paddystore.util.AutoTranslator
import com.temple.paddystore.util.Formatters
import com.temple.paddystore.util.LocaleHelper
import com.temple.paddystore.util.ThemeHelper
import com.temple.paddystore.util.Validation
import java.time.LocalDate
import java.time.temporal.ChronoUnit
import java.util.UUID

/**
 * Dedicated Aramaya Rice Needs Dashboard:
 * - KPI strip (Pending kg/count, Fulfilled This Month kg, Store Rice readiness)
 * - Pending / Fulfilled / All filter tabs
 * - Urgent priority, optional Due Date, optional Variety preference, partial delivery tracking
 * - Mark Fulfilled dialog with Fulfilled Date, optional note, and auto-deduct RICE_OUT checkbox (checked by default)
 * - Reopen clears fulfillment fields and reminds editors about any auto-deducted ledger entry
 * - Edit dialog supports editing all request fields AND fulfillment fields (note, date, kg)
 */
class RiceNeedsSection(
    private val context: Context,
    parent: ViewGroup,
    private val repo: StoreRepository,
    private val firebaseSync: FirebaseSyncManager,
    private val onDataChanged: () -> Unit = {}
) : SectionController {

    private enum class FilterTab { PENDING, FULFILLED, ALL }

    override val rootView: View =
        LayoutInflater.from(context).inflate(R.layout.section_rice_needs, parent, false)

    private val kpiPendingVal: TextView = rootView.findViewById(R.id.rn_kpi_pending_val)
    private val kpiPendingSub: TextView = rootView.findViewById(R.id.rn_kpi_pending_sub)
    private val kpiMonthVal: TextView = rootView.findViewById(R.id.rn_kpi_month_val)
    private val kpiStoreVal: TextView = rootView.findViewById(R.id.rn_kpi_store_val)
    private val kpiStoreSub: TextView = rootView.findViewById(R.id.rn_kpi_store_sub)
    private val readinessBanner: TextView = rootView.findViewById(R.id.rn_readiness_banner)
    private val btnAdd: Button = rootView.findViewById(R.id.btn_rn_add_request)

    private val btnTabPending: Button = rootView.findViewById(R.id.btn_rn_tab_pending)
    private val btnTabFulfilled: Button = rootView.findViewById(R.id.btn_rn_tab_fulfilled)
    private val btnTabAll: Button = rootView.findViewById(R.id.btn_rn_tab_all)
    private val emptyText: TextView = rootView.findViewById(R.id.rn_empty_text)
    private val listContainer: LinearLayout = rootView.findViewById(R.id.rn_list_container)

    private var activeTab: FilterTab = FilterTab.PENDING
    private var isEditorMode: Boolean = false

    init {
        btnTabPending.setOnClickListener { activeTab = FilterTab.PENDING; refresh() }
        btnTabFulfilled.setOnClickListener { activeTab = FilterTab.FULFILLED; refresh() }
        btnTabAll.setOnClickListener { activeTab = FilterTab.ALL; refresh() }
        btnAdd.setOnClickListener {
            showAddEditDialog(null) {
                activeTab = FilterTab.PENDING
                refresh()
                onDataChanged()
            }
        }
        setEditorMode(false)
    }

    fun setEditorMode(enabled: Boolean) {
        isEditorMode = enabled
        btnAdd.visibility = if (enabled) View.VISIBLE else View.GONE
    }

    override fun refresh() {
        val d = context.resources.displayMetrics.density
        val unit = LocaleHelper.getWeightUnit(context)
        val state = repo.getAramayaRiceMeterState()

        kpiPendingVal.text = Formatters.formatWeightWithUnit(state.pendingRemainingKg, unit, context)
        kpiPendingSub.text = context.getString(R.string.rn_kpi_count_fmt, state.pendingCount)
        kpiMonthVal.text = Formatters.formatWeightWithUnit(state.fulfilledThisMonthKg, unit, context)
        kpiStoreVal.text = Formatters.formatWeightWithUnit(state.storeRiceKg, unit, context)

        val diff = Validation.roundKg(state.storeRiceKg - state.pendingRemainingKg)
        val green = ThemeHelper.resolveColor(context, R.attr.psDeltaPositive)
        val orange = ThemeHelper.resolveColor(context, R.attr.psAccentOrange)
        val crimson = ThemeHelper.resolveColor(context, R.attr.psAccentCrimson)

        if (state.pendingRemainingKg > Validation.EPSILON && diff < -Validation.EPSILON) {
            val shortFmt = Formatters.formatWeightWithUnit(-diff, unit, context)
            kpiStoreSub.text = context.getString(R.string.rn_short_by_fmt, shortFmt)
            kpiStoreSub.setTextColor(crimson)
            readinessBanner.text = context.getString(
                R.string.rn_readiness_short_fmt,
                Formatters.formatWeightWithUnit(state.storeRiceKg, unit, context),
                Formatters.formatWeightWithUnit(state.pendingRemainingKg, unit, context),
                shortFmt
            )
            readinessBanner.setTextColor(crimson)
            readinessBanner.background = GradientDrawable().apply {
                shape = GradientDrawable.RECTANGLE
                cornerRadius = 9f * d
                setColor((crimson and 0x00FFFFFF) or 0x1A000000)
                setStroke((1f * d).toInt().coerceAtLeast(1), (crimson and 0x00FFFFFF) or 0x55000000)
            }
            readinessBanner.setPadding((10f * d).toInt(), (6f * d).toInt(), (10f * d).toInt(), (6f * d).toInt())
            readinessBanner.visibility = View.VISIBLE
        } else if (state.pendingRemainingKg > Validation.EPSILON) {
            kpiStoreSub.text = context.getString(R.string.rn_enough_short)
            kpiStoreSub.setTextColor(green)
            readinessBanner.text = context.getString(
                R.string.rn_readiness_ok_fmt,
                Formatters.formatWeightWithUnit(state.storeRiceKg, unit, context),
                Formatters.formatWeightWithUnit(state.pendingRemainingKg, unit, context)
            )
            readinessBanner.setTextColor(green)
            readinessBanner.background = GradientDrawable().apply {
                shape = GradientDrawable.RECTANGLE
                cornerRadius = 9f * d
                setColor((green and 0x00FFFFFF) or 0x18000000)
                setStroke((1f * d).toInt().coerceAtLeast(1), (green and 0x00FFFFFF) or 0x4D000000)
            }
            readinessBanner.setPadding((10f * d).toInt(), (6f * d).toInt(), (10f * d).toInt(), (6f * d).toInt())
            readinessBanner.visibility = View.VISIBLE
        } else {
            kpiStoreSub.text = context.getString(R.string.rn_no_open_short)
            kpiStoreSub.setTextColor(green)
            readinessBanner.visibility = View.GONE
        }

        val onPrimary = ThemeHelper.resolveColor(context, R.attr.psTextOnPrimary)
        val primary = ThemeHelper.resolveColor(context, R.attr.psTextPrimary)
        listOf(
            btnTabPending to FilterTab.PENDING,
            btnTabFulfilled to FilterTab.FULFILLED,
            btnTabAll to FilterTab.ALL
        ).forEach { (btn, tab) ->
            val selected = activeTab == tab
            btn.setBackgroundResource(if (selected) R.drawable.bg_btn_primary else R.drawable.bg_notice_btn_neutral)
            btn.setTextColor(if (selected) onPrimary else primary)
            btn.setPadding((6f * d).toInt(), (6f * d).toInt(), (6f * d).toInt(), (6f * d).toInt())
        }
        btnTabPending.text = "${context.getString(R.string.rn_tab_pending)} (${state.pendingCount})"
        btnTabFulfilled.text = "${context.getString(R.string.rn_tab_fulfilled)} (${state.fulfilledCount})"

        val filtered = when (activeTab) {
            FilterTab.PENDING -> state.needs.filter { it.status == AramayaNeedStatus.OPEN }
            FilterTab.FULFILLED -> state.needs.filter { it.status == AramayaNeedStatus.FULFILLED }
            FilterTab.ALL -> state.needs
        }

        listContainer.removeAllViews()
        if (filtered.isEmpty()) {
            emptyText.setText(
                when (activeTab) {
                    FilterTab.PENDING -> R.string.rn_empty_pending
                    FilterTab.FULFILLED -> R.string.rn_empty_fulfilled
                    FilterTab.ALL -> R.string.aramaya_empty_list
                }
            )
            emptyText.visibility = View.VISIBLE
            return
        }
        emptyText.visibility = View.GONE

        val today = LocalDate.now()
        for (n in filtered) {
            val isFulfilled = n.status == AramayaNeedStatus.FULFILLED
            val isUrgent = !isFulfilled && n.priority == NoticePriority.URGENT
            val delivered = (n.fulfilledKg ?: 0.0).coerceAtLeast(0.0)
            val isPartial = !isFulfilled && delivered > Validation.EPSILON
            val dueDays = n.dueDate?.takeIf { Validation.isValidIsoDate(it) }?.let {
                ChronoUnit.DAYS.between(today, LocalDate.parse(it))
            }
            val isOverdue = !isFulfilled && dueDays != null && dueDays < 0

            val borderColor = when {
                isFulfilled -> green
                isUrgent || isOverdue -> crimson
                isPartial -> ThemeHelper.resolveColor(context, R.attr.psAccentBlue)
                else -> ThemeHelper.resolveColor(context, R.attr.psBorderSubtle)
            }
            val card = LinearLayout(context).apply {
                orientation = LinearLayout.VERTICAL
                setPadding((12f * d).toInt(), (10f * d).toInt(), (12f * d).toInt(), (10f * d).toInt())
                background = GradientDrawable().apply {
                    shape = GradientDrawable.RECTANGLE
                    cornerRadius = 12f * d
                    setColor(
                        if (isUrgent) (crimson and 0x00FFFFFF) or 0x10000000
                        else ThemeHelper.resolveColor(context, R.attr.psBgCard)
                    )
                    setStroke((if (isUrgent || isOverdue || isFulfilled) 1.4f else 1f).let { (it * d).toInt().coerceAtLeast(1) }, borderColor)
                }
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT,
                    ViewGroup.LayoutParams.WRAP_CONTENT
                ).apply { bottomMargin = (8f * d).toInt() }
            }

            // Row 1: Status pill + Variety + Amount
            val topRow = LinearLayout(context).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
            }
            val (badgeText, badgeBg, badgeFg) = when {
                isFulfilled -> Triple(context.getString(R.string.rn_status_fulfilled), (green and 0x00FFFFFF) or 0x26000000, green)
                isUrgent -> Triple(context.getString(R.string.notices_priority_urgent), crimson, 0xFFFFFFFF.toInt())
                isPartial -> Triple(context.getString(R.string.rn_status_partial), (ThemeHelper.resolveColor(context, R.attr.psAccentBlue) and 0x00FFFFFF) or 0x24000000, ThemeHelper.resolveColor(context, R.attr.psTextBlue))
                else -> Triple(context.getString(R.string.rn_status_pending), (orange and 0x00FFFFFF) or 0x24000000, orange)
            }
            topRow.addView(TextView(context).apply {
                text = badgeText
                textSize = 11f
                setTypeface(typeface, android.graphics.Typeface.BOLD)
                setTextColor(badgeFg)
                background = GradientDrawable().apply {
                    shape = GradientDrawable.RECTANGLE
                    cornerRadius = 99f * d
                    setColor(badgeBg)
                }
                setPadding((8f * d).toInt(), (2.5f * d).toInt(), (8f * d).toInt(), (2.5f * d).toInt())
            })
            val titlePart = n.note?.takeIf { it.isNotBlank() }?.let { AutoTranslator.display(context, it) }
                ?: context.getString(R.string.aramaya_default_entry_label)
            topRow.addView(TextView(context).apply {
                text = titlePart
                textSize = 14.5f
                setTypeface(typeface, android.graphics.Typeface.BOLD)
                setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextPrimary))
                layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply {
                    marginStart = (8f * d).toInt()
                    marginEnd = (8f * d).toInt()
                }
            })
            topRow.addView(TextView(context).apply {
                text = Formatters.formatWeightWithUnit(n.kg, unit, context)
                textSize = 15f
                setTypeface(typeface, android.graphics.Typeface.BOLD)
                setTextColor(if (isFulfilled) green else ThemeHelper.resolveColor(context, R.attr.psTextGold))
            })
            card.addView(topRow)

            // Variety preference chip line
            if (!n.variety.isNullOrBlank()) {
                card.addView(TextView(context).apply {
                    text = context.getString(R.string.subtitle_variety, AutoTranslator.display(context, n.variety))
                    textSize = 12f
                    setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextSecondary))
                    setPadding(0, (3f * d).toInt(), 0, 0)
                })
            }

            // Partial progress bar
            if (isPartial) {
                val pct = ((delivered / n.kg) * 100.0).toInt().coerceIn(0, 100)
                card.addView(TextView(context).apply {
                    text = context.getString(
                        R.string.rn_partial_fmt,
                        Formatters.formatWeightWithUnit(delivered, unit, context),
                        Formatters.formatWeightWithUnit(n.kg, unit, context),
                        Formatters.formatWeightWithUnit(n.remainingKg, unit, context)
                    )
                    textSize = 12f
                    setTypeface(typeface, android.graphics.Typeface.BOLD)
                    setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextBlue))
                    setPadding(0, (5f * d).toInt(), 0, (2f * d).toInt())
                })
                card.addView(ProgressBar(context, null, android.R.attr.progressBarStyleHorizontal).apply {
                    max = 100
                    progress = pct
                    layoutParams = LinearLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT,
                        (7f * d).toInt()
                    ).apply { bottomMargin = (4f * d).toInt() }
                })
            }

            // Dates row (Requested / Due / Fulfilled)
            val dateParts = ArrayList<String>(3)
            dateParts.add(context.getString(R.string.rn_date_requested_fmt, n.date ?: "—"))
            if (!n.dueDate.isNullOrBlank()) {
                val dueSuffix = when {
                    isFulfilled -> ""
                    dueDays == null -> ""
                    dueDays < 0 -> " (${context.getString(R.string.rn_overdue_fmt, -dueDays)})"
                    dueDays == 0L -> " (${context.getString(R.string.daily_btn_today)})"
                    else -> " (${context.getString(R.string.rn_due_in_fmt, dueDays)})"
                }
                dateParts.add(context.getString(R.string.rn_date_due_fmt, n.dueDate) + dueSuffix)
            }
            if (isFulfilled || !n.fulfilledDate.isNullOrBlank()) {
                dateParts.add(context.getString(R.string.rn_date_fulfilled_fmt, n.fulfilledDate ?: "—"))
            }
            card.addView(TextView(context).apply {
                text = dateParts.joinToString(" · ")
                textSize = 11.5f
                setTextColor(if (isOverdue) crimson else ThemeHelper.resolveColor(context, R.attr.psTextSecondary))
                setPadding(0, (4f * d).toInt(), 0, 0)
            })

            // Who requested / fulfilled
            val metaParts = ArrayList<String>(2)
            if (!n.requestedBy.isNullOrBlank()) metaParts.add(context.getString(R.string.rn_by_req_fmt, n.requestedBy))
            if (!n.fulfilledBy.isNullOrBlank() && (isFulfilled || isPartial)) {
                metaParts.add(context.getString(R.string.rn_by_ful_fmt, n.fulfilledBy))
            }
            if (metaParts.isNotEmpty()) {
                card.addView(TextView(context).apply {
                    text = metaParts.joinToString(" · ")
                    textSize = 11f
                    setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextSecondary))
                    setPadding(0, (2f * d).toInt(), 0, 0)
                })
            }

            // Fulfillment note callout
            if (!n.fulfilledNote.isNullOrBlank()) {
                card.addView(TextView(context).apply {
                    text = context.getString(
                        R.string.notices_label_fulfill_note,
                        AutoTranslator.display(context, n.fulfilledNote)
                    )
                    textSize = 12f
                    setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextPrimary))
                    background = GradientDrawable().apply {
                        shape = GradientDrawable.RECTANGLE
                        cornerRadius = 8f * d
                        setColor((green and 0x00FFFFFF) or 0x1A000000)
                        setStroke((1f * d).toInt().coerceAtLeast(1), (green and 0x00FFFFFF) or 0x55000000)
                    }
                    setPadding((9f * d).toInt(), (5f * d).toInt(), (9f * d).toInt(), (5f * d).toInt())
                    layoutParams = LinearLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT,
                        ViewGroup.LayoutParams.WRAP_CONTENT
                    ).apply { topMargin = (6f * d).toInt() }
                })
            }

            // Editor actions
            if (isEditorMode) {
                val actions = LinearLayout(context).apply {
                    orientation = LinearLayout.VERTICAL
                    layoutParams = LinearLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT,
                        ViewGroup.LayoutParams.WRAP_CONTENT
                    ).apply { topMargin = (8f * d).toInt() }
                }
                val btnToggle = Button(context).apply {
                    text = context.getString(
                        if (isFulfilled) R.string.notices_btn_reopen else R.string.notices_btn_mark_fulfilled
                    )
                    isAllCaps = false
                    textSize = 12.5f
                    setTypeface(typeface, android.graphics.Typeface.BOLD)
                    setTextColor(if (isFulfilled) primary else 0xFFFFFFFF.toInt())
                    setBackgroundResource(if (isFulfilled) R.drawable.bg_notice_btn_neutral else R.drawable.bg_btn_primary)
                    setPadding((10f * d).toInt(), (7f * d).toInt(), (10f * d).toInt(), (7f * d).toInt())
                    minHeight = 0
                    minimumHeight = (36f * d).toInt()
                    elevation = 0f
                    stateListAnimator = null
                    setOnClickListener {
                        if (isFulfilled) {
                            val reopened = n.copy(
                                status = AramayaNeedStatus.OPEN,
                                fulfilledKg = null,
                                fulfilledDate = null,
                                fulfilledBy = null,
                                fulfilledAt = null,
                                fulfilledNote = null,
                                updatedAt = System.currentTimeMillis()
                            )
                            firebaseSync.upsertAramayaNeed(reopened) { _, _ -> }
                            Toast.makeText(context, R.string.rn_toast_reopened, Toast.LENGTH_LONG).show()
                            refresh()
                            onDataChanged()
                        } else {
                            showFulfillDialog(n) {
                                refresh()
                                onDataChanged()
                            }
                        }
                    }
                }
                actions.addView(btnToggle)

                val subRow = LinearLayout(context).apply {
                    orientation = LinearLayout.HORIZONTAL
                    layoutParams = LinearLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT,
                        ViewGroup.LayoutParams.WRAP_CONTENT
                    ).apply { topMargin = (5f * d).toInt() }
                }
                subRow.addView(Button(context).apply {
                    text = context.getString(R.string.meter_btn_edit)
                    isAllCaps = false
                    textSize = 12f
                    setTypeface(typeface, android.graphics.Typeface.BOLD)
                    setTextColor(primary)
                    setBackgroundResource(R.drawable.bg_notice_btn_neutral)
                    setPadding((8f * d).toInt(), (5f * d).toInt(), (8f * d).toInt(), (5f * d).toInt())
                    minHeight = 0
                    minimumHeight = (34f * d).toInt()
                    elevation = 0f
                    stateListAnimator = null
                    layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply {
                        marginEnd = (4f * d).toInt()
                    }
                    setOnClickListener {
                        showAddEditDialog(n) {
                            refresh()
                            onDataChanged()
                        }
                    }
                })
                subRow.addView(Button(context).apply {
                    text = context.getString(R.string.btn_delete)
                    isAllCaps = false
                    textSize = 12f
                    setTypeface(typeface, android.graphics.Typeface.BOLD)
                    setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextError))
                    setBackgroundResource(R.drawable.bg_notice_btn_danger)
                    setPadding((8f * d).toInt(), (5f * d).toInt(), (8f * d).toInt(), (5f * d).toInt())
                    minHeight = 0
                    minimumHeight = (34f * d).toInt()
                    elevation = 0f
                    stateListAnimator = null
                    layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply {
                        marginStart = (4f * d).toInt()
                    }
                    setOnClickListener { confirmDelete(n) }
                })
                actions.addView(subRow)
                card.addView(actions)
            }

            listContainer.addView(card)
        }
    }

    private fun showFulfillDialog(need: AramayaRiceNeed, onDone: () -> Unit) {
        val d = context.resources.displayMetrics.density
        val unit = LocaleHelper.getWeightUnit(context)
        val remKg = need.remainingKg
        val root = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            setPadding((16f * d).toInt(), (12f * d).toInt(), (16f * d).toInt(), (6f * d).toInt())
        }
        fun makeLabel(t: String) = TextView(context).apply {
            text = t
            textSize = 12.5f
            setTypeface(typeface, android.graphics.Typeface.BOLD)
            setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextSecondary))
            setPadding(0, (8f * d).toInt(), 0, (3f * d).toInt())
        }
        fun makeInput(hint: String, type: Int, valStr: String? = null) = EditText(context).apply {
            this.hint = hint
            this.inputType = type
            if (!valStr.isNullOrBlank()) setText(valStr)
            textSize = 14f
            setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextPrimary))
            setHintTextColor(ThemeHelper.resolveColor(context, R.attr.psTextSecondary))
            setBackgroundResource(R.drawable.bg_input)
            setPadding((10f * d).toInt(), (8f * d).toInt(), (10f * d).toInt(), (8f * d).toInt())
        }

        root.addView(TextView(context).apply {
            val noteDisp = need.note?.takeIf { it.isNotBlank() }?.let { AutoTranslator.display(context, it) }
                ?: context.getString(R.string.aramaya_default_entry_label)
            text = "${Formatters.formatWeightWithUnit(need.kg, unit, context)} · $noteDisp"
            textSize = 14.5f
            setTypeface(typeface, android.graphics.Typeface.BOLD)
            setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextPrimary))
        })

        val kgInput = makeInput(
            "kg",
            InputType.TYPE_CLASS_NUMBER or InputType.TYPE_NUMBER_FLAG_DECIMAL,
            Formatters.formatPlainKgForInput(remKg)
        )
        root.addView(makeLabel(context.getString(R.string.rn_label_delivered_now)))
        root.addView(kgInput)

        val dateInput = makeInput(
            "yyyy-MM-dd",
            InputType.TYPE_CLASS_DATETIME or InputType.TYPE_DATETIME_VARIATION_DATE,
            Formatters.todayIso()
        )
        val pickBtn = Button(context).apply {
            text = context.getString(R.string.btn_pick)
            isAllCaps = false
            textSize = 12f
            setBackgroundResource(R.drawable.bg_notice_btn_neutral)
            setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextPrimary))
            elevation = 0f
            stateListAnimator = null
            setPadding((10f * d).toInt(), (6f * d).toInt(), (10f * d).toInt(), (6f * d).toInt())
        }
        UiHelpers.bindDatePicker(context, dateInput, pickBtn, defaultToToday = false)
        val dateRow = LinearLayout(context).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            addView(dateInput, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply { marginEnd = (6f * d).toInt() })
            addView(pickBtn)
        }
        root.addView(makeLabel(context.getString(R.string.rn_label_fulfilled_date)))
        root.addView(dateRow)

        val noteInput = makeInput(
            context.getString(R.string.notices_hint_fulfill_note),
            InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE,
            need.fulfilledNote
        ).apply {
            minLines = 2
            maxLines = 4
            filters = arrayOf(InputFilter.LengthFilter(500))
        }
        root.addView(makeLabel(context.getString(R.string.notices_field_fulfill_note)))
        root.addView(noteInput)

        val deductCheck = CheckBox(context).apply {
            isChecked = true
            text = context.getString(R.string.rn_chk_auto_deduct)
            textSize = 12.5f
            setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextPrimary))
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT
            ).apply { topMargin = (8f * d).toInt() }
        }
        root.addView(deductCheck)

        val dialog = AlertDialog.Builder(context)
            .setTitle(R.string.notices_dialog_fulfill_title)
            .setView(ScrollView(context).apply { addView(root) })
            .setNegativeButton(R.string.btn_cancel, null)
            .setPositiveButton(R.string.notices_btn_mark_fulfilled, null)
            .create()

        dialog.setOnShowListener {
            dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener {
                val delivNow = kgInput.text.toString().trim().toDoubleOrNull()
                if (delivNow == null || !delivNow.isFinite() || delivNow <= 0.0 || delivNow > Validation.MAX_KG) {
                    Toast.makeText(context, R.string.aramaya_err_qty, Toast.LENGTH_SHORT).show()
                    return@setOnClickListener
                }
                val fDate = dateInput.text.toString().trim()
                if (!Validation.isValidIsoDate(fDate)) {
                    Toast.makeText(context, R.string.meter_err_date, Toast.LENGTH_SHORT).show()
                    return@setOnClickListener
                }
                val newTotalFulfilled = Validation.roundKg((need.fulfilledKg ?: 0.0) + delivNow)
                val nowFulfilled = newTotalFulfilled + Validation.EPSILON >= need.kg
                val fNote = noteInput.text.toString().trim().take(500).ifEmpty { null }
                val updated = need.copy(
                    status = if (nowFulfilled) AramayaNeedStatus.FULFILLED else AramayaNeedStatus.OPEN,
                    fulfilledKg = newTotalFulfilled,
                    fulfilledDate = fDate,
                    fulfilledBy = firebaseSync.editorEmail,
                    fulfilledAt = System.currentTimeMillis(),
                    fulfilledNote = fNote,
                    updatedAt = System.currentTimeMillis()
                )
                firebaseSync.upsertAramayaNeed(updated) { _, _ -> }

                if (deductCheck.isChecked) {
                    val ledgerNote = listOfNotNull(
                        need.note?.takeIf { it.isNotBlank() }?.let { "Aramaya: $it" } ?: "Aramaya rice request",
                        fNote
                    ).joinToString(" · ").take(300)
                    repo.addDailyUpdates(
                        fDate,
                        listOf(
                            DailyUpdateItem(
                                commodity = Commodity.RICE,
                                isAdd = false,
                                weightKg = Validation.roundKg(delivNow),
                                bags = null,
                                variety = need.variety,
                                destination = "Aramaya",
                                note = ledgerNote
                            )
                        )
                    )
                }

                Toast.makeText(
                    context,
                    if (nowFulfilled) R.string.notices_toast_fulfilled else R.string.rn_toast_partial_saved,
                    Toast.LENGTH_SHORT
                ).show()
                dialog.dismiss()
                onDone()
            }
        }
        dialog.show()
    }

    private fun showAddEditDialog(existing: AramayaRiceNeed?, onSaved: () -> Unit) {
        val d = context.resources.displayMetrics.density
        val root = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            setPadding((16f * d).toInt(), (12f * d).toInt(), (16f * d).toInt(), (6f * d).toInt())
        }
        fun makeLabel(t: String) = TextView(context).apply {
            text = t
            textSize = 12.5f
            setTypeface(typeface, android.graphics.Typeface.BOLD)
            setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextSecondary))
            setPadding(0, (8f * d).toInt(), 0, (3f * d).toInt())
        }
        fun makeInput(hint: String, type: Int, valStr: String? = null) = EditText(context).apply {
            this.hint = hint
            this.inputType = type
            if (!valStr.isNullOrBlank()) setText(valStr)
            textSize = 14f
            setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextPrimary))
            setHintTextColor(ThemeHelper.resolveColor(context, R.attr.psTextSecondary))
            setBackgroundResource(R.drawable.bg_input)
            setPadding((10f * d).toInt(), (8f * d).toInt(), (10f * d).toInt(), (8f * d).toInt())
        }

        val kgInput = makeInput("e.g. 250", InputType.TYPE_CLASS_NUMBER or InputType.TYPE_NUMBER_FLAG_DECIMAL, existing?.kg?.let { Formatters.formatPlainKgForInput(it) })
        val reqDateInput = makeInput("yyyy-MM-dd", InputType.TYPE_CLASS_DATETIME or InputType.TYPE_DATETIME_VARIATION_DATE, existing?.date ?: Formatters.todayIso())
        val dueDateInput = makeInput(context.getString(R.string.hint_optional), InputType.TYPE_CLASS_DATETIME or InputType.TYPE_DATETIME_VARIATION_DATE, existing?.dueDate)
        val noteInput = makeInput(context.getString(R.string.aramaya_hint_note), InputType.TYPE_CLASS_TEXT, existing?.note)

        // Quick weight chips
        root.addView(makeLabel(context.getString(R.string.aramaya_label_qty_fmt, "kg")))
        val kgChipsRow = LinearLayout(context).apply { orientation = LinearLayout.HORIZONTAL }
        for (q in listOf(500, 1000, 3000, 5000)) {
            kgChipsRow.addView(Button(context).apply {
                text = "$q kg"
                isAllCaps = false
                textSize = 11.5f
                minWidth = 0
                minimumWidth = 0
                minHeight = (30f * d).toInt()
                minimumHeight = (30f * d).toInt()
                elevation = 0f
                stateListAnimator = null
                setBackgroundResource(R.drawable.bg_notice_btn_neutral)
                setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextPrimary))
                setPadding((8f * d).toInt(), (3f * d).toInt(), (8f * d).toInt(), (3f * d).toInt())
                layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply { marginEnd = (4f * d).toInt() }
                setOnClickListener { kgInput.setText(q.toString()) }
            })
        }
        root.addView(kgChipsRow)
        root.addView(kgInput.apply {
            layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = (5f * d).toInt() }
        })

        // Priority chips
        var priority = existing?.priority ?: NoticePriority.NORMAL
        root.addView(makeLabel(context.getString(R.string.notices_field_priority)))
        val btnNormal = Button(context).apply {
            text = context.getString(R.string.notices_priority_normal)
            isAllCaps = false; textSize = 12.5f; elevation = 0f; stateListAnimator = null
            layoutParams = LinearLayout.LayoutParams(0, (38f * d).toInt(), 1f).apply { marginEnd = (4f * d).toInt() }
        }
        val btnUrgent = Button(context).apply {
            text = context.getString(R.string.notices_priority_urgent)
            isAllCaps = false; textSize = 12.5f; elevation = 0f; stateListAnimator = null
            layoutParams = LinearLayout.LayoutParams(0, (38f * d).toInt(), 1f).apply { marginStart = (4f * d).toInt() }
        }
        fun applyPrio() {
            val onP = ThemeHelper.resolveColor(context, R.attr.psTextOnPrimary)
            val pTxt = ThemeHelper.resolveColor(context, R.attr.psTextPrimary)
            if (priority == NoticePriority.NORMAL) {
                btnNormal.setBackgroundResource(R.drawable.bg_btn_primary); btnNormal.setTextColor(onP)
                btnUrgent.setBackgroundResource(R.drawable.bg_notice_btn_neutral); btnUrgent.setTextColor(pTxt)
            } else {
                btnNormal.setBackgroundResource(R.drawable.bg_notice_btn_neutral); btnNormal.setTextColor(pTxt)
                btnUrgent.setBackgroundResource(R.drawable.bg_notice_badge); btnUrgent.setTextColor(0xFFFFFFFF.toInt())
            }
        }
        applyPrio()
        btnNormal.setOnClickListener { priority = NoticePriority.NORMAL; applyPrio() }
        btnUrgent.setOnClickListener { priority = NoticePriority.URGENT; applyPrio() }
        root.addView(LinearLayout(context).apply {
            orientation = LinearLayout.HORIZONTAL
            addView(btnNormal); addView(btnUrgent)
        })

        // Requested & Due Dates
        val reqPick = Button(context).apply {
            text = context.getString(R.string.btn_pick); isAllCaps = false; textSize = 12f
            setBackgroundResource(R.drawable.bg_notice_btn_neutral)
            setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextPrimary))
            elevation = 0f; stateListAnimator = null
        }
        UiHelpers.bindDatePicker(context, reqDateInput, reqPick, defaultToToday = false)
        root.addView(makeLabel(context.getString(R.string.rn_label_req_date)))
        root.addView(LinearLayout(context).apply {
            orientation = LinearLayout.HORIZONTAL
            addView(reqDateInput, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply { marginEnd = (6f * d).toInt() })
            addView(reqPick)
        })

        val duePick = Button(context).apply {
            text = context.getString(R.string.btn_pick); isAllCaps = false; textSize = 12f
            setBackgroundResource(R.drawable.bg_notice_btn_neutral)
            setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextPrimary))
            elevation = 0f; stateListAnimator = null
        }
        UiHelpers.bindDatePicker(context, dueDateInput, duePick, defaultToToday = false)
        root.addView(makeLabel(context.getString(R.string.rn_label_due_date)))
        root.addView(LinearLayout(context).apply {
            orientation = LinearLayout.HORIZONTAL
            addView(dueDateInput, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply { marginEnd = (6f * d).toInt() })
            addView(duePick)
        })

        // Variety preference
        val varietyInput = AutoCompleteTextView(context).apply {
            hint = context.getString(R.string.hint_optional)
            isFocusable = false
            if (!existing?.variety.isNullOrBlank()) setText(existing?.variety)
            textSize = 14f
            setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextPrimary))
            setHintTextColor(ThemeHelper.resolveColor(context, R.attr.psTextSecondary))
            setBackgroundResource(R.drawable.bg_input)
            setPadding((10f * d).toInt(), (8f * d).toInt(), (10f * d).toInt(), (8f * d).toInt())
        }
        val varPick = Button(context).apply {
            text = context.getString(R.string.btn_pick); isAllCaps = false; textSize = 12f
            setBackgroundResource(R.drawable.bg_notice_btn_neutral)
            setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextPrimary))
            elevation = 0f; stateListAnimator = null
        }
        UiHelpers.bindVarietyDropdown(context, repo, Commodity.RICE, varietyInput, varPick)
        root.addView(makeLabel(context.getString(R.string.label_rice_variety)))
        root.addView(LinearLayout(context).apply {
            orientation = LinearLayout.HORIZONTAL
            addView(varietyInput, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply { marginEnd = (6f * d).toInt() })
            addView(varPick)
        })

        // Reason quick picks + note
        root.addView(makeLabel(context.getString(R.string.label_note_optional)))
        val reasonsRow = LinearLayout(context).apply { orientation = LinearLayout.HORIZONTAL }
        for (resId in listOf(R.string.rn_preset_katina, R.string.rn_preset_poya, R.string.rn_preset_dakkhineyyo)) {
            val lbl = context.getString(resId)
            reasonsRow.addView(Button(context).apply {
                text = lbl; isAllCaps = false; textSize = 11.5f; minWidth = 0; minimumWidth = 0
                minHeight = (30f * d).toInt(); minimumHeight = (30f * d).toInt()
                elevation = 0f; stateListAnimator = null
                setBackgroundResource(R.drawable.bg_notice_btn_neutral)
                setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextPrimary))
                setPadding((9f * d).toInt(), (3f * d).toInt(), (9f * d).toInt(), (3f * d).toInt())
                layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { marginEnd = (5f * d).toInt() }
                setOnClickListener { noteInput.setText(lbl); noteInput.setSelection(lbl.length) }
            })
        }
        root.addView(HorizontalScrollView(context).apply {
            isHorizontalScrollBarEnabled = false
            addView(reasonsRow)
        })
        root.addView(noteInput.apply {
            layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = (5f * d).toInt() }
        })

        // Editing fulfillment fields when existing request is fulfilled or partially delivered
        val showFulfillEdit = existing != null && (existing.status == AramayaNeedStatus.FULFILLED || (existing.fulfilledKg ?: 0.0) > 0.0)
        val fDateEdit = makeInput("yyyy-MM-dd", InputType.TYPE_CLASS_DATETIME or InputType.TYPE_DATETIME_VARIATION_DATE, existing?.fulfilledDate)
        val fKgEdit = makeInput("kg", InputType.TYPE_CLASS_NUMBER or InputType.TYPE_NUMBER_FLAG_DECIMAL, existing?.fulfilledKg?.let { Formatters.formatPlainKgForInput(it) })
        val fNoteEdit = makeInput(context.getString(R.string.notices_hint_fulfill_note), InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE, existing?.fulfilledNote)
        if (showFulfillEdit) {
            root.addView(makeLabel(context.getString(R.string.rn_label_fulfilled_date)))
            root.addView(fDateEdit)
            root.addView(makeLabel(context.getString(R.string.rn_label_fulfilled_kg)))
            root.addView(fKgEdit)
            root.addView(makeLabel(context.getString(R.string.notices_field_fulfill_note)))
            root.addView(fNoteEdit)
        }

        val dialog = AlertDialog.Builder(context)
            .setTitle(if (existing == null) R.string.rn_btn_add else R.string.aramaya_edit_title)
            .setView(ScrollView(context).apply { addView(root) })
            .setNegativeButton(R.string.btn_cancel, null)
            .setPositiveButton(R.string.meter_btn_save, null)
            .create()

        dialog.setOnShowListener {
            dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener {
                val kgVal = kgInput.text.toString().trim().toDoubleOrNull()?.let { Validation.roundKg(it) }
                if (kgVal == null || kgVal <= 0.0 || kgVal > Validation.MAX_KG) {
                    Toast.makeText(context, R.string.aramaya_err_qty, Toast.LENGTH_SHORT).show()
                    return@setOnClickListener
                }
                val rDate = reqDateInput.text.toString().trim().ifEmpty { null }
                if (rDate != null && !Validation.isValidIsoDate(rDate)) {
                    Toast.makeText(context, R.string.meter_err_date, Toast.LENGTH_SHORT).show()
                    return@setOnClickListener
                }
                val dDate = dueDateInput.text.toString().trim().ifEmpty { null }
                if (dDate != null && !Validation.isValidIsoDate(dDate)) {
                    Toast.makeText(context, R.string.meter_err_date, Toast.LENGTH_SHORT).show()
                    return@setOnClickListener
                }
                val fDate = if (showFulfillEdit) fDateEdit.text.toString().trim().ifEmpty { null } else existing?.fulfilledDate
                if (fDate != null && !Validation.isValidIsoDate(fDate)) {
                    Toast.makeText(context, R.string.meter_err_date, Toast.LENGTH_SHORT).show()
                    return@setOnClickListener
                }
                val fKg = if (showFulfillEdit) {
                    val raw = fKgEdit.text.toString().trim()
                    if (raw.isEmpty()) {
                        null
                    } else {
                        val parsed = raw.toDoubleOrNull()?.let { Validation.roundKg(it) }
                        if (parsed == null || parsed < 0.0 || parsed > Validation.MAX_KG) {
                            Toast.makeText(context, R.string.aramaya_err_qty, Toast.LENGTH_SHORT).show()
                            return@setOnClickListener
                        }
                        parsed
                    }
                } else {
                    existing?.fulfilledKg
                }
                val fNote = if (showFulfillEdit) fNoteEdit.text.toString().trim().take(500).ifEmpty { null } else existing?.fulfilledNote
                val now = System.currentTimeMillis()
                val rec = AramayaRiceNeed(
                    id = existing?.id ?: ("ar_" + UUID.randomUUID().toString().replace("-", "").take(16)),
                    kg = kgVal,
                    date = rDate,
                    note = noteInput.text.toString().trim().take(300).ifEmpty { null },
                    updatedAt = now,
                    status = existing?.status ?: AramayaNeedStatus.OPEN,
                    priority = priority,
                    dueDate = dDate,
                    variety = varietyInput.text.toString().trim().ifEmpty { null },
                    requestedBy = existing?.requestedBy ?: firebaseSync.editorEmail,
                    fulfilledKg = fKg,
                    fulfilledDate = fDate,
                    fulfilledBy = existing?.fulfilledBy,
                    fulfilledAt = existing?.fulfilledAt,
                    fulfilledNote = fNote
                )
                firebaseSync.upsertAramayaNeed(rec) { _, _ -> }
                Toast.makeText(context, R.string.aramaya_toast_saved, Toast.LENGTH_SHORT).show()
                dialog.dismiss()
                onSaved()
            }
        }
        dialog.show()
    }

    private fun confirmDelete(item: AramayaRiceNeed) {
        AlertDialog.Builder(context)
            .setTitle(R.string.aramaya_delete_title)
            .setMessage(R.string.aramaya_delete_msg)
            .setNegativeButton(R.string.btn_cancel, null)
            .setPositiveButton(R.string.btn_delete) { _, _ ->
                firebaseSync.deleteAramayaNeed(item.id) { _, _ -> }
                Toast.makeText(context, R.string.aramaya_toast_deleted, Toast.LENGTH_SHORT).show()
                refresh()
                onDataChanged()
            }
            .show()
    }
}
