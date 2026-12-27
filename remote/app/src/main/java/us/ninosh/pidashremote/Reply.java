package us.ninosh.pidashremote;

import org.json.JSONException;
import org.json.JSONObject;

/** One answer of the Pi, sorted by what the app should do about it. */
final class Reply {
    enum Kind { OK, UNAUTHORIZED, OFFLINE, REFUSED, SERVER }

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

    static Reply image(int status, byte[] data) {
        if (status == 401) return unauthorized();
        return status == 200 ? new Reply(Kind.OK, data, null) : server(status);
    }
}
