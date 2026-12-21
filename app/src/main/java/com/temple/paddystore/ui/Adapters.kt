package com.temple.paddystore.ui

import android.content.Context
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.widget.TextView
import androidx.recyclerview.widget.DiffUtil
import androidx.recyclerview.widget.ListAdapter
import androidx.recyclerview.widget.RecyclerView
import com.temple.paddystore.R
import com.temple.paddystore.model.Commodity
import com.temple.paddystore.model.HistoryItem
import com.temple.paddystore.model.LedgerEntry
import com.temple.paddystore.model.LedgerKind
import com.temple.paddystore.model.MillingRecord
import com.temple.paddystore.util.Formatters
import com.temple.paddystore.util.LocaleHelper
import com.temple.paddystore.util.ThemeHelper

/**
 * Single fixed header adapter paired with list adapters via ConcatAdapter so EditTexts keep focus.
 */
class SingleHeaderAdapter(private val headerView: View) :
    RecyclerView.Adapter<SingleHeaderAdapter.HeaderViewHolder>() {

    class HeaderViewHolder(view: View) : RecyclerView.ViewHolder(view)

    override fun onCreateViewHolder(parent: ViewGroup, viewType: Int): HeaderViewHolder {
        return HeaderViewHolder(headerView).apply { setIsRecyclable(false) }
    }

    override fun onBindViewHolder(holder: HeaderViewHolder, position: Int) = Unit

    override fun getItemCount(): Int = 1
}

class LedgerEntryAdapter(
    private val onClick: (LedgerEntry) -> Unit,
    private val onLongClick: (LedgerEntry) -> Unit
) : ListAdapter<LedgerEntry, LedgerEntryAdapter.EntryVH>(DIFF) {

    class EntryVH(view: View) : RecyclerView.ViewHolder(view) {
        val title: TextView = view.findViewById(R.id.row_title)
        val delta: TextView = view.findViewById(R.id.row_delta)
        val subtitle: TextView = view.findViewById(R.id.row_subtitle)
    }

    override fun onCreateViewHolder(parent: ViewGroup, viewType: Int): EntryVH {
        val v = LayoutInflater.from(parent.context).inflate(R.layout.item_ledger_entry, parent, false)
        return EntryVH(v)
    }

    override fun onBindViewHolder(holder: EntryVH, position: Int) {
        val item = getItem(position)
        val ctx = holder.itemView.context

        holder.title.text = "${item.date ?: "—"} · ${item.kind.label(ctx)}"
        holder.delta.text = formatLedgerDelta(ctx, item)
        val isPositive = (item.deltaKg ?: 0.0) > 0.0 ||
            ((item.deltaKg ?: 0.0) == 0.0 && (item.deltaBags ?: 0L) > 0L)
        val colorAttr = if (isPositive) R.attr.psDeltaPositive else R.attr.psDeltaNegative
        holder.delta.setTextColor(ThemeHelper.resolveColor(ctx, colorAttr))

        val sub = buildLedgerSubtitle(ctx, item)
        if (sub.isEmpty()) {
            holder.subtitle.visibility = View.GONE
        } else {
            holder.subtitle.visibility = View.VISIBLE
            holder.subtitle.text = sub
        }

        holder.itemView.setOnClickListener { onClick(item) }
        holder.itemView.setOnLongClickListener {
            onLongClick(item)
            true
        }
    }

    companion object {
        private val DIFF = object : DiffUtil.ItemCallback<LedgerEntry>() {
            override fun areItemsTheSame(a: LedgerEntry, b: LedgerEntry): Boolean = a.id == b.id
            override fun areContentsTheSame(a: LedgerEntry, b: LedgerEntry): Boolean = a == b
        }

        fun formatLedgerDelta(ctx: Context, e: LedgerEntry): String {
            val unit = LocaleHelper.getWeightUnit(ctx)
            val bags = ctx.getString(R.string.unit_bags)
            val dash = ctx.getString(R.string.label_not_counted)
            return when (e.commodity) {
                Commodity.PADDY -> {
                    val kgPart = e.deltaKg?.let { Formatters.formatSignedWeightWithUnit(it, unit, ctx) } ?: dash
                    val bagsPart = e.deltaBags?.let { "${Formatters.formatSignedBags(it)} $bags" } ?: dash
                    "$kgPart ($bagsPart)"
                }
                Commodity.RICE -> {
                    val kgPart = e.deltaKg?.let { Formatters.formatSignedWeightWithUnit(it, unit, ctx) } ?: dash
                    val bagsPart = if (e.deltaBags != null && e.deltaBags != 0L) {
                        " (${Formatters.formatSignedBags(e.deltaBags)} $bags)"
                    } else ""
                    "$kgPart$bagsPart"
                }
                Commodity.BROKEN -> e.deltaKg?.let { Formatters.formatSignedWeightWithUnit(it, unit, ctx) } ?: dash
                Commodity.HUSK -> e.deltaBags?.let { "${Formatters.formatSignedBags(it)} $bags" } ?: dash
            }
        }

        fun buildLedgerSubtitle(ctx: Context, e: LedgerEntry): String {
            val parts = ArrayList<String>(6)
            if (!e.variety.isNullOrBlank()) parts.add(ctx.getString(R.string.subtitle_variety, com.temple.paddystore.util.AutoTranslator.display(ctx, e.variety)))
            if (!e.harvestDate.isNullOrBlank()) parts.add(ctx.getString(R.string.subtitle_harvest, e.harvestDate))
            if (!e.donorName.isNullOrBlank()) parts.add(ctx.getString(R.string.subtitle_donor, e.donorName))
            if (!e.donorPhone.isNullOrBlank()) parts.add(e.donorPhone)
            if (!e.donorAddress.isNullOrBlank()) parts.add(e.donorAddress)
            if (!e.destination.isNullOrBlank()) parts.add(ctx.getString(R.string.subtitle_to, UiHelpers.displayDestination(ctx, e.destination)))
            if (!e.note.isNullOrBlank()) parts.add(com.temple.paddystore.util.AutoTranslator.display(ctx, e.note))
            if (e.millingId != null) parts.add(ctx.getString(R.string.subtitle_tap_milling))
            return parts.joinToString(" · ")
        }
    }
}

class MillingEntryAdapter(
    private val onClick: (MillingRecord) -> Unit,
    private val onLongClick: (MillingRecord) -> Unit
) : ListAdapter<MillingRecord, MillingEntryAdapter.MillingVH>(DIFF) {

    class MillingVH(view: View) : RecyclerView.ViewHolder(view) {
        val date: TextView = view.findViewById(R.id.row_milling_date)
        val badge: TextView = view.findViewById(R.id.row_service_badge)
        val input: TextView = view.findViewById(R.id.row_milling_input)
        val output: TextView = view.findViewById(R.id.row_milling_output)
    }

    override fun onCreateViewHolder(parent: ViewGroup, viewType: Int): MillingVH {
        val v = LayoutInflater.from(parent.context).inflate(R.layout.item_milling_entry, parent, false)
        return MillingVH(v)
    }

    override fun onBindViewHolder(holder: MillingVH, position: Int) {
        val m = getItem(position)
        val ctx = holder.itemView.context
        val unit = LocaleHelper.getWeightUnit(ctx)
        val notCounted = ctx.getString(R.string.label_not_counted)
        val bagsWord = ctx.getString(R.string.unit_bags)

        val range = Formatters.formatDateRange(m.date, m.endDate)
        holder.date.text = if (!m.variety.isNullOrBlank()) "$range · ${com.temple.paddystore.util.AutoTranslator.display(ctx, m.variety)}" else range
        holder.badge.visibility = if (m.serviceDone) View.VISIBLE else View.GONE

        val pKg = m.paddyKg?.let { Formatters.formatWeightWithUnit(it, unit, ctx) } ?: notCounted
        val pBags = m.paddyBags?.let { "${Formatters.formatBags(it)} $bagsWord" } ?: notCounted
        holder.input.text = ctx.getString(R.string.milling_row_range_input, range, pKg, pBags)

        val rKg = m.riceKg?.let { Formatters.formatWeightWithUnit(it, unit, ctx) } ?: notCounted
        val bKg = m.brokenKg?.let { Formatters.formatWeightWithUnit(it, unit, ctx) } ?: notCounted
        val hBags = m.huskBags?.let { "${Formatters.formatBags(it)} $bagsWord" } ?: notCounted
        val unitsTag = m.unitsUsed?.let { " · ${Formatters.formatKwh(it)}" } ?: ""
        holder.output.text = ctx.getString(R.string.milling_row_range_output, rKg, bKg, hBags, unitsTag)

        holder.itemView.setOnClickListener { onClick(m) }
        holder.itemView.setOnLongClickListener {
            onLongClick(m)
            true
        }
    }

    companion object {
        private val DIFF = object : DiffUtil.ItemCallback<MillingRecord>() {
            override fun areItemsTheSame(a: MillingRecord, b: MillingRecord): Boolean = a.id == b.id
            override fun areContentsTheSame(a: MillingRecord, b: MillingRecord): Boolean = a == b
        }
    }
}

class HistoryAdapter(
    private val onClick: (HistoryItem) -> Unit,
    private val onLongClick: (HistoryItem) -> Unit,
    private val onNearEnd: () -> Unit,
    private val rowLayoutResId: Int = R.layout.item_history_row
) : ListAdapter<HistoryItem, HistoryAdapter.HistoryVH>(DIFF) {

    class HistoryVH(view: View) : RecyclerView.ViewHolder(view) {
        val line: TextView = view.findViewById(R.id.row_history_line)
    }

    override fun onCreateViewHolder(parent: ViewGroup, viewType: Int): HistoryVH {
        val v = LayoutInflater.from(parent.context).inflate(rowLayoutResId, parent, false)
        return HistoryVH(v)
    }

    override fun onBindViewHolder(holder: HistoryVH, position: Int) {
        val item = getItem(position)
        holder.line.text = formatSingleLine(holder.itemView.context, item)

        if (position >= itemCount - 10) {
            onNearEnd()
        }

        holder.itemView.setOnClickListener { onClick(item) }
        holder.itemView.setOnLongClickListener {
            onLongClick(item)
            true
        }
    }

    companion object {
        private val DIFF = object : DiffUtil.ItemCallback<HistoryItem>() {
            override fun areItemsTheSame(a: HistoryItem, b: HistoryItem): Boolean {
                return when {
                    a is HistoryItem.LedgerItem && b is HistoryItem.LedgerItem -> a.entry.id == b.entry.id
                    a is HistoryItem.MillingItem && b is HistoryItem.MillingItem -> a.milling.id == b.milling.id
                    else -> false
                }
            }

            override fun areContentsTheSame(a: HistoryItem, b: HistoryItem): Boolean = a == b
        }

        fun formatSingleLine(ctx: Context, item: HistoryItem): String {
            val unit = LocaleHelper.getWeightUnit(ctx)
            val notCounted = ctx.getString(R.string.label_not_counted)
            val bagsWord = ctx.getString(R.string.unit_bags)
            fun fmtW(v: Double?): String = v?.let { Formatters.formatWeightWithUnit(it, unit, ctx) } ?: notCounted
            fun fmtB(v: Long?): String = v?.let { "${Formatters.formatBags(it)} $bagsWord" } ?: notCounted

            return when (item) {
                is HistoryItem.MillingItem -> {
                    val m = item.milling
                    val range = Formatters.formatDateRange(m.date, m.endDate)
                    val varTag = if (!m.variety.isNullOrBlank()) " (${com.temple.paddystore.util.AutoTranslator.display(ctx, m.variety)})" else ""
                    val unitsTag = m.unitsUsed?.let { " · ${Formatters.formatKwh(it)}" } ?: ""
                    val svc = if (m.serviceDone) ctx.getString(R.string.history_serviced_tag) else ""
                    ctx.getString(
                        R.string.history_plain_milling,
                        range,
                        fmtW(m.paddyKg),
                        varTag,
                        fmtW(m.riceKg),
                        fmtW(m.brokenKg),
                        fmtB(m.huskBags),
                        unitsTag,
                        svc
                    )
                }
                is HistoryItem.LedgerItem -> {
                    val e = item.entry
                    val dateStr = e.date ?: "—"
                    val destStr = UiHelpers.displayDestination(ctx, e.destination)
                    when (e.kind) {
                        LedgerKind.PADDY_IN -> {
                            val extras = listOfNotNull(
                                e.variety?.takeIf { it.isNotBlank() }?.let { com.temple.paddystore.util.AutoTranslator.display(ctx, it) },
                                e.deltaBags?.let { "${Formatters.formatBags(it)} $bagsWord" },
                                e.donorName?.takeIf { it.isNotBlank() },
                                e.note?.takeIf { it.isNotBlank() }?.let { com.temple.paddystore.util.AutoTranslator.display(ctx, it) }
                            ).joinToString(", ")
                            val suffix = if (extras.isNotEmpty()) " ($extras)" else ""
                            ctx.getString(R.string.history_plain_paddy_in, dateStr, fmtW(e.deltaKg), suffix)
                        }
                        LedgerKind.RICE_IN -> {
                            val extras = listOfNotNull(
                                e.variety?.takeIf { it.isNotBlank() }?.let { com.temple.paddystore.util.AutoTranslator.display(ctx, it) },
                                e.deltaBags?.let { "${Formatters.formatBags(it)} $bagsWord" },
                                e.note?.takeIf { it.isNotBlank() }?.let { com.temple.paddystore.util.AutoTranslator.display(ctx, it) }
                            ).joinToString(", ")
                            val suffix = if (extras.isNotEmpty()) " ($extras)" else ""
                            ctx.getString(R.string.history_plain_rice_in, dateStr, fmtW(e.deltaKg), suffix)
                        }
                        LedgerKind.RICE_OUT -> {
                            val varSuffix = if (!e.variety.isNullOrBlank()) " (${com.temple.paddystore.util.AutoTranslator.display(ctx, e.variety)})" else ""
                            val noteSuffix = if (!e.note.isNullOrBlank()) " · ${com.temple.paddystore.util.AutoTranslator.display(ctx, e.note)}" else ""
                            ctx.getString(R.string.history_plain_rice_out, dateStr, fmtW(e.deltaKg?.let { kotlin.math.abs(it) }), destStr, varSuffix) + noteSuffix
                        }
                        LedgerKind.BROKEN_OUT -> {
                            val noteSuffix = if (!e.note.isNullOrBlank()) " · ${com.temple.paddystore.util.AutoTranslator.display(ctx, e.note)}" else ""
                            ctx.getString(R.string.history_plain_broken_out, dateStr, fmtW(e.deltaKg?.let { kotlin.math.abs(it) }), destStr) + noteSuffix
                        }
                        LedgerKind.HUSK_OUT -> {
                            val noteSuffix = if (!e.note.isNullOrBlank()) " · ${com.temple.paddystore.util.AutoTranslator.display(ctx, e.note)}" else ""
                            ctx.getString(R.string.history_plain_husk_out, dateStr, fmtB(e.deltaBags?.let { kotlin.math.abs(it) }), destStr) + noteSuffix
                        }
                        LedgerKind.CORRECTION -> {
                            val noteSuffix = if (!e.note.isNullOrBlank()) " · ${com.temple.paddystore.util.AutoTranslator.display(ctx, e.note)}" else ""
                            ctx.getString(
                                R.string.history_plain_correction,
                                dateStr,
                                e.commodity.label(ctx),
                                LedgerEntryAdapter.formatLedgerDelta(ctx, e),
                                noteSuffix
                            )
                        }
                        else -> {
                            val delta = LedgerEntryAdapter.formatLedgerDelta(ctx, e)
                            "$dateStr · ${e.kind.label(ctx)} $delta"
                        }
                    }
                }
            }
        }
    }
}
