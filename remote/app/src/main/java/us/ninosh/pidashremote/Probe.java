package us.ninosh.pidashremote;

import java.io.IOException;
import java.net.HttpURLConnection;
import java.net.URL;

/** Whether the Pi answers at an address: its cheap `/health` route. The public name answers 401 until the page sends
 * the password, which still proves the Pi is there; the page asks for the password itself. */
final class Probe {
    static final String OK = "ok";
    // A phone that reaches the Pi through a Tailscale relay needs seconds to open a path and finish a TLS handshake.
    static final int WAIT_MS = 6000;

    private Probe() {}

    /** Ask every address at once and return the index of the most preferred that answers, or -1 when none does.
     * `notes[i]` becomes {@link #OK} or why address i failed, for every address up to the one returned. */
    static int first(String[] addresses, String[] notes, int waitMs) throws InterruptedException {
        Thread[] probes = new Thread[addresses.length];
        for (int i = 0; i < addresses.length; i++) {
            final int at = i;
            probes[i] = new Thread(() -> notes[at] = ask(addresses[at], waitMs));
            probes[i].start();
        }
        for (int i = 0; i < probes.length; i++) {
            probes[i].join();
            if (OK.equals(notes[i])) return i;
        }
        return -1;
    }

    private static String ask(String address, int waitMs) {
        HttpURLConnection c = null;
        try {
            c = (HttpURLConnection) new URL(address + "/health").openConnection();
            c.setConnectTimeout(waitMs);
            c.setReadTimeout(waitMs);
            int code = c.getResponseCode();
            return code == 200 || code == 401 ? OK : "HTTP " + code;
        } catch (IOException e) {
            return e.getClass().getSimpleName(); // refused, unresolvable or silent: not on this phone's path
        } finally {
            if (c != null) c.disconnect();
        }
    }
}
