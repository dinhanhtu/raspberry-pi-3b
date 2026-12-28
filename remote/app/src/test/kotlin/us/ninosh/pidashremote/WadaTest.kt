package us.ninosh.pidashremote

import androidx.compose.ui.graphics.Color
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class WadaTest {
    private val all = (0..4).map(Combos::of)

    @Test fun everyTabHasItsOwnCombination() {
        assertEquals(listOf(340, 170, 344, 155, 295), all.map { it.id })
    }

    /** The five combinations as printed in the book: name and sRGB of each colour. */
    private val book = mapOf(
        340 to listOf(0xFF111314, 0xFF00B49B, 0xFFF15A30, 0xFFB6BFC1),
        170 to listOf(0xFF59256A, 0xFFFCB315, 0xFFB73F74),
        344 to listOf(0xFF111314, 0xFFA36AA5, 0xFFFDC57E, 0xFF1C4286),
        155 to listOf(0xFFEB5324, 0xFF00978D, 0xFF051230),
        295 to listOf(0xFF1E0E3F, 0xFF006EB8, 0xFFFDBF68, 0xFFFFF200),
    ).mapValues { (_, v) -> v.map { Color(it) } }

    /** The same colour as `src`, at most lifted or dimmed: the hue stays within a degree and a half (a grey has none to keep). */
    private fun derivesFrom(c: Color, src: Color): Boolean {
        val (hc, sc) = c.toHsv()
        val (hs, ss) = src.toHsv()
        if (sc < 0.1f || ss < 0.1f) return sc < 0.1f && ss < 0.1f
        val d = Math.abs(hc - hs)
        return minOf(d, 360f - d) < 1.5f
    }

    @Test fun everyLightIsAColourOfItsCombinationOnlyLiftedOrDimmed() {
        for (w in all) {
            val colours = book.getValue(w.id)
            for (c in listOf(w.base) + w.lights) assertTrue("combo ${w.id}: no source for $c", colours.any { derivesFrom(c, it) })
        }
    }

    @Test fun aSongAlwaysGetsTheSameLightOfItsTab() {
        for (w in all) {
            assertEquals(w.pick("Rock/Neon Sky.mp3"), w.pick("Rock/Neon Sky.mp3"))
            assertTrue(w.pick("Jazz/Static.mp3") in w.vivid)
        }
        val picks = (1..40).map { all[0].pick("song $it") }.toSet()
        assertEquals(all[0].vivid.toSet(), picks)
    }

    @Test fun theTrackOnlyMovesTheThirdLight() {
        val w = Combos.player.withTrack(Color(0xFFEB5324))
        assertEquals(Combos.player.accent, w.accent)
        assertEquals(Combos.player.glow2, w.glow2)
        assertNotEquals(Combos.player.glow3, w.glow3)
        assertEquals(Combos.player.base, w.base)
    }

    /**
     * The worst the backdrop can be: all three lights at their peak on top of each other, under a pane with the scrim,
     * the tint wash and the top sheen. Text must still be readable there, whichever light the pane is tinted by.
     */
    @Test fun textOnGlassStaysLegibleOverTheBrightestAurora() {
        for (w in all) {
            var back = w.base
            back = w.accent.copy(alpha = AuroraStyle.PEAK_1).over(back)
            back = w.glow2.copy(alpha = AuroraStyle.PEAK_2).over(back)
            back = w.glow3.copy(alpha = AuroraStyle.PEAK_3).over(back)
            for (tint in w.lights) {
                var pane = Ink.base.copy(alpha = GlassStyle.SCRIM).over(back)
                pane = tint.copy(alpha = GlassStyle.WASH_TOP).over(pane)
                pane = Color.White.copy(alpha = GlassStyle.SHEEN).over(pane)
                val where = "combo ${w.id} tint $tint"
                assertTrue("text $where", contrastRatio(Ink.text, pane) >= 4.5f)
                assertTrue("soft $where", contrastRatio(Ink.soft(tint).over(pane), pane) >= 4.5f)
                assertTrue("faint $where", contrastRatio(Ink.faint(tint).over(pane), pane) >= 4.5f)
            }
        }
    }

    @Test fun theMeterZonesAreLightsOfTheCombination() {
        for (w in all) {
            assertEquals(3, w.zones.size)
            for (z in w.zones) assertTrue(z in w.lights)
        }
    }

}
