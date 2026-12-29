package us.ninosh.pidashremote;

import static org.junit.Assert.assertArrayEquals;
import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertTrue;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.FileNotFoundException;
import java.io.IOException;
import java.net.InetAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.util.concurrent.atomic.AtomicReference;
import org.junit.Test;

public class UploadTest {
    /** A Pi that keeps what it was sent (plain or chunked) and answers once with `status` and `words`. */
    private static ServerSocket pi(int status, String words, AtomicReference<byte[]> got, AtomicReference<String> asked) throws Exception {
        ServerSocket server = new ServerSocket(0, 5, InetAddress.getLoopbackAddress());
        Thread t = new Thread(() -> {
            try (Socket c = server.accept()) {
                DataInputStream in = new DataInputStream(c.getInputStream());
                asked.set(line(in));
                int length = -1;
                boolean chunked = false;
                for (String h = line(in); !h.isEmpty(); h = line(in)) {
                    String low = h.toLowerCase();
                    if (low.startsWith("content-length:")) length = Integer.parseInt(low.substring(15).trim());
                    if (low.startsWith("transfer-encoding:") && low.contains("chunked")) chunked = true;
                }
                ByteArrayOutputStream body = new ByteArrayOutputStream();
                if (chunked) {
                    for (int n = Integer.parseInt(line(in).trim(), 16); n > 0; n = Integer.parseInt(line(in).trim(), 16)) {
                        byte[] chunk = new byte[n];
                        in.readFully(chunk);
                        body.write(chunk);
                        line(in);
                    }
                } else {
                    byte[] all = new byte[length];
                    in.readFully(all);
                    body.write(all);
                }
                got.set(body.toByteArray());
                byte[] out = words.getBytes();
                c.getOutputStream().write(("HTTP/1.1 " + status + " x\r\nContent-Length: " + out.length + "\r\nConnection: close\r\n\r\n").getBytes());
                c.getOutputStream().write(out);
            } catch (IOException e) {
                // closed by the test
            }
        });
        t.setDaemon(true);
        t.start();
        return server;
    }

    private static String line(DataInputStream in) throws IOException {
        StringBuilder sb = new StringBuilder();
        for (int b = in.read(); b >= 0 && b != '\n'; b = in.read()) if (b != '\r') sb.append((char) b);
        return sb.toString();
    }

    private static PiApi to(ServerSocket server) {
        return new PiApi("http://127.0.0.1:" + server.getLocalPort(), null);
    }

    @Test
    public void aSongGoesAsTheRawBodyAndProgressIsReported() throws Exception {
        AtomicReference<byte[]> got = new AtomicReference<>();
        AtomicReference<String> asked = new AtomicReference<>();
        ServerSocket server = pi(201, "Stored.", got, asked);
        try {
            byte[] song = new byte[600 * 1024];
            for (int i = 0; i < song.length; i++) song[i] = (byte) i;
            long[] last = {0};
            Reply r = to(server).upload("/native/upload?name=a.mp3&dir=Uploads", () -> new ByteArrayInputStream(song), song.length, b -> last[0] = b, () -> false);
            assertTrue(r.error, r.ok());
            assertArrayEquals(song, got.get());
            assertEquals("POST /native/upload?name=a.mp3&dir=Uploads HTTP/1.1", asked.get());
            assertTrue("progress " + last[0], last[0] > 0 && last[0] <= song.length);
        } finally {
            server.close();
        }
    }

    @Test
    public void aSongWhoseSizeIsUnknownStillGoes() throws Exception {
        AtomicReference<byte[]> got = new AtomicReference<>();
        ServerSocket server = pi(201, "Stored.", got, new AtomicReference<>());
        try {
            assertTrue(to(server).upload("/native/upload?name=a.mp3", () -> new ByteArrayInputStream(new byte[] {1, 2, 3}), -1, b -> {}, () -> false).ok());
            assertArrayEquals(new byte[] {1, 2, 3}, got.get());
        } finally {
            server.close();
        }
    }

    @Test
    public void aFileThePiAlreadyHasIsCountedApartFromAFailure() throws Exception {
        ServerSocket server = pi(409, "Already on the Pi.", new AtomicReference<>(), new AtomicReference<>());
        try {
            Reply r = to(server).upload("/native/upload?name=a.mp3", () -> new ByteArrayInputStream(new byte[1]), 1, b -> {}, () -> false);
            assertEquals(Reply.Kind.REFUSED, r.kind);
            assertEquals(Reply.ALREADY_THERE, r.value);
        } finally {
            server.close();
        }
    }

    @Test
    public void aRefusalCarriesThePisWords() throws Exception {
        ServerSocket server = pi(507, "The Pi's disk is full.", new AtomicReference<>(), new AtomicReference<>());
        try {
            Reply r = to(server).upload("/native/upload?name=a.mp3", () -> new ByteArrayInputStream(new byte[1]), 1, b -> {}, () -> false);
            assertEquals(Reply.Kind.REFUSED, r.kind);
            assertEquals("The Pi's disk is full.", r.error);
        } finally {
            server.close();
        }
    }

    @Test
    public void aFileThePhoneCannotReadIsRefusedWithoutAskingThePi() {
        Reply r = new PiApi("http://127.0.0.1:1", null).upload("/native/upload?name=a.mp3", () -> {
            throw new FileNotFoundException();
        }, 1, b -> {}, () -> false);
        assertEquals(Reply.Kind.REFUSED, r.kind);
    }

    @Test
    public void aCancelledUploadStopsSendingAndIsNotAFailureOfThePi() throws Exception {
        ServerSocket server = pi(201, "Stored.", new AtomicReference<>(), new AtomicReference<>());
        try {
            boolean[] stop = {false};
            long[] sent = {0};
            Reply r = to(server).upload("/native/upload?name=a.mp3", () -> new ByteArrayInputStream(new byte[4 * 1024 * 1024]), 4 * 1024 * 1024,
                b -> { sent[0] = b; stop[0] = true; }, () -> stop[0]);
            assertEquals(Reply.Kind.REFUSED, r.kind);
            assertEquals("Cancelled.", r.error);
            assertTrue(sent[0] < 4 * 1024 * 1024);
        } finally {
            server.close();
        }
    }
}
