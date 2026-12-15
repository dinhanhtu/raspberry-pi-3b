package us.ninosh.pidash;

import java.io.IOException;
import java.net.HttpURLConnection;
import java.net.URL;

/** Whether the Pi answers at an address: its cheap `/health` route, with a short wait. */
final class Probe {
    private static final int WAIT_MS = 1500;

    private Probe() {}

    /** Ask every address at once: the wait is one probe, not the sum. Blocks until all have answered or timed out. */
    static boolean[] all(String[] addresses) throws InterruptedException {
        boolean[] reached = new boolean[addresses.length];
        Thread[] probes = new Thread[addresses.length];
        for (int i = 0; i < addresses.length; i++) {
            final int at = i;
            probes[i] = new Thread(() -> reached[at] = answers(addresses[at]));
            probes[i].start();
        }
        for (Thread t : probes) t.join();
        return reached;
    }

    private static boolean answers(String address) {
        HttpURLConnection c = null;
        try {
            c = (HttpURLConnection) new URL(address + "/health").openConnection();
            c.setConnectTimeout(WAIT_MS);
            c.setReadTimeout(WAIT_MS);
            return c.getResponseCode() == 200;
        } catch (IOException e) {
            return false; // refused, unresolvable or silent: not on this phone's path
        } finally {
            if (c != null) c.disconnect();
        }
    }
}
