package us.ninosh.pidashremote;

import static org.junit.Assert.assertArrayEquals;
import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertTrue;

import org.junit.Test;

public class MeterTest {
    @Test
    public void theScaleRunsFromTheFloorToFullScale() {
        assertEquals(Ballistics.FLOOR_DB, Ballistics.db(0), 0f);
        assertEquals(0f, Ballistics.db(32768), 0.001f);
        assertEquals(-6.02f, Ballistics.db(16384), 0.01f);
        assertEquals(0f, Ballistics.fraction(Ballistics.FLOOR_DB), 0f);
        assertEquals(1f, Ballistics.fraction(0f), 0f);
    }

    @Test
    public void aBarRisesAtOnceAndSinksAtAFixedRate() {
        Ballistics b = new Ballistics();
        b.step(-10f, -10f, 120);
        assertEquals(-10f, b.level, 0f);
        b.step(Ballistics.FLOOR_DB, Ballistics.FLOOR_DB, 500);
        assertEquals(-28f, b.level, 0.01f); // 36 dB/s for half a second
    }

    @Test
    public void sinkingInFramesLandsWhereOneBigStepDoes() {
        Ballistics frames = new Ballistics(), once = new Ballistics();
        frames.step(-10f, -10f, 0);
        once.step(-10f, -10f, 0);
        for (int i = 0; i < 25; i++) frames.step(Ballistics.FLOOR_DB, Ballistics.FLOOR_DB, 20);
        once.step(Ballistics.FLOOR_DB, Ballistics.FLOOR_DB, 500);
        assertEquals(once.level, frames.level, 0.01f);
        assertEquals(once.peak, frames.peak, 0.01f);
    }

    @Test
    public void aPeakIsHeldThenSinksSlowerAndNeverBelowTheBar() {
        Ballistics b = new Ballistics();
        b.step(-30f, -6f, 100);
        b.step(Ballistics.FLOOR_DB, Ballistics.FLOOR_DB, 500);
        assertEquals(-6f, b.peak, 0f); // still held
        b.step(Ballistics.FLOOR_DB, Ballistics.FLOOR_DB, 500);
        b.step(Ballistics.FLOOR_DB, Ballistics.FLOOR_DB, 500);
        b.step(Ballistics.FLOOR_DB, Ballistics.FLOOR_DB, 500); // hold over: 18 dB/s
        assertEquals(-6f - 9f, b.peak, 0.01f);
        b.step(-5f, -5f, 100);
        assertTrue(b.peak >= b.level);
    }

    @Test
    public void thePisAnswerGivesLevelsPerChannelAndSilenceWhenItIsEmpty() throws Exception {
        assertArrayEquals(new int[] {50, 9000, 100, 20000}, MeterView.levels(Fixtures.value("meter.json")));
        assertArrayEquals(new int[4], MeterView.levels(new org.json.JSONObject()));
    }

    @Test
    public void theLooksCycleAndAnUnknownKeyIsTheFirst() {
        assertEquals(Look.NEEDLE, Look.BARS.next());
        assertEquals(Look.SPECTRUM, Look.TALL.next());
        assertEquals(Look.BARS, Look.SPECTRUM.next());
        assertEquals(Look.TALL, Look.of("tall"));
        assertEquals(Look.BARS, Look.of(null));
        assertEquals(Look.BARS, Look.of("spiral"));
    }

    @Test
    public void silenceHasNoNumberAndALevelIsWholeDb() {
        Ballistics b = new Ballistics();
        assertEquals("\u2013", MeterDraw.readout(b));
        b.step(-23.4f, -23.4f, 0);
        assertEquals("-23", MeterDraw.readout(b));
    }
}
