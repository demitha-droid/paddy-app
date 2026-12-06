package com.temple.paddystore

import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.os.Looper
import android.view.View
import android.widget.Button
import android.widget.CheckBox
import android.widget.EditText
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
import com.temple.paddystore.ui.MainActivity
import com.temple.paddystore.ui.MillingDetailActivity
import com.temple.paddystore.util.LocaleHelper
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows
import org.robolectric.annotation.Config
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
        LocaleHelper.setWeightUnit(context, WeightUnit.KG)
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
    fun mainActivityOpensOnPaddyAndSwitchesAllSectionsCleanly() {
        val controller = Robolectric.buildActivity(MainActivity::class.java).setup()
        val activity = controller.get()
        layoutWindow(activity)

        val paddyBal = activity.findViewById<TextView>(R.id.paddy_balance_text)
        val homeRiceStock = activity.findViewById<TextView>(R.id.paddy_rice_stock_text)
        val headerLogo = activity.findViewById<View>(R.id.header_app_logo)
        assertNotNull(headerLogo)
        assertTrue(headerLogo.isShown)
        assertNotNull(paddyBal)
        assertNotNull(homeRiceStock)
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

        // Switching back to home Paddy tab shows updated Rice Stock below Paddy Stock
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

        // Verify Shadvarna 6-band ribbon and More drawer behavior
        assertEquals(View.VISIBLE, activity.findViewById<View>(R.id.shadvarna_ribbon).visibility)
        assertEquals(View.GONE, activity.findViewById<View>(R.id.more_scrim).visibility)
        assertEquals(View.GONE, activity.findViewById<View>(R.id.active_section_banner).visibility)
        activity.findViewById<View>(R.id.tab_more).performClick()
        layoutWindow(activity)
        assertEquals(View.VISIBLE, activity.findViewById<View>(R.id.more_scrim).visibility)
        activity.findViewById<View>(R.id.btn_more_close).performClick()
        layoutWindow(activity)
        assertEquals(View.GONE, activity.findViewById<View>(R.id.more_scrim).visibility)
        activity.findViewById<View>(R.id.tab_more).performClick()
        layoutWindow(activity)
        assertEquals(View.VISIBLE, activity.findViewById<View>(R.id.more_scrim).visibility)

        // Visit remaining tabs via More drawer cleanly
        val tabs = listOf(
            R.id.tab_broken,
            R.id.tab_husk,
            R.id.tab_summary,
            R.id.tab_history,
            R.id.tab_report,
            R.id.tab_backup
        )
        for (tabId in tabs) {
            activity.findViewById<View>(tabId).performClick()
            layoutWindow(activity)
            assertEquals(View.GONE, activity.findViewById<View>(R.id.more_scrim).visibility)
            assertEquals(View.VISIBLE, activity.findViewById<View>(R.id.active_section_banner).visibility)
        }
        assertTrue(
            activity.findViewById<TextView>(R.id.backup_cloud_note_text).text.toString()
                .contains("Google Drive")
        )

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
        assertEquals("වී ගබඩාව", siAct.findViewById<TextView>(R.id.header_app_title).text.toString())
        assertEquals("වී", siAct.findViewById<TextView>(R.id.tab_paddy).text.toString())
        assertEquals("සහල්", siAct.findViewById<TextView>(R.id.tab_rice).text.toString())
        assertEquals("සහල් කුඩු", siAct.findViewById<TextView>(R.id.tab_broken).text.toString())
        assertEquals("දහයියා", siAct.findViewById<TextView>(R.id.tab_husk).text.toString())

        // Verify Rice tab remained selected after recreate and Sinhala report generates cleanly
        assertTrue(siAct.findViewById<TextView>(R.id.rice_balance_text).isShown)
        val siReport = ReportGenerator.generateCurrentReport(repo, siAct)
        assertTrue(siReport.contains("වී ගබඩාව - තොග වාර්තාව"))

        // Toggle back to English
        siAct.findViewById<Button>(R.id.btn_lang_switch).performClick()
        assertEquals(LocaleHelper.LANG_EN, LocaleHelper.getLanguage(context))
    }

    @Test
    fun weightUnitSettingsSwitchesBetweenKgAndTonsAcrossApp() {
        val activity = Robolectric.buildActivity(MainActivity::class.java).setup().get()
        layoutWindow(activity)

        // Open Settings tab and select Metric Tons (tons)
        activity.findViewById<View>(R.id.tab_settings).performClick()
        layoutWindow(activity)
        activity.findViewById<View>(R.id.btn_settings_unit_tons).performClick()
        layoutWindow(activity)
        assertEquals(WeightUnit.TONS, LocaleHelper.getWeightUnit(context))

        // Return to Paddy tab: inputs and balances should display in tons while SQLite stores kg
        activity.findViewById<View>(R.id.tab_paddy).performClick()
        layoutWindow(activity)
        assertEquals("Weight (tons)", activity.findViewById<TextView>(R.id.paddy_kg_label).text.toString())

        activity.findViewById<EditText>(R.id.paddy_variety).setText("Samba")
        activity.findViewById<EditText>(R.id.paddy_kg).setText("0.5")
        activity.findViewById<EditText>(R.id.paddy_bags).setText("10")
        activity.findViewById<Button>(R.id.btn_save_paddy_in).performClick()
        layoutWindow(activity)

        assertEquals("0.5 tons · 10 bags", activity.findViewById<TextView>(R.id.paddy_balance_text).text.toString())
        assertEquals(500.0, repo.getBalances().paddyKg, 1e-6)

        // Switch to Rice tab: add 0.2 tons and verify live remaining calculation in tons
        activity.findViewById<View>(R.id.tab_rice).performClick()
        layoutWindow(activity)
        assertEquals("Weight (tons)", activity.findViewById<TextView>(R.id.rice_in_kg_label).text.toString())

        activity.findViewById<EditText>(R.id.rice_in_kg).setText("0.2")
        activity.findViewById<Button>(R.id.btn_save_rice_in).performClick()
        layoutWindow(activity)
        assertEquals("0.2 tons", activity.findViewById<TextView>(R.id.rice_balance_text).text.toString())

        activity.findViewById<EditText>(R.id.rice_out_kg).setText("0.05")
        assertEquals(
            "Rice left after this: 0.15 tons",
            activity.findViewById<TextView>(R.id.rice_left_live).text.toString()
        )

        // Paddy home card reflects Rice Stock in tons too
        activity.findViewById<View>(R.id.tab_paddy).performClick()
        layoutWindow(activity)
        assertEquals("0.2 tons", activity.findViewById<TextView>(R.id.paddy_rice_stock_text).text.toString())

        // Report reflects active tons unit
        val tonsReport = ReportGenerator.generateCurrentReport(repo, activity)
        assertTrue(tonsReport.contains("0.5 tons"))

        // Switch back to kg in Settings: existing data converts seamlessly back to kg
        activity.findViewById<View>(R.id.tab_settings).performClick()
        layoutWindow(activity)
        activity.findViewById<View>(R.id.btn_settings_unit_kg).performClick()
        layoutWindow(activity)
        assertEquals(WeightUnit.KG, LocaleHelper.getWeightUnit(context))

        activity.findViewById<View>(R.id.tab_paddy).performClick()
        layoutWindow(activity)
        assertEquals("500 kg · 10 bags", activity.findViewById<TextView>(R.id.paddy_balance_text).text.toString())
        assertEquals("200 kg", activity.findViewById<TextView>(R.id.paddy_rice_stock_text).text.toString())
    }
}
