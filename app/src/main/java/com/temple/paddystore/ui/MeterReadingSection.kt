package com.temple.paddystore.ui

import android.content.Context
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView
import com.temple.paddystore.R
import com.temple.paddystore.cloud.FirebaseSyncManager
import com.temple.paddystore.data.StoreRepository
import com.temple.paddystore.util.Formatters
import com.temple.paddystore.util.ThemeHelper

/**
 * Dedicated Meter Reading section reachable from the More menu.
 * Displays both milling-session kWh readings and standalone manual kWh readings.
 */
class MeterReadingSection(
    private val context: Context,
    parent: ViewGroup,
    private val repo: StoreRepository,
    private val firebaseSync: FirebaseSyncManager,
    private val onOpenMilling: () -> Unit,
    private val onDataChanged: () -> Unit = {}
) : SectionController {

    override val rootView: View =
        LayoutInflater.from(context).inflate(R.layout.section_meter_reading, parent, false)

    private val totalText: TextView = rootView.findViewById(R.id.meter_screen_total)
    private val barView: KwhMeterBarView = rootView.findViewById(R.id.meter_screen_bar)
    private val actionsRow: View = rootView.findViewById(R.id.meter_screen_actions)
    private val addBtn: Button = rootView.findViewById(R.id.btn_meter_add)
    private val openMillingBtn: Button = rootView.findViewById(R.id.btn_meter_open_milling)
    private val listContainer: LinearLayout = rootView.findViewById(R.id.meter_screen_list)

    private var isEditorMode: Boolean = false

    init {
        addBtn.setOnClickListener {
            MeterReadingsUi.showAddEditDialog(context, repo, firebaseSync, null) {
                refresh()
                onDataChanged()
            }
        }
        openMillingBtn.setOnClickListener { onOpenMilling() }
        setEditorMode(false)
    }

    fun setEditorMode(enabled: Boolean) {
        isEditorMode = enabled
        actionsRow.visibility = if (enabled) View.VISIBLE else View.GONE
    }

    override fun refresh() {
        val readings = repo.getAllKwhMeterReadings()
        val total = readings.sumOf { it.kwh }
        totalText.text = context.getString(R.string.dash_kwh_total_fmt, Formatters.formatKg(total))
        totalText.setTextColor(
            ThemeHelper.resolveColor(
                context,
                if (readings.isEmpty()) R.attr.psTextSecondary else R.attr.psTextPrimary
            )
        )
        val segments = readings.mapIndexed { i, r ->
            KwhMeterBarView.Segment(r.kwh, KwhMeterBarView.colorForIndex(i))
        }
        barView.setSegments(segments)

        MeterReadingsUi.populateReadingRows(
            context = context,
            container = listContainer,
            readings = readings,
            isEditor = isEditorMode,
            onEdit = { mr ->
                MeterReadingsUi.showAddEditDialog(context, repo, firebaseSync, mr) {
                    refresh()
                    onDataChanged()
                }
            },
            onDelete = { mr ->
                MeterReadingsUi.confirmDelete(context, repo, firebaseSync, mr) {
                    refresh()
                    onDataChanged()
                }
            },
            onOpenMilling = onOpenMilling
        )
    }
}
