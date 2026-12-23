package com.temple.paddystore.util

import android.content.ContentValues
import android.content.Context
import android.database.sqlite.SQLiteDatabase
import android.os.Handler
import android.os.Looper
import org.json.JSONArray
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder
import java.nio.charset.StandardCharsets
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.Executors

/**
 * Display-only Sinhala <-> English translator for user-entered text.
 *
 * Strategy:
 * 1. Instant offline exact mapping for built-in presets & dropdowns (Store Needs presets, Aramaya, Kitchen).
 * 2. Local SQLite + in-memory cache (`translation_cache`) — original stored records are never modified.
 * 3. Free background online translation (Google GTX primary, MyMemory fallback) with deduplication,
 *    60-second failure cooldown, and debounced UI refresh callbacks.
 */
object AutoTranslator {
    private const val CACHE_TABLE = "translation_cache"
    private const val MAX_TEXT_LEN = 500
    private const val FAIL_COOLDOWN_MS = 60_000L
    private const val NOTIFY_DEBOUNCE_MS = 180L
    private const val CONNECT_TIMEOUT_MS = 6_000
    private const val READ_TIMEOUT_MS = 6_000

    private val DATE_REGEX = Regex("^\\d{4}-\\d{2}-\\d{2}$")
    private val NUM_UNIT_REGEX = Regex("^[\\d.,+\\-\\s/()]+(kg|g|t|tons?|kwh|bags?|%)?$", RegexOption.IGNORE_CASE)

    // Built-in offline bidirectional pairs (EN, SI)
    private val EXACT_PAIRS: List<Pair<String, String>> = listOf(
        "Aramaya" to "ආරාමය",
        "Arama" to "ආරාමය",
        "Kitchen" to "මුළුතැන්ගෙය",
        "Store needs masks" to "ගබඩාවට මුඛ ආවරණ (Masks) අවශ්‍යයි",
        "Need paddy bags" to "වී මලු අවශ්‍යයි",
        "Need bag stitching thread" to "මලු මහන නූල් අවශ්‍යයි",
        "Need machine oil / grease" to "යන්ත්‍ර තෙල් / ග්‍රීස් අවශ්‍යයි",
        "Need cleaning supplies" to "පිරිසිදු කිරීමේ ද්‍රව්‍ය අවශ්‍යයි",
        "Morning offering" to "උදෑසන දානය",
        "Sent to Aramaya" to "ආරාමයට යැව්වා",
        "Sent to Kitchen" to "මුළුතැන්ගෙයට යැව්වා",
        "Spoiled / damaged" to "නරක් වූ / හානි",
        "Given away" to "ලබා දුන්නා",
        "Monthly alms" to "මාසික දානය",
        "Katina" to "කඨින පින්කම",
        "Poya day" to "පෝය දිනය",
        "Special dana" to "විශේෂ දානය",
        "Dakkhineyyo" to "දක්ඛිණෙය්‍යෝ"
    )

    private val enByKey: Map<String, String> = buildMap {
        for ((en, si) in EXACT_PAIRS) {
            put(en.lowercase(), if (en.equals("Arama", ignoreCase = true)) "Aramaya" else en)
            put(si.lowercase(), if (en.equals("Arama", ignoreCase = true)) "Aramaya" else en)
        }
    }

    private val siByKey: Map<String, String> = buildMap {
        for ((en, si) in EXACT_PAIRS) {
            put(en.lowercase(), si)
            put(si.lowercase(), si)
        }
    }

    private val cache = ConcurrentHashMap<String, String>()
    private val inFlight = ConcurrentHashMap.newKeySet<String>()
    private val failedUntil = ConcurrentHashMap<String, Long>()
    private val listeners = CopyOnWriteArrayList<() -> Unit>()

    private val mainHandler = Handler(Looper.getMainLooper())
    private val executor = Executors.newFixedThreadPool(2)

    @Volatile
    private var initialized = false

    @Volatile
    private var dbRef: SQLiteDatabase? = null

    @Volatile
    private var notifyPending = false

    private val notifyRunnable = Runnable {
        notifyPending = false
        for (l in listeners) {
            try {
                l()
            } catch (_: Exception) {
                // Ignore listener errors from closing dialogs
            }
        }
    }

    fun init(context: Context, db: SQLiteDatabase) {
        dbRef = db
        if (initialized) return
        synchronized(this) {
            if (initialized) return
            try {
                ensureCacheTable(db)
                db.rawQuery(
                    "SELECT src_text, target_lang, translated_text FROM $CACHE_TABLE",
                    null
                ).use { c ->
                    while (c.moveToNext()) {
                        val src = c.getString(0) ?: continue
                        val tl = c.getString(1) ?: continue
                        val tr = c.getString(2) ?: continue
                        if (tr.isNotBlank()) {
                            cache[cacheKey(tl, src)] = tr
                        }
                    }
                }
            } catch (_: Exception) {
                // Cache is best-effort; continue gracefully
            }
            initialized = true
        }
    }

    fun ensureCacheTable(db: SQLiteDatabase) {
        db.execSQL(
            """
            CREATE TABLE IF NOT EXISTS $CACHE_TABLE (
                src_text TEXT NOT NULL,
                target_lang TEXT NOT NULL,
                translated_text TEXT NOT NULL,
                updated_at INTEGER NOT NULL,
                PRIMARY KEY (src_text, target_lang)
            )
            """.trimIndent()
        )
    }

    fun addListener(listener: () -> Unit) {
        listeners.addIfAbsent(listener)
    }

    fun removeListener(listener: () -> Unit) {
        listeners.remove(listener)
    }

    /**
     * Returns the best display text for [raw] in the app's active language.
     * Always returns synchronously (offline preset -> cache -> original), and queues
     * a background online lookup if needed.
     */
    fun display(context: Context, raw: String?): String {
        val trimmed = raw?.trim().orEmpty()
        if (trimmed.isEmpty()) return ""
        val targetLang = LocaleHelper.getLanguage(context)
        return displayForLang(trimmed, targetLang)
    }

    fun displayForLang(raw: String?, targetLang: String): String {
        val trimmed = raw?.trim().orEmpty()
        if (trimmed.isEmpty()) return ""

        // 1. Offline exact preset/dropdown mapping (instant, works offline)
        val lower = trimmed.lowercase()
        val presetHit = if (targetLang == "si") siByKey[lower] else enByKey[lower]
        if (presetHit != null) return presetHit

        // 2. Determine whether translation is needed at all
        val sourceLang = detectNeededSourceLang(trimmed, targetLang) ?: return trimmed

        // 3. In-memory cache hit
        val key = cacheKey(targetLang, trimmed)
        val cached = cache[key]
        if (cached != null) return cached

        // 4. Cooldown check + deduped background fetch
        val now = System.currentTimeMillis()
        val cooldown = failedUntil[key]
        if (cooldown != null && now < cooldown) {
            return trimmed
        }
        if (!inFlight.add(key)) {
            return trimmed
        }

        executor.execute {
            try {
                val translated = fetchOnlineTranslation(trimmed, sourceLang, targetLang)
                if (!translated.isNullOrBlank() && translated != trimmed) {
                    cache[key] = translated
                    failedUntil.remove(key)
                    persistCacheEntry(trimmed, targetLang, translated, System.currentTimeMillis())
                    scheduleNotify()
                } else {
                    failedUntil[key] = System.currentTimeMillis() + FAIL_COOLDOWN_MS
                }
            } catch (_: Exception) {
                failedUntil[key] = System.currentTimeMillis() + FAIL_COOLDOWN_MS
            } finally {
                inFlight.remove(key)
            }
        }
        return trimmed
    }

    internal fun detectNeededSourceLang(trimmed: String, targetLang: String): String? {
        if (trimmed.length < 2 || trimmed.length > MAX_TEXT_LEN) return null
        if (trimmed.contains('@') && trimmed.contains('.')) return null
        if (DATE_REGEX.matches(trimmed)) return null
        if (NUM_UNIT_REGEX.matches(trimmed)) return null

        val hasSi = hasSinhala(trimmed)
        val hasLat = hasLatinLetter(trimmed)
        return when (targetLang) {
            "en" -> if (hasSi) "si" else null
            "si" -> if (hasLat && !hasSi) "en" else null
            else -> null
        }
    }

    private fun hasSinhala(s: String): Boolean {
        for (ch in s) {
            if (ch in '\u0D80'..'\u0DFF') return true
        }
        return false
    }

    private fun hasLatinLetter(s: String): Boolean {
        for (ch in s) {
            if (ch in 'A'..'Z' || ch in 'a'..'z') return true
        }
        return false
    }

    private fun cacheKey(targetLang: String, srcText: String): String = "$targetLang\u0000$srcText"

    private fun persistCacheEntry(src: String, targetLang: String, translated: String, updatedAt: Long) {
        val db = dbRef ?: return
        try {
            val cv = ContentValues().apply {
                put("src_text", src)
                put("target_lang", targetLang)
                put("translated_text", translated)
                put("updated_at", updatedAt)
            }
            db.insertWithOnConflict(CACHE_TABLE, null, cv, SQLiteDatabase.CONFLICT_REPLACE)
        } catch (_: Exception) {
            // Non-fatal cache write error
        }
    }

    private fun scheduleNotify() {
        mainHandler.post {
            if (!notifyPending) {
                notifyPending = true
                mainHandler.postDelayed(notifyRunnable, NOTIFY_DEBOUNCE_MS)
            }
        }
    }

    private fun fetchOnlineTranslation(text: String, sourceLang: String, targetLang: String): String? {
        return fetchGoogleGtx(text, sourceLang, targetLang)
            ?: fetchMyMemory(text, sourceLang, targetLang)
    }

    private fun fetchGoogleGtx(text: String, sourceLang: String, targetLang: String): String? {
        val q = URLEncoder.encode(text, StandardCharsets.UTF_8.name())
        val url = "https://translate.googleapis.com/translate_a/single?client=gtx&sl=$sourceLang&tl=$targetLang&dt=t&q=$q"
        val body = httpGet(url) ?: return null
        return parseGoogleGtxResponse(body)
    }

    private fun fetchMyMemory(text: String, sourceLang: String, targetLang: String): String? {
        val q = URLEncoder.encode(text, StandardCharsets.UTF_8.name())
        val pair = URLEncoder.encode("$sourceLang|$targetLang", StandardCharsets.UTF_8.name())
        val url = "https://api.mymemory.translated.net/get?q=$q&langpair=$pair"
        val body = httpGet(url) ?: return null
        return parseMyMemoryResponse(body)
    }

    private fun httpGet(urlStr: String): String? {
        var conn: HttpURLConnection? = null
        return try {
            conn = (URL(urlStr).openConnection() as HttpURLConnection).apply {
                requestMethod = "GET"
                connectTimeout = CONNECT_TIMEOUT_MS
                readTimeout = READ_TIMEOUT_MS
                setRequestProperty("User-Agent", "PaddyStore/1.16")
            }
            if (conn.responseCode != HttpURLConnection.HTTP_OK) return null
            conn.inputStream.bufferedReader(StandardCharsets.UTF_8).use { it.readText() }
        } catch (_: Exception) {
            null
        } finally {
            conn?.disconnect()
        }
    }

    internal fun parseGoogleGtxResponse(body: String): String? {
        return try {
            val root = JSONArray(body)
            val sentences = root.optJSONArray(0) ?: return null
            val sb = StringBuilder()
            for (i in 0 until sentences.length()) {
                val seg = sentences.optJSONArray(i) ?: continue
                val chunk = seg.optString(0, "")
                if (chunk.isNotEmpty()) sb.append(chunk)
            }
            sb.toString().trim().takeIf { it.isNotEmpty() }
        } catch (_: Exception) {
            null
        }
    }

    internal fun parseMyMemoryResponse(body: String): String? {
        return try {
            val root = JSONObject(body)
            if (root.optInt("responseStatus", 0) != 200) return null
            val data = root.optJSONObject("responseData") ?: return null
            val text = data.optString("translatedText", "").trim()
            if (text.isEmpty() || text.contains("MYMEMORY WARNING", ignoreCase = true) ||
                text.contains("PLEASE SELECT TWO DISTINCT", ignoreCase = true)
            ) {
                null
            } else {
                text
            }
        } catch (_: Exception) {
            null
        }
    }
}
