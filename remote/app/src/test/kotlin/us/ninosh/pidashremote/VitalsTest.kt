package us.ninosh.pidashremote

import androidx.compose.ui.graphics.Color
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class VitalsTest {
    private val v = Vitals.parse(Fixtures.value("system.json"))

    @Test fun gaugesReadTheFixture() {
        assertEquals("52.6\u00b0", v.temperature.text)
        assertEquals("0.31", v.load.text)
        assertEquals("42%", v.memory.text)
        assertEquals(SystemModel.bytes(560_000_000) + " free", v.memory.detail)
        assertEquals("27%", v.disk.text)
        assertEquals("10.1 GB free", v.disk.detail)
    }

    @Test fun aHealthyPiShowsNoHeat() {
        listOf(v.temperature, v.load, v.memory, v.disk).forEach { assertEquals(0f, it.heat, 0f) }
    }

    @Test fun aHotFullPiShowsFullHeat() {
        val s = JSONObject("""{"status":{"cpu_temp":84.0,"load":[6.0,5.0,4.0],"memory":{"total":100,"used":99,"available":1},"disk":{"total":100,"used":96,"free":4}}}""")
        val hot = Vitals.parse(s)
        listOf(hot.temperature, hot.load, hot.memory, hot.disk).forEach { assertEquals(1f, it.heat, 0f) }
        assertEquals(1f, hot.load.fraction, 0f)
    }

    @Test fun missingReadingsAreDashesNotZeros() {
        val none = Vitals.parse(JSONObject("""{"status":{"cpu_temp":null}}"""))
        listOf(none.temperature, none.load, none.memory, none.disk).forEach {
            assertEquals("\u2013", it.text)
            assertEquals(0f, it.fraction, 0f)
        }
    }

    @Test fun rampIsZeroBelowAndOneAbove() {
        assertEquals(0f, ramp(50f, 55f, 80f), 0f)
        assertEquals(0.5f, ramp(67.5f, 55f, 80f), 1e-6f)
        assertEquals(1f, ramp(90f, 55f, 80f), 0f)
    }

    @Test fun heatingKeepsTheColourAtZeroAndReachesTheHotOneAtOne() {
        val blue = Tint.system
        assertEquals(blue, blue.heated(Tint.speakers, 0f))
        val end = blue.heated(Tint.speakers, 1f)
        assertEquals(Tint.speakers.toHsv()[0], end.toHsv()[0], 1f)
    }

    @Test fun heatingNeverGoesGrey() {
        val mid = Color(0xFF3F8FD6).heated(Color(0xFFF15A30), 0.5f)
        assertTrue(mid.toHsv()[1] > 0.4f)
    }

    @Test fun warningsSplitIntoSentences() {
        assertEquals(listOf("Has brown-out history since boot.", "Has throttled since boot."), warningLines("Has brown-out history since boot. Has throttled since boot."))
        assertEquals(emptyList<String>(), warningLines(""))
    }
}
