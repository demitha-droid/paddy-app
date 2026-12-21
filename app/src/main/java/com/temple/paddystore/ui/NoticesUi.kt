package com.temple.paddystore.ui

import android.app.AlertDialog
import android.content.Context
import android.view.LayoutInflater
import android.view.View
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.TextView
import android.widget.Toast
import com.temple.paddystore.R
import com.temple.paddystore.cloud.FirebaseSyncManager
import com.temple.paddystore.data.StoreRepository
import com.temple.paddystore.model.NoticePriority
import com.temple.paddystore.model.NoticeStatus
import com.temple.paddystore.model.StoreNotice
import com.temple.paddystore.util.ThemeHelper
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.UUID

/**
 * Shared dialogs for viewing and (for authorized editors) posting, editing,
 * fulfilling, and deleting Store Needs notices.
 */
object NoticesUi {
    private val DATE_FMT: DateTimeFormatter = DateTimeFormatter.ofPattern("yyyy-MM-dd HH:mm")

    private fun presetResIds(): List<Int> = listOf(
        R.string.notices_preset_masks,
        R.string.notices_preset_bags,
        R.string.notices_preset_thread,
        R.string.notices_preset_oil,
        R.string.notices_preset_cleaning
    )

    fun showNoticesDialog(
        context: Context,
        repo: StoreRepository,
        firebaseSync: FirebaseSyncManager,
        onChanged: () -> Unit
    ) {
        val view = LayoutInflater.from(context).inflate(R.layout.dialog_notices, null)
        val btnAdd = view.findViewById<Button>(R.id.btn_notice_add)
        val btnTabOpen = view.findViewById<Button>(R.id.btn_notices_tab_open)
        val btnTabFulfilled = view.findViewById<Button>(R.id.btn_notices_tab_fulfilled)
        val btnClose = view.findViewById<Button>(R.id.btn_notices_close)
        val emptyText = view.findViewById<TextView>(R.id.notices_empty_text)
        val listContainer = view.findViewById<LinearLayout>(R.id.notices_list_container)

        val isEditor = firebaseSync.isEditorAuthorized
        btnAdd.visibility = if (isEditor) View.VISIBLE else View.GONE

        var showOpen = true
        val dialog = AlertDialog.Builder(context)
            .setView(view)
            .create()
        btnClose.setOnClickListener { dialog.dismiss() }

        fun markSeenNow() {
            val maxOpenUpdated = repo.getOpenNotices().maxOfOrNull { it.updatedAt } ?: 0L
            val ts = maxOf(System.currentTimeMillis(), maxOpenUpdated)
            repo.setLastSeenNoticesAt(ts)
            onChanged()
        }

        fun applyTabStyle() {
            val d = context.resources.displayMetrics.density
            val pH = (8 * d).toInt()
            val pV = (8 * d).toInt()
            val onPrimary = ThemeHelper.resolveColor(context, R.attr.psTextOnPrimary)
            val primaryText = ThemeHelper.resolveColor(context, R.attr.psTextPrimary)
            if (showOpen) {
                btnTabOpen.setBackgroundResource(R.drawable.bg_btn_primary)
                btnTabOpen.setTextColor(onPrimary)
                btnTabFulfilled.setBackgroundResource(R.drawable.bg_notice_btn_neutral)
                btnTabFulfilled.setTextColor(primaryText)
            } else {
                btnTabOpen.setBackgroundResource(R.drawable.bg_notice_btn_neutral)
                btnTabOpen.setTextColor(primaryText)
                btnTabFulfilled.setBackgroundResource(R.drawable.bg_btn_primary)
                btnTabFulfilled.setTextColor(onPrimary)
            }
            btnTabOpen.setPadding(pH, pV, pH, pV)
            btnTabFulfilled.setPadding(pH, pV, pH, pV)
        }

        fun renderList() {
            applyTabStyle()
            val all = repo.getNotices(50)
            val filtered = all.filter {
                if (showOpen) it.status == NoticeStatus.OPEN else it.status == NoticeStatus.FULFILLED
            }
            listContainer.removeAllViews()
            if (filtered.isEmpty()) {
                emptyText.setText(
                    if (showOpen) R.string.notices_empty_open else R.string.notices_empty_fulfilled
                )
                emptyText.visibility = View.VISIBLE
                return
            }
            emptyText.visibility = View.GONE
            val inflater = LayoutInflater.from(context)
            for (n in filtered) {
                val row = inflater.inflate(R.layout.item_notice_row, listContainer, false)
                val pill = row.findViewById<TextView>(R.id.notice_priority_pill)
                val titleTv = row.findViewById<TextView>(R.id.notice_row_title)
                val noteTv = row.findViewById<TextView>(R.id.notice_row_note)
                val resolvedNoteTv = row.findViewById<TextView>(R.id.notice_row_resolved_note)
                val metaTv = row.findViewById<TextView>(R.id.notice_row_meta)
                val actionsRow = row.findViewById<View>(R.id.notice_editor_actions)
                val btnToggle = row.findViewById<Button>(R.id.btn_notice_toggle_status)
                val btnEdit = row.findViewById<Button>(R.id.btn_notice_edit)
                val btnDel = row.findViewById<Button>(R.id.btn_notice_delete)

                val isUrgent = n.priority == NoticePriority.URGENT && n.status == NoticeStatus.OPEN
                val density = context.resources.displayMetrics.density
                val rowPad = (12 * density).toInt()
                val pillPadH = (9 * density).toInt()
                val pillPadV = (3 * density).toInt()

                pill.text = context.getString(
                    when {
                        n.status == NoticeStatus.FULFILLED -> R.string.notices_status_fulfilled
                        n.priority == NoticePriority.URGENT -> R.string.notices_priority_urgent
                        else -> R.string.notices_priority_normal
                    }
                )
                pill.setBackgroundResource(
                    if (isUrgent) R.drawable.bg_notice_badge else R.drawable.bg_notice_pill_normal
                )
                pill.setPadding(pillPadH, pillPadV, pillPadH, pillPadV)
                pill.setTextColor(
                    if (isUrgent) 0xFFFFFFFF.toInt()
                    else ThemeHelper.resolveColor(context, R.attr.psTextGold)
                )
                row.setBackgroundResource(
                    if (isUrgent) R.drawable.bg_card_milling else R.drawable.bg_card
                )
                row.setPadding(rowPad, rowPad, rowPad, rowPad)

                titleTv.text = com.temple.paddystore.util.AutoTranslator.display(context, n.title)
                if (!n.note.isNullOrBlank()) {
                    noteTv.text = com.temple.paddystore.util.AutoTranslator.display(context, n.note)
                    noteTv.visibility = View.VISIBLE
                } else {
                    noteTv.visibility = View.GONE
                }
                if (n.status == NoticeStatus.FULFILLED && !n.resolvedNote.isNullOrBlank()) {
                    val rPadH = (9 * density).toInt()
                    val rPadV = (5 * density).toInt()
                    resolvedNoteTv.text = context.getString(
                        R.string.notices_label_fulfill_note,
                        com.temple.paddystore.util.AutoTranslator.display(context, n.resolvedNote)
                    )
                    val greenColor = ThemeHelper.resolveColor(context, R.attr.psDeltaPositive)
                    resolvedNoteTv.background = android.graphics.drawable.GradientDrawable().apply {
                        shape = android.graphics.drawable.GradientDrawable.RECTANGLE
                        cornerRadius = 8f * density
                        setColor((greenColor and 0x00FFFFFF) or 0x1A000000)
                        setStroke((1f * density).toInt().coerceAtLeast(1), (greenColor and 0x00FFFFFF) or 0x55000000)
                    }
                    resolvedNoteTv.setPadding(rPadH, rPadV, rPadH, rPadV)
                    resolvedNoteTv.visibility = View.VISIBLE
                } else {
                    resolvedNoteTv.visibility = View.GONE
                }

                val ts = if (n.status == NoticeStatus.FULFILLED) (n.resolvedAt ?: n.updatedAt) else n.updatedAt
                val dateStr = formatTimestamp(ts)
                val who = if (n.status == NoticeStatus.FULFILLED) {
                    n.resolvedBy?.takeIf { it.isNotBlank() } ?: n.createdBy.orEmpty()
                } else {
                    n.createdBy.orEmpty()
                }
                metaTv.text = if (who.isNotBlank()) "$dateStr · $who" else dateStr

                if (isEditor) {
                    actionsRow.visibility = View.VISIBLE
                    btnToggle.setText(
                        if (n.status == NoticeStatus.OPEN) R.string.notices_btn_mark_fulfilled
                        else R.string.notices_btn_reopen
                    )
                    btnToggle.setOnClickListener {
                        if (n.status == NoticeStatus.OPEN) {
                            showFulfillNoticeDialog(context, firebaseSync, n) {
                                renderList()
                                onChanged()
                            }
                        } else {
                            val now = System.currentTimeMillis()
                            val updated = n.copy(
                                status = NoticeStatus.OPEN,
                                updatedAt = now,
                                resolvedBy = null,
                                resolvedAt = null,
                                resolvedNote = null
                            )
                            firebaseSync.upsertNotice(updated) { ok, err ->
                                if (!ok && !err.isNullOrBlank()) {
                                    Toast.makeText(context, err, Toast.LENGTH_SHORT).show()
                                }
                            }
                            renderList()
                            onChanged()
                        }
                    }
                    btnEdit.setOnClickListener {
                        showEditNoticeDialog(context, firebaseSync, existing = n) {
                            renderList()
                            onChanged()
                        }
                    }
                    btnDel.setOnClickListener {
                        firebaseSync.deleteNotice(n.id) { ok, err ->
                            if (!ok && !err.isNullOrBlank()) {
                                Toast.makeText(context, err, Toast.LENGTH_SHORT).show()
                            }
                        }
                        renderList()
                        onChanged()
                    }
                } else {
                    actionsRow.visibility = View.GONE
                }

                listContainer.addView(row)
            }
        }

        btnTabOpen.setOnClickListener {
            showOpen = true
            renderList()
        }
        btnTabFulfilled.setOnClickListener {
            showOpen = false
            renderList()
        }
        btnAdd.setOnClickListener {
            showEditNoticeDialog(context, firebaseSync, existing = null) {
                showOpen = true
                renderList()
                onChanged()
            }
        }

        val trListener: () -> Unit = { renderList() }
        com.temple.paddystore.util.AutoTranslator.addListener(trListener)
        dialog.setOnDismissListener {
            com.temple.paddystore.util.AutoTranslator.removeListener(trListener)
        }
        renderList()
        markSeenNow()
        dialog.show()
        dialog.window?.let { win ->
            val dm = context.resources.displayMetrics
            val targetW = minOf((dm.widthPixels * 0.94f).toInt(), (520f * dm.density).toInt())
            win.setLayout(targetW, android.view.WindowManager.LayoutParams.WRAP_CONTENT)
        }
    }

    fun showEditNoticeDialog(
        context: Context,
        firebaseSync: FirebaseSyncManager,
        existing: StoreNotice?,
        onSaved: () -> Unit
    ) {
        val view = LayoutInflater.from(context).inflate(R.layout.dialog_edit_notice, null)
        val presetsRow = view.findViewById<LinearLayout>(R.id.notice_presets_row)
        val titleInput = view.findViewById<EditText>(R.id.notice_input_title)
        val noteInput = view.findViewById<EditText>(R.id.notice_input_note)
        val btnNormal = view.findViewById<Button>(R.id.btn_priority_normal)
        val btnUrgent = view.findViewById<Button>(R.id.btn_priority_urgent)
        val errorTv = view.findViewById<TextView>(R.id.notice_form_error)

        var priority = existing?.priority ?: NoticePriority.NORMAL
        if (existing != null) {
            titleInput.setText(existing.title)
            titleInput.setSelection(existing.title.length)
            noteInput.setText(existing.note ?: "")
        }

        val density = context.resources.displayMetrics.density
        val padH = (12 * density).toInt()
        val padV = (6 * density).toInt()
        val marginEnd = (6 * density).toInt()
        for (resId in presetResIds()) {
            val label = context.getString(resId)
            val chip = Button(context).apply {
                text = label
                isAllCaps = false
                includeFontPadding = false
                gravity = android.view.Gravity.CENTER
                textSize = 12f
                minWidth = 0
                minimumWidth = 0
                minHeight = (36 * density).toInt()
                minimumHeight = (36 * density).toInt()
                elevation = 0f
                stateListAnimator = null
                setBackgroundResource(R.drawable.bg_notice_btn_neutral)
                setPadding(padH, padV, padH, padV)
                setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextPrimary))
                layoutParams = LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT
                ).apply { rightMargin = marginEnd }
                setOnClickListener {
                    titleInput.setText(label)
                    titleInput.setSelection(label.length)
                }
            }
            presetsRow.addView(chip)
        }

        fun applyPriorityUi() {
            val pH = (8 * density).toInt()
            val pV = (8 * density).toInt()
            val onPrimary = ThemeHelper.resolveColor(context, R.attr.psTextOnPrimary)
            val primaryText = ThemeHelper.resolveColor(context, R.attr.psTextPrimary)
            val errColor = ThemeHelper.resolveColor(context, R.attr.psTextError)
            if (priority == NoticePriority.NORMAL) {
                btnNormal.setBackgroundResource(R.drawable.bg_btn_primary)
                btnNormal.setTextColor(onPrimary)
                btnUrgent.setBackgroundResource(R.drawable.bg_notice_btn_neutral)
                btnUrgent.setTextColor(primaryText)
            } else {
                btnNormal.setBackgroundResource(R.drawable.bg_notice_btn_neutral)
                btnNormal.setTextColor(primaryText)
                btnUrgent.setBackgroundResource(R.drawable.bg_notice_badge)
                btnUrgent.setTextColor(0xFFFFFFFF.toInt())
                errorTv.setTextColor(errColor)
            }
            btnNormal.setPadding(pH, pV, pH, pV)
            btnUrgent.setPadding(pH, pV, pH, pV)
        }
        applyPriorityUi()

        btnNormal.setOnClickListener {
            priority = NoticePriority.NORMAL
            applyPriorityUi()
        }
        btnUrgent.setOnClickListener {
            priority = NoticePriority.URGENT
            applyPriorityUi()
        }

        val dialog = AlertDialog.Builder(context)
            .setTitle(
                if (existing == null) R.string.notices_dialog_post_title
                else R.string.notices_dialog_edit_title
            )
            .setView(view)
            .setNegativeButton(R.string.btn_cancel, null)
            .setPositiveButton(
                if (existing == null) R.string.notices_btn_post
                else R.string.btn_update_milling,
                null
            )
            .create()

        dialog.setOnShowListener {
            dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener {
                val cleanTitle = titleInput.text.toString().trim()
                if (cleanTitle.isEmpty()) {
                    errorTv.setText(R.string.notices_err_title_required)
                    errorTv.visibility = View.VISIBLE
                    return@setOnClickListener
                }
                if (cleanTitle.length > 120) {
                    errorTv.setText(R.string.notices_err_title_len)
                    errorTv.visibility = View.VISIBLE
                    return@setOnClickListener
                }
                val cleanNote = noteInput.text.toString().trim().takeIf { it.isNotEmpty() }
                val now = System.currentTimeMillis()
                val notice = if (existing == null) {
                    StoreNotice(
                        id = "n_${now}_${UUID.randomUUID().toString().take(6)}",
                        title = cleanTitle,
                        note = cleanNote,
                        priority = priority,
                        status = NoticeStatus.OPEN,
                        createdBy = firebaseSync.editorEmail,
                        createdAt = now,
                        updatedAt = now
                    )
                } else {
                    existing.copy(
                        title = cleanTitle,
                        note = cleanNote,
                        priority = priority,
                        updatedAt = now
                    )
                }
                firebaseSync.upsertNotice(notice) { ok, err ->
                    if (!ok && !err.isNullOrBlank()) {
                        Toast.makeText(context, err, Toast.LENGTH_SHORT).show()
                    }
                }
                Toast.makeText(
                    context,
                    if (existing == null) R.string.notices_toast_posted else R.string.notices_toast_updated,
                    Toast.LENGTH_SHORT
                ).show()
                dialog.dismiss()
                onSaved()
            }
        }
        dialog.show()
        dialog.window?.let { win ->
            val dm = context.resources.displayMetrics
            val targetW = minOf((dm.widthPixels * 0.94f).toInt(), (520f * dm.density).toInt())
            win.setLayout(targetW, android.view.WindowManager.LayoutParams.WRAP_CONTENT)
        }
    }

    fun showFulfillNoticeDialog(
        context: Context,
        firebaseSync: FirebaseSyncManager,
        notice: StoreNotice,
        onFulfilled: () -> Unit
    ) {
        val d = context.resources.displayMetrics.density
        val pad = (16f * d).toInt()
        val root = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(pad, (12f * d).toInt(), pad, (6f * d).toInt())
        }
        root.addView(TextView(context).apply {
            text = com.temple.paddystore.util.AutoTranslator.display(context, notice.title)
            textSize = 14.5f
            setTypeface(typeface, android.graphics.Typeface.BOLD)
            setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextPrimary))
            setPadding(0, 0, 0, (10f * d).toInt())
        })
        root.addView(TextView(context).apply {
            text = context.getString(R.string.notices_field_fulfill_note)
            textSize = 12.5f
            setTypeface(typeface, android.graphics.Typeface.BOLD)
            setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextSecondary))
            setPadding(0, 0, 0, (4f * d).toInt())
        })
        val msgInput = EditText(context).apply {
            hint = context.getString(R.string.notices_hint_fulfill_note)
            inputType = android.text.InputType.TYPE_CLASS_TEXT or
                android.text.InputType.TYPE_TEXT_FLAG_MULTI_LINE or
                android.text.InputType.TYPE_TEXT_FLAG_CAP_SENTENCES
            minLines = 2
            maxLines = 4
            filters = arrayOf(android.text.InputFilter.LengthFilter(500))
            textSize = 14f
            setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextPrimary))
            setHintTextColor(ThemeHelper.resolveColor(context, R.attr.psTextSecondary))
            setBackgroundResource(R.drawable.bg_input)
            setPadding((10f * d).toInt(), (9f * d).toInt(), (10f * d).toInt(), (9f * d).toInt())
        }
        root.addView(msgInput)

        val errTv = TextView(context).apply {
            textSize = 12f
            setTextColor(ThemeHelper.resolveColor(context, R.attr.psTextError))
            setPadding(0, (6f * d).toInt(), 0, 0)
            visibility = View.GONE
        }
        root.addView(errTv)

        val dialog = AlertDialog.Builder(context)
            .setTitle(R.string.notices_dialog_fulfill_title)
            .setView(root)
            .setNegativeButton(R.string.btn_cancel, null)
            .setPositiveButton(R.string.notices_btn_mark_fulfilled, null)
            .create()

        dialog.setOnShowListener {
            dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener {
                val msg = msgInput.text.toString().trim()
                if (msg.length > 500) {
                    errTv.setText(R.string.notices_err_fulfill_note_len)
                    errTv.visibility = View.VISIBLE
                    return@setOnClickListener
                }
                val now = System.currentTimeMillis()
                val updated = notice.copy(
                    status = NoticeStatus.FULFILLED,
                    updatedAt = now,
                    resolvedBy = firebaseSync.editorEmail,
                    resolvedAt = now,
                    resolvedNote = msg.takeIf { it.isNotEmpty() }
                )
                firebaseSync.upsertNotice(updated) { ok, err ->
                    if (!ok && !err.isNullOrBlank()) {
                        Toast.makeText(context, err, Toast.LENGTH_SHORT).show()
                    }
                }
                Toast.makeText(context, R.string.notices_toast_fulfilled, Toast.LENGTH_SHORT).show()
                dialog.dismiss()
                onFulfilled()
            }
        }
        dialog.show()
        dialog.window?.let { win ->
            val dm = context.resources.displayMetrics
            val targetW = minOf((dm.widthPixels * 0.94f).toInt(), (520f * dm.density).toInt())
            win.setLayout(targetW, android.view.WindowManager.LayoutParams.WRAP_CONTENT)
        }
    }

    private fun formatTimestamp(ms: Long): String {
        if (ms <= 0L) return "—"
        return Instant.ofEpochMilli(ms).atZone(ZoneId.systemDefault()).format(DATE_FMT)
    }
}
