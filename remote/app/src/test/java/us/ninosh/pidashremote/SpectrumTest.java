package us.ninosh.pidashremote;

import static org.junit.Assert.assertArrayEquals;
import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import org.junit.Test;

public class SpectrumTest {
    @Test
    public void theBandsSpanTheAxisOnALogScale() {
        float first = Spectrum.centre(0, 24), second = Spectrum.centre(1, 24), last = Spectrum.centre(23, 24);
        assertTrue(first > Spectrum.LOW_HZ && last < Spectrum.HIGH_HZ);
        assertEquals(second / first, last / Spectrum.centre(22, 24), 0.001);
    }

    @Test
    public void theTiltLiftsTheTrebleAndSilenceIsTheFloor() {
        assertEquals(Ballistics.FLOOR_DB, Spectrum.shown(0, 1000f), 0f);
        float mid = Spectrum.shown(1000, 1000f);
        assertEquals(mid + 3f, Spectrum.shown(1000, 2000f), 0.01f); // 3 dB an octave
        assertEquals(mid - 3f, Spectrum.shown(1000, 500f), 0.01f);
        assertEquals(0f, Spectrum.shown(32768, 16000f), 0f); // never past full
    }

    @Test
    public void anAnswerRisesAtOnceAndEveryBandSinksToTheFloor() throws Exception {
        Spectrum s = new Spectrum();
        int[] amps = Spectrum.amplitudes(Fixtures.value("spectrum.json"));
        assertEquals(24, amps.length);
        s.answer(amps);
        assertTrue(s.band[10].level > s.band[5].level);
        assertEquals(s.band[10].level, s.band[10].peak, 0f);
        assertTrue(s.fall(100));
        boolean moving = true;
        for (int i = 0; i < 100 && moving; i++) moving = s.fall(100);
        assertFalse(moving);
        assertEquals(Ballistics.FLOOR_DB, s.band[10].level, 0f);
    }

    @Test
    public void missingDataIsNoBandsAndABandCountFromTheServerIsDrawnAsSent() {
        assertArrayEquals(new int[0], Spectrum.amplitudes(new org.json.JSONObject()));
        assertArrayEquals(new int[0], Spectrum.amplitudes(null));
        Spectrum s = new Spectrum();
        s.answer(new int[0]);
        assertEquals(Spectrum.BANDS, s.band.length);
        s.answer(new int[] {100, 200, 300});
        assertEquals(3, s.band.length);
    }
}
