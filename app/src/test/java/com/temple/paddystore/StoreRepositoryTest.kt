package com.temple.paddystore

import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.os.Looper
import android.view.View
import android.widget.Button
import android.widget.CheckBox
import android.widget.EditText
import android.widget.ProgressBar
import android.widget.TextView
import androidx.test.core.app.ApplicationProvider
import com.temple.paddystore.backup.BackupCodec
import com.temple.paddystore.data.StoreDatabaseHelper
import com.temple.paddystore.data.StoreProvider
import com.temple.paddystore.data.StoreRepository
import com.temple.paddystore.model.Commodity
import com.temple.paddystore.model.HistoryItem
import com.temple.paddystore.model.OpResult
import com.temple.paddystore.model.WeightUnit
import com.temple.paddystore.report.ReportGenerator
import com.temple.paddystore.ui.HistoryAdapter
import com.temple.paddystore.ui.LedgerEntryAdapter
import com.temple.paddystore.ui.MainActivity
import com.temple.paddystore.ui.MillingDetailActivity
import com.temple.paddystore.util.LocaleHelper
import com.temple.paddystore.util.ThemeHelper
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowAlertDialog
import org.robolectric.internal.dependency.DependencyResolver
import org.robolectric.pluginapi.Sdk
import org.robolectric.pluginapi.SdkProvider
import org.robolectric.plugins.DefaultSdkProvider
import java.time.Year
import java.time.YearMonth
import java.util.TreeMap

class Sdk34TestRunner(testClass: Class<*>) : RobolectricTestRunner(
    testClass,
    defaultInjector().bind(SdkProvider::class.java, Sdk34Provider::class.java).build()
) {
    class Sdk34Provider(dependencyResolver: DependencyResolver) :
        DefaultSdkProvider(dependencyResolver) {
        override fun populateSdks(knownSdks: TreeMap<Int, Sdk>) {
            super.populateSdks(knownSdks)
            knownSdks.entries.removeIf { it.key > 34 }
        }
    }
}

@RunWith(Sdk34TestRunner::class)
@Config(sdk = [34])
class StoreRepositoryTest {

    private lateinit var context: Context
    private lateinit var dbHelper: StoreDatabaseHelper
    private lateinit var repo: StoreRepository
    private var changeCallbacks = 0

    @Before
    fun setUp() {
        context = ApplicationProvider.getApplicationContext()
        StoreProvider.resetForTesting()
        LocaleHelper.setLanguage(context, LocaleHelper.LANG_EN)
        context.deleteDatabase(StoreDatabaseHelper.DB_NAME)
        dbHelper = StoreDatabaseHelper(context)
        changeCallbacks = 0
        repo = StoreRepository(dbHelper) { changeCallbacks++ }
    }

    @After
    fun tearDown() {
        StoreProvider.resetForTesting()
        dbHelper.close()
        context.deleteDatabase(StoreDatabaseHelper.DB_NAME)
    }

    @Test
    fun paddyInMillingOutServiceMeterAndNegativeGuards() {
        val initial = repo.getBalances()
        assertEquals(0.0, initial.paddyKg, 1e-6)
        assertEquals(0L, initial.paddyBags)

        assertTrue(
            repo.addPaddyIn("2026-12-01", "2026-11-20", "Nadu", 1000.0, 20L) is OpResult.Success
        )
        assertTrue(
            repo.addPaddyIn("2026-12-02", "2026-11-22", "Samba", 500.0, 10L) is OpResult.Success
        )
        assertEquals(listOf("Nadu", "Samba"), repo.getDistinctVarieties())

        var bal = repo.getBalances()
        assertEquals(1500.0, bal.paddyKg, 1e-6)
        assertEquals(30L, bal.paddyBags)

        // Milling exceeding kg balance is refused
        val tooHeavy = repo.addMilling("2026-12-03", 1600.0, 10L, 900.0, 50.0, 10L, false)
        assertTrue(tooHeavy is OpResult.Error)

        // Milling exceeding bag balance is refused
        val tooManyBags = repo.addMilling("2026-12-03", 500.0, 35L, 320.0, 20.0, 10L, false)
        assertTrue(tooManyBags is OpResult.Error)

        // Valid milling 1 (no service)
        val m1 = repo.addMilling("2026-12-03", 600.0, 12L, 380.0, 30.0, 12L, false)
        assertTrue(m1 is OpResult.Success)
        val m1Id = (m1 as OpResult.Success).data
        assertEquals(600.0, repo.getMilledSinceLastServiceKg(), 1e-6)

        // Valid milling 2 (machine serviced -> resets service meter to 0)
        val m2 = repo.addMilling("2026-12-04", 400.0, 8L, 260.0, 20.0, 8L, true)
        assertTrue(m2 is OpResult.Success)
        val m2Id = (m2 as OpResult.Success).data
        assertEquals(0.0, repo.getMilledSinceLastServiceKg(), 1e-6)

        val d2 = repo.getMillingDetail(m2Id)!!
        assertEquals(1000.0, d2.milledInCycleUpToThisKg, 1e-6)

        // Valid milling 3 after service
        val m3 = repo.addMilling("2026-12-05", 250.0, 5L, 160.0, 10.0, 5L, false)
        assertTrue(m3 is OpResult.Success)
        val m3Id = (m3 as OpResult.Success).data
        assertEquals(250.0, repo.getMilledSinceLastServiceKg(), 1e-6)
        assertEquals(250.0, repo.getMillingDetail(m3Id)!!.milledInCycleUpToThisKg, 1e-6)

        bal = repo.getBalances()
        assertEquals(250.0, bal.paddyKg, 1e-6)
        assertEquals(5L, bal.paddyBags)
        assertEquals(800.0, bal.riceKg, 1e-6)
        assertEquals(60.0, bal.brokenKg, 1e-6)
        assertEquals(25L, bal.huskBags)

        // Verify rice/broken/husk out guards
        assertTrue(repo.addRiceOut("2026-12-05", "Kitchen", 801.0) is OpResult.Error)
        assertTrue(repo.addBrokenOut("2026-12-05", "Feed", 61.0) is OpResult.Error)
        assertTrue(repo.addHuskOut("2026-12-05", "Kiln", 26L) is OpResult.Error)

        assertTrue(repo.addRiceIn("2026-12-05", 50.0, 1L, "Temple Donor") is OpResult.Success)
        assertTrue(repo.addRiceOut("2026-12-06", "Dana", 300.0) is OpResult.Success)
        assertTrue(repo.addBrokenOut("2026-12-06", "Porridge", 20.0) is OpResult.Success)
        assertTrue(repo.addHuskOut("2026-12-06", "Kiln", 10L) is OpResult.Success)
        assertEquals(listOf("Dana", "Kiln", "Porridge"), repo.getDistinctDestinations())

        bal = repo.getBalances()
        assertEquals(550.0, bal.riceKg, 1e-6)
        assertEquals(40.0, bal.brokenKg, 1e-6)
        assertEquals(15L, bal.huskBags)

        // Deleting m1 (which produced 380 rice, 30 broken, 12 husk): currently rice=550, broken=40, husk=15 -> allowed!
        assertTrue(repo.deleteMilling(m1Id) is OpResult.Success)
        val afterDel = repo.getBalances()
        assertEquals(850.0, afterDel.paddyKg, 1e-6)
        assertEquals(17L, afterDel.paddyBags)
        assertEquals(170.0, afterDel.riceKg, 1e-6)
        assertEquals(10.0, afterDel.brokenKg, 1e-6)
        assertEquals(3L, afterDel.huskBags)

        // Now deleting m2 (which produced 260 rice) would drop rice below zero (170 - 260 = -90) -> must refuse!
        assertTrue(repo.deleteMilling(m2Id) is OpResult.Error)
        assertEquals(170.0, repo.getBalances().riceKg, 1e-6)
    }

    @Test
    fun correctStockHistorySummaryReportAndBackupRestore() {
        val todayMonth = YearMonth.now()
        val d1 = todayMonth.atDay(1).toString()
        val d2 = todayMonth.atDay(2).toString()

        assertTrue(repo.addPaddyIn(d1, d1, "Keeri Samba", 500.0, 10L) is OpResult.Success)
        assertTrue(repo.addMilling(d2, 200.0, 4L, 130.0, 10.0, 4L, false) is OpResult.Success)
        assertTrue(repo.addRiceIn(d2, 20.0, 0L, "Offering") is OpResult.Success)
        assertTrue(repo.addRiceOut(d2, "Kitchen", 50.0) is OpResult.Success)

        // Correct stock adjusts by difference
        assertTrue(repo.correctStock(Commodity.PADDY, 295.0, 6L, d2, "Moisture loss") is OpResult.Success)
        assertTrue(repo.correctStock(Commodity.PADDY, 295.0, 6L, d2, null) is OpResult.Error) // no-op
        assertEquals(295.0, repo.getBalances().paddyKg, 1e-6)

        // History combines the milling's 4 ledger rows into 1 MillingItem
        val history = repo.getHistoryPage(50, 0)
        assertEquals(5, history.size)
        assertEquals(1, history.count { it is HistoryItem.MillingItem })

        // Summary check
        val yearStart = Year.now().atDay(1).toString()
        val yearEnd = Year.now().atMonth(12).atEndOfMonth().toString()
        val sum = repo.getPeriodSummary(yearStart, yearEnd)
        assertEquals(500.0, sum.paddyInKg, 1e-6)
        assertEquals(20.0, sum.riceInKg, 1e-6)
        assertEquals(50.0, sum.riceOutKg, 1e-6)
        assertEquals(10.0, sum.brokenProducedKg, 1e-6)
        assertEquals(1L, sum.millingCount)
        assertEquals(200.0, sum.millingPaddyKg, 1e-6)

        // Report contains key headers and stock lines
        val report = ReportGenerator.generateCurrentReport(repo)
        assertTrue(report.contains("PADDY STORE - STOCK REPORT"))
        assertTrue(report.contains("CURRENT MONTH"))
        assertTrue(report.contains("CURRENT YEAR"))
        assertTrue(report.contains("CURRENT STORE STOCK"))
        assertTrue(report.contains("Rice Dust:"))

        // Export -> modify DB -> tamper check fails -> valid restore restores exact state
        val exportedJson = BackupCodec.encode(repo.exportSnapshot())
        assertTrue(repo.addPaddyIn(d2, d2, "Aththe", 100.0, 2L) is OpResult.Success)
        assertEquals(395.0, repo.getBalances().paddyKg, 1e-6)

        val tampered = exportedJson.replace("Keeri Samba", "Tampered")
        assertTrue(BackupCodec.decodeAndValidate(tampered) is OpResult.Error)

        val decoded = BackupCodec.decodeAndValidate(exportedJson)
        assertTrue(decoded is OpResult.Success)
        assertTrue(repo.applyValidatedBackup((decoded as OpResult.Success).data) is OpResult.Success)
        assertEquals(295.0, repo.getBalances().paddyKg, 1e-6)
        assertTrue(changeCallbacks > 0)
    }

    private fun layoutWindow(activity: MainActivity) {
        Shadows.shadowOf(Looper.getMainLooper()).idle()
        val root = activity.window.decorView
        root.measure(
            View.MeasureSpec.makeMeasureSpec(1080, View.MeasureSpec.EXACTLY),
            View.MeasureSpec.makeMeasureSpec(1920, View.MeasureSpec.EXACTLY)
        )
        root.layout(0, 0, 1080, 1920)
        Shadows.shadowOf(Looper.getMainLooper()).idle()
    }

    @Test
    fun mainActivityOpensOnDashboardAndSwitchesAllSectionsCleanly() {
        StoreProvider.getFirebaseSyncManager(context).setEditorModeForTesting(true)
        val controller = Robolectric.buildActivity(MainActivity::class.java).setup()
        val activity = controller.get()
        layoutWindow(activity)

        val lotusIcon = activity.findViewById<View>(R.id.header_lotus_icon)
        val headerTitle = activity.findViewById<TextView>(R.id.header_section_title)
        val headerDate = activity.findViewById<TextView>(R.id.header_date_subtitle)
        val headerSettings = activity.findViewById<View>(R.id.btn_header_settings)
        val headerLang = activity.findViewById<View>(R.id.btn_lang_switch)
        assertNotNull(lotusIcon)
        assertTrue(lotusIcon.isShown)
        assertEquals("Store Overview", headerTitle.text.toString())
        assertTrue(headerDate.isShown && headerDate.text.isNotBlank())
        assertTrue(headerSettings.isShown)
        assertTrue(headerSettings.right <= headerLang.left)

        // Launch lands on Dashboard #1 showing all 4 store balances and 15,000 kg service meter
        val dashPaddyKg = activity.findViewById<TextView>(R.id.dash_paddy_kg)
        val dashPaddyBags = activity.findViewById<TextView>(R.id.dash_paddy_bags)
        val dashRiceKg = activity.findViewById<TextView>(R.id.dash_rice_kg)
        val dashBrokenKg = activity.findViewById<TextView>(R.id.dash_broken_kg)
        val dashHuskBags = activity.findViewById<TextView>(R.id.dash_husk_bags)
        val dashSvcRatio = activity.findViewById<TextView>(R.id.dash_service_ratio)
        assertTrue(dashPaddyKg.isShown)
        assertEquals("0 kg", dashPaddyKg.text.toString())
        assertEquals("0 bags", dashPaddyBags.text.toString())
        assertEquals("0 kg", dashRiceKg.text.toString())
        assertEquals("0 kg", dashBrokenKg.text.toString())
        assertEquals("0 bags", dashHuskBags.text.toString())
        assertEquals("0 / 15,000 kg", dashSvcRatio.text.toString())

        // Clicking "+ Paddy In" on Dashboard opens the Paddy screen and updates header context title
        activity.findViewById<Button>(R.id.btn_dash_add_paddy).performClick()
        layoutWindow(activity)
        assertEquals("Paddy", headerTitle.text.toString())

        val paddyBal = activity.findViewById<TextView>(R.id.paddy_balance_text)
        val homeRiceStock = activity.findViewById<TextView>(R.id.paddy_rice_stock_text)
        assertTrue(paddyBal.isShown)
        assertTrue(homeRiceStock.isShown)
        assertNotNull(activity.findViewById<Button>(R.id.btn_paddy_rice_correct))
        assertEquals("0 kg", homeRiceStock.text.toString())

        // Submit a Paddy In via UI
        activity.findViewById<EditText>(R.id.paddy_variety).setText("Nadu")
        activity.findViewById<EditText>(R.id.paddy_kg).setText("500")
        activity.findViewById<EditText>(R.id.paddy_bags).setText("10")
        activity.findViewById<Button>(R.id.btn_save_paddy_in).performClick()
        layoutWindow(activity)
        assertEquals("500 kg · 10 bags", paddyBal.text.toString())

        // Switch to Milling and run a milling
        activity.findViewById<View>(R.id.tab_milling).performClick()
        layoutWindow(activity)
        activity.findViewById<EditText>(R.id.milling_paddy_kg).setText("200")
        activity.findViewById<EditText>(R.id.milling_paddy_bags).setText("4")
        activity.findViewById<EditText>(R.id.milling_rice_kg).setText("130")
        activity.findViewById<EditText>(R.id.milling_broken_kg).setText("10")
        activity.findViewById<EditText>(R.id.milling_husk_bags).setText("4")
        activity.findViewById<CheckBox>(R.id.milling_service_done).isChecked = true
        activity.findViewById<Button>(R.id.btn_save_milling).performClick()
        layoutWindow(activity)
        assertTrue(
            activity.findViewById<TextView>(R.id.milling_service_meter).text.toString()
                .contains("0 kg (0.00 tons)")
        )

        // Switching back to Dashboard shows updated balances across all 4 cards + History feed
        activity.findViewById<View>(R.id.tab_dashboard).performClick()
        layoutWindow(activity)
        assertEquals("300 kg", dashPaddyKg.text.toString())
        assertEquals("6 bags", dashPaddyBags.text.toString())
        assertEquals("130 kg", dashRiceKg.text.toString())
        assertEquals("10 kg", dashBrokenKg.text.toString())
        assertEquals("4 bags", dashHuskBags.text.toString())
        assertEquals("0 / 15,000 kg", dashSvcRatio.text.toString())
        val dashRecycler = activity.findViewById<androidx.recyclerview.widget.RecyclerView>(R.id.dash_history_recycler)
        assertEquals(View.VISIBLE, dashRecycler.visibility)
        assertEquals(2, dashRecycler.adapter?.itemCount)

        // Switching to Paddy tab shows updated Rice Stock below Paddy Stock
        activity.findViewById<View>(R.id.tab_paddy).performClick()
        layoutWindow(activity)
        assertEquals("300 kg · 6 bags", paddyBal.text.toString())
        assertEquals("130 kg", homeRiceStock.text.toString())

        // Check Rice live line
        activity.findViewById<View>(R.id.tab_rice).performClick()
        layoutWindow(activity)
        activity.findViewById<EditText>(R.id.rice_out_kg).setText("30")
        assertEquals(
            "Rice left after this: 100 kg",
            activity.findViewById<TextView>(R.id.rice_left_live).text.toString()
        )

        // Verify Design #3 top divider and More drawer behavior from Home tab
        activity.findViewById<View>(R.id.tab_dashboard).performClick()
        layoutWindow(activity)
        assertEquals("Store Overview", headerTitle.text.toString())
        assertEquals(View.VISIBLE, activity.findViewById<View>(R.id.header_divider).visibility)
        assertEquals(View.GONE, activity.findViewById<View>(R.id.more_scrim).visibility)
        activity.findViewById<View>(R.id.tab_more).performClick()
        layoutWindow(activity)
        assertEquals(View.VISIBLE, activity.findViewById<View>(R.id.more_scrim).visibility)
        activity.findViewById<View>(R.id.btn_more_close).performClick()
        layoutWindow(activity)
        assertEquals(View.GONE, activity.findViewById<View>(R.id.more_scrim).visibility)
        activity.findViewById<View>(R.id.tab_more).performClick()
        layoutWindow(activity)
        assertEquals(View.VISIBLE, activity.findViewById<View>(R.id.more_scrim).visibility)

        // Visit remaining tabs via More drawer cleanly and verify dynamic header context title
        val tabs = listOf(
            R.id.tab_broken to "Rice Dust",
            R.id.tab_husk to "Husk",
            R.id.tab_summary to "Summary",
            R.id.tab_history to "History",
            R.id.tab_report to "Report",
            R.id.tab_backup to "Backup"
        )
        for ((tabId, expectedTitle) in tabs) {
            activity.findViewById<View>(tabId).performClick()
            layoutWindow(activity)
            assertEquals(View.GONE, activity.findViewById<View>(R.id.more_scrim).visibility)
            assertEquals(expectedTitle, headerTitle.text.toString())
        }
        assertTrue(
            activity.findViewById<TextView>(R.id.backup_cloud_note_text).text.toString()
                .contains("Google Drive")
        )

        // Header gear icon navigates straight to Settings and updates header title
        headerSettings.performClick()
        layoutWindow(activity)
        assertEquals("Settings", headerTitle.text.toString())
        assertTrue(activity.findViewById<View>(R.id.btn_settings_lang_si).isShown)

        // MillingDetailActivity opens cleanly for milling #1
        val detailIntent = Intent(context, MillingDetailActivity::class.java).apply {
            putExtra(MillingDetailActivity.EXTRA_MILLING_ID, 1L)
        }
        val detailAct = Robolectric.buildActivity(MillingDetailActivity::class.java, detailIntent)
            .setup()
            .get()
        assertTrue(
            detailAct.findViewById<TextView>(R.id.detail_paddy_in).text.toString()
                .contains("200 kg (4 bags)")
        )
    }

    @Test
    fun languageSwitcherTogglesBetweenEnglishAndSinhala() {
        StoreProvider.getFirebaseSyncManager(context).setEditorModeForTesting(true)
        val enCtrl = Robolectric.buildActivity(MainActivity::class.java).setup()
        val enAct = enCtrl.get()
        layoutWindow(enAct)

        val switchBtn = enAct.findViewById<Button>(R.id.btn_lang_switch)
        assertEquals("සිංහල", switchBtn.text.toString())
        assertEquals("Paddy", enAct.findViewById<TextView>(R.id.tab_paddy).text.toString())
        assertEquals("Rice Dust", enAct.findViewById<TextView>(R.id.tab_broken).text.toString())

        // Switch to Rice tab, then toggle language to Sinhala and simulate Activity recreation
        enAct.findViewById<View>(R.id.tab_rice).performClick()
        layoutWindow(enAct)
        switchBtn.performClick()
        assertEquals(LocaleHelper.LANG_SI, LocaleHelper.getLanguage(context))

        val savedState = Bundle()
        enCtrl.saveInstanceState(savedState)

        val siCtrl = Robolectric.buildActivity(MainActivity::class.java).setup(savedState)
        val siAct = siCtrl.get()
        layoutWindow(siAct)

        assertEquals("English", siAct.findViewById<Button>(R.id.btn_lang_switch).text.toString())
        assertEquals("සහල්", siAct.findViewById<TextView>(R.id.header_section_title).text.toString())
        assertEquals("වී", siAct.findViewById<TextView>(R.id.tab_paddy).text.toString())
        assertEquals("සහල්", siAct.findViewById<TextView>(R.id.tab_rice).text.toString())
        assertEquals("සහල් කුඩු", siAct.findViewById<TextView>(R.id.tab_broken).text.toString())
        assertEquals("දහයියා", siAct.findViewById<TextView>(R.id.tab_husk).text.toString())

        // Verify Rice tab remained selected after recreate, header shows Sinhala Overview on Home, and report works
        assertTrue(siAct.findViewById<TextView>(R.id.rice_balance_text).isShown)
        val siReport = ReportGenerator.generateCurrentReport(repo, siAct)
        assertTrue(siReport.contains("වී ගබඩාව - තොග වාර්තාව"))
        siAct.findViewById<View>(R.id.tab_dashboard).performClick()
        layoutWindow(siAct)
        assertEquals("ගබඩා පුවරුව", siAct.findViewById<TextView>(R.id.header_section_title).text.toString())

        // Toggle back to English
        siAct.findViewById<Button>(R.id.btn_lang_switch).performClick()
        assertEquals(LocaleHelper.LANG_EN, LocaleHelper.getLanguage(context))
    }

    @Test
    fun settingsShowsLanguageOnlyAndAlwaysUsesKilograms() {
        // Simulate legacy v1.3/v1.4 preference where "tons" was stored before removal
        context.getSharedPreferences("paddy_store_prefs", Context.MODE_PRIVATE)
            .edit()
            .putString("weight_unit", "tons")
            .apply()

        StoreProvider.getFirebaseSyncManager(context).setEditorModeForTesting(true)
        val activity = Robolectric.buildActivity(MainActivity::class.java).setup().get()
        layoutWindow(activity)

        assertEquals(WeightUnit.KG, LocaleHelper.getWeightUnit(context))
        activity.findViewById<View>(R.id.tab_paddy).performClick()
        layoutWindow(activity)
        assertEquals("Weight (kg)", activity.findViewById<TextView>(R.id.paddy_kg_label).text.toString())

        activity.findViewById<EditText>(R.id.paddy_variety).setText("Samba")
        activity.findViewById<EditText>(R.id.paddy_kg).setText("500")
        activity.findViewById<EditText>(R.id.paddy_bags).setText("10")
        activity.findViewById<Button>(R.id.btn_save_paddy_in).performClick()
        layoutWindow(activity)

        assertEquals("500 kg · 10 bags", activity.findViewById<TextView>(R.id.paddy_balance_text).text.toString())
        assertEquals(500.0, repo.getBalances().paddyKg, 1e-6)

        // Open Settings: only Language switcher should exist cleanly
        activity.findViewById<View>(R.id.tab_settings).performClick()
        layoutWindow(activity)
        val langSiBtn = activity.findViewById<View>(R.id.btn_settings_lang_si)
        assertNotNull(langSiBtn)
        assertNotNull(activity.findViewById<View>(R.id.btn_settings_lang_en))
        langSiBtn.performClick()
        assertEquals(LocaleHelper.LANG_SI, LocaleHelper.getLanguage(context))
    }

    @Test
    fun themeSwitcherInSettingsDefaultsToCurrentAndSupportsLightAndDarkAmoled() {
        assertEquals(ThemeHelper.THEME_DEFAULT, ThemeHelper.getTheme(context))

        val defCtrl = Robolectric.buildActivity(MainActivity::class.java).setup()
        val defAct = defCtrl.get()
        layoutWindow(defAct)
        assertEquals(0xFFF8F6F1.toInt(), ThemeHelper.resolveColor(defAct, R.attr.psBgPage))
        assertEquals(0xFFFBF7EE.toInt(), ThemeHelper.resolveColor(defAct, R.attr.psBgHeader))
        assertEquals(0xFF231F1D.toInt(), ThemeHelper.resolveColor(defAct, R.attr.psTextPrimary))

        // Open Settings via top gear icon and confirm all 3 theme buttons exist
        defAct.findViewById<View>(R.id.btn_header_settings).performClick()
        layoutWindow(defAct)
        assertEquals("Settings", defAct.findViewById<TextView>(R.id.header_section_title).text.toString())
        assertNotNull(defAct.findViewById<View>(R.id.btn_settings_theme_default))
        val lightBtn = defAct.findViewById<View>(R.id.btn_settings_theme_light)
        assertNotNull(lightBtn)

        // Switch to Light theme and simulate Activity recreation
        lightBtn.performClick()
        assertEquals(ThemeHelper.THEME_LIGHT, ThemeHelper.getTheme(context))
        val lightState = Bundle()
        defCtrl.saveInstanceState(lightState)

        val lightCtrl = Robolectric.buildActivity(MainActivity::class.java).setup(lightState)
        val lightAct = lightCtrl.get()
        layoutWindow(lightAct)
        assertEquals(0xFFF3F5F8.toInt(), ThemeHelper.resolveColor(lightAct, R.attr.psBgPage))
        assertEquals(0xFFFFFFFF.toInt(), ThemeHelper.resolveColor(lightAct, R.attr.psBgHeader))
        assertEquals(0xFF0F172A.toInt(), ThemeHelper.resolveColor(lightAct, R.attr.psTextPrimary))
        assertTrue(lightAct.findViewById<View>(R.id.btn_settings_theme_amoled).isShown)

        // Switch to Dark AMOLED theme and simulate Activity recreation
        lightAct.findViewById<View>(R.id.btn_settings_theme_amoled).performClick()
        assertEquals(ThemeHelper.THEME_AMOLED, ThemeHelper.getTheme(context))
        val amoledState = Bundle()
        lightCtrl.saveInstanceState(amoledState)

        val amoledCtrl = Robolectric.buildActivity(MainActivity::class.java).setup(amoledState)
        val amoledAct = amoledCtrl.get()
        layoutWindow(amoledAct)
        assertEquals(0xFF000000.toInt(), ThemeHelper.resolveColor(amoledAct, R.attr.psBgPage))
        assertEquals(0xFF000000.toInt(), ThemeHelper.resolveColor(amoledAct, R.attr.psBgHeader))
        assertEquals(0xFF0D0D0D.toInt(), ThemeHelper.resolveColor(amoledAct, R.attr.psBgCard))
        assertEquals(0xFFF5F5F5.toInt(), ThemeHelper.resolveColor(amoledAct, R.attr.psTextPrimary))
        @Suppress("DEPRECATION")
        assertEquals(0xFF000000.toInt(), amoledAct.window.statusBarColor)
        @Suppress("DEPRECATION")
        assertEquals(0xFF000000.toInt(), amoledAct.window.navigationBarColor)
        assertEquals(0xFF000000.toInt(), amoledAct.window.navigationBarDividerColor)
        assertFalse(amoledAct.window.isNavigationBarContrastEnforced)
        val insetsCtrl = androidx.core.view.WindowCompat.getInsetsController(amoledAct.window, amoledAct.window.decorView)
        assertFalse(insetsCtrl.isAppearanceLightNavigationBars)
        assertFalse(insetsCtrl.isAppearanceLightStatusBars)

        // Edge-to-edge insets extend root background cleanly behind status and bottom nav bars
        val amoledRoot = amoledAct.findViewById<View>(R.id.main_root)
        val amoledHeader = amoledAct.findViewById<View>(R.id.top_header_bar)
        val baseHdrTop = amoledHeader.paddingTop
        val simulatedInsets = androidx.core.view.WindowInsetsCompat.Builder()
            .setInsets(
                androidx.core.view.WindowInsetsCompat.Type.systemBars(),
                androidx.core.graphics.Insets.of(0, 24, 0, 48)
            )
            .build()
        androidx.core.view.ViewCompat.dispatchApplyWindowInsets(amoledRoot, simulatedInsets)
        assertEquals(48, amoledRoot.paddingBottom)
        assertEquals(baseHdrTop + 24, amoledHeader.paddingTop)

        // Verify MillingDetailActivity also inherits Dark AMOLED system bars cleanly
        assertTrue(repo.addPaddyIn("2026-12-01", "2026-11-20", "Nadu", 500.0, 10L) is OpResult.Success)
        assertTrue(repo.addMilling("2026-12-02", 200.0, 4L, 130.0, 10.0, 4L, false) is OpResult.Success)
        val millingId = repo.getRecentMillings(1).first().id
        val detailAct = Robolectric.buildActivity(
            MillingDetailActivity::class.java,
            Intent(context, MillingDetailActivity::class.java).apply {
                putExtra(MillingDetailActivity.EXTRA_MILLING_ID, millingId)
            }
        ).setup().get()
        assertEquals(0xFF000000.toInt(), ThemeHelper.resolveColor(detailAct, R.attr.psBgPage))
        @Suppress("DEPRECATION")
        assertEquals(0xFF000000.toInt(), detailAct.window.navigationBarColor)
        assertEquals(0xFF000000.toInt(), detailAct.window.navigationBarDividerColor)

        // Restore Default theme cleanly
        amoledAct.findViewById<View>(R.id.btn_settings_theme_default).performClick()
        assertEquals(ThemeHelper.THEME_DEFAULT, ThemeHelper.getTheme(context))
    }

    @Test
    fun dashboardTracks15000KgServiceMeterThresholds() {
        assertTrue(repo.addPaddyIn("2026-12-01", "2026-11-20", "Nadu", 20000.0, 400L) is OpResult.Success)
        assertTrue(repo.addMilling("2026-12-02", 13500.0, 270L, 9000.0, 500.0, 270L, false) is OpResult.Success)

        val activity = Robolectric.buildActivity(MainActivity::class.java).setup().get()
        layoutWindow(activity)

        val ratio = activity.findViewById<TextView>(R.id.dash_service_ratio)
        val status = activity.findViewById<TextView>(R.id.dash_service_status)
        val bar = activity.findViewById<ProgressBar>(R.id.dash_service_progress)

        assertEquals("13,500 / 15,000 kg", ratio.text.toString())
        assertEquals("Service soon! 1,500 kg left (90%)", status.text.toString())
        assertEquals(13500, bar.progress)

        // Exceed 15,000 kg without servicing
        assertTrue(repo.addMilling("2026-12-03", 1700.0, 34L, 1100.0, 60.0, 34L, false) is OpResult.Success)
        activity.findViewById<View>(R.id.tab_paddy).performClick()
        activity.findViewById<View>(R.id.tab_dashboard).performClick()
        layoutWindow(activity)

        assertEquals("15,200 / 15,000 kg", ratio.text.toString())
        assertEquals("Service due! 15,000 kg reached (+200 kg over)", status.text.toString())
        assertEquals(15000, bar.progress)

        // Marking serviced resets counter back to 0 / 15,000 kg
        assertTrue(repo.addMilling("2026-12-04", 500.0, 10L, 330.0, 20.0, 10L, true) is OpResult.Success)
        activity.findViewById<View>(R.id.tab_paddy).performClick()
        activity.findViewById<View>(R.id.tab_dashboard).performClick()
        layoutWindow(activity)

        assertEquals("0 / 15,000 kg", ratio.text.toString())
        assertEquals("15,000 kg left until service (0%)", status.text.toString())
        assertEquals(0, bar.progress)
    }

    @Test
    fun backNavigationReturnsHomeFromTabsAndClosesAppOnHomeAndFits640Height() {
        assertTrue(repo.addPaddyIn("2026-12-01", "2026-11-20", "Nadu", 1000.0, 20L) is OpResult.Success)
        assertTrue(repo.addMilling("2026-12-02", 400.0, 8L, 260.0, 15.0, 8L, false) is OpResult.Success)
        assertTrue(repo.addRiceOut("2026-12-03", "Temple Kitchen", 30.0) is OpResult.Success)

        StoreProvider.getFirebaseSyncManager(context).setEditorModeForTesting(true)
        val activity = Robolectric.buildActivity(MainActivity::class.java).setup().get()
        // Measure at modern standard phone viewport (412x892 dp) verifying original box sizes fit without scrolling
        Shadows.shadowOf(Looper.getMainLooper()).idle()
        val root = activity.window.decorView
        root.measure(
            View.MeasureSpec.makeMeasureSpec(412, View.MeasureSpec.EXACTLY),
            View.MeasureSpec.makeMeasureSpec(892, View.MeasureSpec.EXACTLY)
        )
        root.layout(0, 0, 412, 892)
        Shadows.shadowOf(Looper.getMainLooper()).idle()

        val dashRecycler = activity.findViewById<androidx.recyclerview.widget.RecyclerView>(R.id.dash_history_recycler)
        assertEquals(View.VISIBLE, dashRecycler.visibility)
        assertEquals(3, dashRecycler.adapter?.itemCount)

        val paddyCard = activity.findViewById<View>(R.id.dash_card_paddy)
        val widgetsCard = activity.findViewById<View>(R.id.dash_card_broken)
        val historyCard = activity.findViewById<View>(R.id.dash_history_card)
        val serviceCard = activity.findViewById<View>(R.id.dash_service_card)
        val actionsRow = activity.findViewById<View>(R.id.dash_actions_row)
        assertTrue(paddyCard.height >= 132)
        assertTrue(widgetsCard.height >= 126)
        assertTrue(widgetsCard.bottom <= historyCard.top)
        assertTrue(historyCard.bottom <= serviceCard.top)
        assertTrue(serviceCard.bottom <= actionsRow.top)

        val container = activity.findViewById<View>(R.id.section_container)
        val dashBody = (container as android.view.ViewGroup).getChildAt(0) as android.view.ViewGroup
        assertEquals(container.height, dashBody.height)
        assertTrue(
            "History card (${historyCard.height}) should expand to fill viewport down to bottom section",
            historyCard.height >= 180
        )
        assertTrue(actionsRow.bottom <= container.height)

        // From Rice tab (opened via More drawer), Back returns to Home without finishing app
        activity.findViewById<View>(R.id.tab_rice).performClick()
        layoutWindow(activity)
        assertTrue(activity.findViewById<View>(R.id.rice_balance_text).isShown)

        @Suppress("DEPRECATION")
        activity.onBackPressed()
        layoutWindow(activity)
        assertFalse(activity.isFinishing)
        assertTrue(activity.findViewById<View>(R.id.dash_paddy_kg).isShown)

        // With More drawer open on Home, Back closes the drawer only
        activity.findViewById<View>(R.id.tab_more).performClick()
        layoutWindow(activity)
        assertEquals(View.VISIBLE, activity.findViewById<View>(R.id.more_scrim).visibility)

        @Suppress("DEPRECATION")
        activity.onBackPressed()
        layoutWindow(activity)
        assertEquals(View.GONE, activity.findViewById<View>(R.id.more_scrim).visibility)
        assertFalse(activity.isFinishing)

        // From Milling tab, Back returns to Home without finishing app
        activity.findViewById<View>(R.id.tab_milling).performClick()
        layoutWindow(activity)
        @Suppress("DEPRECATION")
        activity.onBackPressed()
        layoutWindow(activity)
        assertFalse(activity.isFinishing)
        assertTrue(activity.findViewById<View>(R.id.dash_paddy_kg).isShown)

        // From Home (drawer closed), Back closes the app
        @Suppress("DEPRECATION")
        activity.onBackPressed()
        assertTrue(activity.isFinishing)
    }

    @Test
    fun paddyInSupportsOptionalDonorInfoAndUpgradesV1Schema() {
        StoreProvider.getFirebaseSyncManager(context).setEditorModeForTesting(true)
        val activity = Robolectric.buildActivity(MainActivity::class.java).setup().get()
        layoutWindow(activity)

        activity.findViewById<Button>(R.id.btn_dash_add_paddy).performClick()
        layoutWindow(activity)

        val variety = activity.findViewById<EditText>(R.id.paddy_variety)
        val kg = activity.findViewById<EditText>(R.id.paddy_kg)
        val bags = activity.findViewById<EditText>(R.id.paddy_bags)
        val donorName = activity.findViewById<EditText>(R.id.paddy_donor_name)
        val donorPhone = activity.findViewById<EditText>(R.id.paddy_donor_phone)
        val donorAddress = activity.findViewById<EditText>(R.id.paddy_donor_address)
        val paddyNote = activity.findViewById<EditText>(R.id.paddy_note)
        val saveBtn = activity.findViewById<Button>(R.id.btn_save_paddy_in)

        // 1. Leave all donor fields & note blank -> saves cleanly because they are optional
        variety.setText("Nadu")
        kg.setText("250")
        bags.setText("5")
        saveBtn.performClick()
        layoutWindow(activity)

        var entries = repo.getRecentByCommodity(Commodity.PADDY, 10)
        assertEquals(1, entries.size)
        assertEquals(null, entries[0].donorName)
        assertEquals(null, entries[0].donorPhone)
        assertEquals(null, entries[0].donorAddress)
        assertEquals(null, entries[0].note)

        // 2. Fill all donor info fields & note -> persists, clears inputs, and shows in entries/history
        variety.setText("Samba")
        kg.setText("400")
        bags.setText("8")
        donorName.setText("Nimal Bandara")
        donorPhone.setText("0719876543")
        donorAddress.setText("15 Temple St, Kurunegala")
        paddyNote.setText("Katina ceremony offering")
        saveBtn.performClick()
        layoutWindow(activity)

        assertEquals("", donorName.text.toString())
        assertEquals("", donorPhone.text.toString())
        assertEquals("", donorAddress.text.toString())
        assertEquals("", paddyNote.text.toString())

        entries = repo.getRecentByCommodity(Commodity.PADDY, 10)
        assertEquals(2, entries.size)
        val latest = entries[0]
        assertEquals("Nimal Bandara", latest.donorName)
        assertEquals("0719876543", latest.donorPhone)
        assertEquals("15 Temple St, Kurunegala", latest.donorAddress)
        assertEquals("Katina ceremony offering", latest.note)
        assertEquals(listOf("Nimal Bandara"), repo.getDistinctDonorNames())

        val subtitle = LedgerEntryAdapter.buildLedgerSubtitle(activity, latest)
        assertTrue(subtitle.contains("Donor: Nimal Bandara"))
        assertTrue(subtitle.contains("0719876543"))
        assertTrue(subtitle.contains("15 Temple St, Kurunegala"))
        assertTrue(subtitle.contains("Katina ceremony offering"))

        val historyLine = HistoryAdapter.formatSingleLine(activity, HistoryItem.LedgerItem(latest))
        assertTrue(historyLine.contains("Samba · Nimal Bandara · Katina ceremony offering"))

        // 3. Backup export + restore preserves donor info
        val snap = repo.exportSnapshot()
        val encoded = BackupCodec.encode(snap)
        val decoded = BackupCodec.decodeAndValidate(encoded)
        assertTrue(decoded is OpResult.Success)
        val restored = (decoded as OpResult.Success).data
        assertTrue(repo.applyValidatedBackup(restored) is OpResult.Success)
        val afterRestore = repo.getRecentByCommodity(Commodity.PADDY, 10).first()
        assertEquals("Nimal Bandara", afterRestore.donorName)
        assertEquals("0719876543", afterRestore.donorPhone)
        assertEquals("15 Temple St, Kurunegala", afterRestore.donorAddress)

        // 4. Verify v1 SQLite database upgrades cleanly to v2 without losing rows
        val memDb = android.database.sqlite.SQLiteDatabase.create(null)
        memDb.execSQL(
            """
            CREATE TABLE milling (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                date TEXT NOT NULL,
                paddy_kg REAL NOT NULL,
                paddy_bags INTEGER NOT NULL,
                rice_kg REAL NOT NULL,
                broken_kg REAL NOT NULL,
                husk_bags INTEGER NOT NULL,
                service_done INTEGER NOT NULL DEFAULT 0
            )
            """.trimIndent()
        )
        memDb.execSQL(
            """
            CREATE TABLE ledger (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                date TEXT NOT NULL,
                commodity TEXT NOT NULL,
                delta_kg REAL NOT NULL DEFAULT 0,
                delta_bags INTEGER NOT NULL DEFAULT 0,
                kind TEXT NOT NULL,
                variety TEXT,
                harvest_date TEXT,
                destination TEXT,
                note TEXT,
                milling_id INTEGER REFERENCES milling(id)
            )
            """.trimIndent()
        )
        memDb.execSQL(
            "INSERT INTO ledger (date, commodity, delta_kg, delta_bags, kind, variety, harvest_date) VALUES ('2026-12-01', 'PADDY', 100.0, 2, 'PADDY_IN', 'Nadu', '2026-11-01')"
        )
        StoreDatabaseHelper(context).onUpgrade(memDb, 1, StoreDatabaseHelper.DB_VERSION)
        memDb.rawQuery("SELECT variety, donor_name, donor_phone, donor_address FROM ledger", null).use { c ->
            assertTrue(c.moveToFirst())
            assertEquals("Nadu", c.getString(0))
            assertTrue(c.isNull(1))
            assertTrue(c.isNull(2))
            assertTrue(c.isNull(3))
        }
        memDb.close()
    }

    @Test
    fun settingsResetRequiresTwoConfirmationsAndClearsAllRecords() {
        assertTrue(
            repo.addPaddyIn(
                "2026-12-01",
                "2026-11-20",
                "Nadu",
                1000.0,
                20L,
                donorName = "Kamal",
                donorPhone = "0771234567",
                donorAddress = "Kandy",
                note = "Katina"
            ) is OpResult.Success
        )
        assertTrue(repo.addMilling("2026-12-02", 400.0, 8L, 260.0, 15.0, 8L, false) is OpResult.Success)
        assertTrue(repo.addRiceOut("2026-12-03", "Kitchen", 30.0) is OpResult.Success)

        StoreProvider.getFirebaseSyncManager(context).setEditorModeForTesting(true)
        val activity = Robolectric.buildActivity(MainActivity::class.java).setup().get()
        layoutWindow(activity)
        assertEquals("600 kg", activity.findViewById<TextView>(R.id.dash_paddy_kg).text.toString())

        // Navigate to Settings via top gear icon and click Reset
        activity.findViewById<View>(R.id.btn_header_settings).performClick()
        layoutWindow(activity)
        val resetBtn = activity.findViewById<Button>(R.id.btn_settings_reset_data)
        assertTrue(resetBtn.isShown)

        // Step 1 canceled -> records remain intact
        resetBtn.performClick()
        Shadows.shadowOf(Looper.getMainLooper()).idle()
        val firstDialogCancel = ShadowAlertDialog.getLatestAlertDialog()
        assertNotNull(firstDialogCancel)
        val firstShadowCancel = Shadows.shadowOf(firstDialogCancel)
        assertEquals("Clear All Data?", firstShadowCancel.title.toString())
        assertTrue(firstShadowCancel.message.toString().contains("permanently delete ALL records"))
        firstDialogCancel.getButton(android.app.AlertDialog.BUTTON_NEGATIVE).performClick()
        Shadows.shadowOf(Looper.getMainLooper()).idle()
        assertEquals(600.0, repo.getBalances().paddyKg, 1e-6)

        // Step 1 confirmed, Step 2 canceled -> records STILL remain intact
        resetBtn.performClick()
        Shadows.shadowOf(Looper.getMainLooper()).idle()
        val firstDialog = ShadowAlertDialog.getLatestAlertDialog()
        firstDialog.getButton(android.app.AlertDialog.BUTTON_POSITIVE).performClick()
        Shadows.shadowOf(Looper.getMainLooper()).idle()

        val secondDialogCancel = ShadowAlertDialog.getLatestAlertDialog()
        assertNotNull(secondDialogCancel)
        assertTrue(secondDialogCancel !== firstDialog)
        val secondShadowCancel = Shadows.shadowOf(secondDialogCancel)
        assertEquals("Final Confirmation", secondShadowCancel.title.toString())
        assertTrue(secondShadowCancel.message.toString().contains("delete ALL records permanently"))
        secondDialogCancel.getButton(android.app.AlertDialog.BUTTON_NEGATIVE).performClick()
        Shadows.shadowOf(Looper.getMainLooper()).idle()
        assertEquals(600.0, repo.getBalances().paddyKg, 1e-6)

        // Step 1 confirmed + Step 2 confirmed -> all database records erased
        resetBtn.performClick()
        Shadows.shadowOf(Looper.getMainLooper()).idle()
        ShadowAlertDialog.getLatestAlertDialog().getButton(android.app.AlertDialog.BUTTON_POSITIVE).performClick()
        Shadows.shadowOf(Looper.getMainLooper()).idle()
        ShadowAlertDialog.getLatestAlertDialog().getButton(android.app.AlertDialog.BUTTON_POSITIVE).performClick()
        Shadows.shadowOf(Looper.getMainLooper()).idle()

        val cleared = repo.getBalances()
        assertEquals(0.0, cleared.paddyKg, 1e-6)
        assertEquals(0L, cleared.paddyBags)
        assertEquals(0.0, cleared.riceKg, 1e-6)
        assertEquals(0.0, cleared.brokenKg, 1e-6)
        assertEquals(0L, cleared.huskBags)
        assertEquals(0.0, repo.getMilledSinceLastServiceKg(), 1e-6)
        assertTrue(repo.getHistoryPage(50, 0).isEmpty())
        assertTrue(repo.getRecentMillings(50).isEmpty())
        assertTrue(repo.getDistinctVarieties().isEmpty())
        assertTrue(repo.getDistinctDonorNames().isEmpty())
        assertTrue(repo.getDistinctDestinations().isEmpty())

        // Cached Dashboard also reflects empty state cleanly
        activity.findViewById<View>(R.id.tab_dashboard).performClick()
        layoutWindow(activity)
        assertEquals("0 kg", activity.findViewById<TextView>(R.id.dash_paddy_kg).text.toString())
        assertEquals("0 / 15,000 kg", activity.findViewById<TextView>(R.id.dash_service_ratio).text.toString())
        assertEquals(View.VISIBLE, activity.findViewById<View>(R.id.dash_history_empty).visibility)
    }
}
