package com.temple.paddystore.data

import android.content.Context
import com.temple.paddystore.backup.AutoBackupManager
import com.temple.paddystore.cloud.FirebaseSyncManager

/**
 * Application-scoped holder so MainActivity and MillingDetailActivity share one
 * SQLiteOpenHelper, AutoBackupManager, and FirebaseSyncManager instance.
 */
object StoreProvider {
    @Volatile
    private var dbHelper: StoreDatabaseHelper? = null

    @Volatile
    private var repository: StoreRepository? = null

    @Volatile
    private var autoBackupManager: AutoBackupManager? = null

    @Volatile
    private var firebaseSyncManager: FirebaseSyncManager? = null

    fun getRepository(context: Context): StoreRepository {
        val existing = repository
        if (existing != null) return existing
        return synchronized(this) {
            repository ?: run {
                val appCtx = context.applicationContext
                val backup = getAutoBackupManager(appCtx)
                val helper = StoreDatabaseHelper(appCtx).also { dbHelper = it }
                com.temple.paddystore.util.AutoTranslator.init(appCtx, helper.writableDatabase)
                lateinit var repoRef: StoreRepository
                repoRef = StoreRepository(helper, appCtx) {
                    backup.triggerAsyncBackup(repoRef)
                    if (!repoRef.isApplyingCloudSnapshot) {
                        firebaseSyncManager?.onLocalEditorMutation(repoRef)
                    }
                }
                repository = repoRef
                repoRef
            }
        }
    }

    fun getAutoBackupManager(context: Context): AutoBackupManager {
        val existing = autoBackupManager
        if (existing != null) return existing
        return synchronized(this) {
            autoBackupManager ?: AutoBackupManager(context.applicationContext).also {
                autoBackupManager = it
            }
        }
    }

    fun getFirebaseSyncManager(context: Context): FirebaseSyncManager {
        val existing = firebaseSyncManager
        if (existing != null) return existing
        return synchronized(this) {
            firebaseSyncManager ?: run {
                val appCtx = context.applicationContext
                val repo = getRepository(appCtx)
                FirebaseSyncManager(appCtx, repo).also {
                    firebaseSyncManager = it
                }
            }
        }
    }

    internal fun resetForTesting() {
        synchronized(this) {
            firebaseSyncManager?.shutdown()
            autoBackupManager?.flushAndShutdownForTesting()
            dbHelper?.close()
            firebaseSyncManager = null
            repository = null
            dbHelper = null
            autoBackupManager = null
        }
    }
}
