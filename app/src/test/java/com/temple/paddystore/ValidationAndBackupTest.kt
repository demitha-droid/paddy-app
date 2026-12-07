package com.temple.paddystore

import com.temple.paddystore.backup.BackupCodec
import com.temple.paddystore.data.BackupSnapshot
import com.temple.paddystore.model.Commodity
import com.temple.paddystore.model.LedgerEntry
import com.temple.paddystore.model.LedgerKind
import com.temple.paddystore.model.MillingRecord
import com.temple.paddystore.model.OpResult
import com.temple.paddystore.model.WeightUnit
import com.temple.paddystore.util.Formatters
import com.temple.paddystore.util.ParseResult
import com.temple.paddystore.util.Validation
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ValidationAndBackupTest {

    @Test
    fun validationRejectsNegativeZeroOverMaxAndBadDates() {
        assertTrue(Validation.parsePositiveKg("-5", "Weight") is ParseResult.Err)
        assertTrue(Validation.parsePositiveKg("0", "Weight") is ParseResult.Err)
        assertTrue(Validation.parsePositiveKg("", "Weight") is ParseResult.Err)
        assertTrue(Validation.parsePositiveKg("1000000.1", "Weight") is ParseResult.Err)
        assertTrue(Validation.parsePositiveKg("1.2345", "Weight") is ParseResult.Err)

        val validKg = Validation.parsePositiveKg("125.5", "Weight")
        assertTrue(validKg is ParseResult.Ok && validKg.value == 125.5)

        val zeroAllowed = Validation.parseNonNegativeKg("0", "Broken")
        assertTrue(zeroAllowed is ParseResult.Ok && zeroAllowed.value == 0.0)
        assertTrue(Validation.parseNonNegativeKg("", "Broken", allowEmptyAsZero = false) is ParseResult.Err)

        assertTrue(Validation.parsePositiveBags("0", "Bags") is ParseResult.Err)
        assertTrue(Validation.parsePositiveBags("-1", "Bags") is ParseResult.Err)
        assertTrue(Validation.parsePositiveBags("100001", "Bags") is ParseResult.Err)
        assertTrue(Validation.parsePositiveBags("2.5", "Bags") is ParseResult.Err)
        val optionalBags = Validation.parseNonNegativeBags("", "Bags", allowEmptyAsZero = true)
        assertTrue(optionalBags is ParseResult.Ok && optionalBags.value == 0L)

        assertFalse(Validation.isValidIsoDate("2026-02-30"))
        assertFalse(Validation.isValidIsoDate("06-12-2026"))
        assertTrue(Validation.isValidIsoDate("2026-12-06"))
    }

    @Test
    fun formattersCleanNumbersAndTons() {
        assertEquals("1,250", Formatters.formatKg(1250.0))
        assertEquals("1,250.5", Formatters.formatKg(1250.5))
        assertEquals("0.85", Formatters.formatTons(850.0))
        assertEquals("+500", Formatters.formatSignedKg(500.0))
        assertEquals("-25", Formatters.formatSignedBags(-25L))
    }

    @Test
    fun tonsParsingAndFormattingWorkCleanly() {
        val okTons = Validation.parsePositiveWeight("1.25", "Weight (tons)", WeightUnit.TONS)
        assertTrue(okTons is ParseResult.Ok && okTons.value == 1250.0)

        val smallTons = Validation.parsePositiveWeight("0.005", "Weight (tons)", WeightUnit.TONS)
        assertTrue(smallTons is ParseResult.Ok && smallTons.value == 5.0)

        val precisionTons = Validation.parsePositiveWeight("0.123456", "Weight (tons)", WeightUnit.TONS)
        assertTrue(precisionTons is ParseResult.Ok && precisionTons.value == 123.456)

        assertTrue(Validation.parsePositiveWeight("0.1234567", "Weight (tons)", WeightUnit.TONS) is ParseResult.Err)
        assertTrue(Validation.parsePositiveWeight("1000.1", "Weight (tons)", WeightUnit.TONS) is ParseResult.Err)
        assertTrue(Validation.parseNonNegativeWeight("0", "Rice Dust", WeightUnit.TONS) is ParseResult.Ok)

        assertEquals("1.25 tons", Formatters.formatWeightWithUnit(1250.0, WeightUnit.TONS))
        assertEquals("0.005 tons", Formatters.formatWeightWithUnit(5.0, WeightUnit.TONS))
        assertEquals("1,250 kg", Formatters.formatWeightWithUnit(1250.0, WeightUnit.KG))
        assertEquals("+0.5 tons", Formatters.formatSignedWeightWithUnit(500.0, WeightUnit.TONS))
        assertEquals("-0.025 tons", Formatters.formatSignedWeightWithUnit(-25.0, WeightUnit.TONS))
        assertEquals("0.25", Formatters.formatPlainWeightForInput(250.0, WeightUnit.TONS))
        assertEquals("250", Formatters.formatPlainWeightForInput(250.0, WeightUnit.KG))
    }

    @Test
    fun backupRoundTripSucceedsAndTamperIsRejected() {
        val snapshot = BackupSnapshot(
            millings = listOf(
                MillingRecord(
                    id = 1L,
                    date = "2026-12-02",
                    paddyKg = 500.0,
                    paddyBags = 10L,
                    riceKg = 320.0,
                    brokenKg = 25.0,
                    huskBags = 10L,
                    serviceDone = true
                )
            ),
            ledgerEntries = listOf(
                LedgerEntry(
                    id = 1L,
                    date = "2026-12-01",
                    commodity = Commodity.PADDY,
                    deltaKg = 1000.0,
                    deltaBags = 20L,
                    kind = LedgerKind.PADDY_IN,
                    variety = "Nadu",
                    harvestDate = "2026-11-15",
                    destination = null,
                    note = null,
                    millingId = null,
                    donorName = "Kamal Perera",
                    donorPhone = "0771234567",
                    donorAddress = "Kandy Road, Peradeniya"
                ),
                LedgerEntry(
                    id = 2L,
                    date = "2026-12-02",
                    commodity = Commodity.PADDY,
                    deltaKg = -500.0,
                    deltaBags = -10L,
                    kind = LedgerKind.MILLING_PADDY_OUT,
                    variety = null,
                    harvestDate = null,
                    destination = null,
                    note = null,
                    millingId = 1L
                ),
                LedgerEntry(
                    id = 3L,
                    date = "2026-12-02",
                    commodity = Commodity.RICE,
                    deltaKg = 320.0,
                    deltaBags = 0L,
                    kind = LedgerKind.MILLING_RICE_IN,
                    variety = null,
                    harvestDate = null,
                    destination = null,
                    note = null,
                    millingId = 1L
                ),
                LedgerEntry(
                    id = 4L,
                    date = "2026-12-02",
                    commodity = Commodity.BROKEN,
                    deltaKg = 25.0,
                    deltaBags = 0L,
                    kind = LedgerKind.MILLING_BROKEN_IN,
                    variety = null,
                    harvestDate = null,
                    destination = null,
                    note = null,
                    millingId = 1L
                ),
                LedgerEntry(
                    id = 5L,
                    date = "2026-12-02",
                    commodity = Commodity.HUSK,
                    deltaKg = 0.0,
                    deltaBags = 10L,
                    kind = LedgerKind.MILLING_HUSK_IN,
                    variety = null,
                    harvestDate = null,
                    destination = null,
                    note = null,
                    millingId = 1L
                )
            )
        )

        val json = BackupCodec.encode(snapshot)
        val decoded = BackupCodec.decodeAndValidate(json)
        assertTrue(decoded is OpResult.Success)
        val restored = (decoded as OpResult.Success).data
        assertEquals(snapshot.millings, restored.millings)
        assertEquals(snapshot.ledgerEntries, restored.ledgerEntries)

        // Tamper a single value in JSON
        val tampered = json.replace("320.0", "920.0").replace("320", "920")
        val tamperResult = BackupCodec.decodeAndValidate(tampered)
        assertTrue(tamperResult is OpResult.Error)

        // Tamper donor name in JSON
        val donorTampered = json.replace("Kamal Perera", "Other Donor")
        assertTrue(BackupCodec.decodeAndValidate(donorTampered) is OpResult.Error)

        // Legacy version 1 backup without donor fields still restores cleanly
        val md = java.security.MessageDigest.getInstance("SHA-256")
        val v1Payload = "PaddyStore|1|0|1\nL|1|2026-12-01|PADDY|500.0|10|PADDY_IN|Nadu|2026-11-15|~|~|~\n"
        val v1Checksum = md.digest(v1Payload.toByteArray()).joinToString("") { "%02x".format(it) }
        val legacyV1Json = """
            {
              "app": "PaddyStore",
              "version": 1,
              "exported_at": "2026-12-06T12:00:00",
              "checksum_sha256": "$v1Checksum",
              "milling": [],
              "ledger": [
                {
                  "id": 1,
                  "date": "2026-12-01",
                  "commodity": "PADDY",
                  "delta_kg": 500.0,
                  "delta_bags": 10,
                  "kind": "PADDY_IN",
                  "variety": "Nadu",
                  "harvest_date": "2026-11-15",
                  "destination": null,
                  "note": null,
                  "milling_id": null
                }
              ]
            }
        """.trimIndent()
        val legacyDecoded = BackupCodec.decodeAndValidate(legacyV1Json)
        assertTrue(legacyDecoded is OpResult.Success)
        val legacyEntry = (legacyDecoded as OpResult.Success).data.ledgerEntries.single()
        assertEquals("Nadu", legacyEntry.variety)
        assertEquals(null, legacyEntry.donorName)

        // Wrong JSON / missing fields
        assertTrue(BackupCodec.decodeAndValidate("{}") is OpResult.Error)
        assertTrue(BackupCodec.decodeAndValidate("not json") is OpResult.Error)
    }
}
