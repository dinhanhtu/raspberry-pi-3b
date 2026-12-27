package us.ninosh.pidashremote

import androidx.compose.ui.graphics.Color
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Test

class HuesTest {
    @Test fun primariesRoundTrip() {
        for (hue in listOf(0f, 60f, 120f, 180f, 240f, 300f)) {
            assertEquals(hue, hsv(hue, 1f, 1f).toHsv()[0], 0.5f)
        }
    }

    @Test fun shiftingBy360ReturnsTheSameColour() {
        val c = Color(0xFF00B49B)
        val back = c.shiftHue(360f)
        assertEquals(c.red, back.red, 0.01f)
        assertEquals(c.green, back.green, 0.01f)
        assertEquals(c.blue, back.blue, 0.01f)
    }

    @Test fun negativeShiftWrapsAround() {
        assertEquals(350f, hsv(10f, 1f, 1f).shiftHue(-20f).toHsv()[0], 0.5f)
    }

    @Test fun trackColourIsStablePerFileAndDiffersBetweenFiles() {
        assertEquals(trackColor("Rock/Neon Sky.mp3"), trackColor("Rock/Neon Sky.mp3"))
        assertNotEquals(trackColor("Rock/Neon Sky.mp3"), trackColor("Jazz/Static.mp3"))
    }

    @Test fun trackColourIsBrightEnoughForABlackScreen() {
        for (name in listOf("a", "b", "Rock/Neon Sky.mp3", "")) assertEquals(0.95f, trackColor(name).toHsv()[2], 0.01f)
    }
}
