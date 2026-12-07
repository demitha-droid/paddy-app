package com.temple.paddystore.ui

import android.app.AlertDialog
import android.app.DatePickerDialog
import android.content.Context
import android.content.Intent
import android.view.LayoutInflater
import android.view.View
import android.widget.ArrayAdapter
import android.widget.AutoCompleteTextView
import android.widget.Button
import android.widget.EditText
import android.widget.TextView
import android.widget.Toast
import com.temple.paddystore.R
import com.temple.paddystore.data.StoreRepository
import com.temple.paddystore.model.Commodity
import com.temple.paddystore.model.HistoryItem
import com.temple.paddystore.model.LedgerEntry
import com.temple.paddystore.model.LedgerKind
import com.temple.paddystore.model.MillingRecord
import com.temple.paddystore.model.OpResult
import com.temple.paddystore.util.Formatters
import com.temple.paddystore.util.LocaleHelper
import com.temple.paddystore.util.ParseResult
import com.temple.paddystore.util.Validation
import java.time.LocalDate

/**
 * Shared UI utilities for date pickers, autocomplete refresh, stock correction, and safe deletion.
 */
object UiHelpers {

    fun bindDatePicker(context: Context, editText: EditText, pickButton: Button) {
        if (editText.text.isNullOrBlank()) {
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
                val dateRes = Validation.parseDate(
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
                    val kgRes = Validation.parseNonNegativeWeight(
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
                } else {
                    0.0
                }

                val countedBags = if (bagsGroup.visibility == View.VISIBLE) {
                    val bagsRes = Validation.parseNonNegativeBags(
                        bagsInput.text.toString(),
                        context.getString(R.string.field_counted_bags),
                        context = context
                    )
                    if (bagsRes is ParseResult.Err) {
                        showInfoDialog(context, context.getString(R.string.dialog_invalid_input_title), bagsRes.message)
                        return@setOnClickListener
                    }
                    (bagsRes as ParseResult.Ok).value
                } else {
                    0L
                }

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
        val message = if (entry.millingId != null) {
            context.getString(R.string.dialog_delete_entry_milling, entry.date)
        } else {
            context.getString(
                R.string.dialog_delete_entry_single,
                entry.kind.label(context),
                entry.date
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
        AlertDialog.Builder(context)
            .setTitle(R.string.dialog_delete_milling_title)
            .setMessage(
                context.getString(
                    R.string.dialog_delete_milling_msg,
                    milling.date,
                    Formatters.formatWeightWithUnit(milling.paddyKg, unit, context),
                    Formatters.formatWeightWithUnit(milling.riceKg, unit, context)
                )
            )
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
            lines.add(context.getString(R.string.detail_row_dest, e.destination))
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
