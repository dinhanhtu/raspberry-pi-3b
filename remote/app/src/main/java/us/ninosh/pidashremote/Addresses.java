package us.ninosh.pidashremote;

import java.net.URI;

/** Where the Pi can be reached from this phone. Pure, so it is unit-tested. */
final class Addresses {
    /** The one name that sits behind HTTP Basic auth; LAN and tailnet addresses are open. */
    static final String PUBLIC_HOST = "pi-dash.ninosh.us";

    /** In order of preference, after the Pi's address on the phone's own Wi-Fi when {@link Lan} finds one: that is
     * the shortest path, and it moves with the router's lease so it is never written here. The tailnet name is
     * https; the tailnet IP serves a phone on Tailscale without MagicDNS. The public name is last: it works from any
     * network but asks for a password, so it is the way in only when the Pi is not reachable directly. */
    static final String[] CANDIDATES = {
        "https://raspberrypi-1.tail433491.ts.net",
        "http://100.89.17.83:8080",
        "https://" + PUBLIC_HOST,
    };

    private Addresses() {}

    /** Whether requests to `origin` carry the password: only the public name, never an address that is open anyway. */
    static boolean needsPassword(String origin) {
        try {
            return PUBLIC_HOST.equalsIgnoreCase(URI.create(origin).getHost());
        } catch (RuntimeException e) {
            return false; // a malformed address is not the public name
        }
    }
}
