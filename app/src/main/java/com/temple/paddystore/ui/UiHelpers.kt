package com.temple.paddystore.ui

import android.app.AlertDialog
import android.app.DatePickerDialog
import android.content.Context
import android.content.Intent
import android.text.Editable
import android.text.TextWatcher
import android.view.LayoutInflater
import android.view.View
import android.widget.ArrayAdapter
import android.widget.AutoCompleteTextView
import android.widget.Button
import android.widget.CheckBox
import android.widget.EditText
import android.widget.TextView
import android.widget.Toast
import com.temple.paddystore.R
import com.temple.paddystore.data.StoreProvider
import com.temple.paddystore.data.StoreRepository
import com.temple.paddystore.model.Commodity
import com.temple.paddystore.model.HistoryItem
import com.temple.paddystore.model.LedgerEntry
import com.temple.paddystore.model.LedgerKind
import com.temple.paddystore.model.MillingRecord
import com.temple.paddystore.model.OpResult
import com.temple.paddystore.model.WeightUnit
import com.temple.paddystore.util.Formatters
import com.temple.paddystore.util.LocaleHelper
import com.temple.paddystore.util.ParseResult
import com.temple.paddystore.util.ThemeHelper
import com.temple.paddystore.util.Validation
import java.time.LocalDate

/**
 * Shared UI utilities for date pickers, variety/destination dropdowns, approx. bag hints,
 * kWh meter live diff, milling session editor, stock correction, and safe deletion.
 */
object UiHelpers {

    fun bindDatePicker(
        context: Context,
        editText: EditText,
        pickButton: Button,
        defaultToToday: Boolean = true
    ) {
        if (defaultToToday && editText.text.isNullOrBlank()) {
            editText.setText(Formatters.todayIso())
        }
        pickButton.setOnClickListener {
            val initial = try {
                LocalDate.parse(editText.text.toString().trim())
            } catch (_: Exception) {
                LocalDate.now()
            }
            DatePickerDialog(
                context,
                { _, year, month, dayOfMonth ->
                    val picked = LocalDate.of(year, month + 1, dayOfMonth).toString()
                    editText.setText(picked)
                    editText.setSelection(picked.length)
                },
                initial.year,
                initial.monthValue - 1,
                initial.dayOfMonth
            ).show()
        }
    }

    fun updateAutoComplete(context: Context, field: AutoCompleteTextView, items: List<String>) {
        val adapter = ArrayAdapter(context, android.R.layout.simple_dropdown_item_1line, items)
        field.setAdapter(adapter)
    }

    private fun isEditor(context: Context): Boolean =
        StoreProvider.getFirebaseSyncManager(context).isEditorAuthorized

    fun bindVarietyDropdown(
        context: Context,
        repo: StoreRepository,
        commodity: Commodity,
        field: AutoCompleteTextView,
        pickButton: Button
    ) {
        val titleRes = if (commodity == Commodity.RICE) R.string.label_rice_variety
        else R.string.label_paddy_variety
        val opener = View.OnClickListener {
            val existing = repo.getVarietyOptions(commodity)
            val editor = isEditor(context)
            val addNewLabel = context.getString(R.string.action_add_new_variety)
            val clearLabel = "— (${context.getString(R.string.hint_optional)})"
            val options = ArrayList<String>(existing.size + 2)
            options.addAll(existing)
            if (editor) options.add(addNewLabel)
            options.add(clearLabel)

            val builder = AlertDialog.Builder(context)
                .setTitle(titleRes)
                .setItems(options.toTypedArray()) { _, which ->
                    val chosen = options[which]
                    when {
                        editor && chosen == addNewLabel ->
                            promptNewVariety(context, repo, commodity, field)
                        chosen == clearLabel -> field.setText("")
                        else -> field.setText(chosen)
                    }
                }
                .setNegativeButton(R.string.btn_cancel, null)

            if (editor) {
                builder.setNeutralButton(R.string.btn_manage_list) { _, _ ->
                    showManageDropdownDialog(
                        context = context,
                        title = context.getString(titleRes),
                        loadItems = { repo.getVarietyOptions(commodity) },
                        displayItem = { it },
                        onAdd = { name ->
                            repo.addCustomVariety(commodity, name)
                            field.setText(name)
                        },
                        onRename = { oldVal, newVal ->
                            repo.renameVarietyOption(commodity, oldVal, newVal)
                            if (field.text.toString().trim().equals(oldVal, ignoreCase = true)) {
                                field.setText(newVal)
                            }
                        },
                        onRemove = { oldVal ->
                            repo.removeVarietyOption(commodity, oldVal)
                            if (field.text.toString().trim().equals(oldVal, ignoreCase = true)) {
                                field.setText("")
                            }
                        },
                        addTitleRes = R.string.dialog_add_variety_title
                    )
                }
            }
            builder.show()
        }
        field.setOnClickListener(opener)
        pickButton.setOnClickListener(opener)
    }

    private fun promptNewVariety(
        context: Context,
        repo: StoreRepository,
        commodity: Commodity,
        field: AutoCompleteTextView
    ) {
        val input = EditText(context).apply {
            hint = context.getString(R.string.hint_new_variety_name)
            setPadding(48, 32, 48, 24)
        }
        AlertDialog.Builder(context)
            .setTitle(R.string.dialog_add_variety_title)
            .setView(input)
            .setNegativeButton(R.string.btn_cancel, null)
            .setPositiveButton(R.string.btn_add) { _, _ ->
                val name = input.text.toString().trim()
                if (name.isNotEmpty()) {
                    repo.addCustomVariety(commodity, name)
                    field.setText(name)
                }
            }
            .show()
    }

    private fun showManageDropdownDialog(
        context: Context,
        title: String,
        loadItems: () -> List<String>,
        displayItem: (String) -> String,
        onAdd: (String) -> Unit,
        onRename: (String, String) -> Unit,
        onRemove: (String) -> Unit,
        addTitleRes: Int
    ) {
        val items = loadItems()
        val displayItems = items.map(displayItem).toTypedArray()
        val builder = AlertDialog.Builder(context)
            .setTitle("${context.getString(R.string.dialog_manage_list_title)} · $title")
            .setNegativeButton(R.string.more_menu_close, null)
            .setPositiveButton(R.string.btn_add) { _, _ ->
                val input = EditText(context).apply {
                    hint = context.getString(R.string.hint_item_name)
                    setPadding(48, 32, 48, 24)
                }
                AlertDialog.Builder(context)
                    .setTitle(addTitleRes)
                    .setView(input)
                    .setNegativeButton(R.string.btn_cancel, null)
                    .setPositiveButton(R.string.btn_add) { _, _ ->
                        val name = input.text.toString().trim()
                        if (name.isNotEmpty()) onAdd(name)
                    }
                    .show()
            }

        if (items.isEmpty()) {
            builder.setMessage(R.string.msg_list_empty)
        } else {
            builder.setItems(displayItems) { _, which ->
                val chosenRaw = items[which]
                val chosenDisplay = displayItems[which]
                val actions = arrayOf(
                    context.getString(R.string.action_edit_item),
                    context.getString(R.string.action_remove_item)
                )
                AlertDialog.Builder(context)
                    .setTitle(chosenDisplay)
                    .setItems(actions) { _, act ->
                        if (act == 0) {
                            val input = EditText(context).apply {
                                hint = context.getString(R.string.hint_item_name)
                                setText(chosenDisplay)
                                setSelection(text.length)
                                setPadding(48, 32, 48, 24)
                            }
                            AlertDialog.Builder(context)
                                .setTitle(R.string.dialog_edit_item_title)
                                .setView(input)
                                .setNegativeButton(R.string.btn_cancel, null)
                                .setPositiveButton(R.string.btn_update_milling) { _, _ ->
                                    val updated = input.text.toString().trim()
                                    if (updated.isNotEmpty()) onRename(chosenRaw, updated)
                                }
                                .show()
                        } else {
                            onRemove(chosenRaw)
                        }
                    }
                    .setNegativeButton(R.string.btn_cancel, null)
                    .show()
            }
        }
        builder.show()
    }

    fun displayDestination(context: Context, raw: String?): String {
        val trimmed = raw?.trim().orEmpty()
        if (trimmed.isEmpty()) return "—"
        return when (trimmed.lowercase()) {
            "aramaya", "arama", "ආරාමය" -> context.getString(R.string.dest_aramaya)
            "kitchen", "මුළුතැන්ගෙය" -> context.getString(R.string.dest_kitchen)
            else -> com.temple.paddystore.util.AutoTranslator.display(context, trimmed)
        }
    }

    fun canonicalDestination(raw: String?): String? {
        val trimmed = raw?.trim().orEmpty()
        if (trimmed.isEmpty()) return null
        return when (trimmed.lowercase()) {
            "aramaya", "arama", "ආරාමය" -> "Aramaya"
            "kitchen", "මුළුතැන්ගෙය" -> "Kitchen"
            else -> trimmed
        }
    }

    fun bindRiceDestinationDropdown(
        context: Context,
        repo: StoreRepository,
        field: AutoCompleteTextView,
        pickButton: Button
    ) {
        val opener = View.OnClickListener {
            val rawOptions = repo.getRiceDestinationOptions()
            val editor = isEditor(context)
            val addNewLabel = context.getString(R.string.action_add_new_item)
            val clearLabel = "— (${context.getString(R.string.hint_optional)})"
            val displayList = ArrayList<String>(rawOptions.size + 2)
            for (raw in rawOptions) displayList.add(displayDestination(context, raw))
            if (editor) displayList.add(addNewLabel)
            displayList.add(clearLabel)

            val builder = AlertDialog.Builder(context)
                .setTitle(R.string.field_destination)
                .setItems(displayList.toTypedArray()) { _, which ->
                    when {
                        which < rawOptions.size -> field.setText(displayList[which])
                        editor && displayList[which] == addNewLabel -> {
                            val input = EditText(context).apply {
                                hint = context.getString(R.string.hint_item_name)
                                setPadding(48, 32, 48, 24)
                            }
                            AlertDialog.Builder(context)
                                .setTitle(R.string.dialog_add_dest_title)
                                .setView(input)
                                .setNegativeButton(R.string.btn_cancel, null)
                                .setPositiveButton(R.string.btn_add) { _, _ ->
                                    val name = input.text.toString().trim()
                                    val canonical = canonicalDestination(name)
                                    if (canonical != null) {
                                        repo.addRiceDestination(canonical)
                                        field.setText(displayDestination(context, canonical))
                                    }
                                }
                                .show()
                        }
                        else -> field.setText("")
                    }
                }
                .setNegativeButton(R.string.btn_cancel, null)

            if (editor) {
                builder.setNeutralButton(R.string.btn_manage_list) { _, _ ->
                    showManageDropdownDialog(
                        context = context,
                        title = context.getString(R.string.field_destination),
                        loadItems = { repo.getRiceDestinationOptions() },
                        displayItem = { displayDestination(context, it) },
                        onAdd = { name ->
                            val canonical = canonicalDestination(name) ?: return@showManageDropdownDialog
                            repo.addRiceDestination(canonical)
                            field.setText(displayDestination(context, canonical))
                        },
                        onRename = { oldVal, newVal ->
                            val newCanonical = canonicalDestination(newVal) ?: return@showManageDropdownDialog
                            repo.renameRiceDestination(oldVal, newCanonical)
                            val curCanon = canonicalDestination(field.text.toString())
                            if (curCanon != null && curCanon.equals(oldVal, ignoreCase = true)) {
                                field.setText(displayDestination(context, newCanonical))
                            }
                        },
                        onRemove = { oldVal ->
                            repo.removeRiceDestination(oldVal)
                            val curCanon = canonicalDestination(field.text.toString())
                            if (curCanon != null && curCanon.equals(oldVal, ignoreCase = true)) {
                                field.setText("")
                            }
                        },
                        addTitleRes = R.string.dialog_add_dest_title
                    )
                }
            }
            builder.show()
        }
        field.setOnClickListener(opener)
        pickButton.setOnClickListener(opener)
    }

    fun bindApproxBagsHint(
        context: Context,
        kgInput: EditText,
        bagsInput: EditText,
        hintView: TextView
    ) {
        val update = {
            val bagsRaw = bagsInput.text.toString().trim()
            val kgRaw = kgInput.text.toString().trim()
            val kgVal = kgRaw.toDoubleOrNull()
            val unit = LocaleHelper.getWeightUnit(context)
            if (bagsRaw.isEmpty() && kgVal != null && kgVal.isFinite() && kgVal > 0.0) {
                val kg = if (unit == WeightUnit.TONS) kgVal * 1000.0 else kgVal
                val approx = Formatters.formatApproxBags(kg)
                hintView.text = context.getString(
                    R.string.label_approx_bags_fmt,
                    Formatters.formatBags(approx)
                )
                hintView.visibility = View.VISIBLE
            } else {
                hintView.visibility = View.GONE
            }
        }
        val watcher = object : TextWatcher {
            override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) = Unit
            override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) = Unit
            override fun afterTextChanged(s: Editable?) = update()
        }
        kgInput.addTextChangedListener(watcher)
        bagsInput.addTextChangedListener(watcher)
        update()
    }

    fun bindMeterUnitsHint(
        context: Context,
        startInput: EditText,
        endInput: EditText,
        hintView: TextView
    ) {
        val update = {
            val s = startInput.text.toString().trim().toDoubleOrNull()
            val e = endInput.text.toString().trim().toDoubleOrNull()
            when {
                s == null || e == null || !s.isFinite() || !e.isFinite() -> {
                    hintView.text = context.getString(R.string.label_meter_units_blank)
                    hintView.setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextSecondary))
                }
                e < s -> {
                    hintView.text = context.getString(R.string.label_meter_units_invalid)
                    hintView.setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextError))
                }
                else -> {
                    val used = Validation.roundKg(e - s)
                    hintView.text = context.getString(R.string.label_meter_units_used, Formatters.formatKwh(used))
                    hintView.setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextBlue))
                }
            }
        }
        val watcher = object : TextWatcher {
            override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) = Unit
            override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) = Unit
            override fun afterTextChanged(s: Editable?) = update()
        }
        startInput.addTextChangedListener(watcher)
        endInput.addTextChangedListener(watcher)
        update()
    }

    fun showError(errorView: TextView, message: String) {
        errorView.text = message
        errorView.visibility = View.VISIBLE
    }

    fun clearError(errorView: TextView) {
        errorView.text = ""
        errorView.visibility = View.GONE
    }

    fun showInfoDialog(context: Context, title: String, message: String) {
        AlertDialog.Builder(context)
            .setTitle(title)
            .setMessage(message)
            .setPositiveButton(R.string.btn_ok, null)
            .show()
    }

    fun openMillingDetail(context: Context, millingId: Long) {
        val intent = Intent(context, MillingDetailActivity::class.java).apply {
            putExtra(MillingDetailActivity.EXTRA_MILLING_ID, millingId)
        }
        context.startActivity(intent)
    }

    fun showEditMillingDialog(
        context: Context,
        repo: StoreRepository,
        milling: MillingRecord,
        onSaved: () -> Unit
    ) {
        val unit = LocaleHelper.getWeightUnit(context)
        val unitLabel = Formatters.unitLabel(unit, context)
        val view = LayoutInflater.from(context).inflate(R.layout.dialog_edit_milling, null)

        val startInput = view.findViewById<EditText>(R.id.edit_milling_start)
        val startPick = view.findViewById<Button>(R.id.btn_edit_milling_start_pick)
        val endInput = view.findViewById<EditText>(R.id.edit_milling_end)
        val endPick = view.findViewById<Button>(R.id.btn_edit_milling_end_pick)
        val varietyInput = view.findViewById<AutoCompleteTextView>(R.id.edit_milling_variety)
        val varietyPick = view.findViewById<Button>(R.id.btn_edit_milling_variety_pick)
        val paddyKgLabel = view.findViewById<TextView>(R.id.edit_milling_paddy_kg_label)
        val paddyKgInput = view.findViewById<EditText>(R.id.edit_milling_paddy_kg)
        val paddyBagsInput = view.findViewById<EditText>(R.id.edit_milling_paddy_bags)
        val approxView = view.findViewById<TextView>(R.id.edit_milling_paddy_bags_approx)
        val riceKgLabel = view.findViewById<TextView>(R.id.edit_milling_rice_kg_label)
        val riceKgInput = view.findViewById<EditText>(R.id.edit_milling_rice_kg)
        val brokenKgLabel = view.findViewById<TextView>(R.id.edit_milling_broken_kg_label)
        val brokenKgInput = view.findViewById<EditText>(R.id.edit_milling_broken_kg)
        val huskBagsInput = view.findViewById<EditText>(R.id.edit_milling_husk_bags)
        val meterStartInput = view.findViewById<EditText>(R.id.edit_milling_meter_start)
        val meterEndInput = view.findViewById<EditText>(R.id.edit_milling_meter_end)
        val meterUnitsLive = view.findViewById<TextView>(R.id.edit_milling_meter_units_live)
        val serviceCheck = view.findViewById<CheckBox>(R.id.edit_milling_service_done)
        val errorView = view.findViewById<TextView>(R.id.edit_milling_error)

        paddyKgLabel.text = context.getString(R.string.label_paddy_out_unit_fmt, unitLabel)
        riceKgLabel.text = context.getString(R.string.label_rice_produced_unit_fmt, unitLabel)
        brokenKgLabel.text = context.getString(R.string.label_broken_unit_fmt, unitLabel)

        startInput.setText(milling.date ?: "")
        endInput.setText(milling.endDate ?: "")
        varietyInput.setText(milling.variety ?: "")
        paddyKgInput.setText(milling.paddyKg?.let { Formatters.formatPlainWeightForInput(it, unit) } ?: "")
        paddyBagsInput.setText(milling.paddyBags?.toString() ?: "")
        riceKgInput.setText(milling.riceKg?.let { Formatters.formatPlainWeightForInput(it, unit) } ?: "")
        brokenKgInput.setText(milling.brokenKg?.let { Formatters.formatPlainWeightForInput(it, unit) } ?: "")
        huskBagsInput.setText(milling.huskBags?.toString() ?: "")
        meterStartInput.setText(milling.meterStart?.let { Formatters.formatPlainKgForInput(it) } ?: "")
        meterEndInput.setText(milling.meterEnd?.let { Formatters.formatPlainKgForInput(it) } ?: "")
        serviceCheck.isChecked = milling.serviceDone

        bindDatePicker(context, startInput, startPick, defaultToToday = false)
        bindDatePicker(context, endInput, endPick, defaultToToday = false)
        bindVarietyDropdown(context, repo, Commodity.PADDY, varietyInput, varietyPick)
        bindApproxBagsHint(context, paddyKgInput, paddyBagsInput, approxView)
        bindMeterUnitsHint(context, meterStartInput, meterEndInput, meterUnitsLive)

        val dialog = AlertDialog.Builder(context)
            .setTitle(R.string.dialog_edit_milling_title)
            .setView(view)
            .setNegativeButton(R.string.btn_cancel, null)
            .setPositiveButton(R.string.btn_update_milling, null)
            .create()

        dialog.setOnShowListener {
            dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener {
                clearError(errorView)

                val startRes = Validation.parseOptionalDate(
                    startInput.text.toString(),
                    context.getString(R.string.label_start_date),
                    context
                )
                if (startRes is ParseResult.Err) {
                    showError(errorView, startRes.message); return@setOnClickListener
                }
                val endRes = Validation.parseOptionalDate(
                    endInput.text.toString(),
                    context.getString(R.string.label_end_date),
                    context
                )
                if (endRes is ParseResult.Err) {
                    showError(errorView, endRes.message); return@setOnClickListener
                }
                val sDate = (startRes as ParseResult.Ok).value
                val eDate = (endRes as ParseResult.Ok).value
                if (sDate != null && eDate != null && eDate < sDate) {
                    showError(errorView, context.getString(R.string.err_end_before_start)); return@setOnClickListener
                }

                val paddyKgRes = Validation.parseOptionalNonNegativeWeight(
                    paddyKgInput.text.toString(),
                    context.getString(R.string.field_paddy_out_unit_fmt, unitLabel),
                    unit, context
                )
                if (paddyKgRes is ParseResult.Err) {
                    showError(errorView, paddyKgRes.message); return@setOnClickListener
                }
                val paddyBagsRes = Validation.parseOptionalNonNegativeBags(
                    paddyBagsInput.text.toString(),
                    context.getString(R.string.field_paddy_out_bags),
                    context
                )
                if (paddyBagsRes is ParseResult.Err) {
                    showError(errorView, paddyBagsRes.message); return@setOnClickListener
                }
                val riceKgRes = Validation.parseOptionalNonNegativeWeight(
                    riceKgInput.text.toString(),
                    context.getString(R.string.field_rice_produced_unit_fmt, unitLabel),
                    unit, context
                )
                if (riceKgRes is ParseResult.Err) {
                    showError(errorView, riceKgRes.message); return@setOnClickListener
                }
                val brokenKgRes = Validation.parseOptionalNonNegativeWeight(
                    brokenKgInput.text.toString(),
                    context.getString(R.string.field_broken_unit_fmt, unitLabel),
                    unit, context
                )
                if (brokenKgRes is ParseResult.Err) {
                    showError(errorView, brokenKgRes.message); return@setOnClickListener
                }
                val huskBagsRes = Validation.parseOptionalNonNegativeBags(
                    huskBagsInput.text.toString(),
                    context.getString(R.string.field_husk_bags),
                    context
                )
                if (huskBagsRes is ParseResult.Err) {
                    showError(errorView, huskBagsRes.message); return@setOnClickListener
                }
                val mStartRes = Validation.parseOptionalMeterReading(
                    meterStartInput.text.toString(),
                    context.getString(R.string.label_meter_start),
                    context
                )
                if (mStartRes is ParseResult.Err) {
                    showError(errorView, mStartRes.message); return@setOnClickListener
                }
                val mEndRes = Validation.parseOptionalMeterReading(
                    meterEndInput.text.toString(),
                    context.getString(R.string.label_meter_end),
                    context
                )
                if (mEndRes is ParseResult.Err) {
                    showError(errorView, mEndRes.message); return@setOnClickListener
                }
                val mStart = (mStartRes as ParseResult.Ok).value
                val mEnd = (mEndRes as ParseResult.Ok).value
                if (mStart != null && mEnd != null && mEnd < mStart) {
                    showError(errorView, context.getString(R.string.err_meter_end_before_start))
                    return@setOnClickListener
                }

                when (val res = repo.updateMilling(
                    millingId = milling.id,
                    date = sDate,
                    endDate = eDate,
                    variety = Validation.parseOptionalText(varietyInput.text.toString(), 120),
                    paddyKg = (paddyKgRes as ParseResult.Ok).value,
                    paddyBags = (paddyBagsRes as ParseResult.Ok).value,
                    riceKg = (riceKgRes as ParseResult.Ok).value,
                    brokenKg = (brokenKgRes as ParseResult.Ok).value,
                    huskBags = (huskBagsRes as ParseResult.Ok).value,
                    meterStart = mStart,
                    meterEnd = mEnd,
                    serviceDone = serviceCheck.isChecked
                )) {
                    is OpResult.Success -> {
                        dialog.dismiss()
                        Toast.makeText(context, R.string.toast_milling_updated, Toast.LENGTH_SHORT).show()
                        onSaved()
                    }
                    is OpResult.Error -> showError(errorView, res.message)
                }
            }
        }
        dialog.show()
    }

    fun showCorrectStockDialog(
        context: Context,
        repo: StoreRepository,
        commodity: Commodity,
        onCorrected: () -> Unit
    ) {
        val unit = LocaleHelper.getWeightUnit(context)
        val unitLabel = Formatters.unitLabel(unit, context)
        val balances = repo.getBalances()
        val dialogView = LayoutInflater.from(context).inflate(R.layout.dialog_correct_stock, null)

        val currentLabel = dialogView.findViewById<TextView>(R.id.correct_current_label)
        val dateInput = dialogView.findViewById<EditText>(R.id.correct_date)
        val kgGroup = dialogView.findViewById<View>(R.id.correct_kg_group)
        val kgLabel = dialogView.findViewById<TextView>(R.id.correct_kg_label)
        val kgInput = dialogView.findViewById<EditText>(R.id.correct_kg)
        val bagsGroup = dialogView.findViewById<View>(R.id.correct_bags_group)
        val bagsInput = dialogView.findViewById<EditText>(R.id.correct_bags)
        val noteInput = dialogView.findViewById<EditText>(R.id.correct_note)

        dateInput.setText(Formatters.todayIso())
        kgLabel.text = context.getString(R.string.label_counted_unit_fmt, unitLabel)

        when (commodity) {
            Commodity.PADDY -> {
                currentLabel.text = context.getString(
                    R.string.current_paddy_fmt,
                    Formatters.formatWeightWithUnit(balances.paddyKg, unit, context),
                    Formatters.formatBags(balances.paddyBags)
                )
                kgGroup.visibility = View.VISIBLE
                bagsGroup.visibility = View.VISIBLE
                kgInput.setText(Formatters.formatPlainWeightForInput(balances.paddyKg, unit))
                bagsInput.setText(balances.paddyBags.toString())
            }
            Commodity.RICE -> {
                currentLabel.text = context.getString(
                    R.string.current_kg_fmt,
                    Formatters.formatWeightWithUnit(balances.riceKg, unit, context)
                )
                kgGroup.visibility = View.VISIBLE
                bagsGroup.visibility = View.GONE
                kgInput.setText(Formatters.formatPlainWeightForInput(balances.riceKg, unit))
            }
            Commodity.BROKEN -> {
                currentLabel.text = context.getString(
                    R.string.current_kg_fmt,
                    Formatters.formatWeightWithUnit(balances.brokenKg, unit, context)
                )
                kgGroup.visibility = View.VISIBLE
                bagsGroup.visibility = View.GONE
                kgInput.setText(Formatters.formatPlainWeightForInput(balances.brokenKg, unit))
            }
            Commodity.HUSK -> {
                currentLabel.text = context.getString(
                    R.string.current_bags_fmt,
                    Formatters.formatBags(balances.huskBags)
                )
                kgGroup.visibility = View.GONE
                bagsGroup.visibility = View.VISIBLE
                bagsInput.setText(balances.huskBags.toString())
            }
        }

        val commodityLabel = commodity.label(context)
        val dialog = AlertDialog.Builder(context)
            .setTitle(context.getString(R.string.dialog_correct_title, commodityLabel))
            .setView(dialogView)
            .setNegativeButton(R.string.btn_cancel, null)
            .setPositiveButton(R.string.btn_apply, null)
            .create()

        dialog.setOnShowListener {
            dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener {
                val dateRes = Validation.parseOptionalDate(
                    dateInput.text.toString(),
                    context.getString(R.string.field_date),
                    context
                )
                if (dateRes is ParseResult.Err) {
                    showInfoDialog(context, context.getString(R.string.dialog_invalid_input_title), dateRes.message)
                    return@setOnClickListener
                }
                val date = (dateRes as ParseResult.Ok).value

                val countedKg = if (kgGroup.visibility == View.VISIBLE) {
                    val kgRes = Validation.parseOptionalNonNegativeWeight(
                        kgInput.text.toString(),
                        context.getString(R.string.field_counted_unit_fmt, unitLabel),
                        unit = unit,
                        context = context
                    )
                    if (kgRes is ParseResult.Err) {
                        showInfoDialog(context, context.getString(R.string.dialog_invalid_input_title), kgRes.message)
                        return@setOnClickListener
                    }
                    (kgRes as ParseResult.Ok).value
                } else null

                val countedBags = if (bagsGroup.visibility == View.VISIBLE) {
                    val bagsRes = Validation.parseOptionalNonNegativeBags(
                        bagsInput.text.toString(),
                        context.getString(R.string.field_counted_bags),
                        context = context
                    )
                    if (bagsRes is ParseResult.Err) {
                        showInfoDialog(context, context.getString(R.string.dialog_invalid_input_title), bagsRes.message)
                        return@setOnClickListener
                    }
                    (bagsRes as ParseResult.Ok).value
                } else null

                val note = Validation.parseOptionalText(noteInput.text.toString())
                when (val res = repo.correctStock(commodity, countedKg, countedBags, date, note)) {
                    is OpResult.Success -> {
                        dialog.dismiss()
                        Toast.makeText(
                            context,
                            context.getString(R.string.toast_stock_adjusted, commodityLabel),
                            Toast.LENGTH_SHORT
                        ).show()
                        onCorrected()
                    }
                    is OpResult.Error -> {
                        showInfoDialog(
                            context,
                            context.getString(R.string.dialog_correct_title_plain),
                            res.message
                        )
                    }
                }
            }
        }
        dialog.show()
    }

    fun confirmDeleteLedgerEntry(
        context: Context,
        repo: StoreRepository,
        entry: LedgerEntry,
        onDeleted: () -> Unit
    ) {
        val dateStr = entry.date ?: "—"
        val message = if (entry.millingId != null) {
            context.getString(R.string.dialog_delete_entry_milling, dateStr)
        } else {
            context.getString(
                R.string.dialog_delete_entry_single,
                entry.kind.label(context),
                dateStr
            )
        }
        AlertDialog.Builder(context)
            .setTitle(R.string.dialog_delete_entry_title)
            .setMessage(message)
            .setNegativeButton(R.string.btn_cancel, null)
            .setPositiveButton(R.string.btn_delete) { _, _ ->
                when (val res = repo.deleteLedgerEntry(entry.id)) {
                    is OpResult.Success -> {
                        Toast.makeText(context, R.string.toast_entry_deleted, Toast.LENGTH_SHORT).show()
                        onDeleted()
                    }
                    is OpResult.Error -> {
                        showInfoDialog(
                            context,
                            context.getString(R.string.dialog_cannot_delete_title),
                            res.message
                        )
                    }
                }
            }
            .show()
    }

    fun confirmDeleteMilling(
        context: Context,
        repo: StoreRepository,
        milling: MillingRecord,
        onDeleted: () -> Unit
    ) {
        val unit = LocaleHelper.getWeightUnit(context)
        val notCounted = context.getString(R.string.label_not_counted)
        val range = Formatters.formatDateRange(milling.date, milling.endDate)
        val pKg = milling.paddyKg?.let { Formatters.formatWeightWithUnit(it, unit, context) } ?: notCounted
        val rKg = milling.riceKg?.let { Formatters.formatWeightWithUnit(it, unit, context) } ?: notCounted
        AlertDialog.Builder(context)
            .setTitle(R.string.dialog_delete_milling_title)
            .setMessage(context.getString(R.string.dialog_delete_milling_msg, range, pKg, rKg))
            .setNegativeButton(R.string.btn_cancel, null)
            .setPositiveButton(R.string.btn_delete) { _, _ ->
                when (val res = repo.deleteMilling(milling.id)) {
                    is OpResult.Success -> {
                        Toast.makeText(context, R.string.toast_milling_deleted, Toast.LENGTH_SHORT).show()
                        onDeleted()
                    }
                    is OpResult.Error -> {
                        showInfoDialog(
                            context,
                            context.getString(R.string.dialog_cannot_delete_title),
                            res.message
                        )
                    }
                }
            }
            .show()
    }

    fun handleHistoryItemClick(context: Context, item: HistoryItem) {
        when (item) {
            is HistoryItem.MillingItem -> openMillingDetail(context, item.milling.id)
            is HistoryItem.LedgerItem -> showLedgerDetailsDialog(context, item.entry)
        }
    }

    fun handleHistoryItemLongClick(
        context: Context,
        repo: StoreRepository,
        item: HistoryItem,
        onDeleted: () -> Unit
    ) {
        when (item) {
            is HistoryItem.MillingItem -> confirmDeleteMilling(context, repo, item.milling, onDeleted)
            is HistoryItem.LedgerItem -> confirmDeleteLedgerEntry(context, repo, item.entry, onDeleted)
        }
    }

    fun showLedgerDetailsDialog(context: Context, e: LedgerEntry) {
        val lines = ArrayList<String>()
        lines.add(context.getString(R.string.detail_row_date, e.date ?: "—"))
        lines.add(context.getString(R.string.detail_row_type, e.kind.label(context)))
        lines.add(context.getString(R.string.detail_row_commodity, e.commodity.label(context)))
        lines.add(
            context.getString(
                R.string.detail_row_change,
                LedgerEntryAdapter.formatLedgerDelta(context, e)
            )
        )
        if (!e.variety.isNullOrBlank()) {
            lines.add(context.getString(R.string.detail_row_variety, e.variety))
        }
        if (e.kind == LedgerKind.PADDY_IN) {
            if (!e.harvestDate.isNullOrBlank()) {
                lines.add(context.getString(R.string.detail_row_harvest, e.harvestDate))
            }
            if (!e.donorName.isNullOrBlank()) {
                lines.add(context.getString(R.string.detail_row_donor_name, e.donorName))
            }
            if (!e.donorPhone.isNullOrBlank()) {
                lines.add(context.getString(R.string.detail_row_donor_phone, e.donorPhone))
            }
            if (!e.donorAddress.isNullOrBlank()) {
                lines.add(context.getString(R.string.detail_row_donor_address, e.donorAddress))
            }
        }
        if (!e.destination.isNullOrBlank()) {
            lines.add(context.getString(R.string.detail_row_dest, displayDestination(context, e.destination)))
        }
        if (!e.note.isNullOrBlank()) {
            lines.add(context.getString(R.string.detail_row_note, e.note))
        }
        showInfoDialog(
            context,
            context.getString(R.string.history_entry_details_title),
            lines.joinToString("\n")
        )
    }
}
