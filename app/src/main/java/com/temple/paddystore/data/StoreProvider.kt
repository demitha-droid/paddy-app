package com.temple.paddystore.data

import android.content.Context
import com.temple.paddystore.backup.AutoBackupManager

/**
 * Application-scoped holder so MainActivity and MillingDetailActivity share one
 * SQLiteOpenHelper and AutoBackupManager instance without memory leaks.
 */
object StoreProvider {
    @Volatile
    private var dbHelper: StoreDatabaseHelper? = null

    @Volatile
    private var repository: StoreRepository? = null

    @Volatile
    private var autoBackupManager: AutoBackupManager? = null

    fun getRepository(context: Context): StoreRepository {
        val existing = repository
        if (existing != null) return existing
        return synchronized(this) {
            repository ?: run {
                val appCtx = context.applicationContext
                val backup = getAutoBackupManager(appCtx)
                val helper = StoreDatabaseHelper(appCtx).also { dbHelper = it }
                lateinit var repoRef: StoreRepository
                repoRef = StoreRepository(helper, appCtx) {
                    backup.triggerAsyncBackup(repoRef)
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

    internal fun resetForTesting() {
        synchronized(this) {
            autoBackupManager?.flushAndShutdownForTesting()
            dbHelper?.close()
            repository = null
            dbHelper = null
            autoBackupManager = null
        }
    }
}
