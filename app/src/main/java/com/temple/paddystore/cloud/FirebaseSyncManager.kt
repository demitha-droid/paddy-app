package com.temple.paddystore.cloud

import android.content.Context
import android.os.Handler
import android.os.Looper
import com.google.firebase.FirebaseApp
import com.google.firebase.FirebaseOptions
import com.google.firebase.auth.FirebaseAuth
import com.google.firebase.firestore.DocumentReference
import com.google.firebase.firestore.FieldValue
import com.google.firebase.firestore.FirebaseFirestore
import com.google.firebase.firestore.FirebaseFirestoreSettings
import com.google.firebase.firestore.ListenerRegistration
import com.google.firebase.firestore.PersistentCacheSettings
import com.google.firebase.firestore.QuerySnapshot
import com.google.firebase.firestore.Source
import com.temple.paddystore.data.BackupSnapshot
import com.temple.paddystore.data.StoreRepository
import com.temple.paddystore.model.AramayaRiceNeed
import com.temple.paddystore.model.Commodity
import com.temple.paddystore.model.LedgerEntry
import com.temple.paddystore.model.LedgerKind
import com.temple.paddystore.model.MeterReading
import com.temple.paddystore.model.MillingRecord
import com.temple.paddystore.model.NoticePriority
import com.temple.paddystore.model.NoticeStatus
import com.temple.paddystore.model.StoreNotice
import com.temple.paddystore.util.Validation
import org.json.JSONObject
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.Executors

data class SharedFirebaseConfig(
    val projectId: String,
    val apiKey: String,
    val appId: String,
    val messagingSenderId: String,
    val storageBucket: String
) {
    fun isConfigured(): Boolean {
        return projectId.isNotBlank() &&
            apiKey.isNotBlank() &&
            appId.isNotBlank() &&
            !projectId.startsWith("YOUR_") &&
            !apiKey.startsWith("YOUR_") &&
            !appId.startsWith("YOUR_")
    }

    companion object {
        fun loadFromAssets(context: Context): SharedFirebaseConfig? {
            return try {
                val raw = context.assets.open("firebase-config.json").bufferedReader().use { it.readText() }
                val obj = JSONObject(raw)
                SharedFirebaseConfig(
                    projectId = obj.optString("project_id", "").trim(),
                    apiKey = obj.optString("api_key", "").trim(),
                    appId = obj.optString("app_id", "").trim(),
                    messagingSenderId = obj.optString("messaging_sender_id", "").trim(),
                    storageBucket = obj.optString("storage_bucket", "").trim()
                )
            } catch (_: Exception) {
                null
            }
        }
    }
}

sealed class SignInOutcome {
    data class Authorized(val email: String) : SignInOutcome()
    data object UnauthorizedDevice : SignInOutcome()
    data class Failed(val message: String) : SignInOutcome()
}

interface SyncStateListener {
    fun onAuthStateChanged(isEditor: Boolean, editorEmail: String?, unauthorizedError: Boolean)
    fun onCloudDataUpdated()
    fun onNoticesUpdated() {}
    fun onMeterReadingsUpdated() {}
    fun onAramayaNeedsUpdated() {}
}

/**
 * Coordinates Firebase Authentication (editor-only login verified against `editors/{uid}`)
 * and Cloud Firestore real-time synchronization under `stores/main/`.
 *
 * View-Only Mode is active immediately on launch with zero login prompt.
 */
class FirebaseSyncManager(
    context: Context,
    private val repo: StoreRepository
) {
    private val appContext = context.applicationContext
    private val mainHandler = Handler(Looper.getMainLooper())
    private val ioExecutor = Executors.newSingleThreadExecutor()
    private val listeners = CopyOnWriteArrayList<SyncStateListener>()

    private val config: SharedFirebaseConfig? = SharedFirebaseConfig.loadFromAssets(appContext)
    val isFirebaseConfigured: Boolean = config?.isConfigured() == true

    private var auth: FirebaseAuth? = null
    private var firestore: FirebaseFirestore? = null

    private var millingsListener: ListenerRegistration? = null
    private var ledgerListener: ListenerRegistration? = null
    private var balancesListener: ListenerRegistration? = null
    private var noticesListener: ListenerRegistration? = null
    private var meterReadingsListener: ListenerRegistration? = null
    private var aramayaNeedsListener: ListenerRegistration? = null

    @Volatile
    private var latestRemoteMillings: List<MillingRecord>? = null

    @Volatile
    private var latestRemoteLedger: List<LedgerEntry>? = null

    @Volatile
    private var remoteStoreInitialized: Boolean = false

    @Volatile
    var isEditorAuthorized: Boolean = false
        private set

    @Volatile
    var editorEmail: String? = null
        private set

    @Volatile
    private var started: Boolean = false

    @Volatile
    private var testingOverrideActive: Boolean = false

    fun addListener(listener: SyncStateListener) {
        listeners.addIfAbsent(listener)
    }

    fun removeListener(listener: SyncStateListener) {
        listeners.remove(listener)
    }

    @Synchronized
    fun start() {
        if (started) return
        started = true

        val cfg = config
        if (cfg == null || !cfg.isConfigured()) {
            return
        }

        try {
            val fbApp = FirebaseApp.getApps(appContext).firstOrNull() ?: run {
                val builder = FirebaseOptions.Builder()
                    .setProjectId(cfg.projectId)
                    .setApiKey(cfg.apiKey)
                    .setApplicationId(cfg.appId)
                if (cfg.messagingSenderId.isNotBlank()) {
                    builder.setGcmSenderId(cfg.messagingSenderId)
                }
                if (cfg.storageBucket.isNotBlank()) {
                    builder.setStorageBucket(cfg.storageBucket)
                }
                FirebaseApp.initializeApp(appContext, builder.build())
            }

            val fbAuth = FirebaseAuth.getInstance(fbApp)
            val fbDb = FirebaseFirestore.getInstance(fbApp)
            val settings = FirebaseFirestoreSettings.Builder()
                .setLocalCacheSettings(PersistentCacheSettings.newBuilder().build())
                .build()
            fbDb.firestoreSettings = settings

            auth = fbAuth
            firestore = fbDb

            verifySessionOnStartup()
            attachRealtimeListeners(fbDb)
        } catch (_: Throwable) {
            // Leave offline View-Only SQLite mode operational if Play Services / Firebase init fails.
        }
    }

    fun shutdown() {
        millingsListener?.remove()
        ledgerListener?.remove()
        balancesListener?.remove()
        noticesListener?.remove()
        meterReadingsListener?.remove()
        aramayaNeedsListener?.remove()
        millingsListener = null
        ledgerListener = null
        balancesListener = null
        noticesListener = null
        meterReadingsListener = null
        aramayaNeedsListener = null
        ioExecutor.shutdownNow()
    }

    private fun mainStoreDoc(): DocumentReference? =
        firestore?.collection("stores")?.document("main")

    private fun verifySessionOnStartup() {
        if (testingOverrideActive) return
        val fbAuth = auth ?: return
        val fbDb = firestore ?: return
        val user = fbAuth.currentUser ?: run {
            setEditorState(false, null, unauthorized = false)
            return
        }

        fbDb.collection("editors").document(user.uid).get(Source.DEFAULT)
            .addOnSuccessListener { doc ->
                if (doc.exists()) {
                    setEditorState(true, user.email ?: "", unauthorized = false)
                } else {
                    fbAuth.signOut()
                    setEditorState(false, null, unauthorized = true)
                }
            }
            .addOnFailureListener {
                // If network fails completely and nothing was cached, stay safely in View-Only Mode.
                setEditorState(false, null, unauthorized = false)
            }
    }

    fun sendPasswordReset(email: String, onComplete: (Boolean, String?) -> Unit) {
        val fbAuth = auth
        if (fbAuth == null) {
            mainHandler.post {
                onComplete(false, "Firebase config is not set in firebase-config.json.")
            }
            return
        }
        fbAuth.sendPasswordResetEmail(email.trim())
            .addOnSuccessListener {
                mainHandler.post { onComplete(true, null) }
            }
            .addOnFailureListener { err ->
                mainHandler.post {
                    onComplete(false, err.localizedMessage ?: "Failed to send password reset email.")
                }
            }
    }

    fun signInEditor(
        email: String,
        password: String,
        onComplete: (SignInOutcome) -> Unit
    ) {
        val fbAuth = auth
        val fbDb = firestore
        if (fbAuth == null || fbDb == null || !isFirebaseConfigured) {
            mainHandler.post {
                onComplete(SignInOutcome.Failed("Firebase config is not set in firebase-config.json."))
            }
            return
        }

        fbAuth.signInWithEmailAndPassword(email.trim(), password)
            .addOnSuccessListener { result ->
                val user = result.user
                if (user == null) {
                    mainHandler.post {
                        onComplete(SignInOutcome.Failed("Sign-in failed: missing user."))
                    }
                    return@addOnSuccessListener
                }
                fbDb.collection("editors").document(user.uid).get(Source.SERVER)
                    .addOnSuccessListener { doc ->
                        if (doc.exists()) {
                            val mail = user.email ?: email.trim()
                            setEditorState(true, mail, unauthorized = false)
                            ioExecutor.execute {
                                pushSnapshotIfRemoteEmpty()
                            }
                            mainHandler.post { onComplete(SignInOutcome.Authorized(mail)) }
                        } else {
                            fbAuth.signOut()
                            setEditorState(false, null, unauthorized = false)
                            mainHandler.post { onComplete(SignInOutcome.UnauthorizedDevice) }
                        }
                    }
                    .addOnFailureListener { ex ->
                        fbAuth.signOut()
                        setEditorState(false, null, unauthorized = false)
                        val msg = ex.localizedMessage ?: "Failed to verify editor access."
                        mainHandler.post { onComplete(SignInOutcome.Failed(msg)) }
                    }
            }
            .addOnFailureListener { ex ->
                val msg = ex.localizedMessage ?: "Invalid email or password."
                mainHandler.post { onComplete(SignInOutcome.Failed(msg)) }
            }
    }

    fun signOutEditor() {
        auth?.signOut()
        setEditorState(false, null, unauthorized = false)
    }

    @androidx.annotation.VisibleForTesting
    internal fun setEditorModeForTesting(authorized: Boolean, email: String? = "test-editor@temple.lk") {
        testingOverrideActive = true
        isEditorAuthorized = authorized
        editorEmail = if (authorized) email else null
        for (l in listeners) {
            l.onAuthStateChanged(authorized, editorEmail, false)
        }
    }

    private fun setEditorState(authorized: Boolean, email: String?, unauthorized: Boolean) {
        isEditorAuthorized = authorized
        editorEmail = email
        mainHandler.post {
            for (l in listeners) {
                l.onAuthStateChanged(authorized, email, unauthorized)
            }
        }
    }

    private fun attachRealtimeListeners(fbDb: FirebaseFirestore) {
        val mainDoc = fbDb.collection("stores").document("main")

        balancesListener = mainDoc.collection("stock").document("balances")
            .addSnapshotListener { snap, err ->
                if (err != null) return@addSnapshotListener
                remoteStoreInitialized = snap != null && snap.exists()
                tryApplyRemoteSnapshot()
            }

        millingsListener = mainDoc.collection("millings")
            .addSnapshotListener { snap, err ->
                if (err != null || snap == null) return@addSnapshotListener
                latestRemoteMillings = parseMillings(snap)
                tryApplyRemoteSnapshot()
            }

        ledgerListener = mainDoc.collection("ledger")
            .addSnapshotListener { snap, err ->
                if (err != null || snap == null) return@addSnapshotListener
                latestRemoteLedger = parseLedger(snap)
                tryApplyRemoteSnapshot()
            }

        noticesListener = mainDoc.collection("notices")
            .addSnapshotListener { snap, err ->
                if (err != null || snap == null) return@addSnapshotListener
                val parsed = parseNotices(snap)
                ioExecutor.execute {
                    val changed = repo.replaceNoticesFromCloud(parsed)
                    if (changed) {
                        mainHandler.post {
                            for (l in listeners) l.onNoticesUpdated()
                        }
                    }
                }
            }

        meterReadingsListener = mainDoc.collection("meter_readings")
            .addSnapshotListener { snap, err ->
                if (err != null || snap == null) return@addSnapshotListener
                val parsed = parseMeterReadings(snap)
                ioExecutor.execute {
                    val changed = repo.replaceMeterReadingsFromCloud(parsed)
                    if (changed) {
                        mainHandler.post {
                            for (l in listeners) l.onMeterReadingsUpdated()
                        }
                    }
                }
            }

        aramayaNeedsListener = mainDoc.collection("aramaya_needs")
            .addSnapshotListener { snap, err ->
                if (err != null || snap == null) return@addSnapshotListener
                val parsed = parseAramayaNeeds(snap)
                ioExecutor.execute {
                    val changed = repo.replaceAramayaNeedsFromCloud(parsed)
                    if (changed) {
                        mainHandler.post {
                            for (l in listeners) l.onAramayaNeedsUpdated()
                        }
                    }
                }
            }
    }

    fun upsertAramayaNeed(need: AramayaRiceNeed, onDone: (Boolean, String?) -> Unit = { _, _ -> }) {
        repo.upsertAramayaNeedLocal(need)
        mainHandler.post {
            for (l in listeners) l.onAramayaNeedsUpdated()
        }
        val fbDb = firestore
        val mainDoc = mainStoreDoc()
        if (!isFirebaseConfigured || !isEditorAuthorized || fbDb == null || mainDoc == null) {
            onDone(true, null)
            return
        }
        val batch = fbDb.batch()
        val data = hashMapOf<String, Any?>(
            "id" to need.id,
            "kg" to Validation.roundKg(need.kg),
            "date" to need.date,
            "note" to need.note,
            "updatedAt" to need.updatedAt,
            "status" to need.status.dbValue,
            "priority" to need.priority.dbValue,
            "dueDate" to need.dueDate,
            "variety" to need.variety,
            "requestedBy" to need.requestedBy,
            "fulfilledKg" to need.fulfilledKg?.let { Validation.roundKg(it) },
            "fulfilledDate" to need.fulfilledDate,
            "fulfilledBy" to need.fulfilledBy,
            "fulfilledAt" to need.fulfilledAt,
            "fulfilledNote" to need.fulfilledNote
        )
        batch.set(mainDoc.collection("aramaya_needs").document(need.id), data)
        batch.set(
            mainDoc.collection("meta").document("aramaya_needs_state"),
            hashMapOf<String, Any?>(
                "updatedAt" to FieldValue.serverTimestamp(),
                "count" to repo.getAramayaRiceNeeds().size
            )
        )
        batch.commit()
            .addOnSuccessListener { onDone(true, null) }
            .addOnFailureListener { e -> onDone(false, e.localizedMessage) }
    }

    fun deleteAramayaNeed(id: String, onDone: (Boolean, String?) -> Unit = { _, _ -> }) {
        repo.deleteAramayaNeedLocal(id)
        mainHandler.post {
            for (l in listeners) l.onAramayaNeedsUpdated()
        }
        val fbDb = firestore
        val mainDoc = mainStoreDoc()
        if (!isFirebaseConfigured || !isEditorAuthorized || fbDb == null || mainDoc == null) {
            onDone(true, null)
            return
        }
        val batch = fbDb.batch()
        batch.delete(mainDoc.collection("aramaya_needs").document(id))
        batch.set(
            mainDoc.collection("meta").document("aramaya_needs_state"),
            hashMapOf<String, Any?>(
                "updatedAt" to FieldValue.serverTimestamp(),
                "count" to repo.getAramayaRiceNeeds().size
            )
        )
        batch.commit()
            .addOnSuccessListener { onDone(true, null) }
            .addOnFailureListener { e -> onDone(false, e.localizedMessage) }
    }

    fun upsertMeterReading(reading: MeterReading, onDone: (Boolean, String?) -> Unit = { _, _ -> }) {
        repo.upsertMeterReadingLocal(reading)
        mainHandler.post {
            for (l in listeners) l.onMeterReadingsUpdated()
        }
        val fbDb = firestore
        val mainDoc = mainStoreDoc()
        if (!isFirebaseConfigured || !isEditorAuthorized || fbDb == null || mainDoc == null) {
            onDone(true, null)
            return
        }
        val batch = fbDb.batch()
        val data = hashMapOf<String, Any?>(
            "id" to reading.id,
            "startDate" to reading.startDate,
            "endDate" to reading.endDate,
            "meterStart" to reading.meterStart?.let { Validation.roundKg(it) },
            "meterEnd" to reading.meterEnd?.let { Validation.roundKg(it) },
            "kwh" to Validation.roundKg(reading.kwh),
            "riceKg" to reading.riceKg?.let { Validation.roundKg(it) },
            "note" to reading.note,
            "updatedAt" to reading.updatedAt
        )
        batch.set(mainDoc.collection("meter_readings").document(reading.id), data)
        batch.set(
            mainDoc.collection("meta").document("meter_readings_state"),
            hashMapOf<String, Any?>(
                "updatedAt" to FieldValue.serverTimestamp(),
                "count" to repo.getStandaloneMeterReadings().size
            )
        )
        batch.commit()
            .addOnSuccessListener { onDone(true, null) }
            .addOnFailureListener { e -> onDone(false, e.localizedMessage) }
    }

    fun deleteMeterReading(id: String, onDone: (Boolean, String?) -> Unit = { _, _ -> }) {
        repo.deleteMeterReadingLocal(id)
        mainHandler.post {
            for (l in listeners) l.onMeterReadingsUpdated()
        }
        val fbDb = firestore
        val mainDoc = mainStoreDoc()
        if (!isFirebaseConfigured || !isEditorAuthorized || fbDb == null || mainDoc == null) {
            onDone(true, null)
            return
        }
        val batch = fbDb.batch()
        batch.delete(mainDoc.collection("meter_readings").document(id))
        batch.set(
            mainDoc.collection("meta").document("meter_readings_state"),
            hashMapOf<String, Any?>(
                "updatedAt" to FieldValue.serverTimestamp(),
                "count" to repo.getStandaloneMeterReadings().size
            )
        )
        batch.commit()
            .addOnSuccessListener { onDone(true, null) }
            .addOnFailureListener { e -> onDone(false, e.localizedMessage) }
    }

    fun upsertNotice(notice: StoreNotice, onDone: (Boolean, String?) -> Unit = { _, _ -> }) {
        repo.upsertNoticeLocal(notice)
        mainHandler.post {
            for (l in listeners) l.onNoticesUpdated()
        }
        val fbDb = firestore
        val mainDoc = mainStoreDoc()
        if (!isFirebaseConfigured || !isEditorAuthorized || fbDb == null || mainDoc == null) {
            onDone(true, null)
            return
        }
        val batch = fbDb.batch()
        val data = hashMapOf<String, Any?>(
            "id" to notice.id,
            "title" to notice.title,
            "note" to notice.note,
            "priority" to notice.priority.dbValue,
            "status" to notice.status.dbValue,
            "createdBy" to notice.createdBy,
            "createdAt" to notice.createdAt,
            "updatedAt" to notice.updatedAt,
            "resolvedBy" to notice.resolvedBy,
            "resolvedAt" to notice.resolvedAt,
            "resolvedNote" to notice.resolvedNote
        )
        batch.set(mainDoc.collection("notices").document(notice.id), data)
        batch.set(
            mainDoc.collection("meta").document("notices_state"),
            hashMapOf<String, Any?>(
                "updatedAt" to FieldValue.serverTimestamp(),
                "openCount" to repo.getOpenNotices().size
            )
        )
        batch.commit()
            .addOnSuccessListener { onDone(true, null) }
            .addOnFailureListener { e -> onDone(false, e.localizedMessage) }
    }

    fun deleteNotice(id: String, onDone: (Boolean, String?) -> Unit = { _, _ -> }) {
        repo.deleteNoticeLocal(id)
        mainHandler.post {
            for (l in listeners) l.onNoticesUpdated()
        }
        val fbDb = firestore
        val mainDoc = mainStoreDoc()
        if (!isFirebaseConfigured || !isEditorAuthorized || fbDb == null || mainDoc == null) {
            onDone(true, null)
            return
        }
        val batch = fbDb.batch()
        batch.delete(mainDoc.collection("notices").document(id))
        batch.set(
            mainDoc.collection("meta").document("notices_state"),
            hashMapOf<String, Any?>(
                "updatedAt" to FieldValue.serverTimestamp(),
                "openCount" to repo.getOpenNotices().size
            )
        )
        batch.commit()
            .addOnSuccessListener { onDone(true, null) }
            .addOnFailureListener { e -> onDone(false, e.localizedMessage) }
    }

    private fun tryApplyRemoteSnapshot() {
        val millings = latestRemoteMillings ?: return
        val ledger = latestRemoteLedger ?: return
        if (!remoteStoreInitialized && millings.isEmpty() && ledger.isEmpty()) {
            return
        }

        // Wait until a complete milling + 4-row ledger commit arrives together cleanly.
        val millingIds = millings.map { it.id }.toSet()
        for (e in ledger) {
            if (e.millingId != null && e.millingId !in millingIds) {
                return
            }
        }
        val ledgerByMilling = ledger.filter { it.millingId != null }.groupBy { it.millingId }
        for (m in millings) {
            if ((ledgerByMilling[m.id]?.size ?: 0) != 4) {
                return
            }
        }

        val remote = BackupSnapshot(
            millings = millings.sortedBy { it.id },
            ledgerEntries = ledger.sortedBy { it.id }
        )

        ioExecutor.execute {
            val changed = repo.applyCloudSnapshot(remote)
            if (changed) {
                mainHandler.post {
                    for (l in listeners) {
                        l.onCloudDataUpdated()
                    }
                }
            }
        }
    }

    fun onLocalEditorMutation(repo: StoreRepository) {
        if (!isFirebaseConfigured || !isEditorAuthorized) return
        val snapshot = repo.exportSnapshot()
        ioExecutor.execute {
            pushFullSnapshot(snapshot, repo)
        }
    }

    private fun pushSnapshotIfRemoteEmpty() {
        val mainDoc = mainStoreDoc() ?: return
        if (!isEditorAuthorized) return
        mainDoc.collection("stock").document("balances").get()
            .addOnSuccessListener { doc ->
                if (!doc.exists()) {
                    val local = repo.exportSnapshot()
                    if (local.millings.isNotEmpty() || local.ledgerEntries.isNotEmpty()) {
                        ioExecutor.execute { pushFullSnapshot(local, repo) }
                    }
                }
            }
    }

    private fun pushFullSnapshot(snapshot: BackupSnapshot, repo: StoreRepository) {
        val fbDb = firestore ?: return
        val mainDoc = fbDb.collection("stores").document("main")
        val updatedBy = editorEmail ?: auth?.currentUser?.email ?: ""
        val balances = repo.getBalances()
        val serviceKg = repo.getMilledSinceLastServiceKg()

        val ops = ArrayList<Pair<DocumentReference, Map<String, Any?>?>>()

        // Stock summary document
        val stockData = hashMapOf<String, Any?>(
            "paddyKg" to Validation.roundKg(balances.paddyKg),
            "paddyBags" to balances.paddyBags,
            "riceKg" to Validation.roundKg(balances.riceKg),
            "brokenKg" to Validation.roundKg(balances.brokenKg),
            "huskBags" to balances.huskBags,
            "milledSinceLastServiceKg" to Validation.roundKg(serviceKg),
            "updatedBy" to updatedBy,
            "updatedAt" to FieldValue.serverTimestamp()
        )
        ops.add(mainDoc.collection("stock").document("balances") to stockData)

        // Delete remote milling docs no longer present
        val localMillingIds = snapshot.millings.map { it.id }.toSet()
        for (rm in latestRemoteMillings.orEmpty()) {
            if (rm.id !in localMillingIds) {
                ops.add(mainDoc.collection("millings").document(rm.id.toString()) to null)
            }
        }

        for (m in snapshot.millings) {
            val map = hashMapOf<String, Any?>(
                "id" to m.id,
                "date" to m.date,
                "endDate" to m.endDate,
                "variety" to m.variety,
                "paddyKg" to m.paddyKg?.let { Validation.roundKg(it) },
                "paddyBags" to m.paddyBags,
                "riceKg" to m.riceKg?.let { Validation.roundKg(it) },
                "brokenKg" to m.brokenKg?.let { Validation.roundKg(it) },
                "huskBags" to m.huskBags,
                "meterStart" to m.meterStart?.let { Validation.roundKg(it) },
                "meterEnd" to m.meterEnd?.let { Validation.roundKg(it) },
                "serviceDone" to m.serviceDone,
                "updatedBy" to updatedBy,
                "updatedAt" to FieldValue.serverTimestamp()
            )
            ops.add(mainDoc.collection("millings").document(m.id.toString()) to map)
        }

        // Delete remote ledger & mirrored purchase/sale docs no longer present
        val localLedgerIds = snapshot.ledgerEntries.map { it.id }.toSet()
        for (re in latestRemoteLedger.orEmpty()) {
            if (re.id !in localLedgerIds) {
                val idStr = re.id.toString()
                ops.add(mainDoc.collection("ledger").document(idStr) to null)
                ops.add(mainDoc.collection("purchases").document("ledger_$idStr") to null)
                ops.add(mainDoc.collection("sales").document("ledger_$idStr") to null)
            }
        }

        for (e in snapshot.ledgerEntries) {
            val map = hashMapOf<String, Any?>(
                "id" to e.id,
                "date" to e.date,
                "commodity" to e.commodity.dbValue,
                "deltaKg" to e.deltaKg?.let { Validation.roundKg(it) },
                "deltaBags" to e.deltaBags,
                "kind" to e.kind.dbValue,
                "variety" to e.variety,
                "harvestDate" to e.harvestDate,
                "destination" to e.destination,
                "note" to e.note,
                "millingId" to e.millingId,
                "donorName" to e.donorName,
                "donorPhone" to e.donorPhone,
                "donorAddress" to e.donorAddress,
                "updatedBy" to updatedBy,
                "updatedAt" to FieldValue.serverTimestamp()
            )
            ops.add(mainDoc.collection("ledger").document(e.id.toString()) to map)

            if (e.kind == LedgerKind.PADDY_IN) {
                val pMap = hashMapOf<String, Any?>(
                    "ledgerId" to e.id,
                    "date" to e.date,
                    "variety" to e.variety,
                    "kg" to e.deltaKg?.let { Validation.roundKg(it) },
                    "bags" to e.deltaBags,
                    "donorName" to e.donorName,
                    "donorPhone" to e.donorPhone,
                    "donorAddress" to e.donorAddress,
                    "note" to e.note,
                    "updatedBy" to updatedBy,
                    "updatedAt" to FieldValue.serverTimestamp()
                )
                ops.add(mainDoc.collection("purchases").document("ledger_${e.id}") to pMap)

                val dName = e.donorName?.trim().orEmpty()
                if (dName.isNotEmpty()) {
                    val farmerKey = dName.lowercase().replace(Regex("[^a-z0-9]+"), "_").trim('_')
                        .ifEmpty { "donor_${e.id}" }
                    val fMap = hashMapOf<String, Any?>(
                        "name" to dName,
                        "phone" to e.donorPhone,
                        "address" to e.donorAddress,
                        "lastDate" to e.date,
                        "updatedBy" to updatedBy,
                        "updatedAt" to FieldValue.serverTimestamp()
                    )
                    ops.add(mainDoc.collection("farmers").document(farmerKey) to fMap)
                }
            } else if (e.kind == LedgerKind.RICE_IN ||
                e.kind == LedgerKind.RICE_OUT ||
                e.kind == LedgerKind.BROKEN_OUT ||
                e.kind == LedgerKind.HUSK_OUT
            ) {
                val sMap = hashMapOf<String, Any?>(
                    "ledgerId" to e.id,
                    "date" to e.date,
                    "kind" to e.kind.dbValue,
                    "commodity" to e.commodity.dbValue,
                    "deltaKg" to e.deltaKg?.let { Validation.roundKg(it) },
                    "deltaBags" to e.deltaBags,
                    "destination" to e.destination,
                    "note" to e.note,
                    "updatedBy" to updatedBy,
                    "updatedAt" to FieldValue.serverTimestamp()
                )
                ops.add(mainDoc.collection("sales").document("ledger_${e.id}") to sMap)
            }
        }

        // Firestore limits each WriteBatch to 500 writes. Chunk safely at 400.
        var idx = 0
        while (idx < ops.size) {
            val end = minOf(idx + 400, ops.size)
            val batch = fbDb.batch()
            for (i in idx until end) {
                val (ref, data) = ops[i]
                if (data == null) {
                    batch.delete(ref)
                } else {
                    batch.set(ref, data)
                }
            }
            batch.commit()
            idx = end
        }
    }

    private fun parseMillings(snap: QuerySnapshot): List<MillingRecord> {
        val out = ArrayList<MillingRecord>(snap.size())
        for (doc in snap.documents) {
            val id = doc.getLong("id") ?: continue
            val date = doc.getString("date")
            out.add(
                MillingRecord(
                    id = id,
                    date = date,
                    endDate = doc.getString("endDate") ?: date,
                    variety = doc.getString("variety"),
                    paddyKg = doc.getDouble("paddyKg")?.let { Validation.roundKg(it) },
                    paddyBags = doc.getLong("paddyBags"),
                    riceKg = doc.getDouble("riceKg")?.let { Validation.roundKg(it) },
                    brokenKg = doc.getDouble("brokenKg")?.let { Validation.roundKg(it) },
                    huskBags = doc.getLong("huskBags"),
                    meterStart = doc.getDouble("meterStart")?.let { Validation.roundKg(it) },
                    meterEnd = doc.getDouble("meterEnd")?.let { Validation.roundKg(it) },
                    serviceDone = doc.getBoolean("serviceDone") == true
                )
            )
        }
        return out.sortedBy { it.id }
    }

    private fun parseLedger(snap: QuerySnapshot): List<LedgerEntry> {
        val out = ArrayList<LedgerEntry>(snap.size())
        for (doc in snap.documents) {
            val id = doc.getLong("id") ?: continue
            val date = doc.getString("date")
            val commodity = Commodity.fromDb(doc.getString("commodity") ?: "") ?: continue
            val kind = LedgerKind.fromDb(doc.getString("kind") ?: "") ?: continue
            out.add(
                LedgerEntry(
                    id = id,
                    date = date,
                    commodity = commodity,
                    deltaKg = doc.getDouble("deltaKg")?.let { Validation.roundKg(it) },
                    deltaBags = doc.getLong("deltaBags"),
                    kind = kind,
                    variety = doc.getString("variety"),
                    harvestDate = doc.getString("harvestDate"),
                    destination = doc.getString("destination"),
                    note = doc.getString("note"),
                    millingId = doc.getLong("millingId"),
                    donorName = doc.getString("donorName"),
                    donorPhone = doc.getString("donorPhone"),
                    donorAddress = doc.getString("donorAddress")
                )
            )
        }
        return out.sortedBy { it.id }
    }

    private fun parseNotices(snap: QuerySnapshot): List<StoreNotice> {
        val out = ArrayList<StoreNotice>(snap.size())
        for (doc in snap.documents) {
            val id = doc.getString("id")?.takeIf { it.isNotBlank() } ?: doc.id
            val title = doc.getString("title")?.trim().orEmpty()
            if (title.isEmpty()) continue
            out.add(
                StoreNotice(
                    id = id,
                    title = title,
                    note = doc.getString("note")?.takeIf { it.isNotBlank() },
                    priority = NoticePriority.fromDb(doc.getString("priority")),
                    status = NoticeStatus.fromDb(doc.getString("status")),
                    createdBy = doc.getString("createdBy"),
                    createdAt = doc.getLong("createdAt") ?: 0L,
                    updatedAt = doc.getLong("updatedAt") ?: 0L,
                    resolvedBy = doc.getString("resolvedBy"),
                    resolvedAt = doc.getLong("resolvedAt"),
                    resolvedNote = doc.getString("resolvedNote")?.takeIf { it.isNotBlank() }
                )
            )
        }
        return out.sortedBy { it.id }
    }

    private fun parseMeterReadings(snap: QuerySnapshot): List<MeterReading> {
        val out = ArrayList<MeterReading>(snap.size())
        for (doc in snap.documents) {
            val id = doc.getString("id")?.takeIf { it.isNotBlank() } ?: doc.id
            val startDate = doc.getString("startDate")?.takeIf { Validation.isValidIsoDate(it) } ?: continue
            val kwh = doc.getDouble("kwh")?.let { Validation.roundKg(it) } ?: continue
            if (kwh <= 0.0) continue
            out.add(
                MeterReading(
                    id = id,
                    startDate = startDate,
                    endDate = doc.getString("endDate")?.takeIf { Validation.isValidIsoDate(it) },
                    meterStart = doc.getDouble("meterStart")?.let { Validation.roundKg(it) },
                    meterEnd = doc.getDouble("meterEnd")?.let { Validation.roundKg(it) },
                    kwh = kwh,
                    riceKg = doc.getDouble("riceKg")?.takeIf { it.isFinite() && it >= 0.0 }?.let { Validation.roundKg(it) },
                    note = doc.getString("note")?.takeIf { it.isNotBlank() },
                    updatedAt = doc.getLong("updatedAt") ?: 0L
                )
            )
        }
        return out.sortedBy { it.id }
    }

    private fun parseAramayaNeeds(snap: QuerySnapshot): List<AramayaRiceNeed> {
        val out = ArrayList<AramayaRiceNeed>(snap.size())
        for (doc in snap.documents) {
            val id = doc.getString("id")?.takeIf { it.isNotBlank() } ?: doc.id
            val kg = doc.getDouble("kg")?.let { Validation.roundKg(it) } ?: continue
            if (kg <= 0.0) continue
            out.add(
                AramayaRiceNeed(
                    id = id,
                    kg = kg,
                    date = doc.getString("date")?.takeIf { Validation.isValidIsoDate(it) },
                    note = doc.getString("note")?.takeIf { it.isNotBlank() },
                    updatedAt = doc.getLong("updatedAt") ?: 0L,
                    status = com.temple.paddystore.model.AramayaNeedStatus.fromDb(doc.getString("status")),
                    priority = NoticePriority.fromDb(doc.getString("priority")),
                    dueDate = doc.getString("dueDate")?.takeIf { Validation.isValidIsoDate(it) },
                    variety = doc.getString("variety")?.takeIf { it.isNotBlank() },
                    requestedBy = doc.getString("requestedBy")?.takeIf { it.isNotBlank() },
                    fulfilledKg = doc.getDouble("fulfilledKg")?.takeIf { it.isFinite() && it >= 0.0 }?.let { Validation.roundKg(it) },
                    fulfilledDate = doc.getString("fulfilledDate")?.takeIf { Validation.isValidIsoDate(it) },
                    fulfilledBy = doc.getString("fulfilledBy")?.takeIf { it.isNotBlank() },
                    fulfilledAt = doc.getLong("fulfilledAt"),
                    fulfilledNote = doc.getString("fulfilledNote")?.takeIf { it.isNotBlank() }
                )
            )
        }
        return out.sortedBy { it.id }
    }
}
