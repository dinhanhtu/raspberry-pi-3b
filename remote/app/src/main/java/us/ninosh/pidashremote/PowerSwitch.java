package us.ninosh.pidashremote;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;

/** One Wi-Fi power switch from GET /native/switches. */
final class PowerSwitch {
    final String ip;
    final String name;
    /** False when the switch did not answer the Pi: unplugged, or on another network. */
    final boolean reachable;
    final boolean on;

    PowerSwitch(JSONObject v) {
        ip = Json.str(v, "ip");
        name = Json.str(v, "name");
        reachable = !v.isNull("on") && v.has("on");
        on = reachable && v.optBoolean("on");
    }

    static List<PowerSwitch> list(JSONArray a) {
        List<PowerSwitch> out = new ArrayList<>();
        for (int i = 0; a != null && i < a.length(); i++) {
            JSONObject o = a.optJSONObject(i);
            if (o != null) out.add(new PowerSwitch(o));
        }
        return out;
    }
}
