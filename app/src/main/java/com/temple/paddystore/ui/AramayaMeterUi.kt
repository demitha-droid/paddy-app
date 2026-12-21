package com.temple.paddystore.ui

import android.app.AlertDialog
import android.content.Context
import android.graphics.drawable.GradientDrawable
import android.text.InputType
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import android.widget.Toast
import com.temple.paddystore.R
import com.temple.paddystore.cloud.FirebaseSyncManager
import com.temple.paddystore.data.StoreRepository
import com.temple.paddystore.model.AramayaRiceNeed
import com.temple.paddystore.model.WeightUnit
import com.temple.paddystore.util.Formatters
import com.temple.paddystore.util.LocaleHelper
import com.temple.paddystore.util.ThemeHelper
import com.temple.paddystore.util.Validation
import java.util.UUID

/**
 * Dialog helpers for viewing and (for authorized editors) adding, editing, and removing
 * Aramaya rice-needed target entries. Shipped rice is always computed live from `RICE_OUT`
 * ledger entries tagged Aramaya.
 */
object AramayaMeterUi {

    const val COLOR_GREEN = 0xFF16A34A.toInt()
    const val COLOR_TEAL = 0xFF0D9488.toInt()

    fun showAramayaMeterDialog(
        context: Context,
        repo: StoreRepository,
        firebaseSync: FirebaseSyncManager,
        onChanged: () -> Unit
    ) {
        val d = context.resources.displayMetrics.density
        val isEditor = firebaseSync.isEditorAuthorized
        val unit = LocaleHelper.getWeightUnit(context)

        val root = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            setPadding((16f * d).toInt(), (14f * d).toInt(), (16f * d).toInt(), (8f * d).toInt())
        }

        root.addView(TextView(context).apply {
            text = context.getString(R.string.aramaya_dialog_title)
            textSize = 18f
            setTypeface(typeface, android.graphics.Typeface.BOLD)
            setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextPrimary))
        })
        root.addView(TextView(context).apply {
            text = context.getString(R.string.aramaya_dialog_desc)
            textSize = 12f
            setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextSecondary))
            setPadding(0, (2f * d).toInt(), 0, (10f * d).toInt())
        })

        val summaryCard = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            setPadding((12f * d).toInt(), (10f * d).toInt(), (12f * d).toInt(), (10f * d).toInt())
            background = GradientDrawable().apply {
                shape = GradientDrawable.RECTANGLE
                cornerRadius = 11f * d
                setColor(ThemeHelper.resolveColor(context, R.attr.psBgTabBar))
            }
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT
            ).apply { bottomMargin = (10f * d).toInt() }
        }
        val summaryRow = LinearLayout(context).apply {
            orientation = LinearLayout.HORIZONTAL
        }
        val neededColVal = TextView(context).apply {
            textSize = 15f
            setTypeface(typeface, android.graphics.Typeface.BOLD)
            setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextPrimary))
        }
        val sentColVal = TextView(context).apply {
            textSize = 15f
            setTypeface(typeface, android.graphics.Typeface.BOLD)
            setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextBlue))
        }
        val balanceColLabel = TextView(context).apply {
            textSize = 11f
            setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextSecondary))
        }
        val balanceColVal = TextView(context).apply {
            textSize = 15f
            setTypeface(typeface, android.graphics.Typeface.BOLD)
        }

        fun makeStatCol(labelText: String?, labelView: TextView? = null, valView: TextView): LinearLayout {
            return LinearLayout(context).apply {
                orientation = LinearLayout.VERTICAL
                layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
                val lbl = labelView ?: TextView(context).apply {
                    text = labelText
                    textSize = 11f
                    setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextSecondary))
                }
                addView(lbl)
                addView(valView)
            }
        }
        summaryRow.addView(makeStatCol(context.getString(R.string.aramaya_stat_needed), null, neededColVal))
        summaryRow.addView(makeStatCol(context.getString(R.string.aramaya_stat_sent), null, sentColVal))
        summaryRow.addView(makeStatCol(null, balanceColLabel, balanceColVal))
        summaryCard.addView(summaryRow)
        root.addView(summaryCard)

        val listContainer = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
        }

        fun renderContent() {
            val state = repo.getAramayaRiceMeterState()
            neededColVal.text = Formatters.formatWeightWithUnit(state.totalNeededKg, unit, context)
            sentColVal.text = Formatters.formatWeightWithUnit(state.totalSentKg, unit, context)
            val bal = state.balanceKg
            when {
                state.totalNeededKg <= 0.0 && state.totalSentKg <= 0.0 -> {
                    balanceColLabel.text = context.getString(R.string.aramaya_stat_remaining)
                    balanceColVal.text = "—"
                    balanceColVal.setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextSecondary))
                }
                bal > Validation.EPSILON -> {
                    balanceColLabel.text = context.getString(R.string.aramaya_stat_surplus)
                    balanceColVal.text = "+" + Formatters.formatWeightWithUnit(bal, unit, context)
                    balanceColVal.setTextColor(COLOR_GREEN)
                }
                bal < -Validation.EPSILON -> {
                    balanceColLabel.text = context.getString(R.string.aramaya_stat_remaining)
                    balanceColVal.text = Formatters.formatWeightWithUnit(-bal, unit, context)
                    balanceColVal.setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextOrange))
                }
                else -> {
                    balanceColLabel.text = context.getString(R.string.aramaya_stat_status)
                    balanceColVal.text = context.getString(R.string.aramaya_goal_met_short)
                    balanceColVal.setTextColor(COLOR_GREEN)
                }
            }

            listContainer.removeAllViews()
            if (state.needs.isEmpty()) {
                listContainer.addView(TextView(context).apply {
                    text = context.getString(R.string.aramaya_empty_list)
                    textSize = 13.5f
                    setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextSecondary))
                    setPadding(0, (12f * d).toInt(), 0, (12f * d).toInt())
                    gravity = Gravity.CENTER
                })
                return
            }

            for (item in state.needs) {
                val card = LinearLayout(context).apply {
                    orientation = LinearLayout.VERTICAL
                    setPadding((11f * d).toInt(), (9f * d).toInt(), (11f * d).toInt(), (9f * d).toInt())
                    background = GradientDrawable().apply {
                        shape = GradientDrawable.RECTANGLE
                        cornerRadius = 11f * d
                        setColor(ThemeHelper.resolveColor(context, R.attr.psBgCard))
                        setStroke(
                            (1.1f * d).toInt().coerceAtLeast(1),
                            ThemeHelper.resolveColor(context, R.attr.psBorderSubtle)
                        )
                    }
                    layoutParams = LinearLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT,
                        ViewGroup.LayoutParams.WRAP_CONTENT
                    ).apply { bottomMargin = (7f * d).toInt() }
                }

                val topRow = LinearLayout(context).apply {
                    orientation = LinearLayout.HORIZONTAL
                    gravity = Gravity.CENTER_VERTICAL
                }
                val infoCol = LinearLayout(context).apply {
                    orientation = LinearLayout.VERTICAL
                    layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
                }
                infoCol.addView(TextView(context).apply {
                    text = item.note?.takeIf { it.isNotBlank() }?.let {
                        com.temple.paddystore.util.AutoTranslator.display(context, it)
                    } ?: context.getString(R.string.aramaya_default_entry_label)
                    textSize = 13.5f
                    setTypeface(typeface, android.graphics.Typeface.BOLD)
                    setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextPrimary))
                })
                if (!item.date.isNullOrBlank()) {
                    infoCol.addView(TextView(context).apply {
                        text = item.date
                        textSize = 11.5f
                        setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextSecondary))
                    })
                }
                val qtyView = TextView(context).apply {
                    text = Formatters.formatWeightWithUnit(item.kg, unit, context)
                    textSize = 14.5f
                    setTypeface(typeface, android.graphics.Typeface.BOLD)
                    setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextGold))
                    layoutParams = LinearLayout.LayoutParams(
                        ViewGroup.LayoutParams.WRAP_CONTENT,
                        ViewGroup.LayoutParams.WRAP_CONTENT
                    ).apply { marginStart = (8f * d).toInt() }
                }
                topRow.addView(infoCol)
                topRow.addView(qtyView)
                card.addView(topRow)

                if (isEditor) {
                    val actions = LinearLayout(context).apply {
                        orientation = LinearLayout.HORIZONTAL
                        layoutParams = LinearLayout.LayoutParams(
                            ViewGroup.LayoutParams.MATCH_PARENT,
                            ViewGroup.LayoutParams.WRAP_CONTENT
                        ).apply { topMargin = (7f * d).toInt() }
                    }
                    val btnEdit = Button(context).apply {
                        text = context.getString(R.string.meter_btn_edit)
                        isAllCaps = false
                        textSize = 12f
                        setTypeface(typeface, android.graphics.Typeface.BOLD)
                        setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextPrimary))
                        setBackgroundResource(R.drawable.bg_notice_btn_neutral)
                        setPadding((8f * d).toInt(), (5f * d).toInt(), (8f * d).toInt(), (5f * d).toInt())
                        minHeight = 0
                        minimumHeight = (34f * d).toInt()
                        elevation = 0f
                        stateListAnimator = null
                        layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply {
                            marginEnd = (5f * d).toInt()
                        }
                        setOnClickListener {
                            showAddEditNeedDialog(context, firebaseSync, item) {
                                renderContent()
                                onChanged()
                            }
                        }
                    }
                    val btnDel = Button(context).apply {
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
                            marginStart = (5f * d).toInt()
                        }
                        setOnClickListener {
                            confirmDeleteNeed(context, firebaseSync, item) {
                                renderContent()
                                onChanged()
                            }
                        }
                    }
                    actions.addView(btnEdit)
                    actions.addView(btnDel)
                    card.addView(actions)
                }

                listContainer.addView(card)
            }
        }

        if (isEditor) {
            val addBtn = Button(context).apply {
                text = context.getString(R.string.aramaya_btn_add)
                isAllCaps = false
                textSize = 14f
                setTypeface(typeface, android.graphics.Typeface.BOLD)
                setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextOnPrimary))
                setBackgroundResource(R.drawable.bg_btn_primary)
                setPadding((12f * d).toInt(), (9f * d).toInt(), (12f * d).toInt(), (9f * d).toInt())
                elevation = 0f
                stateListAnimator = null
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT,
                    ViewGroup.LayoutParams.WRAP_CONTENT
                ).apply { bottomMargin = (8f * d).toInt() }
                setOnClickListener {
                    showAddEditNeedDialog(context, firebaseSync, null) {
                        renderContent()
                        onChanged()
                    }
                }
            }
            root.addView(addBtn)
        }

        val scroll = ScrollView(context).apply {
            addView(listContainer)
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                0,
                1f
            )
        }
        root.addView(scroll)

        val dialog = AlertDialog.Builder(context)
            .setView(root)
            .setNegativeButton(R.string.more_menu_close, null)
            .create()
        val trListener: () -> Unit = { renderContent() }
        com.temple.paddystore.util.AutoTranslator.addListener(trListener)
        dialog.setOnDismissListener {
            com.temple.paddystore.util.AutoTranslator.removeListener(trListener)
        }
        renderContent()
        dialog.show()
    }

    fun showAddEditNeedDialog(
        context: Context,
        firebaseSync: FirebaseSyncManager,
        existing: AramayaRiceNeed?,
        onSaved: () -> Unit
    ) {
        val d = context.resources.displayMetrics.density
        val unit = LocaleHelper.getWeightUnit(context)
        val unitLabel = Formatters.unitLabel(unit, context)
        val pad = (16f * d).toInt()

        val root = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(pad, (12f * d).toInt(), pad, (6f * d).toInt())
        }

        fun makeLabel(text: String): TextView = TextView(context).apply {
            this.text = text
            textSize = 12.5f
            setTypeface(typeface, android.graphics.Typeface.BOLD)
            setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextSecondary))
            setPadding(0, (8f * d).toInt(), 0, (3f * d).toInt())
        }

        fun makeInput(hint: String, inputType: Int, value: String? = null): EditText = EditText(context).apply {
            this.hint = hint
            this.inputType = inputType
            if (!value.isNullOrBlank()) setText(value)
            textSize = 14.5f
            setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextPrimary))
            setHintTextColor(ThemeHelper.resolveColor(context, R.attr.psTextSecondary))
            setBackgroundResource(R.drawable.bg_input)
            setPadding((10f * d).toInt(), (9f * d).toInt(), (10f * d).toInt(), (9f * d).toInt())
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT
            )
        }

        val initialQty = existing?.let { Formatters.formatPlainWeightForInput(it.kg, unit) }
        val qtyInput = makeInput(
            if (unit == WeightUnit.TONS) "e.g. 0.5" else "e.g. 500",
            InputType.TYPE_CLASS_NUMBER or InputType.TYPE_NUMBER_FLAG_DECIMAL,
            initialQty
        )
        val dateInput = makeInput(
            "yyyy-MM-dd",
            InputType.TYPE_CLASS_DATETIME or InputType.TYPE_DATETIME_VARIATION_DATE,
            existing?.date ?: Formatters.todayIso()
        )
        val noteInput = makeInput(
            context.getString(R.string.aramaya_hint_note),
            InputType.TYPE_CLASS_TEXT,
            existing?.note
        )

        val dateRow = LinearLayout(context).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
        }
        dateInput.layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply {
            marginEnd = (6f * d).toInt()
        }
        val pickBtn = Button(context).apply {
            text = context.getString(R.string.btn_pick)
            isAllCaps = false
            textSize = 12f
            setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextPrimary))
            setBackgroundResource(R.drawable.bg_notice_btn_neutral)
            setPadding((10f * d).toInt(), (7f * d).toInt(), (10f * d).toInt(), (7f * d).toInt())
            minWidth = 0
            minHeight = 0
            elevation = 0f
            stateListAnimator = null
        }
        val clrBtn = Button(context).apply {
            text = "×"
            isAllCaps = false
            textSize = 15f
            setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextSecondary))
            setBackgroundResource(R.drawable.bg_notice_btn_neutral)
            setPadding((9f * d).toInt(), (5f * d).toInt(), (9f * d).toInt(), (5f * d).toInt())
            minWidth = 0
            minHeight = 0
            elevation = 0f
            stateListAnimator = null
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT,
                ViewGroup.LayoutParams.WRAP_CONTENT
            ).apply { marginStart = (4f * d).toInt() }
            setOnClickListener { dateInput.setText("") }
        }
        UiHelpers.bindDatePicker(context, dateInput, pickBtn, defaultToToday = false)
        dateRow.addView(dateInput)
        dateRow.addView(pickBtn)
        dateRow.addView(clrBtn)

        root.addView(makeLabel(context.getString(R.string.aramaya_label_qty_fmt, unitLabel)))
        root.addView(qtyInput)
        root.addView(makeLabel(context.getString(R.string.aramaya_label_date_optional)))
        root.addView(dateRow)
        root.addView(makeLabel(context.getString(R.string.label_note_optional)))
        root.addView(noteInput)

        val scroll = ScrollView(context).apply { addView(root) }
        val titleRes = if (existing == null) R.string.aramaya_add_title else R.string.aramaya_edit_title

        val dialog = AlertDialog.Builder(context)
            .setTitle(titleRes)
            .setView(scroll)
            .setNegativeButton(R.string.btn_cancel, null)
            .setPositiveButton(R.string.meter_btn_save, null)
            .create()

        dialog.setOnShowListener {
            dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener {
                val rawQty = qtyInput.text.toString().trim().toDoubleOrNull()
                val kgVal = rawQty?.let {
                    if (unit == WeightUnit.TONS) Validation.roundKg(it * 1000.0) else Validation.roundKg(it)
                }
                if (kgVal == null || kgVal <= 0.0 || kgVal > Validation.MAX_KG) {
                    Toast.makeText(context, context.getString(R.string.aramaya_err_qty), Toast.LENGTH_SHORT).show()
                    return@setOnClickListener
                }
                val dateRaw = dateInput.text.toString().trim()
                val cleanDate = if (dateRaw.isEmpty()) null else {
                    if (!Validation.isValidIsoDate(dateRaw)) {
                        Toast.makeText(context, context.getString(R.string.meter_err_date), Toast.LENGTH_SHORT).show()
                        return@setOnClickListener
                    }
                    dateRaw
                }
                val note = noteInput.text.toString().trim().take(200).ifEmpty { null }
                val rec = AramayaRiceNeed(
                    id = existing?.id ?: ("ar_" + UUID.randomUUID().toString().replace("-", "").take(16)),
                    kg = kgVal,
                    date = cleanDate,
                    note = note,
                    updatedAt = System.currentTimeMillis()
                )
                firebaseSync.upsertAramayaNeed(rec) { _, _ -> }
                Toast.makeText(context, context.getString(R.string.aramaya_toast_saved), Toast.LENGTH_SHORT).show()
                dialog.dismiss()
                onSaved()
            }
        }
        dialog.show()
    }

    private fun confirmDeleteNeed(
        context: Context,
        firebaseSync: FirebaseSyncManager,
        item: AramayaRiceNeed,
        onDeleted: () -> Unit
    ) {
        AlertDialog.Builder(context)
            .setTitle(R.string.aramaya_delete_title)
            .setMessage(R.string.aramaya_delete_msg)
            .setNegativeButton(R.string.btn_cancel, null)
            .setPositiveButton(R.string.btn_delete) { _, _ ->
                firebaseSync.deleteAramayaNeed(item.id) { _, _ -> }
                Toast.makeText(context, context.getString(R.string.aramaya_toast_deleted), Toast.LENGTH_SHORT).show()
                onDeleted()
            }
            .show()
    }
}
