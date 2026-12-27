package us.ninosh.pidashremote;

import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;

/** application/x-www-form-urlencoded, both ways: what the act routes take and what their x-location carries. */
final class Form {
    private static final String HEX = "0123456789ABCDEF";

    private Form() {}

    /** name, value, name, value ... as one body. */
    static String body(String... pairs) {
        StringBuilder out = new StringBuilder();
        for (int i = 0; i + 1 < pairs.length; i += 2) {
            if (out.length() > 0) out.append('&');
            out.append(encode(pairs[i])).append('=').append(encode(pairs[i + 1]));
        }
        return out.toString();
    }

    static String encode(String s) {
        StringBuilder out = new StringBuilder();
        for (byte b : s.getBytes(StandardCharsets.UTF_8)) {
            char c = (char) (b & 0xff);
            if (c >= 'a' && c <= 'z' || c >= 'A' && c <= 'Z' || c >= '0' && c <= '9' || "-._~".indexOf(c) >= 0) {
                out.append(c);
            } else {
                out.append('%').append(HEX.charAt(c >> 4)).append(HEX.charAt(c & 15));
            }
        }
        return out.toString();
    }

    /** Undoes {@link #encode}; a stray '%' without two hex digits stays as typed. */
    static String decode(String s) {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        byte[] raw = s.getBytes(StandardCharsets.UTF_8);
        for (int i = 0; i < raw.length; i++) {
            int hi = i + 2 < raw.length && raw[i] == '%' ? digit(raw[i + 1]) : -1;
            int lo = hi >= 0 ? digit(raw[i + 2]) : -1;
            if (hi >= 0 && lo >= 0) {
                out.write(hi << 4 | lo);
                i += 2;
            } else {
                out.write(raw[i] == '+' ? ' ' : raw[i]);
            }
        }
        return new String(out.toByteArray(), StandardCharsets.UTF_8);
    }

    private static int digit(byte b) {
        return Character.digit((char) (b & 0xff), 16);
    }

    /** The value of `key` in the query of an x-location, or null. */
    static String query(String location, String key) {
        int q = location == null ? -1 : location.indexOf('?');
        if (q < 0) return null;
        for (String part : location.substring(q + 1).split("&")) {
            int eq = part.indexOf('=');
            if (eq > 0 && part.substring(0, eq).equals(key)) return decode(part.substring(eq + 1));
        }
        return null;
    }
}
