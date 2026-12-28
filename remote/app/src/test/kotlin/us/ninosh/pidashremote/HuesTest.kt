package us.ninosh.pidashremote

import androidx.compose.ui.graphics.Color
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class HuesTest {
    @Test fun primariesRoundTrip() {
        for (hue in listOf(0f, 60f, 120f, 180f, 240f, 300f)) {
            assertEquals(hue, hsv(hue, 1f, 1f).toHsv()[0], 0.5f)
        }
    }

    @Test fun anotherValueKeepsTheHueAndSaturation() {
        val c = Color(0xFFF15A30)
        val dim = c.withValue(0.4f)
        assertEquals(c.toHsv()[0], dim.toHsv()[0], 0.5f)
        assertEquals(c.toHsv()[1], dim.toHsv()[1], 0.01f)
        assertEquals(0.4f, dim.toHsv()[2], 0.01f)
    }

    @Test fun contrastIsTheWcagRatio() {
        assertEquals(21f, contrastRatio(Color.White, Color.Black), 0.05f)
        assertEquals(1f, contrastRatio(Color(0xFF3366CC), Color(0xFF3366CC)), 0.001f)
        // order does not matter
        assertEquals(contrastRatio(Color.Red, Color.White), contrastRatio(Color.White, Color.Red), 0f)
    }

    @Test fun overBlendsInPlainSrgbByItsOwnAlpha() {
        val c = Color.White.copy(alpha = 0.25f).over(Color.Black)
        assertEquals(0.25f, c.red, 0.001f)
        assertEquals(1f, c.alpha, 0f)
    }

    @Test fun inkOnAFillIsWhicheverReadsBetter() {
        assertEquals(Ink.base, Ink.on(Color(0xFFFDBF68))) // Cream Yellow is light
        assertEquals(Ink.text, Ink.on(Color(0xFF1C4286))) // Deep Lyons Blue is dark
        for (w in listOf(Combos.player, Combos.queue, Combos.library, Combos.speakers, Combos.system)) {
            for (fill in w.lights) assertTrue(contrastRatio(Ink.on(fill), fill) >= 4.5f)
        }
    }
}
