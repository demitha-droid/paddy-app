package com.temple.paddystore.backup

import com.temple.paddystore.data.BackupSnapshot
import com.temple.paddystore.model.AramayaRiceNeed
import com.temple.paddystore.model.Commodity
import com.temple.paddystore.model.LedgerEntry
import com.temple.paddystore.model.LedgerKind
import com.temple.paddystore.model.MeterReading
import com.temple.paddystore.model.MillingRecord
import com.temple.paddystore.model.NoticePriority
import com.temple.paddystore.model.NoticeStatus
import com.temple.paddystore.model.OpResult
import com.temple.paddystore.model.StoreNotice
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
 * Supports reading legacy v1/v2 backups as well as v3 backups with nullable optional fields,
 * milling date ranges, varieties, and kWh meter readings.
 */
object BackupCodec {
    private const val APP_ID = "PaddyStore"
    private const val FORMAT_VERSION = 9
    const val MAX_BACKUP_BYTES = 16 * 1024 * 1024

    fun encode(snapshot: BackupSnapshot): String {
        val sortedMillings = snapshot.millings.sortedBy { it.id }
        val sortedLedger = snapshot.ledgerEntries.sortedBy { it.id }
        val sortedNotices = snapshot.notices.sortedBy { it.id }
        val sortedMeters = snapshot.meterReadings.sortedBy { it.id }
        val sortedAramaya = snapshot.aramayaNeeds.sortedBy { it.id }

        val checksum = computeChecksum(
            FORMAT_VERSION,
            sortedMillings,
            sortedLedger,
            sortedNotices,
            sortedMeters,
            sortedAramaya
        )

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
                    put("date", m.date ?: JSONObject.NULL)
                    put("end_date", m.endDate ?: JSONObject.NULL)
                    put("variety", m.variety ?: JSONObject.NULL)
                    put("paddy_kg", m.paddyKg?.let { Validation.roundKg(it) } ?: JSONObject.NULL)
                    put("paddy_bags", m.paddyBags ?: JSONObject.NULL)
                    put("rice_kg", m.riceKg?.let { Validation.roundKg(it) } ?: JSONObject.NULL)
                    put("broken_kg", m.brokenKg?.let { Validation.roundKg(it) } ?: JSONObject.NULL)
                    put("husk_bags", m.huskBags ?: JSONObject.NULL)
                    put("meter_start", m.meterStart?.let { Validation.roundKg(it) } ?: JSONObject.NULL)
                    put("meter_end", m.meterEnd?.let { Validation.roundKg(it) } ?: JSONObject.NULL)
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
                    put("date", e.date ?: JSONObject.NULL)
                    put("commodity", e.commodity.dbValue)
                    put("delta_kg", e.deltaKg?.let { Validation.roundKg(it) } ?: JSONObject.NULL)
                    put("delta_bags", e.deltaBags ?: JSONObject.NULL)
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

        val noticesArr = JSONArray()
        for (n in sortedNotices) {
            noticesArr.put(
                JSONObject().apply {
                    put("id", n.id)
                    put("title", n.title)
                    put("note", n.note ?: JSONObject.NULL)
                    put("priority", n.priority.dbValue)
                    put("status", n.status.dbValue)
                    put("created_by", n.createdBy ?: JSONObject.NULL)
                    put("created_at", n.createdAt)
                    put("updated_at", n.updatedAt)
                    put("resolved_by", n.resolvedBy ?: JSONObject.NULL)
                    put("resolved_at", n.resolvedAt ?: JSONObject.NULL)
                    put("resolved_note", n.resolvedNote ?: JSONObject.NULL)
                }
            )
        }
        root.put("notices", noticesArr)

        val meterArr = JSONArray()
        for (mr in sortedMeters) {
            meterArr.put(
                JSONObject().apply {
                    put("id", mr.id)
                    put("start_date", mr.startDate)
                    put("end_date", mr.endDate ?: JSONObject.NULL)
                    put("meter_start", mr.meterStart?.let { Validation.roundKg(it) } ?: JSONObject.NULL)
                    put("meter_end", mr.meterEnd?.let { Validation.roundKg(it) } ?: JSONObject.NULL)
                    put("kwh", Validation.roundKg(mr.kwh))
                    put("rice_kg", mr.riceKg?.let { Validation.roundKg(it) } ?: JSONObject.NULL)
                    put("note", mr.note ?: JSONObject.NULL)
                    put("updated_at", mr.updatedAt)
                }
            )
        }
        root.put("meter_readings", meterArr)

        val aramayaArr = JSONArray()
        for (an in sortedAramaya) {
            aramayaArr.put(
                JSONObject().apply {
                    put("id", an.id)
                    put("kg", Validation.roundKg(an.kg))
                    put("date", an.date ?: JSONObject.NULL)
                    put("note", an.note ?: JSONObject.NULL)
                    put("updated_at", an.updatedAt)
                    put("status", an.status.dbValue)
                    put("priority", an.priority.dbValue)
                    put("due_date", an.dueDate ?: JSONObject.NULL)
                    put("variety", an.variety ?: JSONObject.NULL)
                    put("requested_by", an.requestedBy ?: JSONObject.NULL)
                    put("fulfilled_kg", an.fulfilledKg?.let { Validation.roundKg(it) } ?: JSONObject.NULL)
                    put("fulfilled_date", an.fulfilledDate ?: JSONObject.NULL)
                    put("fulfilled_by", an.fulfilledBy ?: JSONObject.NULL)
                    put("fulfilled_at", an.fulfilledAt ?: JSONObject.NULL)
                    put("fulfilled_note", an.fulfilledNote ?: JSONObject.NULL)
                }
            )
        }
        root.put("aramaya_needs", aramayaArr)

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
        if (version != 1 && version != 2 && version != 3 && version != 4 && version != 5 && version != 6 && version != 7 && version != 8 && version != FORMAT_VERSION) {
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
            val parsed = parseMillingObj(obj, i, version)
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
        val noticesList = ArrayList<StoreNotice>()
        val includesNotices = version >= 4

        if (includesNotices) {
            val noticesArr = root.optJSONArray("notices")
                ?: return OpResult.Error("Invalid backup file: missing 'notices' table.")
            val noticeIds = HashSet<String>(noticesArr.length())
            for (i in 0 until noticesArr.length()) {
                val obj = noticesArr.optJSONObject(i)
                    ?: return OpResult.Error("Invalid notice record at index $i.")
                val id = optNullableString(obj, "id")
                    ?: return OpResult.Error("Invalid notice id at row $i.")
                if (!noticeIds.add(id)) {
                    return OpResult.Error("Invalid backup: duplicate notice id $id.")
                }
                val title = optNullableString(obj, "title")
                    ?: return OpResult.Error("Invalid notice title at row $i.")
                if (title.length > 120) {
                    return OpResult.Error("Notice title too long at row $i.")
                }
                val note = optNullableString(obj, "note")
                if (note != null && note.length > 500) {
                    return OpResult.Error("Notice note too long at row $i.")
                }
                val createdAt = optStrictLong(obj, "created_at")
                    ?: return OpResult.Error("Invalid notice created_at at row $i.")
                val updatedAt = optStrictLong(obj, "updated_at")
                    ?: return OpResult.Error("Invalid notice updated_at at row $i.")
                val resolvedAt = if (!obj.has("resolved_at") || obj.isNull("resolved_at")) null
                else optStrictLong(obj, "resolved_at")
                    ?: return OpResult.Error("Invalid notice resolved_at at row $i.")
                val resolvedNote = if (version >= 8) {
                    optNullableString(obj, "resolved_note")?.also {
                        if (it.length > 500) {
                            return OpResult.Error("Notice resolved_note too long at row $i.")
                        }
                    }
                } else {
                    null
                }
                noticesList.add(
                    StoreNotice(
                        id = id,
                        title = title,
                        note = note,
                        priority = NoticePriority.fromDb(obj.optString("priority", "NORMAL")),
                        status = NoticeStatus.fromDb(obj.optString("status", "OPEN")),
                        createdBy = optNullableString(obj, "created_by"),
                        createdAt = createdAt,
                        updatedAt = updatedAt,
                        resolvedBy = optNullableString(obj, "resolved_by"),
                        resolvedAt = resolvedAt,
                        resolvedNote = resolvedNote
                    )
                )
            }
        }
        val sortedNotices = noticesList.sortedBy { it.id }

        val meterList = ArrayList<MeterReading>()
        val includesMeterReadings = version >= 5
        if (includesMeterReadings) {
            val meterArr = root.optJSONArray("meter_readings")
                ?: return OpResult.Error("Invalid backup file: missing 'meter_readings' table.")
            val meterIds = HashSet<String>(meterArr.length())
            for (i in 0 until meterArr.length()) {
                val obj = meterArr.optJSONObject(i)
                    ?: return OpResult.Error("Invalid meter reading record at index $i.")
                val id = optNullableString(obj, "id")
                    ?: return OpResult.Error("Invalid meter reading id at row $i.")
                if (!meterIds.add(id)) {
                    return OpResult.Error("Invalid backup: duplicate meter reading id $id.")
                }
                val startDate = optNullableString(obj, "start_date")
                    ?: return OpResult.Error("Invalid meter reading start_date at row $i.")
                if (!Validation.isValidIsoDate(startDate)) {
                    return OpResult.Error("Invalid meter reading start_date at row $i.")
                }
                val endDate = optNullableString(obj, "end_date")?.also {
                    if (!Validation.isValidIsoDate(it)) {
                        return OpResult.Error("Invalid meter reading end_date at row $i.")
                    }
                }
                val meterStart = optFiniteDouble(obj, "meter_start")
                val meterEnd = optFiniteDouble(obj, "meter_end")
                val kwh = optFiniteDouble(obj, "kwh")
                    ?: return OpResult.Error("Invalid meter reading kwh at row $i.")
                if (kwh <= 0.0 || kwh > Validation.MAX_KWH) {
                    return OpResult.Error("Invalid meter reading kwh value at row $i.")
                }
                val riceKg = if (version >= 7) {
                    optFiniteDouble(obj, "rice_kg")?.also {
                        if (it < 0.0 || it > Validation.MAX_KG) {
                            return OpResult.Error("Invalid meter reading rice_kg value at row $i.")
                        }
                    }?.let { Validation.roundKg(it) }
                } else {
                    null
                }
                val note = optNullableString(obj, "note")
                if (note != null && note.length > 300) {
                    return OpResult.Error("Meter reading note too long at row $i.")
                }
                val updatedAt = optStrictLong(obj, "updated_at") ?: 0L
                meterList.add(
                    MeterReading(
                        id = id,
                        startDate = startDate,
                        endDate = endDate,
                        meterStart = meterStart,
                        meterEnd = meterEnd,
                        kwh = Validation.roundKg(kwh),
                        riceKg = riceKg,
                        note = note,
                        updatedAt = updatedAt
                    )
                )
            }
        }
        val sortedMeters = meterList.sortedBy { it.id }

        val aramayaList = ArrayList<AramayaRiceNeed>()
        val includesAramayaNeeds = version >= 6
        if (includesAramayaNeeds) {
            val aramayaArr = root.optJSONArray("aramaya_needs")
                ?: return OpResult.Error("Invalid backup file: missing 'aramaya_needs' table.")
            val aramayaIds = HashSet<String>(aramayaArr.length())
            for (i in 0 until aramayaArr.length()) {
                val obj = aramayaArr.optJSONObject(i)
                    ?: return OpResult.Error("Invalid Aramaya rice need record at index $i.")
                val id = optNullableString(obj, "id")
                    ?: return OpResult.Error("Invalid Aramaya rice need id at row $i.")
                if (!aramayaIds.add(id)) {
                    return OpResult.Error("Invalid backup: duplicate Aramaya rice need id $id.")
                }
                val kg = optFiniteDouble(obj, "kg")
                    ?: return OpResult.Error("Invalid Aramaya rice need kg at row $i.")
                if (kg <= 0.0 || kg > Validation.MAX_KG) {
                    return OpResult.Error("Invalid Aramaya rice need kg value at row $i.")
                }
                val date = optNullableString(obj, "date")?.also {
                    if (!Validation.isValidIsoDate(it)) {
                        return OpResult.Error("Invalid Aramaya rice need date at row $i.")
                    }
                }
                val note = optNullableString(obj, "note")
                if (note != null && note.length > 200) {
                    return OpResult.Error("Aramaya rice need note too long at row $i.")
                }
                val updatedAt = optStrictLong(obj, "updated_at") ?: 0L
                val status = if (version >= 9) com.temple.paddystore.model.AramayaNeedStatus.fromDb(optNullableString(obj, "status")) else com.temple.paddystore.model.AramayaNeedStatus.OPEN
                val priority = if (version >= 9) NoticePriority.fromDb(optNullableString(obj, "priority")) else NoticePriority.NORMAL
                val dueDate = if (version >= 9) optNullableString(obj, "due_date")?.also {
                    if (!Validation.isValidIsoDate(it)) return OpResult.Error("Invalid Aramaya rice need due_date at row $i.")
                } else null
                val variety = if (version >= 9) optNullableString(obj, "variety") else null
                val requestedBy = if (version >= 9) optNullableString(obj, "requested_by") else null
                val fulfilledKg = if (version >= 9) optFiniteDouble(obj, "fulfilled_kg")?.let {
                    if (it < 0.0 || it > Validation.MAX_KG) return OpResult.Error("Invalid Aramaya fulfilled_kg at row $i.")
                    Validation.roundKg(it)
                } else null
                val fulfilledDate = if (version >= 9) optNullableString(obj, "fulfilled_date")?.also {
                    if (!Validation.isValidIsoDate(it)) return OpResult.Error("Invalid Aramaya fulfilled_date at row $i.")
                } else null
                val fulfilledBy = if (version >= 9) optNullableString(obj, "fulfilled_by") else null
                val fulfilledAt = if (version >= 9 && obj.has("fulfilled_at") && !obj.isNull("fulfilled_at")) {
                    optStrictLong(obj, "fulfilled_at")
                } else null
                val fulfilledNote = if (version >= 9) optNullableString(obj, "fulfilled_note")?.also {
                    if (it.length > 500) return OpResult.Error("Aramaya fulfilled_note too long at row $i.")
                } else null
                aramayaList.add(
                    AramayaRiceNeed(
                        id = id,
                        kg = Validation.roundKg(kg),
                        date = date,
                        note = note,
                        updatedAt = updatedAt,
                        status = status,
                        priority = priority,
                        dueDate = dueDate,
                        variety = variety,
                        requestedBy = requestedBy,
                        fulfilledKg = fulfilledKg,
                        fulfilledDate = fulfilledDate,
                        fulfilledBy = fulfilledBy,
                        fulfilledAt = fulfilledAt,
                        fulfilledNote = fulfilledNote
                    )
                )
            }
        }
        val sortedAramaya = aramayaList.sortedBy { it.id }

        val actualChecksum = computeChecksum(
            version,
            sortedMillings,
            sortedLedger,
            sortedNotices,
            sortedMeters,
            sortedAramaya
        )
        if (!constantTimeEquals(expectedChecksum, actualChecksum)) {
            return OpResult.Error("Backup file has been modified or tampered with (checksum mismatch). Existing data kept untouched.")
        }

        val semanticError = validateSemantics(sortedMillings, sortedLedger, version)
        if (semanticError != null) {
            return OpResult.Error(semanticError)
        }

        return OpResult.Success(
            BackupSnapshot(
                millings = sortedMillings,
                ledgerEntries = sortedLedger,
                notices = sortedNotices,
                includesNotices = includesNotices,
                meterReadings = sortedMeters,
                includesMeterReadings = includesMeterReadings,
                aramayaNeeds = sortedAramaya,
                includesAramayaNeeds = includesAramayaNeeds
            )
        )
    }

    private fun parseMillingObj(obj: JSONObject, index: Int, version: Int): OpResult<MillingRecord> {
        val id = optStrictLong(obj, "id")
            ?: return OpResult.Error("Invalid milling id at row $index.")
        if (id <= 0L) return OpResult.Error("Invalid milling id ($id) at row $index.")

        val date = if (version >= 3) {
            optNullableString(obj, "date")?.also {
                if (!Validation.isValidIsoDate(it)) return OpResult.Error("Invalid milling date at row $index.")
            }
        } else {
            val d = obj.optString("date", "")
            if (!Validation.isValidIsoDate(d)) return OpResult.Error("Invalid milling date at row $index.")
            d
        }

        val endDate = if (version >= 3) {
            optNullableString(obj, "end_date")?.also {
                if (!Validation.isValidIsoDate(it)) return OpResult.Error("Invalid milling end_date at row $index.")
            }
        } else {
            date
        }

        val variety = if (version >= 3) optNullableString(obj, "variety") else null

        val paddyKg = if (version >= 3 && (!obj.has("paddy_kg") || obj.isNull("paddy_kg"))) null else {
            optFiniteDouble(obj, "paddy_kg") ?: return OpResult.Error("Invalid milling paddy_kg at row $index.")
        }
        val paddyBags = if (version >= 3 && (!obj.has("paddy_bags") || obj.isNull("paddy_bags"))) null else {
            optStrictLong(obj, "paddy_bags") ?: return OpResult.Error("Invalid milling paddy_bags at row $index.")
        }
        val riceKg = if (version >= 3 && (!obj.has("rice_kg") || obj.isNull("rice_kg"))) null else {
            optFiniteDouble(obj, "rice_kg") ?: return OpResult.Error("Invalid milling rice_kg at row $index.")
        }
        val brokenKg = if (version >= 3 && (!obj.has("broken_kg") || obj.isNull("broken_kg"))) null else {
            optFiniteDouble(obj, "broken_kg") ?: return OpResult.Error("Invalid milling broken_kg at row $index.")
        }
        val huskBags = if (version >= 3 && (!obj.has("husk_bags") || obj.isNull("husk_bags"))) null else {
            optStrictLong(obj, "husk_bags") ?: return OpResult.Error("Invalid milling husk_bags at row $index.")
        }
        val meterStart = if (version >= 3 && (!obj.has("meter_start") || obj.isNull("meter_start"))) null else if (version >= 3) {
            optFiniteDouble(obj, "meter_start") ?: return OpResult.Error("Invalid milling meter_start at row $index.")
        } else null
        val meterEnd = if (version >= 3 && (!obj.has("meter_end") || obj.isNull("meter_end"))) null else if (version >= 3) {
            optFiniteDouble(obj, "meter_end") ?: return OpResult.Error("Invalid milling meter_end at row $index.")
        } else null

        if (version < 3) {
            if (paddyKg!! <= 0.0 || paddyKg > Validation.MAX_KG) return OpResult.Error("Out-of-range milling paddy_kg at row $index.")
            if (paddyBags!! <= 0L || paddyBags > Validation.MAX_BAGS) return OpResult.Error("Out-of-range milling paddy_bags at row $index.")
            if (riceKg!! <= 0.0 || riceKg > Validation.MAX_KG) return OpResult.Error("Out-of-range milling rice_kg at row $index.")
        } else {
            if (paddyKg != null && (paddyKg < 0.0 || paddyKg > Validation.MAX_KG)) return OpResult.Error("Out-of-range milling paddy_kg at row $index.")
            if (paddyBags != null && (paddyBags < 0L || paddyBags > Validation.MAX_BAGS)) return OpResult.Error("Out-of-range milling paddy_bags at row $index.")
            if (riceKg != null && (riceKg < 0.0 || riceKg > Validation.MAX_KG)) return OpResult.Error("Out-of-range milling rice_kg at row $index.")
        }
        if (brokenKg != null && (brokenKg < 0.0 || brokenKg > Validation.MAX_KG)) {
            return OpResult.Error("Out-of-range milling broken_kg at row $index.")
        }
        if (huskBags != null && (huskBags < 0L || huskBags > Validation.MAX_BAGS)) {
            return OpResult.Error("Out-of-range milling husk_bags at row $index.")
        }
        if (meterStart != null && (meterStart < 0.0 || meterStart > Validation.MAX_KWH)) {
            return OpResult.Error("Out-of-range milling meter_start at row $index.")
        }
        if (meterEnd != null && (meterEnd < 0.0 || meterEnd > Validation.MAX_KWH)) {
            return OpResult.Error("Out-of-range milling meter_end at row $index.")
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
                endDate = endDate,
                variety = variety,
                paddyKg = paddyKg?.let { Validation.roundKg(it) },
                paddyBags = paddyBags,
                riceKg = riceKg?.let { Validation.roundKg(it) },
                brokenKg = brokenKg?.let { Validation.roundKg(it) },
                huskBags = huskBags,
                meterStart = meterStart?.let { Validation.roundKg(it) },
                meterEnd = meterEnd?.let { Validation.roundKg(it) },
                serviceDone = serviceDone
            )
        )
    }

    private fun parseLedgerObj(obj: JSONObject, index: Int, version: Int): OpResult<LedgerEntry> {
        val id = optStrictLong(obj, "id")
            ?: return OpResult.Error("Invalid ledger id at row $index.")
        if (id <= 0L) return OpResult.Error("Invalid ledger id ($id) at row $index.")

        val date = if (version >= 3) {
            optNullableString(obj, "date")?.also {
                if (!Validation.isValidIsoDate(it)) return OpResult.Error("Invalid ledger date at row $index.")
            }
        } else {
            val d = obj.optString("date", "")
            if (!Validation.isValidIsoDate(d)) return OpResult.Error("Invalid ledger date at row $index.")
            d
        }

        val commodity = Commodity.fromDb(obj.optString("commodity", ""))
            ?: return OpResult.Error("Unknown commodity in ledger row $index.")
        val kind = LedgerKind.fromDb(obj.optString("kind", ""))
            ?: return OpResult.Error("Unknown ledger kind in row $index.")

        val deltaKg = if (version >= 3 && (!obj.has("delta_kg") || obj.isNull("delta_kg"))) null else {
            optFiniteDouble(obj, "delta_kg") ?: return OpResult.Error("Invalid delta_kg in ledger row $index.")
        }
        val deltaBags = if (version >= 3 && (!obj.has("delta_bags") || obj.isNull("delta_bags"))) null else {
            optStrictLong(obj, "delta_bags") ?: return OpResult.Error("Invalid delta_bags in ledger row $index.")
        }

        if ((deltaKg != null && abs(deltaKg) > Validation.MAX_KG) ||
            (deltaBags != null && abs(deltaBags) > Validation.MAX_BAGS)
        ) {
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
                deltaKg = deltaKg?.let { Validation.roundKg(it) },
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
        ledger: List<LedgerEntry>,
        version: Int
    ): String? {
        val millingById = millings.associateBy { it.id }
        val ledgerByMillingId = HashMap<Long, MutableList<LedgerEntry>>()

        var paddyKg = 0.0
        var paddyBags = 0L
        var riceKg = 0.0
        var brokenKg = 0.0
        var huskBags = 0L

        for (e in ledger) {
            when (e.kind) {
                LedgerKind.PADDY_IN -> {
                    val kgBad = if (version < 3) (e.deltaKg ?: 0.0) <= 0.0 else (e.deltaKg ?: 0.0) < 0.0
                    val bagsBad = if (version < 3) (e.deltaBags ?: 0L) <= 0L else (e.deltaBags ?: 0L) < 0L
                    if (e.commodity != Commodity.PADDY || kgBad || bagsBad || e.millingId != null) {
                        return "Invalid PADDY_IN ledger entry #${e.id}."
                    }
                }
                LedgerKind.RICE_IN -> {
                    val kgBad = if (version < 3) (e.deltaKg ?: 0.0) <= 0.0 else (e.deltaKg ?: 0.0) < 0.0
                    val bagsBad = (e.deltaBags ?: 0L) < 0L
                    if (e.commodity != Commodity.RICE || kgBad || bagsBad || e.millingId != null) {
                        return "Invalid RICE_IN ledger entry #${e.id}."
                    }
                }
                LedgerKind.RICE_OUT -> {
                    val kgBad = if (version < 3) (e.deltaKg ?: 0.0) >= 0.0 else (e.deltaKg ?: 0.0) > 0.0
                    if (e.commodity != Commodity.RICE || kgBad || (e.deltaBags ?: 0L) != 0L || e.millingId != null) {
                        return "Invalid RICE_OUT ledger entry #${e.id}."
                    }
                }
                LedgerKind.BROKEN_OUT -> {
                    val kgBad = if (version < 3) (e.deltaKg ?: 0.0) >= 0.0 else (e.deltaKg ?: 0.0) > 0.0
                    if (e.commodity != Commodity.BROKEN || kgBad || (e.deltaBags ?: 0L) != 0L || e.millingId != null) {
                        return "Invalid BROKEN_OUT ledger entry #${e.id}."
                    }
                }
                LedgerKind.HUSK_OUT -> {
                    val bagsBad = if (version < 3) (e.deltaBags ?: 0L) >= 0L else (e.deltaBags ?: 0L) > 0L
                    if (e.commodity != Commodity.HUSK || (e.deltaKg ?: 0.0) != 0.0 || bagsBad || e.millingId != null) {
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
                    paddyKg = Validation.roundKg(paddyKg + (e.deltaKg ?: 0.0))
                    paddyBags += (e.deltaBags ?: 0L)
                }
                Commodity.RICE -> riceKg = Validation.roundKg(riceKg + (e.deltaKg ?: 0.0))
                Commodity.BROKEN -> brokenKg = Validation.roundKg(brokenKg + (e.deltaKg ?: 0.0))
                Commodity.HUSK -> huskBags += (e.deltaBags ?: 0L)
            }
        }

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

            if (abs((pOut.deltaKg ?: 0.0) + (m.paddyKg ?: 0.0)) > Validation.EPSILON ||
                (pOut.deltaBags ?: 0L) != -(m.paddyBags ?: 0L) ||
                abs((rIn.deltaKg ?: 0.0) - (m.riceKg ?: 0.0)) > Validation.EPSILON ||
                abs((bIn.deltaKg ?: 0.0) - (m.brokenKg ?: 0.0)) > Validation.EPSILON ||
                (hIn.deltaBags ?: 0L) != (m.huskBags ?: 0L) ||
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
        ledger: List<LedgerEntry>,
        notices: List<StoreNotice> = emptyList(),
        meterReadings: List<MeterReading> = emptyList(),
        aramayaNeeds: List<AramayaRiceNeed> = emptyList()
    ): String {
        val md = MessageDigest.getInstance("SHA-256")
        val sb = StringBuilder(256 + (millings.size + ledger.size + notices.size + meterReadings.size + aramayaNeeds.size) * 64)
        sb.append(APP_ID).append('|').append(version).append('|')
            .append(millings.size).append('|').append(ledger.size)
        if (version >= 4) {
            sb.append('|').append(notices.size)
        }
        if (version >= 5) {
            sb.append('|').append(meterReadings.size)
        }
        if (version >= 6) {
            sb.append('|').append(aramayaNeeds.size)
        }
        sb.append('\n')

        for (m in millings) {
            sb.append("M|")
                .append(m.id).append('|')
                .append(escapeField(m.date)).append('|')
                .append(m.paddyKg?.let { Validation.roundKg(it).toString() } ?: "~").append('|')
                .append(m.paddyBags?.toString() ?: "~").append('|')
                .append(m.riceKg?.let { Validation.roundKg(it).toString() } ?: "~").append('|')
                .append(m.brokenKg?.let { Validation.roundKg(it).toString() } ?: "~").append('|')
                .append(m.huskBags?.toString() ?: "~").append('|')
                .append(if (m.serviceDone) 1 else 0)
            if (version >= 3) {
                sb.append('|').append(escapeField(m.endDate))
                    .append('|').append(escapeField(m.variety))
                    .append('|').append(m.meterStart?.let { Validation.roundKg(it).toString() } ?: "~")
                    .append('|').append(m.meterEnd?.let { Validation.roundKg(it).toString() } ?: "~")
            }
            sb.append('\n')
        }
        for (e in ledger) {
            sb.append("L|")
                .append(e.id).append('|')
                .append(escapeField(e.date)).append('|')
                .append(e.commodity.dbValue).append('|')
                .append(e.deltaKg?.let { Validation.roundKg(it).toString() } ?: "~").append('|')
                .append(e.deltaBags?.toString() ?: "~").append('|')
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
        if (version >= 4) {
            for (n in notices) {
                sb.append("N|")
                    .append(escapeField(n.id)).append('|')
                    .append(escapeField(n.title)).append('|')
                    .append(escapeField(n.note)).append('|')
                    .append(n.priority.dbValue).append('|')
                    .append(n.status.dbValue).append('|')
                    .append(escapeField(n.createdBy)).append('|')
                    .append(n.createdAt).append('|')
                    .append(n.updatedAt).append('|')
                    .append(escapeField(n.resolvedBy)).append('|')
                    .append(n.resolvedAt?.toString() ?: "~")
                if (version >= 8) {
                    sb.append('|').append(escapeField(n.resolvedNote))
                }
                sb.append('\n')
            }
        }
        if (version >= 5) {
            for (mr in meterReadings) {
                sb.append("K|")
                    .append(escapeField(mr.id)).append('|')
                    .append(escapeField(mr.startDate)).append('|')
                    .append(escapeField(mr.endDate)).append('|')
                    .append(mr.meterStart?.let { Validation.roundKg(it).toString() } ?: "~").append('|')
                    .append(mr.meterEnd?.let { Validation.roundKg(it).toString() } ?: "~").append('|')
                    .append(Validation.roundKg(mr.kwh).toString()).append('|')
                    .append(escapeField(mr.note)).append('|')
                    .append(mr.updatedAt)
                if (version >= 7) {
                    sb.append('|').append(mr.riceKg?.let { Validation.roundKg(it).toString() } ?: "~")
                }
                sb.append('\n')
            }
        }
        if (version >= 6) {
            for (an in aramayaNeeds) {
                sb.append("A|")
                    .append(escapeField(an.id)).append('|')
                    .append(Validation.roundKg(an.kg).toString()).append('|')
                    .append(escapeField(an.date)).append('|')
                    .append(escapeField(an.note)).append('|')
                    .append(an.updatedAt)
                if (version >= 9) {
                    sb.append('|').append(an.status.dbValue)
                        .append('|').append(an.priority.dbValue)
                        .append('|').append(escapeField(an.dueDate))
                        .append('|').append(escapeField(an.variety))
                        .append('|').append(escapeField(an.requestedBy))
                        .append('|').append(an.fulfilledKg?.let { Validation.roundKg(it).toString() } ?: "~")
                        .append('|').append(escapeField(an.fulfilledDate))
                        .append('|').append(escapeField(an.fulfilledBy))
                        .append('|').append(an.fulfilledAt?.toString() ?: "~")
                        .append('|').append(escapeField(an.fulfilledNote))
                }
                sb.append('\n')
            }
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
