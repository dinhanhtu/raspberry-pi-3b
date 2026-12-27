package us.ninosh.pidashremote;

/** How a level moves on the meter: the web page's scale, fall rate and peak hold (src/dx/panel/meter/ballistics.rs). Pure, so it is unit-tested. */
final class Ballistics {
    static final float FLOOR_DB = -48f;
    /** Green up to here, amber to RED_DB, red above. */
    static final float AMBER_DB = -18f;
    static final float RED_DB = -6f;
    private static final float FALL_DB_S = 36f;
    private static final int PEAK_HOLD_MS = 1200;
    private static final float PEAK_FALL_DB_S = 18f;

    float level = FLOOR_DB;
    float peak = FLOOR_DB;
    private int holdMs;

    /** A sample size (0..32768, full scale) in dB below full scale. */
    static float db(int sample) {
        if (sample <= 0) return FLOOR_DB;
        return Math.max(FLOOR_DB, (float) (20 * Math.log10(sample / 32768.0)));
    }

    /** 0 at the floor, 1 at full scale. */
    static float fraction(float db) {
        return Math.min(1f, Math.max(0f, (db - FLOOR_DB) / -FLOOR_DB));
    }

    /** Moves by one answer. The bar rises at once and sinks at a fixed rate; the peak is held, then sinks slower, never below the bar. */
    void step(float rmsDb, float peakDb, int dtMs) {
        float dt = dtMs / 1000f;
        level = rmsDb >= level ? rmsDb : Math.max(rmsDb, level - FALL_DB_S * dt);
        if (peakDb >= peak) {
            peak = peakDb;
            holdMs = PEAK_HOLD_MS;
        } else if (holdMs > 0) {
            holdMs = Math.max(0, holdMs - dtMs);
        } else {
            peak = Math.max(FLOOR_DB, peak - PEAK_FALL_DB_S * dt);
        }
        peak = Math.max(peak, level);
    }
}
