package us.ninosh.pidashremote;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNull;
import static org.junit.Assert.assertTrue;

import java.io.IOException;
import java.net.InetAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.util.Arrays;
import java.util.List;
import org.junit.Test;

public class LanTest {
    /** Answers every request with `code` and `body` on a loopback port. */
    private static ServerSocket host(int code, String body) throws IOException {
        ServerSocket s = new ServerSocket(0, 5, InetAddress.getLoopbackAddress());
        Thread t = new Thread(() -> {
            while (!s.isClosed()) {
                try (Socket c = s.accept()) {
                    c.getInputStream().read(new byte[1024]);
                    c.getOutputStream().write(("HTTP/1.1 " + code + " x\r\nContent-Length: " + body.length()
                            + "\r\nConnection: close\r\n\r\n" + body).getBytes());
                } catch (IOException e) {
                    return; // closed by the test
                }
            }
        });
        t.setDaemon(true);
        t.start();
        return s;
    }

    private static String at(ServerSocket s) {
        return "http://127.0.0.1:" + s.getLocalPort();
    }

    @Test
    public void neighboursAreTheOtherHostsOfTheOwnSubnet() {
        List<String> n = Lan.neighbours(new byte[] {10, (byte) 215, 87, (byte) 200});
        assertEquals(253, n.size());
        assertEquals("http://10.215.87.1:8080", n.get(0));
        assertEquals("http://10.215.87.254:8080", n.get(252));
        assertFalse(n.contains("http://10.215.87.200:8080"));
    }

    @Test
    public void onlyTheDashboardCountsAsTheDashboard() throws Exception {
        try (ServerSocket pi = host(200, "ok\n"); ServerSocket router = host(200, "<html>login</html>");
                ServerSocket gone = host(404, "ok")) {
            assertTrue(Lan.answers(at(pi), 1000));
            assertFalse(Lan.answers(at(router), 1000));
            assertFalse(Lan.answers(at(gone), 1000));
        }
    }

    @Test
    public void theSweepFindsThePiAmongHostsThatAreNot() throws Exception {
        try (ServerSocket pi = host(200, "ok"); ServerSocket router = host(200, "login");
                ServerSocket closed = new ServerSocket(0, 1, InetAddress.getLoopbackAddress())) {
            String shut = at(closed);
            closed.close();
            assertEquals(at(pi), Lan.sweep(Arrays.asList(shut, at(router), at(pi)), 1000));
            assertNull(Lan.sweep(Arrays.asList(shut, at(router)), 1000));
        }
    }
}
