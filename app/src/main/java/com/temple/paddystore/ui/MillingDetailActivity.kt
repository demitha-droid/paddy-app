package com.temple.paddystore.ui

import android.app.Activity
import android.content.Context
import android.os.Bundle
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
 * Non-exported detail activity showing inputs, outputs, yield, and service counter for a milling.
 */
class MillingDetailActivity : Activity() {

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

        val millingId = intent.getLongExtra(EXTRA_MILLING_ID, -1L)
        if (millingId <= 0L) {
            finish()
            return
        }

        val repo = StoreProvider.getRepository(this)
        val detail = repo.getMillingDetail(millingId)
        if (detail == null) {
            finish()
            return
        }

        val unit = LocaleHelper.getWeightUnit(this)
        val m = detail.milling
        findViewById<Button>(R.id.btn_back).setOnClickListener { finish() }

        findViewById<TextView>(R.id.detail_date).text =
            getString(R.string.detail_milling_date, m.date)
        findViewById<TextView>(R.id.detail_service_status).text = if (m.serviceDone) {
            getString(R.string.detail_service_yes)
        } else {
            getString(R.string.detail_service_no)
        }

        findViewById<TextView>(R.id.detail_paddy_in).text = getString(
            R.string.detail_paddy_taken,
            Formatters.formatWeightWithUnit(m.paddyKg, unit, this),
            Formatters.formatBags(m.paddyBags)
        )
        findViewById<TextView>(R.id.detail_rice_out).text =
            getString(R.string.detail_rice_produced, Formatters.formatWeightWithUnit(m.riceKg, unit, this))
        findViewById<TextView>(R.id.detail_broken_out).text =
            getString(R.string.detail_broken_produced, Formatters.formatWeightWithUnit(m.brokenKg, unit, this))
        findViewById<TextView>(R.id.detail_husk_out).text =
            getString(R.string.detail_husk_produced, Formatters.formatBags(m.huskBags))

        val yieldPct = if (m.paddyKg > 0.0) (m.riceKg / m.paddyKg) * 100.0 else 0.0
        findViewById<TextView>(R.id.detail_yield).text =
            getString(R.string.detail_yield, String.format(Locale.US, "%.1f", yieldPct))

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

        val deleteBtn = findViewById<Button>(R.id.btn_delete_milling)
        val isEditor = StoreProvider.getFirebaseSyncManager(this).isEditorAuthorized
        if (isEditor) {
            deleteBtn.visibility = android.view.View.VISIBLE
            deleteBtn.setOnClickListener {
                UiHelpers.confirmDeleteMilling(this, repo, m) {
                    finish()
                }
            }
        } else {
            deleteBtn.visibility = android.view.View.GONE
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
