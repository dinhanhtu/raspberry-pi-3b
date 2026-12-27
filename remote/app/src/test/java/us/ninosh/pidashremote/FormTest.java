package us.ninosh.pidashremote;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertNull;

import org.junit.Test;

public class FormTest {
    @Test
    public void bodyEncodesNamesAndValues() {
        assertEquals("path=Rock%2FNeon%20Sky.mp3&replace=1", Form.body("path", "Rock/Neon Sky.mp3", "replace", "1"));
    }

    @Test
    public void nonAsciiGoesOutAsUtf8() {
        assertEquals("name=caf%C3%A9%20%26%20%E2%99%AA", Form.body("name", "caf\u00e9 & \u266a"));
    }

    @Test
    public void decodeUndoesEncode() {
        String s = "caf\u00e9 & \u266a/100% + more";
        assertEquals(s, Form.decode(Form.encode(s)));
    }

    @Test
    public void plusIsASpaceAndAStrayPercentStays() {
        assertEquals("a b", Form.decode("a+b"));
        assertEquals("50%", Form.decode("50%"));
        assertEquals("%zz", Form.decode("%zz"));
    }

    @Test
    public void queryFindsTheKeyOfAnXLocation() {
        assertEquals("a b", Form.query("/?ok=1&err=a%20b", "err"));
        assertNull(Form.query("/", "err"));
        assertNull(Form.query("/?ok=1", "err"));
        assertNull(Form.query(null, "err"));
    }
}
