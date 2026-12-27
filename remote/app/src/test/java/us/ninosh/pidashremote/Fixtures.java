package us.ninosh.pidashremote;

import org.json.JSONObject;

import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;

/** The Pi's own answers, captured from a running server into src/test/resources. */
final class Fixtures {
    private Fixtures() {}

    static String text(String name) throws IOException {
        try (InputStream in = Fixtures.class.getResourceAsStream("/" + name)) {
            return new String(in.readAllBytes(), StandardCharsets.UTF_8);
        }
    }

    /** The envelope's value, as the app would hand it to a model. */
    static JSONObject value(String name) throws IOException {
        Reply r = Reply.read(200, text(name));
        return (JSONObject) r.value;
    }
}
