package com.temple.paddystore.backup

import com.temple.paddystore.data.BackupSnapshot
import com.temple.paddystore.model.Commodity
import com.temple.paddystore.model.LedgerEntry
import com.temple.paddystore.model.LedgerKind
import com.temple.paddystore.model.MillingRecord
import com.temple.paddystore.model.OpResult
import com.temple.paddystore.util.Validation
import org.json.JSONArray
import org.json.JSONObject
import java.nio.charset.StandardCharsets
import java.security.MessageDigest
import java.time.LocalDateTime
import java.time.format.DateTimeFormatter
import java.util.Locale
import kotlin.math.abs

/**
 * Serializes store snapshots to JSON with a deterministic SHA-256 integrity checksum
 * and strictly validates the entire backup payload before any database write.
 */
object BackupCodec {
    private const val APP_ID = "PaddyStore"
    private const val FORMAT_VERSION = 2
    const val MAX_BACKUP_BYTES = 16 * 1024 * 1024

    fun encode(snapshot: BackupSnapshot): String {
        val sortedMillings = snapshot.millings.sortedBy { it.id }
        val sortedLedger = snapshot.ledgerEntries.sortedBy { it.id }

        val checksum = computeChecksum(FORMAT_VERSION, sortedMillings, sortedLedger)

        val root = JSONObject()
        root.put("app", APP_ID)
        root.put("version", FORMAT_VERSION)
        root.put("exported_at", LocalDateTime.now().format(DateTimeFormatter.ISO_LOCAL_DATE_TIME))
        root.put("checksum_sha256", checksum)

        val millingArr = JSONArray()
        for (m in sortedMillings) {
            millingArr.put(
                JSONObject().apply {
                    put("id", m.id)
                    put("date", m.date)
                    put("paddy_kg", Validation.roundKg(m.paddyKg))
                    put("paddy_bags", m.paddyBags)
                    put("rice_kg", Validation.roundKg(m.riceKg))
                    put("broken_kg", Validation.roundKg(m.brokenKg))
                    put("husk_bags", m.huskBags)
                    put("service_done", if (m.serviceDone) 1 else 0)
                }
            )
        }
        root.put("milling", millingArr)

        val ledgerArr = JSONArray()
        for (e in sortedLedger) {
            ledgerArr.put(
                JSONObject().apply {
                    put("id", e.id)
                    put("date", e.date)
                    put("commodity", e.commodity.dbValue)
                    put("delta_kg", Validation.roundKg(e.deltaKg))
                    put("delta_bags", e.deltaBags)
                    put("kind", e.kind.dbValue)
                    put("variety", e.variety ?: JSONObject.NULL)
                    put("harvest_date", e.harvestDate ?: JSONObject.NULL)
                    put("destination", e.destination ?: JSONObject.NULL)
                    put("note", e.note ?: JSONObject.NULL)
                    put("milling_id", e.millingId ?: JSONObject.NULL)
                    put("donor_name", e.donorName ?: JSONObject.NULL)
                    put("donor_phone", e.donorPhone ?: JSONObject.NULL)
                    put("donor_address", e.donorAddress ?: JSONObject.NULL)
                }
            )
        }
        root.put("ledger", ledgerArr)

        return root.toString(2)
    }

    fun decodeAndValidate(rawJson: String): OpResult<BackupSnapshot> {
        if (rawJson.isBlank()) {
            return OpResult.Error("Backup file is empty.")
        }
        if (rawJson.toByteArray(StandardCharsets.UTF_8).size > MAX_BACKUP_BYTES) {
            return OpResult.Error("Backup file is too large.")
        }

        val root = try {
            JSONObject(rawJson)
        } catch (_: Exception) {
            return OpResult.Error("Invalid backup file: not valid JSON.")
        }

        if (root.optString("app", "") != APP_ID) {
            return OpResult.Error("Invalid backup file: not a Paddy Store backup.")
        }
        val version = root.optInt("version", -1)
        if (version != 1 && version != FORMAT_VERSION) {
            return OpResult.Error("Unsupported backup version ($version).")
        }

        val expectedChecksum = root.optString("checksum_sha256", "").lowercase(Locale.US)
        if (expectedChecksum.length != 64) {
            return OpResult.Error("Backup integrity check failed: missing or invalid checksum.")
        }

        val millingArr = root.optJSONArray("milling")
            ?: return OpResult.Error("Invalid backup file: missing 'milling' table.")
        val ledgerArr = root.optJSONArray("ledger")
            ?: return OpResult.Error("Invalid backup file: missing 'ledger' table.")

        val millings = ArrayList<MillingRecord>(millingArr.length())
        val millingIds = HashSet<Long>(millingArr.length())

        for (i in 0 until millingArr.length()) {
            val obj = millingArr.optJSONObject(i)
                ?: return OpResult.Error("Invalid milling record at index $i.")
            val parsed = parseMillingObj(obj, i)
            if (parsed is OpResult.Error) return parsed
            val rec = (parsed as OpResult.Success).data
            if (!millingIds.add(rec.id)) {
                return OpResult.Error("Invalid backup: duplicate milling id ${rec.id}.")
            }
            millings.add(rec)
        }

        val ledgerEntries = ArrayList<LedgerEntry>(ledgerArr.length())
        val ledgerIds = HashSet<Long>(ledgerArr.length())

        for (i in 0 until ledgerArr.length()) {
            val obj = ledgerArr.optJSONObject(i)
                ?: return OpResult.Error("Invalid ledger record at index $i.")
            val parsed = parseLedgerObj(obj, i, version)
            if (parsed is OpResult.Error) return parsed
            val entry = (parsed as OpResult.Success).data
            if (!ledgerIds.add(entry.id)) {
                return OpResult.Error("Invalid backup: duplicate ledger id ${entry.id}.")
            }
            ledgerEntries.add(entry)
        }

        val sortedMillings = millings.sortedBy { it.id }
        val sortedLedger = ledgerEntries.sortedBy { it.id }

        val actualChecksum = computeChecksum(version, sortedMillings, sortedLedger)
        if (!constantTimeEquals(expectedChecksum, actualChecksum)) {
            return OpResult.Error("Backup file has been modified or tampered with (checksum mismatch). Existing data kept untouched.")
        }

        val semanticError = validateSemantics(sortedMillings, sortedLedger)
        if (semanticError != null) {
            return OpResult.Error(semanticError)
        }

        return OpResult.Success(BackupSnapshot(millings = sortedMillings, ledgerEntries = sortedLedger))
    }

    private fun parseMillingObj(obj: JSONObject, index: Int): OpResult<MillingRecord> {
        val id = optStrictLong(obj, "id")
            ?: return OpResult.Error("Invalid milling id at row $index.")
        if (id <= 0L) return OpResult.Error("Invalid milling id ($id) at row $index.")

        val date = obj.optString("date", "")
        if (!Validation.isValidIsoDate(date)) {
            return OpResult.Error("Invalid milling date at row $index.")
        }

        val paddyKg = optFiniteDouble(obj, "paddy_kg")
            ?: return OpResult.Error("Invalid milling paddy_kg at row $index.")
        val paddyBags = optStrictLong(obj, "paddy_bags")
            ?: return OpResult.Error("Invalid milling paddy_bags at row $index.")
        val riceKg = optFiniteDouble(obj, "rice_kg")
            ?: return OpResult.Error("Invalid milling rice_kg at row $index.")
        val brokenKg = optFiniteDouble(obj, "broken_kg")
            ?: return OpResult.Error("Invalid milling broken_kg at row $index.")
        val huskBags = optStrictLong(obj, "husk_bags")
            ?: return OpResult.Error("Invalid milling husk_bags at row $index.")

        if (paddyKg <= 0.0 || paddyKg > Validation.MAX_KG) {
            return OpResult.Error("Out-of-range milling paddy_kg at row $index.")
        }
        if (paddyBags <= 0L || paddyBags > Validation.MAX_BAGS) {
            return OpResult.Error("Out-of-range milling paddy_bags at row $index.")
        }
        if (riceKg <= 0.0 || riceKg > Validation.MAX_KG) {
            return OpResult.Error("Out-of-range milling rice_kg at row $index.")
        }
        if (brokenKg < 0.0 || brokenKg > Validation.MAX_KG) {
            return OpResult.Error("Out-of-range milling broken_kg at row $index.")
        }
        if (huskBags < 0L || huskBags > Validation.MAX_BAGS) {
            return OpResult.Error("Out-of-range milling husk_bags at row $index.")
        }

        val serviceVal = obj.opt("service_done")
        val serviceDone = when (serviceVal) {
            is Number -> when (serviceVal.toInt()) {
                0 -> false
                1 -> true
                else -> return OpResult.Error("Invalid milling service_done at row $index.")
            }
            is Boolean -> serviceVal
            else -> return OpResult.Error("Invalid milling service_done at row $index.")
        }

        return OpResult.Success(
            MillingRecord(
                id = id,
                date = date,
                paddyKg = Validation.roundKg(paddyKg),
                paddyBags = paddyBags,
                riceKg = Validation.roundKg(riceKg),
                brokenKg = Validation.roundKg(brokenKg),
                huskBags = huskBags,
                serviceDone = serviceDone
            )
        )
    }

    private fun parseLedgerObj(obj: JSONObject, index: Int, version: Int): OpResult<LedgerEntry> {
        val id = optStrictLong(obj, "id")
            ?: return OpResult.Error("Invalid ledger id at row $index.")
        if (id <= 0L) return OpResult.Error("Invalid ledger id ($id) at row $index.")

        val date = obj.optString("date", "")
        if (!Validation.isValidIsoDate(date)) {
            return OpResult.Error("Invalid ledger date at row $index.")
        }

        val commodity = Commodity.fromDb(obj.optString("commodity", ""))
            ?: return OpResult.Error("Unknown commodity in ledger row $index.")
        val kind = LedgerKind.fromDb(obj.optString("kind", ""))
            ?: return OpResult.Error("Unknown ledger kind in row $index.")

        val deltaKg = optFiniteDouble(obj, "delta_kg")
            ?: return OpResult.Error("Invalid delta_kg in ledger row $index.")
        val deltaBags = optStrictLong(obj, "delta_bags")
            ?: return OpResult.Error("Invalid delta_bags in ledger row $index.")

        if (abs(deltaKg) > Validation.MAX_KG || abs(deltaBags) > Validation.MAX_BAGS) {
            return OpResult.Error("Out-of-range ledger delta in row $index.")
        }

        val harvestDate = optNullableString(obj, "harvest_date")
        if (harvestDate != null && !Validation.isValidIsoDate(harvestDate)) {
            return OpResult.Error("Invalid harvest_date in ledger row $index.")
        }

        val millingId = if (!obj.has("milling_id") || obj.isNull("milling_id")) {
            null
        } else {
            optStrictLong(obj, "milling_id")
                ?: return OpResult.Error("Invalid milling_id in ledger row $index.")
        }

        return OpResult.Success(
            LedgerEntry(
                id = id,
                date = date,
                commodity = commodity,
                deltaKg = Validation.roundKg(deltaKg),
                deltaBags = deltaBags,
                kind = kind,
                variety = optNullableString(obj, "variety"),
                harvestDate = harvestDate,
                destination = optNullableString(obj, "destination"),
                note = optNullableString(obj, "note"),
                millingId = millingId,
                donorName = if (version >= 2) optNullableString(obj, "donor_name") else null,
                donorPhone = if (version >= 2) optNullableString(obj, "donor_phone") else null,
                donorAddress = if (version >= 2) optNullableString(obj, "donor_address") else null
            )
        )
    }

    private fun validateSemantics(
        millings: List<MillingRecord>,
        ledger: List<LedgerEntry>
    ): String? {
        val millingById = millings.associateBy { it.id }
        val ledgerByMillingId = HashMap<Long, MutableList<LedgerEntry>>()

        var paddyKg = 0.0
        var paddyBags = 0L
        var riceKg = 0.0
        var brokenKg = 0.0
        var huskBags = 0L

        for (e in ledger) {
            // Verify kind/commodity/milling_id pairing
            when (e.kind) {
                LedgerKind.PADDY_IN -> {
                    if (e.commodity != Commodity.PADDY || e.deltaKg <= 0.0 || e.deltaBags <= 0L || e.millingId != null) {
                        return "Invalid PADDY_IN ledger entry #${e.id}."
                    }
                }
                LedgerKind.RICE_IN -> {
                    if (e.commodity != Commodity.RICE || e.deltaKg <= 0.0 || e.deltaBags < 0L || e.millingId != null) {
                        return "Invalid RICE_IN ledger entry #${e.id}."
                    }
                }
                LedgerKind.RICE_OUT -> {
                    if (e.commodity != Commodity.RICE || e.deltaKg >= 0.0 || e.deltaBags != 0L || e.millingId != null) {
                        return "Invalid RICE_OUT ledger entry #${e.id}."
                    }
                }
                LedgerKind.BROKEN_OUT -> {
                    if (e.commodity != Commodity.BROKEN || e.deltaKg >= 0.0 || e.deltaBags != 0L || e.millingId != null) {
                        return "Invalid BROKEN_OUT ledger entry #${e.id}."
                    }
                }
                LedgerKind.HUSK_OUT -> {
                    if (e.commodity != Commodity.HUSK || e.deltaKg != 0.0 || e.deltaBags >= 0L || e.millingId != null) {
                        return "Invalid HUSK_OUT ledger entry #${e.id}."
                    }
                }
                LedgerKind.MILLING_PADDY_OUT -> {
                    if (e.commodity != Commodity.PADDY || e.millingId == null || !millingById.containsKey(e.millingId)) {
                        return "Orphaned or invalid MILLING_PADDY_OUT entry #${e.id}."
                    }
                }
                LedgerKind.MILLING_RICE_IN -> {
                    if (e.commodity != Commodity.RICE || e.millingId == null || !millingById.containsKey(e.millingId)) {
                        return "Orphaned or invalid MILLING_RICE_IN entry #${e.id}."
                    }
                }
                LedgerKind.MILLING_BROKEN_IN -> {
                    if (e.commodity != Commodity.BROKEN || e.millingId == null || !millingById.containsKey(e.millingId)) {
                        return "Orphaned or invalid MILLING_BROKEN_IN entry #${e.id}."
                    }
                }
                LedgerKind.MILLING_HUSK_IN -> {
                    if (e.commodity != Commodity.HUSK || e.millingId == null || !millingById.containsKey(e.millingId)) {
                        return "Orphaned or invalid MILLING_HUSK_IN entry #${e.id}."
                    }
                }
                LedgerKind.CORRECTION -> {
                    if (e.millingId != null) {
                        return "Invalid CORRECTION entry #${e.id} with milling_id."
                    }
                }
            }

            if (e.millingId != null) {
                ledgerByMillingId.getOrPut(e.millingId) { ArrayList(4) }.add(e)
            }

            when (e.commodity) {
                Commodity.PADDY -> {
                    paddyKg = Validation.roundKg(paddyKg + e.deltaKg)
                    paddyBags += e.deltaBags
                }
                Commodity.RICE -> riceKg = Validation.roundKg(riceKg + e.deltaKg)
                Commodity.BROKEN -> brokenKg = Validation.roundKg(brokenKg + e.deltaKg)
                Commodity.HUSK -> huskBags += e.deltaBags
            }
        }

        // Verify every milling has its exact 4 matching ledger rows
        for (m in millings) {
            val rows = ledgerByMillingId[m.id]
                ?: return "Milling #${m.id} is missing its ledger entries."
            if (rows.size != 4) {
                return "Milling #${m.id} does not have exactly 4 ledger entries."
            }
            val pOut = rows.firstOrNull { it.kind == LedgerKind.MILLING_PADDY_OUT }
                ?: return "Milling #${m.id} missing MILLING_PADDY_OUT entry."
            val rIn = rows.firstOrNull { it.kind == LedgerKind.MILLING_RICE_IN }
                ?: return "Milling #${m.id} missing MILLING_RICE_IN entry."
            val bIn = rows.firstOrNull { it.kind == LedgerKind.MILLING_BROKEN_IN }
                ?: return "Milling #${m.id} missing MILLING_BROKEN_IN entry."
            val hIn = rows.firstOrNull { it.kind == LedgerKind.MILLING_HUSK_IN }
                ?: return "Milling #${m.id} missing MILLING_HUSK_IN entry."

            if (abs(pOut.deltaKg + m.paddyKg) > Validation.EPSILON ||
                pOut.deltaBags != -m.paddyBags ||
                abs(rIn.deltaKg - m.riceKg) > Validation.EPSILON ||
                abs(bIn.deltaKg - m.brokenKg) > Validation.EPSILON ||
                hIn.deltaBags != m.huskBags ||
                pOut.date != m.date || rIn.date != m.date || bIn.date != m.date || hIn.date != m.date
            ) {
                return "Milling #${m.id} totals do not match its ledger entries."
            }
        }

        if (paddyKg < -Validation.EPSILON || paddyBags < 0L ||
            riceKg < -Validation.EPSILON || brokenKg < -Validation.EPSILON || huskBags < 0L
        ) {
            return "Invalid backup: total stock would be negative."
        }
        return null
    }

    private fun computeChecksum(
        version: Int,
        millings: List<MillingRecord>,
        ledger: List<LedgerEntry>
    ): String {
        val md = MessageDigest.getInstance("SHA-256")
        val sb = StringBuilder(256 + (millings.size + ledger.size) * 64)
        sb.append(APP_ID).append('|').append(version).append('|')
            .append(millings.size).append('|').append(ledger.size).append('\n')

        for (m in millings) {
            sb.append("M|")
                .append(m.id).append('|')
                .append(m.date).append('|')
                .append(Validation.roundKg(m.paddyKg)).append('|')
                .append(m.paddyBags).append('|')
                .append(Validation.roundKg(m.riceKg)).append('|')
                .append(Validation.roundKg(m.brokenKg)).append('|')
                .append(m.huskBags).append('|')
                .append(if (m.serviceDone) 1 else 0).append('\n')
        }
        for (e in ledger) {
            sb.append("L|")
                .append(e.id).append('|')
                .append(e.date).append('|')
                .append(e.commodity.dbValue).append('|')
                .append(Validation.roundKg(e.deltaKg)).append('|')
                .append(e.deltaBags).append('|')
                .append(e.kind.dbValue).append('|')
                .append(escapeField(e.variety)).append('|')
                .append(escapeField(e.harvestDate)).append('|')
                .append(escapeField(e.destination)).append('|')
                .append(escapeField(e.note)).append('|')
                .append(e.millingId?.toString() ?: "~")
            if (version >= 2) {
                sb.append('|').append(escapeField(e.donorName))
                    .append('|').append(escapeField(e.donorPhone))
                    .append('|').append(escapeField(e.donorAddress))
            }
            sb.append('\n')
        }

        val digest = md.digest(sb.toString().toByteArray(StandardCharsets.UTF_8))
        return digest.joinToString("") { "%02x".format(it) }
    }

    private fun escapeField(value: String?): String {
        if (value == null) return "~"
        return value.replace("\\", "\\\\")
            .replace("|", "\\p")
            .replace("\n", "\\n")
    }

    private fun constantTimeEquals(a: String, b: String): Boolean {
        if (a.length != b.length) return false
        var diff = 0
        for (i in a.indices) {
            diff = diff or (a[i].code xor b[i].code)
        }
        return diff == 0
    }

    private fun optStrictLong(obj: JSONObject, key: String): Long? {
        if (!obj.has(key) || obj.isNull(key)) return null
        val v = obj.opt(key) ?: return null
        return when (v) {
            is Long -> v
            is Int -> v.toLong()
            is Number -> {
                val d = v.toDouble()
                if (!d.isFinite() || d % 1.0 != 0.0) null else v.toLong()
            }
            else -> null
        }
    }

    private fun optFiniteDouble(obj: JSONObject, key: String): Double? {
        if (!obj.has(key) || obj.isNull(key)) return null
        val v = obj.opt(key) ?: return null
        return if (v is Number) {
            val d = v.toDouble()
            if (d.isFinite()) d else null
        } else null
    }

    private fun optNullableString(obj: JSONObject, key: String): String? {
        if (!obj.has(key) || obj.isNull(key)) return null
        val s = obj.opt(key) as? String ?: return null
        return s.trim().ifEmpty { null }
    }
}
