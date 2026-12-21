package com.temple.paddystore.ui

import android.app.Activity
import android.content.Context
import android.os.Bundle
import android.view.View
import android.widget.Button
import android.widget.TextView
import com.temple.paddystore.R
import com.temple.paddystore.data.StoreProvider
import com.temple.paddystore.model.WeightUnit
import com.temple.paddystore.util.Formatters
import com.temple.paddystore.util.LocaleHelper
import com.temple.paddystore.util.ThemeHelper
import java.util.Locale

/**
 * Non-exported detail activity showing inputs, outputs, yield, kWh meter readings,
 * service counter, and an Edit / Add Outcomes action for authorized editors.
 */
class MillingDetailActivity : Activity() {

    private var millingId: Long = -1L

    override fun attachBaseContext(newBase: Context) {
        super.attachBaseContext(LocaleHelper.wrap(newBase))
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        ThemeHelper.apply(this)
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_milling_detail)
        ThemeHelper.setupEdgeToEdge(
            this,
            findViewById(R.id.milling_detail_root),
            findViewById(R.id.milling_detail_header)
        )

        millingId = intent.getLongExtra(EXTRA_MILLING_ID, -1L)
        if (millingId <= 0L) {
            finish()
            return
        }

        findViewById<Button>(R.id.btn_back).setOnClickListener { finish() }
        bindDetails()
    }

    private fun bindDetails() {
        val repo = StoreProvider.getRepository(this)
        val detail = repo.getMillingDetail(millingId)
        if (detail == null) {
            finish()
            return
        }

        val unit = LocaleHelper.getWeightUnit(this)
        val notCounted = getString(R.string.label_not_counted)
        val bagsWord = getString(R.string.unit_bags)
        val m = detail.milling

        val range = Formatters.formatDateRange(m.date, m.endDate)
        findViewById<TextView>(R.id.detail_date).text =
            getString(R.string.detail_milling_range, range)

        findViewById<TextView>(R.id.detail_service_status).text = if (m.serviceDone) {
            getString(R.string.detail_service_yes)
        } else {
            getString(R.string.detail_service_no)
        }

        val pKg = m.paddyKg?.let { Formatters.formatWeightWithUnit(it, unit, this) } ?: notCounted
        val pBags = m.paddyBags?.let { "${Formatters.formatBags(it)} $bagsWord" } ?: notCounted
        findViewById<TextView>(R.id.detail_paddy_in).text = "$pKg ($pBags)"

        val varietyView = findViewById<TextView>(R.id.detail_variety)
        if (!m.variety.isNullOrBlank()) {
            varietyView.text = getString(
                R.string.detail_milling_variety,
                com.temple.paddystore.util.AutoTranslator.display(this, m.variety)
            )
            varietyView.visibility = View.VISIBLE
        } else {
            varietyView.visibility = View.GONE
        }

        val rKg = m.riceKg?.let { Formatters.formatWeightWithUnit(it, unit, this) } ?: notCounted
        val bKg = m.brokenKg?.let { Formatters.formatWeightWithUnit(it, unit, this) } ?: notCounted
        val hBags = m.huskBags?.let { Formatters.formatBags(it) } ?: notCounted
        findViewById<TextView>(R.id.detail_rice_out).text =
            getString(R.string.detail_rice_produced, rKg)
        findViewById<TextView>(R.id.detail_broken_out).text =
            getString(R.string.detail_broken_produced, bKg)
        findViewById<TextView>(R.id.detail_husk_out).text =
            getString(R.string.detail_husk_produced, hBags)

        val yieldView = findViewById<TextView>(R.id.detail_yield)
        if (m.paddyKg != null && m.paddyKg > 0.0 && m.riceKg != null) {
            val yieldPct = (m.riceKg / m.paddyKg) * 100.0
            yieldView.text = getString(R.string.detail_yield, String.format(Locale.US, "%.1f", yieldPct))
            yieldView.visibility = View.VISIBLE
        } else {
            yieldView.visibility = View.GONE
        }

        val meterView = findViewById<TextView>(R.id.detail_meter_readings)
        if (m.meterStart != null || m.meterEnd != null) {
            val ms = m.meterStart?.let { Formatters.formatKwh(it) } ?: "—"
            val me = m.meterEnd?.let { Formatters.formatKwh(it) } ?: "—"
            val mu = m.unitsUsed?.let { Formatters.formatKwh(it) } ?: "—"
            meterView.text = getString(R.string.detail_meter_readings, ms, me, mu)
            meterView.visibility = View.VISIBLE
        } else {
            meterView.visibility = View.GONE
        }

        val cycleKg = detail.milledInCycleUpToThisKg
        findViewById<TextView>(R.id.detail_milled_since_service).text = when {
            unit == WeightUnit.TONS && m.serviceDone ->
                getString(R.string.detail_milled_cycle_reset_tons, Formatters.formatTonsExact(cycleKg))
            unit == WeightUnit.TONS ->
                getString(R.string.detail_milled_cycle_tons, Formatters.formatTonsExact(cycleKg))
            m.serviceDone ->
                getString(
                    R.string.detail_milled_cycle_reset,
                    Formatters.formatKg(cycleKg),
                    Formatters.formatTons(cycleKg)
                )
            else ->
                getString(
                    R.string.detail_milled_cycle,
                    Formatters.formatKg(cycleKg),
                    Formatters.formatTons(cycleKg)
                )
        }

        val nowKg = detail.milledSinceLastServiceNowKg
        findViewById<TextView>(R.id.detail_current_service_now).text = if (unit == WeightUnit.TONS) {
            getString(R.string.detail_current_service_now_tons, Formatters.formatTonsExact(nowKg))
        } else {
            getString(
                R.string.detail_current_service_now,
                Formatters.formatKg(nowKg),
                Formatters.formatTons(nowKg)
            )
        }

        val editBtn = findViewById<Button>(R.id.btn_edit_milling)
        val deleteBtn = findViewById<Button>(R.id.btn_delete_milling)
        val isEditor = StoreProvider.getFirebaseSyncManager(this).isEditorAuthorized
        if (isEditor) {
            editBtn.visibility = View.VISIBLE
            editBtn.setOnClickListener {
                UiHelpers.showEditMillingDialog(this, repo, m) {
                    bindDetails()
                }
            }
            deleteBtn.visibility = View.VISIBLE
            deleteBtn.setOnClickListener {
                UiHelpers.confirmDeleteMilling(this, repo, m) {
                    finish()
                }
            }
        } else {
            editBtn.visibility = View.GONE
            deleteBtn.visibility = View.GONE
        }
    }

    override fun onResume() {
        super.onResume()
        ThemeHelper.applySystemBars(this)
    }

    companion object {
        const val EXTRA_MILLING_ID = "extra_milling_id"
    }
}
