package com.temple.paddystore.backup

import android.content.Context
import android.os.Handler
import android.os.Looper
import com.temple.paddystore.data.StoreRepository
import com.temple.paddystore.util.Formatters
import java.io.File
import java.nio.charset.StandardCharsets
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit

/**
 * Writes a silent atomic JSON backup to the app's private external files directory
 * after every database mutation without requiring any storage permissions.
 */
class AutoBackupManager(private val context: Context) {
    private val appContext = context.applicationContext
    private val executor = Executors.newSingleThreadExecutor()
    private val mainHandler = Handler(Looper.getMainLooper())
    @Volatile
    var onBackupWrittenListener: (() -> Unit)? = null

    fun getAutoBackupFile(): File {
        val baseDir = appContext.getExternalFilesDir(null) ?: appContext.filesDir
        val dir = File(baseDir, AUTO_BACKUP_DIR)
        if (!dir.exists()) {
            dir.mkdirs()
        }
        return File(dir, AUTO_BACKUP_FILENAME)
    }

    fun getLastAutoBackupText(localizedContext: Context = appContext): String {
        val file = getAutoBackupFile()
        if (!file.exists() || file.length() == 0L) {
            return localizedContext.getString(com.temple.paddystore.R.string.backup_last_auto_never)
        }
        return localizedContext.getString(
            com.temple.paddystore.R.string.backup_last_auto_time,
            Formatters.formatEpochMillis(file.lastModified())
        )
    }

    fun triggerAsyncBackup(repository: StoreRepository, onCompleted: (() -> Unit)? = null) {
        executor.execute {
            try {
                val snapshot = repository.exportSnapshot()
                val json = BackupCodec.encode(snapshot)
                val target = getAutoBackupFile()
                val tmp = File(target.parentFile, "$AUTO_BACKUP_FILENAME.tmp")
                tmp.writeText(json, StandardCharsets.UTF_8)
                if (target.exists()) {
                    target.delete()
                }
                if (!tmp.renameTo(target)) {
                    target.writeText(json, StandardCharsets.UTF_8)
                    tmp.delete()
                }
                if (onCompleted != null || onBackupWrittenListener != null) {
                    mainHandler.post {
                        onCompleted?.invoke()
                        onBackupWrittenListener?.invoke()
                    }
                }
            } catch (_: Exception) {
                // Keep UI unaffected if external storage is temporarily unavailable; never log user data.
            }
        }
    }

    internal fun flushAndShutdownForTesting() {
        onBackupWrittenListener = null
        executor.shutdown()
        try {
            executor.awaitTermination(2, TimeUnit.SECONDS)
        } catch (_: InterruptedException) {
            Thread.currentThread().interrupt()
        }
    }

    companion object {
        private const val AUTO_BACKUP_DIR = "auto-backup"
        private const val AUTO_BACKUP_FILENAME = "paddy-store-auto-backup.json"
    }
}
