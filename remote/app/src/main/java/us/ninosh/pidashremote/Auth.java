package us.ninosh.pidashremote;

import java.nio.charset.StandardCharsets;
import java.util.Base64;

/** The Authorization header for the public name. */
final class Auth {
    private Auth() {}

    static String basic(String user, String password) {
        byte[] raw = (user + ":" + password).getBytes(StandardCharsets.UTF_8);
        return "Basic " + Base64.getEncoder().encodeToString(raw);
    }
}
