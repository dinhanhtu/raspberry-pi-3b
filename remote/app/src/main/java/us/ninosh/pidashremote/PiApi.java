package us.ninosh.pidashremote;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;

/** The Pi's routes, synchronously. Call it from a background thread. */
final class PiApi {
    private static final int MAX_BODY = 4 * 1024 * 1024;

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

    private Reply run(String path, String form, boolean image) {
        HttpURLConnection conn = null;
        try {
            conn = (HttpURLConnection) new URL(origin + path).openConnection();
            conn.setConnectTimeout(5000);
            // A write can run as long as joining a network does (35 s on the Pi); a read never should.
            conn.setReadTimeout(form == null ? 10000 : 45000);
            conn.setInstanceFollowRedirects(false);
            if (authorization != null) conn.setRequestProperty("Authorization", authorization);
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
