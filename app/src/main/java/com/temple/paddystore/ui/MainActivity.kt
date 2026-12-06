package com.temple.paddystore.ui

import android.app.Activity
import android.app.AlertDialog
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.view.View
import android.widget.Button
import android.widget.FrameLayout
import android.widget.TextView
import android.widget.Toast
import androidx.core.content.ContextCompat
import androidx.core.content.FileProvider
import com.temple.paddystore.R
import com.temple.paddystore.backup.AutoBackupManager
import com.temple.paddystore.backup.BackupCodec
import com.temple.paddystore.data.BackupSnapshot
import com.temple.paddystore.data.StoreProvider
import com.temple.paddystore.data.StoreRepository
import com.temple.paddystore.model.OpResult
import com.temple.paddystore.util.Formatters
import com.temple.paddystore.util.LocaleHelper
import java.io.ByteArrayOutputStream
import java.io.File
import java.nio.charset.StandardCharsets
import java.util.EnumMap

/**
 * Single launcher activity hosting all 10 sections under a Shadvarna Ceremonial theme
 * with a big-thumb bottom navigation bar and expandable More drawer.
 * Opens on Paddy section by default.
 */
class MainActivity : Activity() {

    private lateinit var repo: StoreRepository
    private lateinit var autoBackup: AutoBackupManager
    private lateinit var container: FrameLayout
    private lateinit var tabMore: TextView
    private lateinit var moreScrim: View
    private lateinit var activeSectionBanner: View
    private lateinit var activeSectionTitle: TextView

    private val primaryBottomSections = setOf(Section.PADDY, Section.RICE, Section.MILLING)
    private val tabViews = EnumMap<Section, TextView>(Section::class.java)
    private val controllers = EnumMap<Section, SectionController>(Section::class.java)
    private var activeSection: Section = Section.PADDY

    private var pendingSaveContent: String? = null

    override fun attachBaseContext(newBase: Context) {
        super.attachBaseContext(LocaleHelper.wrap(newBase))
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_main)

        repo = StoreProvider.getRepository(this)
        autoBackup = StoreProvider.getAutoBackupManager(this)
        container = findViewById(R.id.section_container)
        tabMore = findViewById(R.id.tab_more)
        moreScrim = findViewById(R.id.more_scrim)
        activeSectionBanner = findViewById(R.id.active_section_banner)
        activeSectionTitle = findViewById(R.id.active_section_title)

        autoBackup.onBackupWrittenListener = {
            if (activeSection == Section.BACKUP) {
                controllers[Section.BACKUP]?.refresh()
            }
        }

        findViewById<Button>(R.id.btn_lang_switch).setOnClickListener {
            LocaleHelper.toggleLanguage(this)
            recreate()
        }

        bindTabs()

        val initialSection = savedInstanceState?.getString(KEY_ACTIVE_SECTION)
            ?.let { name -> Section.entries.firstOrNull { it.name == name } }
            ?: Section.PADDY
        switchSection(initialSection)
    }

    override fun onResume() {
        super.onResume()
        controllers[activeSection]?.refresh()
    }

    override fun onDestroy() {
        autoBackup.onBackupWrittenListener = null
        super.onDestroy()
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putString(KEY_ACTIVE_SECTION, activeSection.name)
    }

    private fun bindTabs() {
        tabViews[Section.PADDY] = findViewById(R.id.tab_paddy)
        tabViews[Section.RICE] = findViewById(R.id.tab_rice)
        tabViews[Section.BROKEN] = findViewById(R.id.tab_broken)
        tabViews[Section.HUSK] = findViewById(R.id.tab_husk)
        tabViews[Section.MILLING] = findViewById(R.id.tab_milling)
        tabViews[Section.SUMMARY] = findViewById(R.id.tab_summary)
        tabViews[Section.HISTORY] = findViewById(R.id.tab_history)
        tabViews[Section.REPORT] = findViewById(R.id.tab_report)
        tabViews[Section.BACKUP] = findViewById(R.id.tab_backup)
        tabViews[Section.SETTINGS] = findViewById(R.id.tab_settings)

        for ((section, view) in tabViews) {
            view.setOnClickListener { switchSection(section) }
        }

        tabMore.setOnClickListener {
            setMoreMenuVisible(moreScrim.visibility != View.VISIBLE)
        }
        moreScrim.setOnClickListener { setMoreMenuVisible(false) }
        findViewById<View>(R.id.btn_more_close).setOnClickListener { setMoreMenuVisible(false) }
        findViewById<View>(R.id.btn_banner_more).setOnClickListener { setMoreMenuVisible(true) }
    }

    private fun setMoreMenuVisible(visible: Boolean) {
        moreScrim.visibility = if (visible) View.VISIBLE else View.GONE
    }

    @Deprecated("Deprecated in Java")
    @Suppress("DEPRECATION")
    override fun onBackPressed() {
        if (moreScrim.visibility == View.VISIBLE) {
            setMoreMenuVisible(false)
            return
        }
        super.onBackPressed()
    }

    private fun switchSection(target: Section) {
        activeSection = target
        setMoreMenuVisible(false)

        val activeFg = ContextCompat.getColor(this, R.color.text_on_primary)
        val inactiveFg = ContextCompat.getColor(this, R.color.text_primary)
        for ((section, view) in tabViews) {
            val isSelected = section == target
            val inactiveBg = if (section in primaryBottomSections) {
                R.drawable.bg_tab_inactive
            } else {
                R.drawable.bg_more_tile
            }
            view.setBackgroundResource(if (isSelected) R.drawable.bg_tab_active else inactiveBg)
            view.setTextColor(if (isSelected) activeFg else inactiveFg)
        }

        val inMoreSection = target !in primaryBottomSections
        tabMore.setBackgroundResource(if (inMoreSection) R.drawable.bg_tab_active else R.drawable.bg_tab_inactive)
        tabMore.setTextColor(if (inMoreSection) activeFg else inactiveFg)

        if (inMoreSection) {
            activeSectionBanner.visibility = View.VISIBLE
            activeSectionTitle.text = tabViews[target]?.text ?: ""
        } else {
            activeSectionBanner.visibility = View.GONE
        }

        val controller = controllers[target] ?: createController(target).also {
            controllers[target] = it
            container.addView(it.rootView)
        }

        for ((section, ctrl) in controllers) {
            ctrl.rootView.visibility = if (section == target) View.VISIBLE else View.GONE
        }
        controller.refresh()
    }

    private fun createController(section: Section): SectionController {
        return when (section) {
            Section.PADDY -> PaddySection(this, container, repo)
            Section.RICE -> RiceSection(this, container, repo)
            Section.BROKEN -> BrokenRiceSection(this, container, repo)
            Section.HUSK -> HuskSection(this, container, repo)
            Section.MILLING -> MillingSection(this, container, repo)
            Section.SUMMARY -> SummarySection(this, container, repo)
            Section.HISTORY -> HistorySection(this, container, repo)
            Section.REPORT -> ReportSection(
                context = this,
                parent = container,
                repo = repo,
                onDownloadReport = { text -> startSaveReport(text) },
                onSendWhatsApp = { text -> shareReportOnWhatsApp(text) }
            )
            Section.BACKUP -> BackupSection(
                context = this,
                parent = container,
                autoBackupManager = autoBackup,
                onExportSave = { startSaveBackup() },
                onExportShare = { shareBackupFile() },
                onRestorePick = { startPickBackupFile() }
            )
            Section.SETTINGS -> SettingsSection(
                context = this,
                parent = container,
                onLanguageSelected = { lang ->
                    LocaleHelper.setLanguage(this, lang)
                    recreate()
                },
                onUnitSelected = { unit ->
                    LocaleHelper.setWeightUnit(this, unit)
                    for ((_, ctrl) in controllers) {
                        ctrl.refresh()
                    }
                }
            )
        }
    }

    private fun startSaveReport(reportText: String) {
        pendingSaveContent = reportText
        val fileName = "paddy-store-report-${Formatters.todayIso()}.txt"
        val intent = Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            type = "text/plain"
            putExtra(Intent.EXTRA_TITLE, fileName)
        }
        try {
            @Suppress("DEPRECATION")
            startActivityForResult(intent, REQ_CREATE_REPORT)
        } catch (_: ActivityNotFoundException) {
            val fallbackDir = getExternalFilesDir("reports") ?: filesDir
            if (!fallbackDir.exists()) fallbackDir.mkdirs()
            val outFile = File(fallbackDir, fileName)
            outFile.writeText(reportText, StandardCharsets.UTF_8)
            pendingSaveContent = null
            UiHelpers.showInfoDialog(
                this,
                getString(R.string.report_saved_title),
                getString(R.string.report_saved_path, outFile.absolutePath)
            )
        }
    }

    private fun shareReportOnWhatsApp(reportText: String) {
        val waPackages = listOf("com.whatsapp", "com.whatsapp.w4b")
        for (pkg in waPackages) {
            val intent = Intent(Intent.ACTION_SEND).apply {
                type = "text/plain"
                putExtra(Intent.EXTRA_TEXT, reportText)
                setPackage(pkg)
            }
            if (intent.resolveActivity(packageManager) != null) {
                try {
                    startActivity(intent)
                    return
                } catch (_: ActivityNotFoundException) {
                    // Fall through to next option
                }
            }
        }
        val generic = Intent(Intent.ACTION_SEND).apply {
            type = "text/plain"
            putExtra(Intent.EXTRA_TEXT, reportText)
        }
        startActivity(Intent.createChooser(generic, getString(R.string.chooser_send_report)))
    }

    private fun startSaveBackup() {
        val json = BackupCodec.encode(repo.exportSnapshot())
        pendingSaveContent = json
        val fileName = "paddy-store-backup-${Formatters.todayIso()}.json"
        val intent = Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            type = "application/json"
            putExtra(Intent.EXTRA_TITLE, fileName)
        }
        try {
            @Suppress("DEPRECATION")
            startActivityForResult(intent, REQ_CREATE_BACKUP)
        } catch (_: ActivityNotFoundException) {
            pendingSaveContent = null
            UiHelpers.showInfoDialog(
                this,
                getString(R.string.dialog_save_unavailable_title),
                getString(R.string.dialog_save_unavailable_msg)
            )
        }
    }

    private fun shareBackupFile() {
        try {
            val json = BackupCodec.encode(repo.exportSnapshot())
            val shareDir = File(cacheDir, "share")
            if (!shareDir.exists()) shareDir.mkdirs()
            val file = File(shareDir, "paddy-store-backup-${Formatters.todayIso()}.json")
            file.writeText(json, StandardCharsets.UTF_8)

            val uri = FileProvider.getUriForFile(this, "${packageName}.fileprovider", file)
            val intent = Intent(Intent.ACTION_SEND).apply {
                type = "application/json"
                putExtra(Intent.EXTRA_STREAM, uri)
                putExtra(
                    Intent.EXTRA_SUBJECT,
                    getString(R.string.subject_backup, Formatters.todayIso())
                )
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            }
            startActivity(Intent.createChooser(intent, getString(R.string.chooser_share_backup)))
        } catch (_: Exception) {
            UiHelpers.showInfoDialog(
                this,
                getString(R.string.dialog_share_failed_title),
                getString(R.string.dialog_share_failed_msg)
            )
        }
    }

    private fun startPickBackupFile() {
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            type = "*/*"
            putExtra(
                Intent.EXTRA_MIME_TYPES,
                arrayOf("application/json", "text/plain", "application/octet-stream")
            )
        }
        try {
            @Suppress("DEPRECATION")
            startActivityForResult(intent, REQ_OPEN_BACKUP)
        } catch (_: ActivityNotFoundException) {
            UiHelpers.showInfoDialog(
                this,
                getString(R.string.dialog_picker_unavailable_title),
                getString(R.string.dialog_picker_unavailable_msg)
            )
        }
    }

    @Deprecated("Handled cleanly without extra activity-result dependencies to keep APK minimal.")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        val uri = data?.data
        if (resultCode != RESULT_OK || uri == null) {
            if (requestCode == REQ_CREATE_REPORT || requestCode == REQ_CREATE_BACKUP) {
                pendingSaveContent = null
            }
            return
        }

        when (requestCode) {
            REQ_CREATE_REPORT -> writePendingContentToUri(uri, getString(R.string.toast_report_saved))
            REQ_CREATE_BACKUP -> writePendingContentToUri(uri, getString(R.string.toast_backup_saved))
            REQ_OPEN_BACKUP -> handlePickedBackupUri(uri)
        }
    }

    private fun writePendingContentToUri(uri: Uri, successMessage: String) {
        val content = pendingSaveContent
        pendingSaveContent = null
        if (content == null) return

        try {
            val stream = contentResolver.openOutputStream(uri)
                ?: throw IllegalStateException("Cannot open destination")
            stream.use { out ->
                out.write(content.toByteArray(StandardCharsets.UTF_8))
                out.flush()
            }
            Toast.makeText(this, successMessage, Toast.LENGTH_SHORT).show()
        } catch (_: Exception) {
            UiHelpers.showInfoDialog(
                this,
                getString(R.string.dialog_save_failed_title),
                getString(R.string.dialog_save_failed_msg)
            )
        }
    }

    private fun handlePickedBackupUri(uri: Uri) {
        val rawJson = readBoundedText(uri)
        if (rawJson == null) {
            UiHelpers.showInfoDialog(
                this,
                getString(R.string.dialog_restore_refused_title),
                getString(R.string.dialog_restore_refused_msg)
            )
            return
        }

        when (val decoded = BackupCodec.decodeAndValidate(rawJson)) {
            is OpResult.Error -> {
                UiHelpers.showInfoDialog(
                    this,
                    getString(R.string.dialog_invalid_backup_title),
                    decoded.message
                )
            }
            is OpResult.Success -> {
                confirmAndApplyRestore(decoded.data)
            }
        }
    }

    private fun readBoundedText(uri: Uri): String? {
        return try {
            val input = contentResolver.openInputStream(uri) ?: return null
            input.use { stream ->
                val baos = ByteArrayOutputStream()
                val buf = ByteArray(8192)
                var total = 0
                while (true) {
                    val n = stream.read(buf)
                    if (n < 0) break
                    total += n
                    if (total > BackupCodec.MAX_BACKUP_BYTES) {
                        return null
                    }
                    baos.write(buf, 0, n)
                }
                String(baos.toByteArray(), StandardCharsets.UTF_8)
            }
        } catch (_: Exception) {
            null
        }
    }

    private fun confirmAndApplyRestore(snapshot: BackupSnapshot) {
        AlertDialog.Builder(this)
            .setTitle(R.string.dialog_confirm_restore_title)
            .setMessage(
                getString(
                    R.string.dialog_confirm_restore_msg,
                    snapshot.ledgerEntries.size.toString(),
                    snapshot.millings.size.toString()
                )
            )
            .setNegativeButton(R.string.btn_cancel, null)
            .setPositiveButton(R.string.btn_restore) { _, _ ->
                when (val res = repo.applyValidatedBackup(snapshot)) {
                    is OpResult.Success -> {
                        Toast.makeText(this, R.string.toast_backup_restored, Toast.LENGTH_SHORT).show()
                        controllers[activeSection]?.refresh()
                    }
                    is OpResult.Error -> {
                        UiHelpers.showInfoDialog(
                            this,
                            getString(R.string.dialog_restore_failed_title),
                            res.message
                        )
                    }
                }
            }
            .show()
    }

    companion object {
        private const val KEY_ACTIVE_SECTION = "active_section"
        private const val REQ_CREATE_REPORT = 1001
        private const val REQ_CREATE_BACKUP = 1002
        private const val REQ_OPEN_BACKUP = 1003
    }
}
