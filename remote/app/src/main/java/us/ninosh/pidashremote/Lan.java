package us.ninosh.pidashremote;

import java.io.IOException;
import java.net.HttpURLConnection;
import java.net.Inet4Address;
import java.net.InterfaceAddress;
import java.net.NetworkInterface;
import java.net.URL;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.concurrent.ExecutorCompletionService;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;

/** Finds the Pi on the Wi-Fi the phone is on. The router hands the Pi a new address whenever it likes, so none is
 * written down: the last one that answered is asked first, and when it does not, the phone's own /24 is swept. */
final class Lan {
    static final int PORT = 8080;
    // Short on purpose: on the Pi's own network a closed or open port answers at once, and anything slower is not it.
    static final int WAIT_MS = 600;
    private static final int THREADS = 64;

    private Lan() {}

    /** The address of the Pi on this Wi-Fi, or null when the phone is not on one or the Pi is not on it.
     * `remembered` is the address returned last time. */
    static String find(String remembered) {
        byte[] own = ownWifi();
        if (own == null) return null;
        if (remembered != null && answers(remembered, WAIT_MS)) return remembered;
        return sweep(neighbours(own), WAIT_MS);
    }

    /** The other 253 hosts of the /24 that `own` is in, as the dashboard's origin on each. */
    static List<String> neighbours(byte[] own) {
        List<String> hosts = new ArrayList<>();
        String net = (own[0] & 0xff) + "." + (own[1] & 0xff) + "." + (own[2] & 0xff) + ".";
        for (int h = 1; h < 255; h++) {
            if (h != (own[3] & 0xff)) hosts.add("http://" + net + h + ":" + PORT);
        }
        return hosts;
    }

    /** The first address that answers like the Pi, or null. Asks them all at once and stops at the first hit. */
    static String sweep(List<String> origins, int waitMs) {
        ExecutorService pool = Executors.newFixedThreadPool(Math.min(THREADS, Math.max(1, origins.size())));
        try {
            ExecutorCompletionService<String> done = new ExecutorCompletionService<>(pool);
            for (String o : origins) done.submit(() -> answers(o, waitMs) ? o : null);
            for (int i = 0; i < origins.size(); i++) {
                Future<String> f = done.take();
                String hit = f.get();
                if (hit != null) return hit;
            }
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        } catch (ExecutionException e) {
            return null; // a probe never throws; nothing to report
        } finally {
            pool.shutdownNow();
        }
        return null;
    }

    /** Whether `origin` is the Pi: /health says "ok". A 200 alone is not enough, a router or printer has pages too. */
    static boolean answers(String origin, int waitMs) {
        HttpURLConnection c = null;
        try {
            c = (HttpURLConnection) new URL(origin + "/health").openConnection();
            c.setConnectTimeout(waitMs);
            c.setReadTimeout(waitMs);
            if (c.getResponseCode() != 200) return false;
            byte[] body = new byte[8];
            int n = c.getInputStream().read(body);
            return n > 0 && new String(body, 0, n).trim().equals("ok");
        } catch (IOException e) {
            return false;
        } finally {
            if (c != null) c.disconnect();
        }
    }

    static boolean onWifi() {
        return ownWifi() != null;
    }

    /** The phone's IPv4 address on its Wi-Fi, or null. Read from the interface so that no permission is needed
     * and a Tailscale tunnel that is up does not hide it. */
    private static byte[] ownWifi() {
        try {
            for (NetworkInterface ni : Collections.list(NetworkInterface.getNetworkInterfaces())) {
                if (!ni.isUp() || !ni.getName().startsWith("wlan")) continue;
                for (InterfaceAddress ia : ni.getInterfaceAddresses()) {
                    if (ia.getAddress() instanceof Inet4Address && ia.getAddress().isSiteLocalAddress()) {
                        return ia.getAddress().getAddress();
                    }
                }
            }
        } catch (IOException e) {
            return null; // no interface list: treat as no Wi-Fi
        }
        return null;
    }
}
