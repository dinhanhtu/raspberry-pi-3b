package us.ninosh.pidashremote

import androidx.compose.ui.graphics.Color
import org.json.JSONObject
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class MeterFeedTest {
    @Test fun thePisAnswerGivesLevelsPerChannelAndSilenceWhenItIsEmpty() {
        assertArrayEquals(intArrayOf(50, 9000, 100, 20000), levelsOf(Fixtures.value("meter.json")))
        assertArrayEquals(IntArray(4), levelsOf(JSONObject()))
        assertArrayEquals(IntArray(4), levelsOf(null))
    }

    @Test fun silenceHasNoNumberAndALevelIsWholeDb() {
        assertEquals("\u2013", readout(Ballistics.FLOOR_DB))
        assertEquals("-23", readout(-23.4f))
        assertEquals("0", readout(0f))
    }

    @Test fun anAnswerRaisesTheBarsAndRemembersWhereItIsUpTo() {
        val feed = MeterFeed()
        feed.answer(Fixtures.value("meter.json"))
        val ch = feed.read()
        assertEquals(Ballistics.db(50), ch[0].level, 0.001f)
        assertEquals(Ballistics.db(20000), ch[1].peak, 0.001f)
        assertEquals(7L, feed.seq)
        assertTrue(feed.moving)
    }

    @Test fun aFailedAskOnlyLetsTheBarsSinkAndKeepsTheSequence() {
        val feed = MeterFeed()
        feed.answer(Fixtures.value("meter.json"))
        val before = feed.read()[1].level
        feed.answer(null)
        assertEquals(before, feed.read()[1].level, 0f)
        assertEquals(7L, feed.seq)
        feed.fall(100)
        assertTrue(feed.read()[1].level < before)
    }

    @Test fun theMeterGoesIdleOnceEverythingHasSunkAndTheAuroraSettlesDark() {
        val feed = MeterFeed()
        feed.answer(Fixtures.value("meter.json"))
        feed.fall(16)
        assertTrue(feed.energy > 0f)
        repeat(300) { feed.fall(100) }
        assertFalse(feed.moving)
        assertEquals(0f, feed.energy, 0f)
    }

    @Test fun theAuroraSwellsQuicklyAndSettlesSlowly() {
        val up = smoothEnergy(0f, 1f, 50)
        val down = 1f - smoothEnergy(1f, 0f, 50)
        assertTrue(up > down)
        assertEquals(1f, smoothEnergy(0f, 1f, 100000), 0.001f)
        assertEquals(0.5f, smoothEnergy(0.5f, 0.5f, 50), 0f)
        assertEquals(Ballistics.fraction(-10f), loudness(-10f, -30f), 0f)
    }

    @Test fun segmentsTopOutInGreenThenAmberThenRed() {
        val quiet = Color.Green
        val loud = Color.Yellow
        val hot = Color.Red
        val zones = listOf(quiet, loud, hot)
        assertEquals(quiet, zoneColor(zones, 0, 24))
        assertEquals(quiet, zoneColor(zones, 14, 24)) // tops out at -18 dB
        assertEquals(loud, zoneColor(zones, 15, 24))
        assertEquals(loud, zoneColor(zones, 20, 24)) // tops out at -6 dB
        assertEquals(hot, zoneColor(zones, 21, 24))
        assertEquals(hot, zoneColor(zones, 29, 30))
    }

    @Test fun theSegmentAtTheTipIsPartlyLitSoABarMovesSmoothly() {
        assertEquals(1f, litAmount(2, 0.5f, 10), 0f)
        assertEquals(0.5f, litAmount(5, 0.55f, 10), 0.001f)
        assertEquals(0f, litAmount(6, 0.55f, 10), 0f)
        assertEquals(0f, litAmount(0, 0f, 10), 0f)
    }

    @Test fun theLooksStepRoundInBothDirections() {
        assertEquals(Look.NEEDLE, Look.BARS.shifted(1))
        assertEquals(Look.SPECTRUM, Look.BARS.shifted(-1))
        assertEquals(Look.BARS, Look.SPECTRUM.shifted(1))
        assertEquals(Look.BARS, Look.TALL.shifted(2))
    }

    @Test fun theDialSweepsEightyDegreesAboutStraightUp() {
        assertEquals(230f, dialAngle(0f), 0f)
        assertEquals(270f, dialAngle(0.5f), 0f)
        assertEquals(310f, dialAngle(1f), 0f)
    }

    @Test fun spectrumMarksSitOnTheirBandAndNoneOffTheAxis() {
        assertEquals("100", hzLabel(100f))
        assertEquals("1k", hzLabel(1000f))
        assertEquals("10k", hzLabel(10000f))
        for (hz in listOf(100f, 1000f, 10000f)) {
            val i = bandAt(hz, Spectrum.BANDS)
            assertTrue(i >= 0)
            assertEquals(hz, Spectrum.centre(i, Spectrum.BANDS), hz * 0.15f)
        }
        assertEquals(-1, bandAt(20f, Spectrum.BANDS))
    }

    @Test fun theSpectrumFeedRisesOnAnAnswerAndSinksWithoutOne() {
        val feed = SpectrumFeed()
        feed.answer(Fixtures.value("spectrum.json"))
        assertEquals(Spectrum.BANDS, feed.read().size)
        val loud = feed.read()[10].level
        assertTrue(loud > Ballistics.FLOOR_DB)
        feed.answer(null)
        assertEquals(loud, feed.read()[10].level, 0f)
        repeat(200) { feed.fall(100) }
        assertFalse(feed.moving)
    }
}
