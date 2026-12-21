package com.temple.paddystore.ui

import android.app.AlertDialog
import android.content.Context
import android.graphics.drawable.GradientDrawable
import android.text.Editable
import android.text.InputType
import android.text.TextWatcher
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
import com.temple.paddystore.model.KwhDisplayReading
import com.temple.paddystore.model.MeterReading
import com.temple.paddystore.util.Formatters
import com.temple.paddystore.util.ThemeHelper
import com.temple.paddystore.util.Validation
import java.util.UUID

/**
 * Shared UI helpers for viewing, adding, editing, and deleting standalone kWh meter readings
 * (while displaying milling-session meter readings alongside them).
 */
object MeterReadingsUi {

    fun formatDateRange(r: KwhDisplayReading): String {
        val s = r.startDate?.takeIf { it.isNotBlank() }
        val e = r.endDate?.takeIf { it.isNotBlank() }
        return when {
            s != null && e != null && s != e -> "$s → $e"
            s != null -> s
            e != null -> e
            else -> "—"
        }
    }

    fun showMeterReadingsDialog(
        context: Context,
        repo: StoreRepository,
        firebaseSync: FirebaseSyncManager,
        onOpenMilling: () -> Unit,
        onChanged: () -> Unit
    ) {
        val d = context.resources.displayMetrics.density
        val isEditor = firebaseSync.isEditorAuthorized

        val root = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            setPadding((16f * d).toInt(), (14f * d).toInt(), (16f * d).toInt(), (8f * d).toInt())
        }

        root.addView(TextView(context).apply {
            text = context.getString(R.string.dash_kwh_dialog_title)
            textSize = 18f
            setTypeface(typeface, android.graphics.Typeface.BOLD)
            setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextPrimary))
        })
        root.addView(TextView(context).apply {
            text = context.getString(R.string.meter_screen_desc)
            textSize = 12f
            setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextSecondary))
            setPadding(0, (2f * d).toInt(), 0, (10f * d).toInt())
        })

        var dialogRef: AlertDialog? = null

        val listContainer = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
        }

        val totalView = TextView(context).apply {
            textSize = 13.5f
            setTypeface(typeface, android.graphics.Typeface.BOLD)
            setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextPrimary))
            setPadding(0, (8f * d).toInt(), 0, (4f * d).toInt())
        }

        fun renderList() {
            val all = repo.getAllKwhMeterReadings()
            populateReadingRows(
                context = context,
                container = listContainer,
                readings = all,
                isEditor = isEditor,
                onEdit = { mr ->
                    showAddEditDialog(context, repo, firebaseSync, mr) {
                        renderList()
                        onChanged()
                    }
                },
                onDelete = { mr ->
                    confirmDelete(context, repo, firebaseSync, mr) {
                        renderList()
                        onChanged()
                    }
                },
                onOpenMilling = {
                    dialogRef?.dismiss()
                    onOpenMilling()
                }
            )
            val total = all.sumOf { it.kwh }
            totalView.text = context.getString(R.string.dash_kwh_total_fmt, Formatters.formatKg(total))
            totalView.visibility = if (all.isEmpty()) View.GONE else View.VISIBLE
        }

        if (isEditor) {
            val addBtn = Button(context).apply {
                text = context.getString(R.string.meter_btn_add)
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
                    showAddEditDialog(context, repo, firebaseSync, null) {
                        renderList()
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
        root.addView(totalView)

        val builder = AlertDialog.Builder(context)
            .setView(root)
            .setNegativeButton(R.string.more_menu_close, null)
        if (isEditor) {
            builder.setPositiveButton(R.string.dash_kwh_dialog_open_milling) { _, _ ->
                onOpenMilling()
            }
        }
        dialogRef = builder.create()
        val trListener: () -> Unit = { renderList() }
        com.temple.paddystore.util.AutoTranslator.addListener(trListener)
        dialogRef.setOnDismissListener {
            com.temple.paddystore.util.AutoTranslator.removeListener(trListener)
        }
        renderList()
        dialogRef.show()
    }

    fun populateReadingRows(
        context: Context,
        container: LinearLayout,
        readings: List<KwhDisplayReading>,
        isEditor: Boolean,
        onEdit: (MeterReading) -> Unit,
        onDelete: (MeterReading) -> Unit,
        onOpenMilling: () -> Unit
    ) {
        val d = context.resources.displayMetrics.density
        container.removeAllViews()

        if (readings.isEmpty()) {
            container.addView(TextView(context).apply {
                text = context.getString(R.string.dash_kwh_empty)
                textSize = 13.5f
                setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextSecondary))
                setPadding(0, (12f * d).toInt(), 0, (12f * d).toInt())
                gravity = Gravity.CENTER
            })
            return
        }

        for (i in readings.lastIndex downTo 0) {
            val r = readings[i]
            val color = KwhMeterBarView.colorForIndex(i)

            val card = LinearLayout(context).apply {
                orientation = LinearLayout.VERTICAL
                setPadding((11f * d).toInt(), (9f * d).toInt(), (11f * d).toInt(), (9f * d).toInt())
                background = GradientDrawable().apply {
                    shape = GradientDrawable.RECTANGLE
                    cornerRadius = 11f * d
                    setColor((color and 0x00FFFFFF) or 0x16000000)
                    setStroke((1.1f * d).toInt().coerceAtLeast(1), (color and 0x00FFFFFF) or 0x60000000)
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
            val dot = View(context).apply {
                background = GradientDrawable().apply {
                    shape = GradientDrawable.OVAL
                    setColor(color)
                }
                layoutParams = LinearLayout.LayoutParams((10f * d).toInt(), (10f * d).toInt()).apply {
                    marginEnd = (9f * d).toInt()
                }
            }
            val textCol = LinearLayout(context).apply {
                orientation = LinearLayout.VERTICAL
                layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
            }
            val titleRow = LinearLayout(context).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
            }
            titleRow.addView(TextView(context).apply {
                text = formatDateRange(r)
                textSize = 13f
                setTypeface(typeface, android.graphics.Typeface.BOLD)
                setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextPrimary))
            })
            val srcBadge = TextView(context).apply {
                text = context.getString(
                    if (r.isFromMilling) R.string.meter_badge_milling else R.string.meter_badge_manual
                )
                textSize = 10f
                setTypeface(typeface, android.graphics.Typeface.BOLD)
                setTextColor(if (r.isFromMilling) 0xFFFFFFFF.toInt() else ThemeHelper.resolveColor(context, R.attr.psTextPrimary))
                background = GradientDrawable().apply {
                    shape = GradientDrawable.RECTANGLE
                    cornerRadius = 99f * d
                    setColor(if (r.isFromMilling) color else ThemeHelper.resolveColor(context, R.attr.psBgTabBar))
                }
                setPadding((6f * d).toInt(), (1.5f * d).toInt(), (6f * d).toInt(), (1.5f * d).toInt())
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.WRAP_CONTENT,
                    ViewGroup.LayoutParams.WRAP_CONTENT
                ).apply { marginStart = (6f * d).toInt() }
            }
            titleRow.addView(srcBadge)
            textCol.addView(titleRow)

            if (r.meterStart != null && r.meterEnd != null) {
                textCol.addView(TextView(context).apply {
                    text = context.getString(
                        R.string.dash_kwh_reading_range_fmt,
                        Formatters.formatKg(r.meterStart),
                        Formatters.formatKg(r.meterEnd)
                    )
                    textSize = 11.5f
                    setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextSecondary))
                })
            }
            if (r.riceKg != null) {
                textCol.addView(TextView(context).apply {
                    text = context.getString(
                        R.string.meter_rice_kg_fmt,
                        Formatters.formatKg(r.riceKg)
                    )
                    textSize = 11.5f
                    setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextSecondary))
                })
            }
            if (!r.note.isNullOrBlank()) {
                textCol.addView(TextView(context).apply {
                    text = com.temple.paddystore.util.AutoTranslator.display(context, r.note)
                    textSize = 11.5f
                    setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextSecondary))
                })
            }

            val kwhText = TextView(context).apply {
                text = "${Formatters.formatKg(r.kwh)} kWh"
                textSize = 14f
                setTypeface(typeface, android.graphics.Typeface.BOLD)
                setTextColor(color)
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.WRAP_CONTENT,
                    ViewGroup.LayoutParams.WRAP_CONTENT
                ).apply { marginStart = (8f * d).toInt() }
            }

            topRow.addView(dot)
            topRow.addView(textCol)
            topRow.addView(kwhText)
            card.addView(topRow)

            if (isEditor && !r.isFromMilling && r.standaloneId != null) {
                val mr = MeterReading(
                    id = r.standaloneId,
                    startDate = r.startDate ?: Formatters.todayIso(),
                    endDate = r.endDate,
                    meterStart = r.meterStart,
                    meterEnd = r.meterEnd,
                    kwh = r.kwh,
                    riceKg = r.riceKg,
                    note = r.note,
                    updatedAt = r.updatedAt
                )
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
                    setOnClickListener { onEdit(mr) }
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
                    setOnClickListener { onDelete(mr) }
                }
                actions.addView(btnEdit)
                actions.addView(btnDel)
                card.addView(actions)
            } else if (isEditor && r.isFromMilling) {
                card.setOnClickListener { onOpenMilling() }
            }

            container.addView(card)
        }
    }

    fun showAddEditDialog(
        context: Context,
        repo: StoreRepository,
        firebaseSync: FirebaseSyncManager,
        existing: MeterReading?,
        onSaved: () -> Unit
    ) {
        val d = context.resources.displayMetrics.density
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

        fun makeDateRow(input: EditText, clearable: Boolean): LinearLayout {
            val row = LinearLayout(context).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
            }
            input.layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply {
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
            UiHelpers.bindDatePicker(context, input, pickBtn, defaultToToday = false)
            row.addView(input)
            row.addView(pickBtn)
            if (clearable) {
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
                    setOnClickListener { input.setText("") }
                }
                row.addView(clrBtn)
            }
            return row
        }

        val startDateInput = makeInput(
            "yyyy-MM-dd",
            InputType.TYPE_CLASS_DATETIME or InputType.TYPE_DATETIME_VARIATION_DATE,
            existing?.startDate ?: Formatters.todayIso()
        )
        val endDateInput = makeInput(
            context.getString(R.string.meter_hint_end_date),
            InputType.TYPE_CLASS_DATETIME or InputType.TYPE_DATETIME_VARIATION_DATE,
            existing?.endDate
        )
        val kwhInput = makeInput(
            "e.g. 145.5",
            InputType.TYPE_CLASS_NUMBER or InputType.TYPE_NUMBER_FLAG_DECIMAL,
            existing?.kwh?.let { Formatters.formatPlainKgForInput(it) }
        )
        val meterStartInput = makeInput(
            context.getString(R.string.hint_optional),
            InputType.TYPE_CLASS_NUMBER or InputType.TYPE_NUMBER_FLAG_DECIMAL,
            existing?.meterStart?.let { Formatters.formatPlainKgForInput(it) }
        )
        val meterEndInput = makeInput(
            context.getString(R.string.hint_optional),
            InputType.TYPE_CLASS_NUMBER or InputType.TYPE_NUMBER_FLAG_DECIMAL,
            existing?.meterEnd?.let { Formatters.formatPlainKgForInput(it) }
        )
        val riceKgInput = makeInput(
            context.getString(R.string.meter_hint_rice_kg),
            InputType.TYPE_CLASS_NUMBER or InputType.TYPE_NUMBER_FLAG_DECIMAL,
            existing?.riceKg?.let { Formatters.formatPlainKgForInput(it) }
        )
        val noteInput = makeInput(
            context.getString(R.string.hint_optional),
            InputType.TYPE_CLASS_TEXT,
            existing?.note
        )

        val meterWatcher = object : TextWatcher {
            override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) = Unit
            override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) = Unit
            override fun afterTextChanged(s: Editable?) {
                val ms = meterStartInput.text.toString().trim().toDoubleOrNull()
                val me = meterEndInput.text.toString().trim().toDoubleOrNull()
                if (ms != null && me != null && me > ms) {
                    kwhInput.setText(Formatters.formatPlainKgForInput(Validation.roundKg(me - ms)))
                }
            }
        }
        meterStartInput.addTextChangedListener(meterWatcher)
        meterEndInput.addTextChangedListener(meterWatcher)

        root.addView(makeLabel(context.getString(R.string.meter_label_start_date)))
        root.addView(makeDateRow(startDateInput, clearable = false))

        root.addView(makeLabel(context.getString(R.string.meter_label_end_date)))
        root.addView(makeDateRow(endDateInput, clearable = true))

        root.addView(makeLabel(context.getString(R.string.meter_label_kwh)))
        root.addView(kwhInput)

        val meterRow = LinearLayout(context).apply {
            orientation = LinearLayout.HORIZONTAL
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT
            ).apply { topMargin = (6f * d).toInt() }
        }
        val leftCol = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply {
                marginEnd = (5f * d).toInt()
            }
        }
        leftCol.addView(makeLabel(context.getString(R.string.meter_label_start_reading)))
        leftCol.addView(meterStartInput)
        val rightCol = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply {
                marginStart = (5f * d).toInt()
            }
        }
        rightCol.addView(makeLabel(context.getString(R.string.meter_label_end_reading)))
        rightCol.addView(meterEndInput)
        meterRow.addView(leftCol)
        meterRow.addView(rightCol)
        root.addView(meterRow)

        root.addView(makeLabel(context.getString(R.string.meter_label_rice_kg)))
        root.addView(riceKgInput)

        root.addView(makeLabel(context.getString(R.string.label_note_optional)))
        root.addView(noteInput)

        val scroll = ScrollView(context).apply { addView(root) }
        val titleRes = if (existing == null) R.string.meter_add_title else R.string.meter_edit_title

        val dialog = AlertDialog.Builder(context)
            .setTitle(titleRes)
            .setView(scroll)
            .setNegativeButton(R.string.btn_cancel, null)
            .setPositiveButton(R.string.meter_btn_save, null)
            .create()

        dialog.setOnShowListener {
            dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener {
                val sDate = startDateInput.text.toString().trim()
                if (!Validation.isValidIsoDate(sDate)) {
                    Toast.makeText(context, context.getString(R.string.meter_err_date), Toast.LENGTH_SHORT).show()
                    return@setOnClickListener
                }
                val eDateRaw = endDateInput.text.toString().trim()
                val eDate = if (eDateRaw.isEmpty()) null else {
                    if (!Validation.isValidIsoDate(eDateRaw)) {
                        Toast.makeText(context, context.getString(R.string.meter_err_date), Toast.LENGTH_SHORT).show()
                        return@setOnClickListener
                    }
                    if (eDateRaw < sDate) {
                        Toast.makeText(context, context.getString(R.string.meter_err_end_before_start), Toast.LENGTH_SHORT).show()
                        return@setOnClickListener
                    }
                    eDateRaw
                }

                val msRaw = meterStartInput.text.toString().trim()
                val meRaw = meterEndInput.text.toString().trim()
                val ms = if (msRaw.isEmpty()) null else msRaw.toDoubleOrNull()
                val me = if (meRaw.isEmpty()) null else meRaw.toDoubleOrNull()
                if (msRaw.isNotEmpty() && (ms == null || ms < 0.0 || ms > Validation.MAX_KWH)) {
                    Toast.makeText(context, context.getString(R.string.meter_err_kwh), Toast.LENGTH_SHORT).show()
                    return@setOnClickListener
                }
                if (meRaw.isNotEmpty() && (me == null || me < 0.0 || me > Validation.MAX_KWH)) {
                    Toast.makeText(context, context.getString(R.string.meter_err_kwh), Toast.LENGTH_SHORT).show()
                    return@setOnClickListener
                }
                if (ms != null && me != null && me <= ms) {
                    Toast.makeText(context, context.getString(R.string.meter_err_end_reading), Toast.LENGTH_SHORT).show()
                    return@setOnClickListener
                }

                val kwhRaw = kwhInput.text.toString().trim()
                val kwhVal = when {
                    kwhRaw.isNotEmpty() -> kwhRaw.toDoubleOrNull()
                    ms != null && me != null -> Validation.roundKg(me - ms)
                    else -> null
                }
                if (kwhVal == null || kwhVal <= 0.0 || kwhVal > Validation.MAX_KWH) {
                    Toast.makeText(context, context.getString(R.string.meter_err_kwh), Toast.LENGTH_SHORT).show()
                    return@setOnClickListener
                }

                val riceRaw = riceKgInput.text.toString().trim()
                val riceVal = if (riceRaw.isEmpty()) null else riceRaw.toDoubleOrNull()
                if (riceRaw.isNotEmpty() && (riceVal == null || !riceVal.isFinite() || riceVal < 0.0 || riceVal > Validation.MAX_KG)) {
                    Toast.makeText(context, context.getString(R.string.meter_err_rice_kg), Toast.LENGTH_SHORT).show()
                    return@setOnClickListener
                }

                val note = noteInput.text.toString().trim().take(300).ifEmpty { null }
                val rec = MeterReading(
                    id = existing?.id ?: ("mr_" + UUID.randomUUID().toString().replace("-", "").take(16)),
                    startDate = sDate,
                    endDate = eDate,
                    meterStart = ms?.let { Validation.roundKg(it) },
                    meterEnd = me?.let { Validation.roundKg(it) },
                    kwh = Validation.roundKg(kwhVal),
                    riceKg = riceVal?.let { Validation.roundKg(it) },
                    note = note,
                    updatedAt = System.currentTimeMillis()
                )
                firebaseSync.upsertMeterReading(rec) { _, _ -> }
                Toast.makeText(context, context.getString(R.string.meter_toast_saved), Toast.LENGTH_SHORT).show()
                dialog.dismiss()
                onSaved()
            }
        }
        dialog.show()
    }

    fun confirmDelete(
        context: Context,
        repo: StoreRepository,
        firebaseSync: FirebaseSyncManager,
        reading: MeterReading,
        onDeleted: () -> Unit
    ) {
        AlertDialog.Builder(context)
            .setTitle(R.string.meter_delete_title)
            .setMessage(R.string.meter_delete_msg)
            .setNegativeButton(R.string.btn_cancel, null)
            .setPositiveButton(R.string.btn_delete) { _, _ ->
                firebaseSync.deleteMeterReading(reading.id) { _, _ -> }
                Toast.makeText(context, context.getString(R.string.meter_toast_deleted), Toast.LENGTH_SHORT).show()
                onDeleted()
            }
            .show()
    }
}
