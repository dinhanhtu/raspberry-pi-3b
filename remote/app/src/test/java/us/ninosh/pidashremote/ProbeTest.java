package us.ninosh.pidashremote;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertNotEquals;

import java.io.IOException;
import java.net.InetAddress;
import java.net.ServerSocket;
import java.net.Socket;
import org.junit.Test;

public class ProbeTest {
    /** A one-route Pi: answers every request with `code` on a loopback port. */
    private static ServerSocket pi(int code) throws IOException {
        ServerSocket s = new ServerSocket(0, 5, InetAddress.getLoopbackAddress());
        Thread t = new Thread(() -> {
            while (!s.isClosed()) {
                try (Socket c = s.accept()) {
                    c.getInputStream().read(new byte[1024]);
                    c.getOutputStream().write(("HTTP/1.1 " + code + " x\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").getBytes());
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
    public void theMostPreferredAddressThatAnswersWins() throws Exception {
        try (ServerSocket first = pi(200); ServerSocket second = pi(200); ServerSocket refused = new ServerSocket(0, 1, InetAddress.getLoopbackAddress())) {
            String closed = at(refused);
            refused.close();
            String[] notes = new String[3];
            assertEquals(1, Probe.first(new String[] {closed, at(first), at(second)}, notes, 1000));
            assertNotEquals(Probe.OK, notes[0]); // says why the first failed
            assertEquals(Probe.OK, notes[1]);
        }
    }

    @Test
    public void aPasswordGateStillMeansThePiIsThere() throws Exception {
        try (ServerSocket gated = pi(401)) {
            String[] notes = new String[1];
            assertEquals(0, Probe.first(new String[] {at(gated)}, notes, 1000));
        }
    }

    @Test
    public void nothingAnsweringIsMinusOneWithAReasonForEach() throws Exception {
        try (ServerSocket broken = pi(500)) {
            String[] notes = new String[1];
            assertEquals(-1, Probe.first(new String[] {at(broken)}, notes, 1000));
            assertEquals("HTTP 500", notes[0]);
        }
    }
}
