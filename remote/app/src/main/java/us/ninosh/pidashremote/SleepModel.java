package us.ninosh.pidashremote;

import org.json.JSONObject;

/** GET /native/sleep: the Pi's sleep timer, which runs there so it still ends the music with the phone asleep. */
final class SleepModel {
    final boolean active;
    final int remainingS;
    /** The length it was set to, for the dialog to start from. */
    final int minutes;
    final boolean switchesOff;

    SleepModel(JSONObject v) {
        active = v.optBoolean("active");
        remainingS = Math.max(0, v.optInt("remaining_s"));
        minutes = v.optInt("minutes");
        switchesOff = v.optBoolean("switches_off");
    }

    /** Seconds left `sinceReadMs` after this was read, so the count ticks between the slow polls. */
    int remainingAfter(long sinceReadMs) {
        return (int) Math.max(0, remainingS - sinceReadMs / 1000);
    }
}
