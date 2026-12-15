package us.ninosh.pidash;

import java.net.URI;

/** Where the Pi can be reached from this phone, and which page of it the app keeps. Pure, so it is unit-tested. */
final class Addresses {
    private Addresses() {}

    /** In order of preference. The tailnet name is https, which the page needs to record the microphone; the other two
     * are plain http, for a phone that is on the Pi's Wi-Fi (the LAN address is the router's lease, so it may move)
     * or on Tailscale without MagicDNS. */
    static final String[] CANDIDATES = {
        "https://raspberrypi-1.tail433491.ts.net",
        "http://10.96.13.94:8080",
        "http://100.89.17.83:8080",
    };

    /** The most preferred address that answered, or null when none did. */
    static String firstReachable(String[] candidates, boolean[] reached) {
        for (int i = 0; i < candidates.length; i++) if (reached[i]) return candidates[i];
        return null;
    }

    /** Whether `url` is on `origin`: the page stays in the app, anything else is handed to the phone's browser. */
    static boolean sameOrigin(String origin, String url) {
        try {
            URI a = URI.create(origin);
            URI b = URI.create(url);
            return a.getScheme().equalsIgnoreCase(b.getScheme())
                    && a.getHost().equalsIgnoreCase(b.getHost())
                    && port(a) == port(b);
        } catch (RuntimeException e) {
            return false; // a malformed address is not the Pi's
        }
    }

    private static int port(URI u) {
        if (u.getPort() != -1) return u.getPort();
        return "https".equalsIgnoreCase(u.getScheme()) ? 443 : 80;
    }

    /** The page worth reopening on: its path and query, or null for the top, the page's own internal reads and files
     * (the player is where a visit starts anyway), and any address outside `origin`. */
    static String pageOf(String origin, String url) {
        if (!sameOrigin(origin, url)) return null;
        URI u = URI.create(url);
        String path = u.getRawPath();
        if (path == null || path.isEmpty() || path.equals("/")) return null;
        String first = path.substring(1).split("/", 2)[0];
        if (first.equals("frag") || first.equals("act") || first.equals("api") || first.equals("dx")) return null;
        if (first.contains(".")) return null; // a stylesheet, a manifest, an icon
        return u.getRawQuery() == null ? path : path + "?" + u.getRawQuery();
    }

    /** The address to open on `origin`: the kept page when it is a page of this app, else the top. */
    static String openAt(String origin, String kept) {
        if (kept == null || !kept.startsWith("/") || kept.startsWith("//")) return origin + "/";
        return origin + kept;
    }
}
