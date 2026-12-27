package us.ninosh.pidashremote;

import org.json.JSONObject;

/** GET /native/player: the transport, the modes and the track on. */
final class Player {
    final String state;
    final String title;
    final String artist;
    final String album;
    final String file;
    final int volume;
    final boolean random;
    final boolean repeat;
    final double duration;
    private final double elapsed;
    private final long at;

    private Player(JSONObject v, long now) {
        JSONObject t = v.optJSONObject("track");
        if (t == null) t = new JSONObject();
        state = Json.str(v, "state");
        file = Json.str(t, "file");
        title = Fmt.firstNonEmpty(Json.str(t, "title"), Fmt.stem(file));
        artist = Json.str(t, "artist");
        album = Json.str(t, "album");
        volume = Json.num(v, "volume", 0);
        random = v.optBoolean("random");
        repeat = v.optBoolean("repeat");
        duration = v.optDouble("duration", 0);
        elapsed = v.optDouble("elapsed", 0);
        at = now;
    }

    /** `now` is the clock {@link #elapsedAt} will be asked with. */
    static Player parse(JSONObject value, long now) {
        return new Player(value, now);
    }

    boolean playing() {
        return state.equals("play");
    }

    boolean stopped() {
        return file.isEmpty();
    }

    /** The server's elapsed time moved on by the time since it was read, so the bar runs between polls. */
    double elapsedAt(long now) {
        if (!playing()) return elapsed;
        double e = elapsed + (now - at) / 1000.0;
        return duration > 0 ? Math.min(duration, e) : e;
    }
}
