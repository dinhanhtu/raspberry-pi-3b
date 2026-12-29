package us.ninosh.pidashremote;

import org.json.JSONException;
import org.json.JSONObject;

/** One answer of the Pi, sorted by what the app should do about it. */
final class Reply {
    enum Kind { OK, UNAUTHORIZED, OFFLINE, REFUSED, SERVER }

    /** The {@code value} of an upload refused because the Pi already has the file. */
    static final Integer ALREADY_THERE = 409;

    final Kind kind;
    /** The envelope's {@code value} (JSONObject or JSONArray) for a read, or the image bytes for the cover. */
    final Object value;
    /** What to tell the person; null when OK. */
    final String error;

    private Reply(Kind kind, Object value, String error) {
        this.kind = kind;
        this.value = value;
        this.error = error;
    }

    boolean ok() {
        return kind == Kind.OK;
    }

    static Reply offline(String why) {
        return new Reply(Kind.OFFLINE, null, why);
    }

    private static Reply unauthorized() {
        return new Reply(Kind.UNAUTHORIZED, null, "The Pi wants its password.");
    }

    private static Reply server(int status) {
        return new Reply(Kind.SERVER, null, "Unexpected answer from the Pi (HTTP " + status + ").");
    }

    /** A native read: {"value": T, "error": "..."?}. A failed read still carries a default-shaped value, so an
     * error makes this a server problem and the caller keeps what it showed before. */
    static Reply read(int status, String body) {
        if (status == 401) return unauthorized();
        JSONObject json;
        try {
            json = new JSONObject(body == null ? "" : body);
        } catch (JSONException e) {
            return server(status); // a login page or proxy error, not the Pi's JSON
        }
        if (status != 200 || !json.has("value")) return server(status);
        String words = json.isNull("error") ? "" : json.optString("error", "");
        if (!words.isEmpty()) return new Reply(Kind.SERVER, null, words);
        return new Reply(Kind.OK, json.opt("value"), null);
    }

    /** A form post sent with x-pi-fetch: 204, and x-location carries ?err= when the Pi refused. */
    static Reply act(int status, String location) {
        if (status == 401) return unauthorized();
        if (status != 204) return server(status);
        String err = Form.query(location, "err");
        return err == null ? new Reply(Kind.OK, null, null) : new Reply(Kind.REFUSED, null, err);
    }

    static Reply refused(String why) {
        return new Reply(Kind.REFUSED, null, why);
    }

    /** Whether the Pi has a song: OK when it does. Anything else, even an older Pi's 404 for a route it lacks, means send it. */
    static Reply have(int status) {
        if (status == 401) return unauthorized();
        return status == 200 ? new Reply(Kind.OK, null, null) : refused("");
    }

    /**
     * An upload: 201 stored. A 409 (the file is already there) is a refusal that carries its status as the value, so
     * a batch can count it apart from real failures; every other refusal carries the Pi's words.
     */
    static Reply upload(int status, String words) {
        if (status == 401) return unauthorized();
        if (status == 201) return new Reply(Kind.OK, null, null);
        if (status == 409) return new Reply(Kind.REFUSED, ALREADY_THERE, words);
        if (status == 400 || status == 507) return refused(words.isEmpty() ? "The Pi did not take the file." : words);
        return server(status);
    }

    static Reply image(int status, byte[] data) {
        if (status == 401) return unauthorized();
        return status == 200 ? new Reply(Kind.OK, data, null) : server(status);
    }
}
