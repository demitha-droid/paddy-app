package com.temple.paddystore.ui

import android.content.Context
import android.text.Editable
import android.text.TextWatcher
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.widget.AutoCompleteTextView
import android.widget.Button
import android.widget.CheckBox
import android.widget.EditText
import android.widget.TextView
import android.widget.Toast
import androidx.recyclerview.widget.ConcatAdapter
import androidx.recyclerview.widget.LinearLayoutManager
import androidx.recyclerview.widget.RecyclerView
import com.temple.paddystore.R
import com.temple.paddystore.data.StoreRepository
import com.temple.paddystore.model.Commodity
import com.temple.paddystore.model.OpResult
import com.temple.paddystore.model.WeightUnit
import com.temple.paddystore.util.Formatters
import com.temple.paddystore.util.LocaleHelper
import com.temple.paddystore.util.ParseResult
import com.temple.paddystore.util.ThemeHelper
import com.temple.paddystore.util.Validation

private const val RECENT_LIMIT = 50

private fun setupStockRecycler(
    context: Context,
    parent: ViewGroup,
    headerResId: Int,
    entriesAdapter: RecyclerView.Adapter<*>
): Pair<View, View> {
    val inflater = LayoutInflater.from(context)
    val recycler = inflater.inflate(R.layout.section_recycler_host, parent, false) as RecyclerView
    recycler.layoutManager = LinearLayoutManager(context)
    val header = inflater.inflate(headerResId, recycler, false)
    recycler.adapter = ConcatAdapter(SingleHeaderAdapter(header), entriesAdapter)
    return recycler to header
}

private fun makeLedgerEntriesAdapter(
    context: Context,
    repo: StoreRepository,
    onMutated: () -> Unit
): LedgerEntryAdapter {
    return LedgerEntryAdapter(
        onClick = { entry ->
            if (entry.millingId != null) {
                UiHelpers.openMillingDetail(context, entry.millingId)
            } else {
                UiHelpers.showLedgerDetailsDialog(context, entry)
            }
        },
        onLongClick = { entry ->
            UiHelpers.confirmDeleteLedgerEntry(context, repo, entry, onMutated)
        }
    )
}

class PaddySection(
    private val context: Context,
    parent: ViewGroup,
    private val repo: StoreRepository
) : SectionController {

    private val entriesAdapter = makeLedgerEntriesAdapter(context, repo) { refresh() }
    private val views = setupStockRecycler(context, parent, R.layout.header_paddy, entriesAdapter)
    override val rootView: View = views.first
    private val header: View = views.second
    private var renderedUnit: WeightUnit? = null

    private val balanceText: TextView = header.findViewById(R.id.paddy_balance_text)
    private val riceStockText: TextView = header.findViewById(R.id.paddy_rice_stock_text)
    private val correctBtn: Button = header.findViewById(R.id.btn_paddy_correct)
    private val riceCorrectBtn: Button = header.findViewById(R.id.btn_paddy_rice_correct)
    private val dateInput: EditText = header.findViewById(R.id.paddy_date)
    private val datePickBtn: Button = header.findViewById(R.id.btn_paddy_date_pick)
    private val harvestInput: EditText = header.findViewById(R.id.paddy_harvest_date)
    private val harvestPickBtn: Button = header.findViewById(R.id.btn_paddy_harvest_pick)
    private val varietyInput: AutoCompleteTextView = header.findViewById(R.id.paddy_variety)
    private val varietyPickBtn: Button = header.findViewById(R.id.btn_paddy_variety_pick)
    private val kgLabel: TextView = header.findViewById(R.id.paddy_kg_label)
    private val kgInput: EditText = header.findViewById(R.id.paddy_kg)
    private val bagsInput: EditText = header.findViewById(R.id.paddy_bags)
    private val bagsApproxText: TextView = header.findViewById(R.id.paddy_bags_approx)
    private val donorNameInput: AutoCompleteTextView = header.findViewById(R.id.paddy_donor_name)
    private val donorPhoneInput: EditText = header.findViewById(R.id.paddy_donor_phone)
    private val donorAddressInput: EditText = header.findViewById(R.id.paddy_donor_address)
    private val noteInput: EditText = header.findViewById(R.id.paddy_note)
    private val errorText: TextView = header.findViewById(R.id.paddy_error)
    private val saveBtn: Button = header.findViewById(R.id.btn_save_paddy_in)
    private val emptyHint: TextView = header.findViewById(R.id.paddy_empty_hint)

    init {
        UiHelpers.bindDatePicker(context, dateInput, datePickBtn, defaultToToday = true)
        UiHelpers.bindDatePicker(context, harvestInput, harvestPickBtn, defaultToToday = false)
        UiHelpers.bindVarietyDropdown(context, repo, Commodity.PADDY, varietyInput, varietyPickBtn)
        UiHelpers.bindApproxBagsHint(context, kgInput, bagsInput, bagsApproxText)

        correctBtn.setOnClickListener {
            UiHelpers.showCorrectStockDialog(context, repo, Commodity.PADDY) { refresh() }
        }
        riceCorrectBtn.setOnClickListener {
            UiHelpers.showCorrectStockDialog(context, repo, Commodity.RICE) { refresh() }
        }

        saveBtn.setOnClickListener { submitPaddyIn() }
    }

    private fun submitPaddyIn() {
        UiHelpers.clearError(errorText)
        val unit = LocaleHelper.getWeightUnit(context)
        val unitLabel = Formatters.unitLabel(unit, context)

        val dateRes = Validation.parseOptionalDate(
            dateInput.text.toString(),
            context.getString(R.string.field_date_brought_in),
            context
        )
        if (dateRes is ParseResult.Err) {
            UiHelpers.showError(errorText, dateRes.message); return
        }
        val harvestRes = Validation.parseOptionalDate(
            harvestInput.text.toString(),
            context.getString(R.string.field_harvest_date),
            context
        )
        if (harvestRes is ParseResult.Err) {
            UiHelpers.showError(errorText, harvestRes.message); return
        }
        val kgRes = Validation.parseOptionalNonNegativeWeight(
            kgInput.text.toString(),
            context.getString(R.string.field_weight_unit_fmt, unitLabel),
            unit,
            context
        )
        if (kgRes is ParseResult.Err) {
            UiHelpers.showError(errorText, kgRes.message); return
        }
        val bagsRes = Validation.parseOptionalNonNegativeBags(
            bagsInput.text.toString(),
            context.getString(R.string.field_num_bags),
            context
        )
        if (bagsRes is ParseResult.Err) {
            UiHelpers.showError(errorText, bagsRes.message); return
        }

        val res = repo.addPaddyIn(
            date = (dateRes as ParseResult.Ok).value,
            harvestDate = (harvestRes as ParseResult.Ok).value,
            variety = Validation.parseOptionalText(varietyInput.text.toString(), 120),
            weightKg = (kgRes as ParseResult.Ok).value,
            bags = (bagsRes as ParseResult.Ok).value,
            donorName = Validation.parseOptionalText(donorNameInput.text.toString(), 120),
            donorPhone = Validation.parseOptionalText(donorPhoneInput.text.toString(), 40),
            donorAddress = Validation.parseOptionalText(donorAddressInput.text.toString(), 200),
            note = Validation.parseOptionalText(noteInput.text.toString())
        )

        when (res) {
            is OpResult.Success -> {
                varietyInput.setText("")
                kgInput.setText("")
                bagsInput.setText("")
                donorNameInput.setText("")
                donorPhoneInput.setText("")
                donorAddressInput.setText("")
                noteInput.setText("")
                Toast.makeText(context, R.string.toast_paddy_in_saved, Toast.LENGTH_SHORT).show()
                refresh()
            }
            is OpResult.Error -> UiHelpers.showError(errorText, res.message)
        }
    }

    override fun refresh() {
        val unit = LocaleHelper.getWeightUnit(context)
        val unitLabel = Formatters.unitLabel(unit, context)
        kgLabel.text = context.getString(R.string.label_weight_unit_fmt, unitLabel)

        val balances = repo.getBalances()
        balanceText.text = context.getString(
            R.string.stock_kg_bags_fmt,
            Formatters.formatWeightWithUnit(balances.paddyKg, unit, context),
            Formatters.formatBags(balances.paddyBags)
        )
        riceStockText.text = context.getString(
            R.string.stock_kg_fmt,
            Formatters.formatWeightWithUnit(balances.riceKg, unit, context)
        )
        UiHelpers.updateAutoComplete(context, donorNameInput, repo.getDistinctDonorNames())

        val recent = repo.getRecentByCommodity(Commodity.PADDY, RECENT_LIMIT)
        entriesAdapter.submitList(recent)
        if (renderedUnit != null && renderedUnit != unit) {
            entriesAdapter.notifyDataSetChanged()
        }
        renderedUnit = unit
        emptyHint.visibility = if (recent.isEmpty()) View.VISIBLE else View.GONE
    }
}

class RiceSection(
    private val context: Context,
    parent: ViewGroup,
    private val repo: StoreRepository
) : SectionController {

    private val entriesAdapter = makeLedgerEntriesAdapter(context, repo) { refresh() }
    private val views = setupStockRecycler(context, parent, R.layout.header_rice, entriesAdapter)
    override val rootView: View = views.first
    private val header: View = views.second
    private var renderedUnit: WeightUnit? = null

    private var currentRiceKg: Double = 0.0

    private val balanceText: TextView = header.findViewById(R.id.rice_balance_text)
    private val correctBtn: Button = header.findViewById(R.id.btn_rice_correct)

    private val inDateInput: EditText = header.findViewById(R.id.rice_in_date)
    private val inDatePick: Button = header.findViewById(R.id.btn_rice_in_date_pick)
    private val inKgLabel: TextView = header.findViewById(R.id.rice_in_kg_label)
    private val inKgInput: EditText = header.findViewById(R.id.rice_in_kg)
    private val inBagsInput: EditText = header.findViewById(R.id.rice_in_bags)
    private val inBagsApproxText: TextView = header.findViewById(R.id.rice_in_bags_approx)
    private val inVarietyInput: AutoCompleteTextView = header.findViewById(R.id.rice_in_variety)
    private val inVarietyPick: Button = header.findViewById(R.id.btn_rice_in_variety_pick)
    private val inNoteInput: EditText = header.findViewById(R.id.rice_in_note)
    private val inErrorText: TextView = header.findViewById(R.id.rice_in_error)
    private val inSaveBtn: Button = header.findViewById(R.id.btn_save_rice_in)

    private val outDateInput: EditText = header.findViewById(R.id.rice_out_date)
    private val outDatePick: Button = header.findViewById(R.id.btn_rice_out_date_pick)
    private val outDestInput: AutoCompleteTextView = header.findViewById(R.id.rice_out_dest)
    private val outDestPick: Button = header.findViewById(R.id.btn_rice_out_dest_pick)
    private val outKgLabel: TextView = header.findViewById(R.id.rice_out_kg_label)
    private val outKgInput: EditText = header.findViewById(R.id.rice_out_kg)
    private val liveLeftText: TextView = header.findViewById(R.id.rice_left_live)
    private val outErrorText: TextView = header.findViewById(R.id.rice_out_error)
    private val outSaveBtn: Button = header.findViewById(R.id.btn_save_rice_out)

    private val emptyHint: TextView = header.findViewById(R.id.rice_empty_hint)

    init {
        UiHelpers.bindDatePicker(context, inDateInput, inDatePick, defaultToToday = true)
        UiHelpers.bindDatePicker(context, outDateInput, outDatePick, defaultToToday = true)
        UiHelpers.bindVarietyDropdown(context, repo, Commodity.RICE, inVarietyInput, inVarietyPick)
        UiHelpers.bindRiceDestinationDropdown(context, repo, outDestInput, outDestPick)
        UiHelpers.bindApproxBagsHint(context, inKgInput, inBagsInput, inBagsApproxText)

        correctBtn.setOnClickListener {
            UiHelpers.showCorrectStockDialog(context, repo, Commodity.RICE) { refresh() }
        }

        outKgInput.addTextChangedListener(object : TextWatcher {
            override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) = Unit
            override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) = Unit
            override fun afterTextChanged(s: Editable?) {
                updateLiveRemainingLine()
            }
        })

        inSaveBtn.setOnClickListener { submitRiceIn() }
        outSaveBtn.setOnClickListener { submitRiceOut() }
    }

    private fun updateLiveRemainingLine() {
        val unit = LocaleHelper.getWeightUnit(context)
        val raw = outKgInput.text.toString().trim()
        val entered = raw.toDoubleOrNull()
        if (raw.isEmpty() || entered == null || !entered.isFinite() || entered < 0.0) {
            liveLeftText.text = context.getString(
                R.string.rice_left_after,
                Formatters.formatWeightWithUnit(currentRiceKg, unit, context)
            )
            liveLeftText.setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextBlue))
            return
        }
        val enteredKg = if (unit == WeightUnit.TONS) entered * 1000.0 else entered
        val remaining = Validation.roundKg(currentRiceKg - enteredKg)
        if (remaining < 0.0) {
            liveLeftText.text = context.getString(
                R.string.rice_left_insufficient,
                Formatters.formatWeightWithUnit(currentRiceKg, unit, context)
            )
            liveLeftText.setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextError))
        } else {
            liveLeftText.text = context.getString(
                R.string.rice_left_after,
                Formatters.formatWeightWithUnit(remaining, unit, context)
            )
            liveLeftText.setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextBlue))
        }
    }

    private fun submitRiceIn() {
        UiHelpers.clearError(inErrorText)
        val unit = LocaleHelper.getWeightUnit(context)
        val unitLabel = Formatters.unitLabel(unit, context)

        val dateRes = Validation.parseOptionalDate(
            inDateInput.text.toString(),
            context.getString(R.string.field_date),
            context
        )
        if (dateRes is ParseResult.Err) {
            UiHelpers.showError(inErrorText, dateRes.message); return
        }
        val kgRes = Validation.parseOptionalNonNegativeWeight(
            inKgInput.text.toString(),
            context.getString(R.string.field_weight_unit_fmt, unitLabel),
            unit,
            context
        )
        if (kgRes is ParseResult.Err) {
            UiHelpers.showError(inErrorText, kgRes.message); return
        }
        val bagsRes = Validation.parseOptionalNonNegativeBags(
            inBagsInput.text.toString(),
            context.getString(R.string.field_bags),
            context
        )
        if (bagsRes is ParseResult.Err) {
            UiHelpers.showError(inErrorText, bagsRes.message); return
        }

        when (val res = repo.addRiceIn(
            date = (dateRes as ParseResult.Ok).value,
            weightKg = (kgRes as ParseResult.Ok).value,
            optionalBags = (bagsRes as ParseResult.Ok).value,
            note = Validation.parseOptionalText(inNoteInput.text.toString()),
            variety = Validation.parseOptionalText(inVarietyInput.text.toString(), 120)
        )) {
            is OpResult.Success -> {
                inKgInput.setText("")
                inBagsInput.setText("")
                inVarietyInput.setText("")
                inNoteInput.setText("")
                Toast.makeText(context, R.string.toast_rice_in_saved, Toast.LENGTH_SHORT).show()
                refresh()
            }
            is OpResult.Error -> UiHelpers.showError(inErrorText, res.message)
        }
    }

    private fun submitRiceOut() {
        UiHelpers.clearError(outErrorText)
        val unit = LocaleHelper.getWeightUnit(context)
        val unitLabel = Formatters.unitLabel(unit, context)

        val dateRes = Validation.parseOptionalDate(
            outDateInput.text.toString(),
            context.getString(R.string.field_date),
            context
        )
        if (dateRes is ParseResult.Err) {
            UiHelpers.showError(outErrorText, dateRes.message); return
        }
        val kgRes = Validation.parseOptionalNonNegativeWeight(
            outKgInput.text.toString(),
            context.getString(R.string.field_weight_unit_fmt, unitLabel),
            unit,
            context
        )
        if (kgRes is ParseResult.Err) {
            UiHelpers.showError(outErrorText, kgRes.message); return
        }

        when (val res = repo.addRiceOut(
            date = (dateRes as ParseResult.Ok).value,
            destination = UiHelpers.canonicalDestination(outDestInput.text.toString()),
            weightKg = (kgRes as ParseResult.Ok).value
        )) {
            is OpResult.Success -> {
                outDestInput.setText("")
                outKgInput.setText("")
                Toast.makeText(context, R.string.toast_rice_out_saved, Toast.LENGTH_SHORT).show()
                refresh()
            }
            is OpResult.Error -> UiHelpers.showError(outErrorText, res.message)
        }
    }

    override fun refresh() {
        val unit = LocaleHelper.getWeightUnit(context)
        val unitLabel = Formatters.unitLabel(unit, context)
        inKgLabel.text = context.getString(R.string.label_weight_unit_fmt, unitLabel)
        outKgLabel.text = context.getString(R.string.label_weight_unit_fmt, unitLabel)

        val balances = repo.getBalances()
        currentRiceKg = balances.riceKg
        balanceText.text = context.getString(
            R.string.stock_kg_fmt,
            Formatters.formatWeightWithUnit(currentRiceKg, unit, context)
        )
        updateLiveRemainingLine()

        val recent = repo.getRecentByCommodity(Commodity.RICE, RECENT_LIMIT)
        entriesAdapter.submitList(recent)
        if (renderedUnit != null && renderedUnit != unit) {
            entriesAdapter.notifyDataSetChanged()
        }
        renderedUnit = unit
        emptyHint.visibility = if (recent.isEmpty()) View.VISIBLE else View.GONE
    }
}

class BrokenRiceSection(
    private val context: Context,
    parent: ViewGroup,
    private val repo: StoreRepository
) : SectionController {

    private val entriesAdapter = makeLedgerEntriesAdapter(context, repo) { refresh() }
    private val views = setupStockRecycler(context, parent, R.layout.header_broken, entriesAdapter)
    override val rootView: View = views.first
    private val header: View = views.second
    private var renderedUnit: WeightUnit? = null

    private val balanceText: TextView = header.findViewById(R.id.broken_balance_text)
    private val correctBtn: Button = header.findViewById(R.id.btn_broken_correct)
    private val dateInput: EditText = header.findViewById(R.id.broken_out_date)
    private val datePickBtn: Button = header.findViewById(R.id.btn_broken_date_pick)
    private val destInput: AutoCompleteTextView = header.findViewById(R.id.broken_out_dest)
    private val kgLabel: TextView = header.findViewById(R.id.broken_out_kg_label)
    private val kgInput: EditText = header.findViewById(R.id.broken_out_kg)
    private val errorText: TextView = header.findViewById(R.id.broken_out_error)
    private val saveBtn: Button = header.findViewById(R.id.btn_save_broken_out)
    private val emptyHint: TextView = header.findViewById(R.id.broken_empty_hint)

    init {
        UiHelpers.bindDatePicker(context, dateInput, datePickBtn, defaultToToday = true)
        correctBtn.setOnClickListener {
            UiHelpers.showCorrectStockDialog(context, repo, Commodity.BROKEN) { refresh() }
        }
        saveBtn.setOnClickListener { submitBrokenOut() }
    }

    private fun submitBrokenOut() {
        UiHelpers.clearError(errorText)
        val unit = LocaleHelper.getWeightUnit(context)
        val unitLabel = Formatters.unitLabel(unit, context)

        val dateRes = Validation.parseOptionalDate(
            dateInput.text.toString(),
            context.getString(R.string.field_date),
            context
        )
        if (dateRes is ParseResult.Err) {
            UiHelpers.showError(errorText, dateRes.message); return
        }
        val kgRes = Validation.parseOptionalNonNegativeWeight(
            kgInput.text.toString(),
            context.getString(R.string.field_weight_unit_fmt, unitLabel),
            unit,
            context
        )
        if (kgRes is ParseResult.Err) {
            UiHelpers.showError(errorText, kgRes.message); return
        }

        when (val res = repo.addBrokenOut(
            date = (dateRes as ParseResult.Ok).value,
            destination = Validation.parseOptionalText(destInput.text.toString(), 120),
            weightKg = (kgRes as ParseResult.Ok).value
        )) {
            is OpResult.Success -> {
                destInput.setText("")
                kgInput.setText("")
                Toast.makeText(context, R.string.toast_broken_out_saved, Toast.LENGTH_SHORT).show()
                refresh()
            }
            is OpResult.Error -> UiHelpers.showError(errorText, res.message)
        }
    }

    override fun refresh() {
        val unit = LocaleHelper.getWeightUnit(context)
        val unitLabel = Formatters.unitLabel(unit, context)
        kgLabel.text = context.getString(R.string.label_weight_unit_fmt, unitLabel)

        val balances = repo.getBalances()
        balanceText.text = context.getString(
            R.string.stock_kg_fmt,
            Formatters.formatWeightWithUnit(balances.brokenKg, unit, context)
        )
        UiHelpers.updateAutoComplete(context, destInput, repo.getDistinctDestinations())

        val recent = repo.getRecentByCommodity(Commodity.BROKEN, RECENT_LIMIT)
        entriesAdapter.submitList(recent)
        if (renderedUnit != null && renderedUnit != unit) {
            entriesAdapter.notifyDataSetChanged()
        }
        renderedUnit = unit
        emptyHint.visibility = if (recent.isEmpty()) View.VISIBLE else View.GONE
    }
}

class HuskSection(
    private val context: Context,
    parent: ViewGroup,
    private val repo: StoreRepository
) : SectionController {

    private val entriesAdapter = makeLedgerEntriesAdapter(context, repo) { refresh() }
    private val views = setupStockRecycler(context, parent, R.layout.header_husk, entriesAdapter)
    override val rootView: View = views.first
    private val header: View = views.second

    private val balanceText: TextView = header.findViewById(R.id.husk_balance_text)
    private val correctBtn: Button = header.findViewById(R.id.btn_husk_correct)
    private val dateInput: EditText = header.findViewById(R.id.husk_out_date)
    private val datePickBtn: Button = header.findViewById(R.id.btn_husk_date_pick)
    private val destInput: AutoCompleteTextView = header.findViewById(R.id.husk_out_dest)
    private val bagsInput: EditText = header.findViewById(R.id.husk_out_bags)
    private val errorText: TextView = header.findViewById(R.id.husk_out_error)
    private val saveBtn: Button = header.findViewById(R.id.btn_save_husk_out)
    private val emptyHint: TextView = header.findViewById(R.id.husk_empty_hint)

    init {
        UiHelpers.bindDatePicker(context, dateInput, datePickBtn, defaultToToday = true)
        correctBtn.setOnClickListener {
            UiHelpers.showCorrectStockDialog(context, repo, Commodity.HUSK) { refresh() }
        }
        saveBtn.setOnClickListener { submitHuskOut() }
    }

    private fun submitHuskOut() {
        UiHelpers.clearError(errorText)

        val dateRes = Validation.parseOptionalDate(
            dateInput.text.toString(),
            context.getString(R.string.field_date),
            context
        )
        if (dateRes is ParseResult.Err) {
            UiHelpers.showError(errorText, dateRes.message); return
        }
        val bagsRes = Validation.parseOptionalNonNegativeBags(
            bagsInput.text.toString(),
            context.getString(R.string.field_bags),
            context
        )
        if (bagsRes is ParseResult.Err) {
            UiHelpers.showError(errorText, bagsRes.message); return
        }

        when (val res = repo.addHuskOut(
            date = (dateRes as ParseResult.Ok).value,
            destination = Validation.parseOptionalText(destInput.text.toString(), 120),
            bags = (bagsRes as ParseResult.Ok).value
        )) {
            is OpResult.Success -> {
                destInput.setText("")
                bagsInput.setText("")
                Toast.makeText(context, R.string.toast_husk_out_saved, Toast.LENGTH_SHORT).show()
                refresh()
            }
            is OpResult.Error -> UiHelpers.showError(errorText, res.message)
        }
    }

    override fun refresh() {
        val balances = repo.getBalances()
        balanceText.text = context.getString(R.string.stock_bags_fmt, Formatters.formatBags(balances.huskBags))
        UiHelpers.updateAutoComplete(context, destInput, repo.getDistinctDestinations())

        val recent = repo.getRecentByCommodity(Commodity.HUSK, RECENT_LIMIT)
        entriesAdapter.submitList(recent)
        emptyHint.visibility = if (recent.isEmpty()) View.VISIBLE else View.GONE
    }
}

class MillingSection(
    private val context: Context,
    parent: ViewGroup,
    private val repo: StoreRepository
) : SectionController {

    private val millingAdapter = MillingEntryAdapter(
        onClick = { m -> UiHelpers.openMillingDetail(context, m.id) },
        onLongClick = { m -> UiHelpers.confirmDeleteMilling(context, repo, m) { refresh() } }
    )
    private val views = setupStockRecycler(context, parent, R.layout.header_milling, millingAdapter)
    override val rootView: View = views.first
    private val header: View = views.second
    private var renderedUnit: WeightUnit? = null

    private val serviceMeterText: TextView = header.findViewById(R.id.milling_service_meter)
    private val serviceTargetText: TextView = header.findViewById(R.id.milling_service_target)
    private val paddyAvailableText: TextView = header.findViewById(R.id.milling_paddy_available)
    private val dateInput: EditText = header.findViewById(R.id.milling_date)
    private val datePickBtn: Button = header.findViewById(R.id.btn_milling_date_pick)
    private val endDateInput: EditText = header.findViewById(R.id.milling_end_date)
    private val endDatePickBtn: Button = header.findViewById(R.id.btn_milling_end_date_pick)
    private val varietyInput: AutoCompleteTextView = header.findViewById(R.id.milling_variety)
    private val varietyPickBtn: Button = header.findViewById(R.id.btn_milling_variety_pick)
    private val paddyKgLabel: TextView = header.findViewById(R.id.milling_paddy_kg_label)
    private val paddyKgInput: EditText = header.findViewById(R.id.milling_paddy_kg)
    private val paddyBagsInput: EditText = header.findViewById(R.id.milling_paddy_bags)
    private val paddyBagsApproxText: TextView = header.findViewById(R.id.milling_paddy_bags_approx)
    private val riceKgLabel: TextView = header.findViewById(R.id.milling_rice_kg_label)
    private val riceKgInput: EditText = header.findViewById(R.id.milling_rice_kg)
    private val brokenKgLabel: TextView = header.findViewById(R.id.milling_broken_kg_label)
    private val brokenKgInput: EditText = header.findViewById(R.id.milling_broken_kg)
    private val huskBagsInput: EditText = header.findViewById(R.id.milling_husk_bags)
    private val meterStartInput: EditText = header.findViewById(R.id.milling_meter_start)
    private val meterEndInput: EditText = header.findViewById(R.id.milling_meter_end)
    private val meterUnitsLive: TextView = header.findViewById(R.id.milling_meter_units_live)
    private val serviceCheck: CheckBox = header.findViewById(R.id.milling_service_done)
    private val errorText: TextView = header.findViewById(R.id.milling_error)
    private val saveBtn: Button = header.findViewById(R.id.btn_save_milling)
    private val emptyHint: TextView = header.findViewById(R.id.milling_empty_hint)

    init {
        UiHelpers.bindDatePicker(context, dateInput, datePickBtn, defaultToToday = true)
        UiHelpers.bindDatePicker(context, endDateInput, endDatePickBtn, defaultToToday = false)
        UiHelpers.bindVarietyDropdown(context, repo, Commodity.PADDY, varietyInput, varietyPickBtn)
        UiHelpers.bindApproxBagsHint(context, paddyKgInput, paddyBagsInput, paddyBagsApproxText)
        UiHelpers.bindMeterUnitsHint(context, meterStartInput, meterEndInput, meterUnitsLive)
        saveBtn.setOnClickListener { submitMilling() }
    }

    private fun submitMilling() {
        UiHelpers.clearError(errorText)
        val unit = LocaleHelper.getWeightUnit(context)
        val unitLabel = Formatters.unitLabel(unit, context)

        val dateRes = Validation.parseOptionalDate(
            dateInput.text.toString(),
            context.getString(R.string.label_start_date),
            context
        )
        if (dateRes is ParseResult.Err) {
            UiHelpers.showError(errorText, dateRes.message); return
        }
        val endDateRes = Validation.parseOptionalDate(
            endDateInput.text.toString(),
            context.getString(R.string.label_end_date),
            context
        )
        if (endDateRes is ParseResult.Err) {
            UiHelpers.showError(errorText, endDateRes.message); return
        }
        val sDate = (dateRes as ParseResult.Ok).value
        val eDate = (endDateRes as ParseResult.Ok).value
        if (sDate != null && eDate != null && eDate < sDate) {
            UiHelpers.showError(errorText, context.getString(R.string.err_end_before_start)); return
        }

        val paddyKgRes = Validation.parseOptionalNonNegativeWeight(
            paddyKgInput.text.toString(),
            context.getString(R.string.field_paddy_out_unit_fmt, unitLabel),
            unit,
            context
        )
        if (paddyKgRes is ParseResult.Err) {
            UiHelpers.showError(errorText, paddyKgRes.message); return
        }
        val paddyBagsRes = Validation.parseOptionalNonNegativeBags(
            paddyBagsInput.text.toString(),
            context.getString(R.string.field_paddy_out_bags),
            context
        )
        if (paddyBagsRes is ParseResult.Err) {
            UiHelpers.showError(errorText, paddyBagsRes.message); return
        }
        val riceKgRes = Validation.parseOptionalNonNegativeWeight(
            riceKgInput.text.toString(),
            context.getString(R.string.field_rice_produced_unit_fmt, unitLabel),
            unit,
            context
        )
        if (riceKgRes is ParseResult.Err) {
            UiHelpers.showError(errorText, riceKgRes.message); return
        }
        val brokenKgRes = Validation.parseOptionalNonNegativeWeight(
            brokenKgInput.text.toString(),
            context.getString(R.string.field_broken_unit_fmt, unitLabel),
            unit,
            context
        )
        if (brokenKgRes is ParseResult.Err) {
            UiHelpers.showError(errorText, brokenKgRes.message); return
        }
        val huskBagsRes = Validation.parseOptionalNonNegativeBags(
            huskBagsInput.text.toString(),
            context.getString(R.string.field_husk_bags),
            context
        )
        if (huskBagsRes is ParseResult.Err) {
            UiHelpers.showError(errorText, huskBagsRes.message); return
        }
        val meterStartRes = Validation.parseOptionalMeterReading(
            meterStartInput.text.toString(),
            context.getString(R.string.label_meter_start),
            context
        )
        if (meterStartRes is ParseResult.Err) {
            UiHelpers.showError(errorText, meterStartRes.message); return
        }
        val meterEndRes = Validation.parseOptionalMeterReading(
            meterEndInput.text.toString(),
            context.getString(R.string.label_meter_end),
            context
        )
        if (meterEndRes is ParseResult.Err) {
            UiHelpers.showError(errorText, meterEndRes.message); return
        }
        val mStart = (meterStartRes as ParseResult.Ok).value
        val mEnd = (meterEndRes as ParseResult.Ok).value
        if (mStart != null && mEnd != null && mEnd < mStart) {
            UiHelpers.showError(errorText, context.getString(R.string.err_meter_end_before_start)); return
        }

        val res = repo.addMilling(
            date = sDate,
            paddyKg = (paddyKgRes as ParseResult.Ok).value,
            paddyBags = (paddyBagsRes as ParseResult.Ok).value,
            riceKg = (riceKgRes as ParseResult.Ok).value,
            brokenKg = (brokenKgRes as ParseResult.Ok).value,
            huskBags = (huskBagsRes as ParseResult.Ok).value,
            serviceDone = serviceCheck.isChecked,
            endDate = eDate,
            variety = Validation.parseOptionalText(varietyInput.text.toString(), 120),
            meterStart = mStart,
            meterEnd = mEnd
        )

        when (res) {
            is OpResult.Success -> {
                endDateInput.setText("")
                varietyInput.setText("")
                paddyKgInput.setText("")
                paddyBagsInput.setText("")
                riceKgInput.setText("")
                brokenKgInput.setText("")
                huskBagsInput.setText("")
                meterStartInput.setText("")
                meterEndInput.setText("")
                serviceCheck.isChecked = false
                Toast.makeText(context, R.string.toast_milling_saved, Toast.LENGTH_SHORT).show()
                refresh()
            }
            is OpResult.Error -> UiHelpers.showError(errorText, res.message)
        }
    }

    override fun refresh() {
        val unit = LocaleHelper.getWeightUnit(context)
        val unitLabel = Formatters.unitLabel(unit, context)
        paddyKgLabel.text = context.getString(R.string.label_paddy_out_unit_fmt, unitLabel)
        riceKgLabel.text = context.getString(R.string.label_rice_produced_unit_fmt, unitLabel)
        brokenKgLabel.text = context.getString(R.string.label_broken_unit_fmt, unitLabel)

        val sinceKg = repo.getMilledSinceLastServiceKg()
        val balances = repo.getBalances()

        serviceMeterText.text = if (unit == WeightUnit.TONS) {
            context.getString(R.string.milled_since_service_tons_only, Formatters.formatTonsExact(sinceKg))
        } else {
            context.getString(
                R.string.milled_since_service,
                Formatters.formatKg(sinceKg),
                Formatters.formatTons(sinceKg)
            )
        }
        val limitKg = StoreRepository.MACHINE_SERVICE_INTERVAL_KG
        if (sinceKg >= limitKg) {
            serviceTargetText.setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextError))
            serviceTargetText.text = context.getString(
                R.string.milling_service_due_banner,
                Formatters.formatKg((sinceKg - limitKg).coerceAtLeast(0.0))
            )
        } else {
            serviceTargetText.setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextSecondary))
            serviceTargetText.text = context.getString(
                R.string.milling_service_target_fmt,
                Formatters.formatKg((limitKg - sinceKg).coerceAtLeast(0.0))
            )
        }
        paddyAvailableText.text = context.getString(
            R.string.available_paddy,
            Formatters.formatWeightWithUnit(balances.paddyKg, unit, context),
            Formatters.formatBags(balances.paddyBags)
        )

        val recent = repo.getRecentMillings(RECENT_LIMIT)
        millingAdapter.submitList(recent)
        if (renderedUnit != null && renderedUnit != unit) {
            millingAdapter.notifyDataSetChanged()
        }
        renderedUnit = unit
        emptyHint.visibility = if (recent.isEmpty()) View.VISIBLE else View.GONE
    }
}
