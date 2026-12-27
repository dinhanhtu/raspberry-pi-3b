package us.ninosh.pidashremote;

import org.json.JSONArray;
import org.json.JSONObject;

/** The spectrum's bands as they move: the meter's scale, fall rate and peak hold, one {@link Ballistics} per band. Pure, so it is unit-tested. */
final class Spectrum {
    /** What the Pi sends today; a different count from a newer Pi is drawn as it comes. */
    static final int BANDS = 24;
    static final float LOW_HZ = 40f, HIGH_HZ = 16000f;
    /** Music falls about 3 dB an octave, so without this the treble would never rise off the floor. */
    private static final float TILT_DB_OCT = 3f;
    /** A band's amplitude is of one bin, far under the whole signal's level, so the scale starts well below the meter's. */
    private static final float LIFT_DB = 6f;

    Ballistics[] band = fresh(BANDS);

    private static Ballistics[] fresh(int n) {
        Ballistics[] b = new Ballistics[n];
        for (int i = 0; i < n; i++) b[i] = new Ballistics();
        return b;
    }

    /** Where band i of n sits, in Hz: the Pi spaces them evenly on a log axis from 40 Hz to 16 kHz. */
    static float centre(int i, int n) {
        return (float) (LOW_HZ * Math.pow(HIGH_HZ / LOW_HZ, (i + 0.5) / n));
    }

    /** A band's amplitude (0..32768) on the meter's dB scale after the tilt; silence is the floor. */
    static float shown(int amplitude, float hz) {
        if (amplitude <= 0) return Ballistics.FLOOR_DB;
        double tilt = TILT_DB_OCT * Math.log(hz / 1000.0) / Math.log(2);
        double db = 20 * Math.log10(amplitude / 32768.0) + tilt + LIFT_DB;
        return (float) Math.min(0, Math.max(Ballistics.FLOOR_DB, db));
    }

    /** The bands of a /native/spectrum value; missing data reads as no bands. */
    static int[] amplitudes(JSONObject v) {
        JSONArray a = v == null ? null : v.optJSONArray("bands");
        int[] out = new int[a == null ? 0 : a.length()];
        for (int i = 0; i < out.length; i++) out[i] = a.optInt(i, 0);
        return out;
    }

    /** An answer only raises the bands; no answer (empty) lets every band sink in {@link #fall}. */
    void answer(int[] amplitudes) {
        if (amplitudes.length > 0 && amplitudes.length != band.length) band = fresh(amplitudes.length);
        for (int i = 0; i < amplitudes.length; i++) {
            float db = shown(amplitudes[i], centre(i, band.length));
            band[i].step(db, db, 0);
        }
    }

    /** One frame's sinking; true while anything is still lit. */
    boolean fall(int dtMs) {
        boolean moving = false;
        for (Ballistics b : band) {
            b.step(Ballistics.FLOOR_DB, Ballistics.FLOOR_DB, dtMs);
            moving |= b.peak > Ballistics.FLOOR_DB;
        }
        return moving;
    }
}
