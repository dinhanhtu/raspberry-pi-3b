package us.ninosh.pidashremote;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertNotEquals;

import org.junit.Test;

public class PaletteTest {
    @Test
    public void mixMovesChannelByChannelAndStaysOpaque() {
        assertEquals(0xFF808080, Palette.mix(0xFF000000, 0xFFFFFFFF, 0.5f));
        assertEquals(0xFF102030, Palette.mix(0xFF102030, 0xFFFFFFFF, 0f));
        assertEquals(0xFFFF0000, Palette.mix(0x00000000, 0xFFFF0000, 1f));
    }

    @Test
    public void backgroundsAreTheDashboardsNotGray() {
        assertEquals(0xFF111314, Palette.of(true).bg);
        assertEquals(0xFFE5E9E9, Palette.of(false).bg);
    }

    @Test
    public void eachTabWashesItsOwnTintIntoItsCard() {
        for (boolean night : new boolean[] {true, false}) {
            Palette p = Palette.of(night);
            assertNotEquals(p.wash(Palette.PLAYER), p.wash(Palette.QUEUE));
            assertNotEquals(p.surface, p.wash(Palette.SPEAKERS));
            assertEquals(Palette.mix(p.text, p.tint(Palette.LIBRARY), 0.55f), p.heading(Palette.LIBRARY));
        }
    }

    @Test
    public void textReadsOnTheCardInBothThemes() {
        assertEquals(0xFF111314, Palette.of(false).text);
        assertNotEquals(Palette.of(true).text, Palette.of(true).bg);
    }

    @Test
    public void theBackdropGlowsGreenThenVioletAroundThePlainBackground() {
        for (boolean night : new boolean[] {true, false}) {
            Palette p = Palette.of(night);
            int[] glow = p.backdrop();
            assertEquals(3, glow.length);
            assertEquals(p.bg, glow[1]);
            assertNotEquals(glow[0], glow[2]);
            assertEquals(0xFF000000, glow[0] & 0xFF000000);
            assertEquals(0xFF000000, glow[2] & 0xFF000000);
        }
    }
}
