package us.ninosh.pidashremote;

import static org.junit.Assert.assertArrayEquals;
import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNull;
import static org.junit.Assert.assertTrue;

import org.json.JSONObject;
import org.junit.Test;

public class ToneTest {
    private static JSONObject installed() throws Exception {
        JSONObject t = Fixtures.value("audio.json").getJSONObject("tone");
        t.put("installed", true).put("max_trim", 10);
        t.getJSONArray("trims").put(new JSONObject().put("key", "HOCO").put("bass", 3).put("mid", 0).put("treble", -6));
        return t;
    }

    @Test
    public void withoutTheToneStageThereIsNothingToDraw() throws Exception {
        ToneModel m = new ToneModel(Fixtures.value("audio.json").getJSONObject("tone"));
        assertFalse(m.installed);
        assertTrue(m.profiles.isEmpty());
        assertNull(m.trim("card"));
    }

    @Test
    public void trimsComeBackPerOutputInBandOrder() throws Exception {
        ToneModel m = new ToneModel(installed());
        assertArrayEquals(new int[] {3, 0, -6}, m.trim("HOCO"));
        assertArrayEquals(new int[] {0, 0, 0}, m.trim("card"));
        assertEquals(10, m.maxTrim);
        assertEquals(3, m.profiles.size());
    }

    @Test
    public void reverbStandsInForTheProfile() throws Exception {
        JSONObject t = installed();
        assertFalse(new ToneModel(t).replacesProfile());
        t.getJSONArray("effects").getJSONObject(0).put("current", "hall");
        assertTrue(new ToneModel(t).replacesProfile());
    }

    @Test
    public void aSpeakerAppearingRedrawsTheRows() throws Exception {
        JSONObject t = installed();
        String with = new ToneModel(t).signature();
        t.put("trims", new org.json.JSONArray());
        assertFalse(with.equals(new ToneModel(t).signature()));
    }

    @Test
    public void decibelsCarryTheirSign() {
        assertEquals("+3 dB", Stepper.db(3));
        assertEquals("\u22122 dB", Stepper.db(-2));
        assertEquals("0 dB", Stepper.db(0));
    }
}
