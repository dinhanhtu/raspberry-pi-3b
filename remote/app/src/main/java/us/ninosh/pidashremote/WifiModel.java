package us.ninosh.pidashremote;

import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;

/** GET /native/wifi: the link the Pi is on, and what the last scan found. */
final class WifiModel {
    static final class Network {
        final String ssid;
        final int signal;
        final String security;
        final boolean active;
        final boolean saved;

        private Network(JSONObject o) {
            ssid = Json.str(o, "ssid");
            signal = Json.num(o, "signal", 0);
            security = Json.str(o, "security");
            active = o.optBoolean("active");
            saved = o.optBoolean("saved");
        }

        boolean open() {
            return security.isEmpty();
        }

        /** A saved or current network joins without asking again; a new secured one needs its password. */
        boolean needsPassword() {
            return !open() && !saved && !active;
        }

        String detail() {
            return word(signal) + " \u00b7 " + signal + "% \u00b7 " + (open() ? "open" : security);
        }
    }

    final String ssid;
    final String state;
    final String ip;
    final String device;
    final int signal;
    final List<Network> networks = new ArrayList<>();

    WifiModel(JSONObject v) {
        JSONObject s = v.optJSONObject("status");
        if (s == null) s = new JSONObject();
        ssid = Json.str(s, "ssid");
        state = Json.str(s, "state");
        ip = Json.str(s, "ip");
        device = Json.str(s, "device");
        signal = Json.num(s, "signal", 0);
        for (JSONObject o : Json.objects(v, "scanned")) networks.add(new Network(o));
    }

    /** The Pi forgets a scan after three minutes, so the page keeps the last list it saw until a newer scan replaces it. */
    void keepScan(List<Network> last) {
        if (networks.isEmpty()) networks.addAll(last);
    }

    /** "5 s ago", "3 min ago": how old the list on screen is. */
    static String ago(long seconds) {
        if (seconds < 5) return "just now";
        if (seconds < 60) return seconds + " s ago";
        if (seconds < 3600) return seconds / 60 + " min ago";
        return seconds / 3600 + " h ago";
    }

    boolean connected() {
        return state.equals("connected");
    }

    /** NetworkManager's link quality (0-100), in the web page's words. */
    static String word(int signal) {
        return signal >= 70 ? "strong" : signal >= 45 ? "ok" : "weak";
    }

    String link() {
        return connected() ? word(signal) + " \u00b7 " + signal + "%" : state;
    }

    /** Equal when the network rows would read and act the same. */
    String signature() {
        StringBuilder s = new StringBuilder();
        for (Network n : networks) s.append(n.ssid).append(n.detail()).append(n.active).append(n.saved).append('|');
        return s.toString();
    }
}
