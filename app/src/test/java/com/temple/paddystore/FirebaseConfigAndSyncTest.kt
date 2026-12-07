package com.temple.paddystore

import android.view.View
import android.widget.TextView
import androidx.test.core.app.ApplicationProvider
import com.temple.paddystore.cloud.SharedFirebaseConfig
import com.temple.paddystore.data.BackupSnapshot
import com.temple.paddystore.data.StoreDatabaseHelper
import com.temple.paddystore.data.StoreProvider
import com.temple.paddystore.data.StoreRepository
import com.temple.paddystore.model.Commodity
import com.temple.paddystore.model.LedgerEntry
import com.temple.paddystore.model.LedgerKind
import com.temple.paddystore.ui.MainActivity
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.annotation.Config

@RunWith(Sdk34TestRunner::class)
@Config(sdk = [34])
class FirebaseConfigAndSyncTest {

    @After
    fun tearDown() {
        StoreProvider.resetForTesting()
    }

    @Test
    fun launchesInViewOnlyModeAndReadsSharedAssetConfig() {
        val ctx = ApplicationProvider.getApplicationContext<android.content.Context>()
        val cfg = SharedFirebaseConfig.loadFromAssets(ctx)
        assertNotNull(cfg)

        val sync = StoreProvider.getFirebaseSyncManager(ctx)
        assertFalse(sync.isEditorAuthorized)
        sync.start()
        assertFalse(sync.isEditorAuthorized)

        val activity = Robolectric.buildActivity(MainActivity::class.java).setup().get()
        val root = activity.window.decorView
        root.measure(
            View.MeasureSpec.makeMeasureSpec(1080, View.MeasureSpec.EXACTLY),
            View.MeasureSpec.makeMeasureSpec(1920, View.MeasureSpec.EXACTLY)
        )
        root.layout(0, 0, 1080, 1920)

        assertEquals("Store Overview", activity.findViewById<TextView>(R.id.header_section_title).text.toString())
        assertTrue(activity.findViewById<View>(R.id.btn_header_editor).isShown)
        assertEquals(View.GONE, activity.findViewById<View>(R.id.dash_actions_row).visibility)
        assertEquals(View.GONE, activity.findViewById<View>(R.id.btn_dash_paddy_correct).visibility)
        assertEquals(View.GONE, activity.findViewById<View>(R.id.tab_milling).visibility)
        assertEquals(View.GONE, activity.findViewById<View>(R.id.more_row_paddy_rice).visibility)
        assertEquals(View.GONE, activity.findViewById<View>(R.id.more_row_broken_husk).visibility)
    }

    @Test
    fun applyCloudSnapshotUpdatesLocalStoreCleanly() {
        val ctx = ApplicationProvider.getApplicationContext<android.content.Context>()
        val helper = StoreDatabaseHelper(ctx)
        var cloudFlagObserved = false
        lateinit var repo: StoreRepository
        repo = StoreRepository(helper, ctx) {
            cloudFlagObserved = repo.isApplyingCloudSnapshot
        }

        val remote = BackupSnapshot(
            millings = emptyList(),
            ledgerEntries = listOf(
                LedgerEntry(
                    id = 10L,
                    date = "2026-12-07",
                    commodity = Commodity.PADDY,
                    deltaKg = 750.0,
                    deltaBags = 15L,
                    kind = LedgerKind.PADDY_IN,
                    variety = "Samba",
                    harvestDate = null,
                    destination = null,
                    note = "Cloud sync test",
                    millingId = null,
                    donorName = "S. Perera",
                    donorPhone = "0771112223",
                    donorAddress = "Matale"
                )
            )
        )

        assertTrue(repo.applyCloudSnapshot(remote))
        assertTrue(cloudFlagObserved)
        assertFalse(repo.applyCloudSnapshot(remote)) // Idempotent on identical snapshot
        assertEquals(750.0, repo.getBalances().paddyKg, 1e-6)
        assertEquals(15L, repo.getBalances().paddyBags)

        helper.close()
    }
}
