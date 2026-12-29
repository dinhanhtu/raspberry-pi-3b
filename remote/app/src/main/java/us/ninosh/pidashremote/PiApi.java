package us.ninosh.pidashremote;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.ScheduledFuture;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;

/** The Pi's routes, synchronously. Call it from a background thread. */
final class PiApi {
    private static final int MAX_BODY = 4 * 1024 * 1024;
    /** After the last byte the Pi still flushes the file to its SD card before it answers. */
    private static final int UPLOAD_ANSWER_MS = 120000;
    private static final int PROGRESS_STEP = 256 * 1024;
    /** No byte accepted for this long and the upload is dropped for a retry. */
    private static final long STALL_MS = 30000;
    private static final ScheduledExecutorService WATCH = Executors.newSingleThreadScheduledExecutor(r -> {
        Thread t = new Thread(r, "pidash-stall");
        t.setDaemon(true);
        return t;
    });

    /** Monotonic milliseconds; unlike SystemClock it also runs in the unit tests. */
    private static long now() {
        return System.nanoTime() / 1_000_000;
    }

    /** The bytes of one file; opened when the upload starts, so a file that went away is a refusal, not a crash. */
    interface Source {
        InputStream open() throws IOException;
    }

    /** Bytes sent so far, called from the uploading thread. */
    interface Progress {
        void sent(long bytes);
    }

    private final String origin;
    private final String authorization;

    /** `authorization` is sent to the public name only; null when there is no password to send. */
    PiApi(String origin, String authorization) {
        this.origin = origin;
        this.authorization = Addresses.needsPassword(origin) ? authorization : null;
    }

    Reply get(String path) {
        return run(path, null, false);
    }

    Reply image(String path) {
        return run(path, null, true);
    }

    /** `pairs` are form fields. x-pi-fetch makes the Pi answer 204 with x-location instead of redirecting a page. */
    Reply post(String path, String... pairs) {
        return run(path, Form.body(pairs), false);
    }

    /** Asks before a song is sent, so one the Pi has is not sent at all. */
    Reply have(String path) {
        HttpURLConnection conn = null;
        try {
            conn = connect(path, 10000);
            return Reply.have(conn.getResponseCode());
        } catch (IOException e) {
            return Reply.offline("Cannot reach the Pi: " + Net.describe(e) + ".");
        } finally {
            if (conn != null) conn.disconnect();
        }
    }

    /** `cancelled` is polled between chunks: when it turns true the connection is dropped and the Pi discards the part. */
    private static final class Cancelled extends IOException {}

    /** One file as the raw body, streamed: `length` is its size, or -1 when the phone does not know it. */
    Reply upload(String path, Source source, long length, Progress progress, java.util.function.BooleanSupplier cancelled) {
        HttpURLConnection conn = null;
        ScheduledFuture<?> watch = null;
        AtomicBoolean stalled = new AtomicBoolean();
        Stall stall = new Stall(STALL_MS, now());
        try (InputStream in = source.open()) {
            conn = connect(path, UPLOAD_ANSWER_MS);
            HttpURLConnection watched = conn;
            watch = WATCH.scheduleWithFixedDelay(() -> {
                if (stall.stuck(now()) && stalled.compareAndSet(false, true)) watched.disconnect();
            }, 5, 5, TimeUnit.SECONDS);
            conn.setRequestMethod("POST");
            conn.setDoOutput(true);
            conn.setRequestProperty("Content-Type", "application/octet-stream");
            if (length >= 0) conn.setFixedLengthStreamingMode(length);
            else conn.setChunkedStreamingMode(0);
            try (OutputStream out = conn.getOutputStream()) {
                byte[] chunk = new byte[16 * 1024];
                long sent = 0;
                long reported = 0;
                int n;
                while ((n = in.read(chunk)) > 0) {
                    if (cancelled.getAsBoolean()) throw new Cancelled();
                    out.write(chunk, 0, n);
                    stall.moved(now());
                    sent += n;
                    if (sent - reported >= PROGRESS_STEP) {
                        reported = sent;
                        progress.sent(sent);
                    }
                }
            }
            // The Pi now flushes to its SD card, which is slow on purpose and answers within UPLOAD_ANSWER_MS.
            watch.cancel(false);
            int status = conn.getResponseCode();
            InputStream answer = status >= 400 ? conn.getErrorStream() : conn.getInputStream();
            return Reply.upload(status, answer == null ? "" : new String(read(answer), StandardCharsets.UTF_8));
        } catch (Cancelled e) {
            return Reply.refused("Cancelled.");
        } catch (java.io.FileNotFoundException e) {
            return Reply.refused("The phone could not read that file.");
        } catch (IOException e) {
            if (stalled.get()) return Reply.offline("Cannot reach the Pi: nothing moved for " + STALL_MS / 1000 + " s.");
            return Reply.offline("Cannot reach the Pi: " + Net.describe(e) + ".");
        } finally {
            if (watch != null) watch.cancel(false);
            if (conn != null) conn.disconnect();
        }
    }

    private HttpURLConnection connect(String path, int readTimeoutMs) throws IOException {
        HttpURLConnection conn = (HttpURLConnection) new URL(origin + path).openConnection();
        conn.setConnectTimeout(5000);
        conn.setReadTimeout(readTimeoutMs);
        conn.setInstanceFollowRedirects(false);
        if (authorization != null) conn.setRequestProperty("Authorization", authorization);
        return conn;
    }

    private Reply run(String path, String form, boolean image) {
        HttpURLConnection conn = null;
        try {
            // A write can run as long as joining a network does (35 s on the Pi); a read never should.
            conn = connect(path, form == null ? 10000 : 45000);
            if (form != null) {
                conn.setRequestMethod("POST");
                conn.setDoOutput(true);
                conn.setRequestProperty("x-pi-fetch", "1");
                conn.setRequestProperty("Content-Type", "application/x-www-form-urlencoded");
                try (OutputStream out = conn.getOutputStream()) {
                    out.write(form.getBytes(StandardCharsets.UTF_8));
                }
            }
            int status = conn.getResponseCode();
            if (form != null) return Reply.act(status, conn.getHeaderField("x-location"));
            InputStream in = status >= 400 ? conn.getErrorStream() : conn.getInputStream();
            byte[] body = in == null ? new byte[0] : read(in);
            return image ? Reply.image(status, body) : Reply.read(status, new String(body, StandardCharsets.UTF_8));
        } catch (IOException e) {
            return Reply.offline("Cannot reach the Pi: " + Net.describe(e) + ".");
        } finally {
            if (conn != null) conn.disconnect();
        }
    }

    private static byte[] read(InputStream in) throws IOException {
        try (InputStream s = in) {
            ByteArrayOutputStream buf = new ByteArrayOutputStream();
            byte[] chunk = new byte[8192];
            int n;
            while ((n = s.read(chunk)) > 0 && buf.size() < MAX_BODY) buf.write(chunk, 0, n);
            return buf.toByteArray();
        }
    }
}
