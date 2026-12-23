package com.temple.paddystore.ui

import android.app.Activity
import android.app.AlertDialog
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.view.View
import android.window.OnBackInvokedCallback
import android.window.OnBackInvokedDispatcher
import android.widget.Button
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.TextView
import android.widget.Toast
import androidx.core.content.FileProvider
import com.temple.paddystore.R
import com.temple.paddystore.backup.AutoBackupManager
import com.temple.paddystore.backup.BackupCodec
import com.temple.paddystore.cloud.FirebaseSyncManager
import com.temple.paddystore.cloud.SignInOutcome
import com.temple.paddystore.cloud.SyncStateListener
import com.temple.paddystore.data.BackupSnapshot
import com.temple.paddystore.data.StoreProvider
import com.temple.paddystore.data.StoreRepository
import com.temple.paddystore.model.OpResult
import com.temple.paddystore.util.Formatters
import com.temple.paddystore.util.LocaleHelper
import com.temple.paddystore.util.ThemeHelper
import java.io.ByteArrayOutputStream
import java.io.File
import java.nio.charset.StandardCharsets
import java.util.EnumMap

/**
 * Single launcher activity hosting all 11 sections under a Shadvarna Ceremonial theme
 * with a big-thumb bottom navigation bar and expandable More drawer.
 * Launches straight into View-Only Dashboard; Editor Mode unlocks via Email/Password login.
 */
class MainActivity : Activity(), SyncStateListener {

    private data class BottomDockTab(val container: View, val icon: ImageView, val label: TextView)

    private lateinit var repo: StoreRepository
    private lateinit var autoBackup: AutoBackupManager
    private lateinit var firebaseSync: FirebaseSyncManager
    private lateinit var container: FrameLayout
    private lateinit var dockMore: BottomDockTab
    private lateinit var moreScrim: View
    private lateinit var moreRowPaddyRice: View
    private lateinit var moreRowBrokenHusk: View
    private lateinit var headerSectionTitle: TextView
    private lateinit var headerDateSubtitle: TextView
    private lateinit var btnHeaderEditor: Button
    private lateinit var btnHeaderNotices: View
    private lateinit var iconHeaderNotices: ImageView
    private lateinit var badgeHeaderNotices: TextView

    private val dockTabs = EnumMap<Section, BottomDockTab>(Section::class.java)
    private val moreTileViews = EnumMap<Section, TextView>(Section::class.java)
    private val controllers = EnumMap<Section, SectionController>(Section::class.java)
    private var activeSection: Section = Section.DASHBOARD
    private var api33BackCallback: Any? = null

    private var pendingSaveContent: String? = null
    private val translationListener: () -> Unit = {
        controllers[activeSection]?.refresh()
        (controllers[activeSection] as? DashboardSection)?.refreshHistoryText()
    }

    override fun attachBaseContext(newBase: Context) {
        super.attachBaseContext(LocaleHelper.wrap(newBase))
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        ThemeHelper.apply(this)
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_main)
        ThemeHelper.setupEdgeToEdge(
            this,
            findViewById(R.id.main_root),
            findViewById(R.id.top_header_bar)
        )

        repo = StoreProvider.getRepository(this)
        autoBackup = StoreProvider.getAutoBackupManager(this)
        firebaseSync = StoreProvider.getFirebaseSyncManager(this)
        container = findViewById(R.id.section_container)
        dockMore = BottomDockTab(
            findViewById(R.id.tab_more),
            findViewById(R.id.icon_tab_more),
            findViewById(R.id.label_tab_more)
        )
        moreScrim = findViewById(R.id.more_scrim)
        moreRowPaddyRice = findViewById(R.id.more_row_paddy_rice)
        moreRowBrokenHusk = findViewById(R.id.more_row_broken_husk)
        headerSectionTitle = findViewById(R.id.header_section_title)
        headerDateSubtitle = findViewById(R.id.header_date_subtitle)
        btnHeaderEditor = findViewById(R.id.btn_header_editor)
        btnHeaderNotices = findViewById(R.id.btn_header_notices)
        iconHeaderNotices = findViewById(R.id.icon_header_notices)
        badgeHeaderNotices = findViewById(R.id.badge_header_notices)
        updateHeaderDate()
        updateNoticesBadge()

        autoBackup.onBackupWrittenListener = {
            if (activeSection == Section.BACKUP) {
                controllers[Section.BACKUP]?.refresh()
            }
        }

        btnHeaderEditor.setOnClickListener {
            handleEditorAuthAction()
        }

        btnHeaderNotices.setOnClickListener {
            openNoticesDialog()
        }

        findViewById<Button>(R.id.btn_lang_switch).setOnClickListener {
            LocaleHelper.toggleLanguage(this)
            recreate()
        }

        bindTabs()

        firebaseSync.addListener(this)
        firebaseSync.start()

        val initialSection = savedInstanceState?.getString(KEY_ACTIVE_SECTION)
            ?.let { name -> Section.entries.firstOrNull { it.name == name } }
            ?: Section.DASHBOARD
        switchSection(initialSection)
        applyEditorRoleUi()
        com.temple.paddystore.util.AutoTranslator.addListener(translationListener)
    }

    override fun onResume() {
        super.onResume()
        ThemeHelper.applySystemBars(this)
        updateHeaderDate()
        updateNoticesBadge()
        controllers[activeSection]?.refresh()
    }

    override fun onDestroy() {
        com.temple.paddystore.util.AutoTranslator.removeListener(translationListener)
        firebaseSync.removeListener(this)
        autoBackup.onBackupWrittenListener = null
        unregisterBackCallback()
        super.onDestroy()
    }

    override fun onAuthStateChanged(
        isEditor: Boolean,
        editorEmail: String?,
        unauthorizedError: Boolean
    ) {
        applyEditorRoleUi()
        if (!isEditor && activeSection in EDITOR_ONLY_SECTIONS) {
            switchSection(Section.DASHBOARD)
        }
        if (unauthorizedError) {
            UiHelpers.showInfoDialog(
                this,
                getString(R.string.editor_login_btn),
                getString(R.string.err_unauthorized_editor)
            )
        }
    }

    override fun onCloudDataUpdated() {
        controllers[activeSection]?.refresh()
    }

    override fun onNoticesUpdated() {
        updateNoticesBadge()
        if (activeSection == Section.DASHBOARD) {
            controllers[Section.DASHBOARD]?.refresh()
        }
    }

    override fun onMeterReadingsUpdated() {
        controllers[Section.DASHBOARD]?.refresh()
        controllers[Section.METER_READING]?.refresh()
    }

    override fun onAramayaNeedsUpdated() {
        controllers[Section.DASHBOARD]?.refresh()
        controllers[Section.RICE_NEEDS]?.refresh()
    }

    private fun openNoticesDialog() {
        NoticesUi.showNoticesDialog(this, repo, firebaseSync) {
            updateNoticesBadge()
            controllers[Section.DASHBOARD]?.refresh()
        }
    }

    private fun updateNoticesBadge() {
        val open = repo.getOpenNotices()
        val lastSeen = repo.getLastSeenNoticesAt()
        val unread = open.count { it.updatedAt > lastSeen }
        val hasUrgent = open.any { it.priority == com.temple.paddystore.model.NoticePriority.URGENT }
        iconHeaderNotices.setColorFilter(
            ThemeHelper.resolveColor(
                this,
                when {
                    hasUrgent -> R.attr.psTextError
                    open.isNotEmpty() -> R.attr.psTextGold
                    else -> R.attr.psTextSecondary
                }
            )
        )
        if (unread > 0) {
            badgeHeaderNotices.text = if (unread > 9) "9+" else unread.toString()
            badgeHeaderNotices.visibility = View.VISIBLE
        } else {
            badgeHeaderNotices.visibility = View.GONE
        }
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putString(KEY_ACTIVE_SECTION, activeSection.name)
    }

    private fun bindTabs() {
        dockTabs[Section.DASHBOARD] = BottomDockTab(
            findViewById(R.id.tab_dashboard),
            findViewById(R.id.icon_tab_dashboard),
            findViewById(R.id.label_tab_dashboard)
        )
        dockTabs[Section.DAILY_UPDATES] = BottomDockTab(
            findViewById(R.id.tab_daily_updates),
            findViewById(R.id.icon_tab_daily_updates),
            findViewById(R.id.label_tab_daily_updates)
        )
        dockTabs[Section.MILLING] = BottomDockTab(
            findViewById(R.id.tab_milling),
            findViewById(R.id.icon_tab_milling),
            findViewById(R.id.label_tab_milling)
        )

        moreTileViews[Section.PADDY] = findViewById(R.id.tab_paddy)
        moreTileViews[Section.RICE] = findViewById(R.id.tab_rice)
        moreTileViews[Section.BROKEN] = findViewById(R.id.tab_broken)
        moreTileViews[Section.HUSK] = findViewById(R.id.tab_husk)
        moreTileViews[Section.SUMMARY] = findViewById(R.id.tab_summary)
        moreTileViews[Section.HISTORY] = findViewById(R.id.tab_history)
        moreTileViews[Section.REPORT] = findViewById(R.id.tab_report)
        moreTileViews[Section.METER_READING] = findViewById(R.id.tab_meter_reading)
        moreTileViews[Section.RICE_NEEDS] = findViewById(R.id.tab_rice_needs)
        moreTileViews[Section.BACKUP] = findViewById(R.id.tab_backup)
        moreTileViews[Section.SETTINGS] = findViewById(R.id.tab_settings)

        for ((section, dockTab) in dockTabs) {
            dockTab.container.setOnClickListener { switchSection(section) }
        }
        for ((section, view) in moreTileViews) {
            view.setOnClickListener { switchSection(section) }
        }

        dockMore.container.setOnClickListener {
            setMoreMenuVisible(moreScrim.visibility != View.VISIBLE)
        }
        moreScrim.setOnClickListener { setMoreMenuVisible(false) }
        findViewById<View>(R.id.btn_more_close).setOnClickListener { setMoreMenuVisible(false) }
    }

    private fun setMoreMenuVisible(visible: Boolean) {
        moreScrim.visibility = if (visible) View.VISIBLE else View.GONE
        syncBackCallback()
    }

    private fun handleBackAction(): Boolean {
        if (moreScrim.visibility == View.VISIBLE) {
            setMoreMenuVisible(false)
            return true
        }
        if (activeSection != Section.DASHBOARD) {
            switchSection(Section.DASHBOARD)
            return true
        }
        return false
    }

    private fun shouldInterceptBack(): Boolean {
        return moreScrim.visibility == View.VISIBLE || activeSection != Section.DASHBOARD
    }

    private fun syncBackCallback() {
        if (Build.VERSION.SDK_INT < 33) return
        if (shouldInterceptBack()) {
            if (api33BackCallback == null) {
                val cb = Api33BackHelper.register(this) { handleBackAction() }
                api33BackCallback = cb
            }
        } else {
            unregisterBackCallback()
        }
    }

    private fun unregisterBackCallback() {
        if (Build.VERSION.SDK_INT < 33) return
        api33BackCallback?.let { Api33BackHelper.unregister(this, it) }
        api33BackCallback = null
    }

    @Deprecated("Deprecated in Java")
    @Suppress("DEPRECATION")
    override fun onBackPressed() {
        if (handleBackAction()) return
        super.onBackPressed()
    }

    @android.annotation.TargetApi(33)
    private object Api33BackHelper {
        fun register(activity: Activity, onBack: () -> Unit): Any {
            val cb = OnBackInvokedCallback { onBack() }
            activity.onBackInvokedDispatcher.registerOnBackInvokedCallback(
                OnBackInvokedDispatcher.PRIORITY_DEFAULT,
                cb
            )
            return cb
        }

        fun unregister(activity: Activity, callback: Any) {
            (callback as? OnBackInvokedCallback)?.let {
                activity.onBackInvokedDispatcher.unregisterOnBackInvokedCallback(it)
            }
        }
    }

    private fun styleDockTab(tab: BottomDockTab, active: Boolean) {
        tab.container.setBackgroundResource(
            if (active) R.drawable.bg_dock_pill_active else R.drawable.bg_tab_inactive
        )
        val fgColor = ThemeHelper.resolveColor(
            this,
            if (active) R.attr.psTextOnGold else R.attr.psDockTextInactive
        )
        tab.label.setTextColor(fgColor)
        tab.icon.setColorFilter(fgColor)
    }

    private fun switchSection(target: Section) {
        val resolvedTarget = if (!firebaseSync.isEditorAuthorized && target in EDITOR_ONLY_SECTIONS) {
            Section.DASHBOARD
        } else {
            target
        }
        activeSection = resolvedTarget
        setMoreMenuVisible(false)

        for ((section, dockTab) in dockTabs) {
            styleDockTab(dockTab, section == resolvedTarget)
        }

        val activeTileFg = ThemeHelper.resolveColor(this, R.attr.psTextOnPrimary)
        val inactiveTileFg = ThemeHelper.resolveColor(this, R.attr.psTextPrimary)
        for ((section, view) in moreTileViews) {
            val isSelected = section == resolvedTarget
            view.setBackgroundResource(if (isSelected) R.drawable.bg_tab_active else R.drawable.bg_more_tile)
            view.setTextColor(if (isSelected) activeTileFg else inactiveTileFg)
        }

        val inMoreSection = resolvedTarget !in dockTabs
        styleDockTab(dockMore, inMoreSection)

        headerSectionTitle.setText(sectionTitleRes(resolvedTarget))
        updateHeaderTitleSizing(resolvedTarget)

        val controller = controllers[resolvedTarget] ?: createController(resolvedTarget).also {
            controllers[resolvedTarget] = it
            container.addView(it.rootView)
        }

        for ((section, ctrl) in controllers) {
            ctrl.rootView.visibility = if (section == resolvedTarget) View.VISIBLE else View.GONE
        }
        syncControllerRole(controller)
        controller.refresh()
    }

    private fun updateHeaderTitleSizing(section: Section) {
        val isSinhala = LocaleHelper.getAppLocale(this).language == "si"
        if (section == Section.DASHBOARD) {
            headerSectionTitle.setAutoSizeTextTypeUniformWithConfiguration(
                11,
                20,
                1,
                android.util.TypedValue.COMPLEX_UNIT_SP,
            )
        } else {
            headerSectionTitle.setAutoSizeTextTypeWithDefaults(
                TextView.AUTO_SIZE_TEXT_TYPE_NONE,
            )
            headerSectionTitle.setTextSize(
                android.util.TypedValue.COMPLEX_UNIT_SP,
                if (isSinhala) 14.5f else 17f,
            )
        }
    }

    private fun updateHeaderDate() {
        val locale = LocaleHelper.getAppLocale(this)
        val isSinhala = locale.language == "si"
        headerDateSubtitle.setTextSize(
            android.util.TypedValue.COMPLEX_UNIT_SP,
            if (isSinhala) 9.5f else 10.5f,
        )
        headerDateSubtitle.text = Formatters.formatHeaderDate(locale)
    }

    private fun sectionTitleRes(section: Section): Int {
        return when (section) {
            Section.DASHBOARD -> R.string.header_overview
            Section.DAILY_UPDATES -> R.string.tab_daily_updates
            Section.PADDY -> R.string.tab_paddy
            Section.RICE -> R.string.tab_rice
            Section.BROKEN -> R.string.tab_broken
            Section.HUSK -> R.string.tab_husk
            Section.MILLING -> R.string.tab_milling
            Section.SUMMARY -> R.string.tab_summary
            Section.HISTORY -> R.string.tab_history
            Section.REPORT -> R.string.tab_report
            Section.METER_READING -> R.string.tab_meter_reading
            Section.RICE_NEEDS -> R.string.rn_title
            Section.BACKUP -> R.string.tab_backup
            Section.SETTINGS -> R.string.tab_settings
        }
    }

    private fun createController(section: Section): SectionController {
        return when (section) {
            Section.DASHBOARD -> DashboardSection(
                context = this,
                parent = container,
                repo = repo,
                onNavigate = { target -> switchSection(target) },
                onOpenNotices = { openNoticesDialog() },
                onOpenKwhMeter = {
                    MeterReadingsUi.showMeterReadingsDialog(
                        context = this,
                        repo = repo,
                        firebaseSync = firebaseSync,
                        onOpenMilling = { switchSection(Section.MILLING) },
                        onChanged = {
                            controllers[Section.DASHBOARD]?.refresh()
                            controllers[Section.METER_READING]?.refresh()
                        }
                    )
                },
                onOpenAramayaMeter = {
                    switchSection(Section.RICE_NEEDS)
                }
            )
            Section.RICE_NEEDS -> RiceNeedsSection(
                context = this,
                parent = container,
                repo = repo,
                firebaseSync = firebaseSync,
                onDataChanged = {
                    controllers[Section.DASHBOARD]?.refresh()
                    controllers[Section.HISTORY]?.refresh()
                    controllers[Section.SUMMARY]?.refresh()
                }
            )
            Section.DAILY_UPDATES -> DailyUpdatesSection(
                context = this,
                parent = container,
                repo = repo,
                onDataChanged = {
                    controllers[Section.DASHBOARD]?.refresh()
                    controllers[Section.HISTORY]?.refresh()
                    controllers[Section.SUMMARY]?.refresh()
                }
            )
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
            Section.METER_READING -> MeterReadingSection(
                context = this,
                parent = container,
                repo = repo,
                firebaseSync = firebaseSync,
                onOpenMilling = { switchSection(Section.MILLING) },
                onDataChanged = { controllers[Section.DASHBOARD]?.refresh() }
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
                onThemeSelected = { theme ->
                    ThemeHelper.setTheme(this, theme)
                    recreate()
                },
                onEditorAuthRequested = {
                    handleEditorAuthAction()
                },
                onResetDataRequested = {
                    confirmClearAllDataStepOne()
                }
            )
        }
    }

    private fun applyEditorRoleUi() {
        val isEditor = firebaseSync.isEditorAuthorized
        dockTabs[Section.MILLING]?.container?.visibility = if (isEditor) View.VISIBLE else View.GONE
        val rowVis = if (isEditor) View.VISIBLE else View.GONE
        moreRowPaddyRice.visibility = rowVis
        moreRowBrokenHusk.visibility = rowVis

        if (isEditor) {
            btnHeaderEditor.text = getString(R.string.editor_badge_active) + " ✓"
            btnHeaderEditor.setBackgroundResource(R.drawable.bg_dock_pill_active)
            btnHeaderEditor.setTextColor(ThemeHelper.resolveColor(this, R.attr.psTextOnGold))
        } else {
            btnHeaderEditor.setText(R.string.editor_login_btn)
            btnHeaderEditor.setBackgroundResource(R.drawable.bg_btn_secondary)
            btnHeaderEditor.setTextColor(ThemeHelper.resolveColor(this, R.attr.psTextPrimary))
        }

        controllers.values.forEach { syncControllerRole(it) }
        controllers[activeSection]?.refresh()
    }

    private fun syncControllerRole(ctrl: SectionController) {
        val isEditor = firebaseSync.isEditorAuthorized
        val email = firebaseSync.editorEmail
        when (ctrl) {
            is DashboardSection -> ctrl.setEditorMode(isEditor)
            is DailyUpdatesSection -> ctrl.setEditorMode(isEditor)
            is MeterReadingSection -> ctrl.setEditorMode(isEditor)
            is RiceNeedsSection -> ctrl.setEditorMode(isEditor)
            is HistorySection -> ctrl.setEditorMode(isEditor)
            is BackupSection -> ctrl.setEditorMode(isEditor)
            is SettingsSection -> ctrl.setEditorMode(isEditor, email)
        }
    }

    private fun handleEditorAuthAction() {
        if (firebaseSync.isEditorAuthorized) {
            firebaseSync.signOutEditor()
            Toast.makeText(this, R.string.toast_signed_out, Toast.LENGTH_SHORT).show()
        } else {
            showEditorLoginDialog()
        }
    }

    private fun showEditorLoginDialog() {
        val dialogView = layoutInflater.inflate(R.layout.dialog_editor_login, null)
        val emailInput = dialogView.findViewById<EditText>(R.id.editor_login_email)
        val passInput = dialogView.findViewById<EditText>(R.id.editor_login_password)
        val errorView = dialogView.findViewById<TextView>(R.id.editor_login_error)

        val dialog = AlertDialog.Builder(this)
            .setTitle(R.string.dialog_editor_login_title)
            .setView(dialogView)
            .setNegativeButton(R.string.btn_cancel, null)
            .setNeutralButton(R.string.btn_forgot_password, null)
            .setPositiveButton(R.string.btn_sign_in, null)
            .create()

        dialog.setOnShowListener {
            val signInBtn = dialog.getButton(AlertDialog.BUTTON_POSITIVE)
            val forgotBtn = dialog.getButton(AlertDialog.BUTTON_NEUTRAL)
            forgotBtn.setOnClickListener {
                val email = emailInput.text.toString().trim()
                if (email.isEmpty()) {
                    UiHelpers.showError(errorView, getString(R.string.err_enter_email_first))
                    return@setOnClickListener
                }
                errorView.visibility = View.GONE
                forgotBtn.isEnabled = false
                signInBtn.isEnabled = false
                firebaseSync.sendPasswordReset(email) { ok, err ->
                    forgotBtn.isEnabled = true
                    signInBtn.isEnabled = true
                    if (ok) {
                        android.widget.Toast.makeText(
                            this,
                            getString(R.string.msg_password_reset_sent),
                            android.widget.Toast.LENGTH_LONG,
                        ).show()
                    } else {
                        UiHelpers.showError(errorView, err ?: "Failed to send password reset email.")
                    }
                }
            }
            signInBtn.setOnClickListener {
                val email = emailInput.text.toString().trim()
                val pass = passInput.text.toString()
                if (email.isEmpty()) {
                    UiHelpers.showError(errorView, getString(R.string.err_required, getString(R.string.field_editor_email)))
                    return@setOnClickListener
                }
                if (pass.isEmpty()) {
                    UiHelpers.showError(errorView, getString(R.string.err_required, getString(R.string.field_editor_password)))
                    return@setOnClickListener
                }
                UiHelpers.clearError(errorView)
                signInBtn.isEnabled = false

                firebaseSync.signInEditor(email, pass) { outcome ->
                    signInBtn.isEnabled = true
                    when (outcome) {
                        is SignInOutcome.Authorized -> {
                            dialog.dismiss()
                            Toast.makeText(
                                this,
                                getString(R.string.toast_editor_unlocked, outcome.email),
                                Toast.LENGTH_SHORT
                            ).show()
                        }
                        is SignInOutcome.UnauthorizedDevice -> {
                            UiHelpers.showError(errorView, getString(R.string.err_unauthorized_editor))
                        }
                        is SignInOutcome.Failed -> {
                            UiHelpers.showError(errorView, outcome.message)
                        }
                    }
                }
            }
        }
        dialog.show()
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

    private fun confirmClearAllDataStepOne() {
        AlertDialog.Builder(this)
            .setTitle(R.string.dialog_reset_1_title)
            .setMessage(R.string.dialog_reset_1_msg)
            .setNegativeButton(R.string.btn_cancel, null)
            .setPositiveButton(R.string.btn_continue) { _, _ ->
                confirmClearAllDataStepTwo()
            }
            .show()
    }

    private fun confirmClearAllDataStepTwo() {
        AlertDialog.Builder(this)
            .setTitle(R.string.dialog_reset_2_title)
            .setMessage(R.string.dialog_reset_2_msg)
            .setNegativeButton(R.string.btn_cancel, null)
            .setPositiveButton(R.string.btn_reset_confirm) { _, _ ->
                when (val res = repo.clearAllData()) {
                    is OpResult.Success -> {
                        controllers.values.forEach { it.refresh() }
                        Toast.makeText(this, R.string.toast_all_data_cleared, Toast.LENGTH_SHORT).show()
                    }
                    is OpResult.Error -> {
                        UiHelpers.showInfoDialog(
                            this,
                            getString(R.string.settings_reset_title),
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
        private val EDITOR_ONLY_SECTIONS = setOf(
            Section.PADDY,
            Section.RICE,
            Section.BROKEN,
            Section.HUSK,
            Section.MILLING
        )
    }
}
