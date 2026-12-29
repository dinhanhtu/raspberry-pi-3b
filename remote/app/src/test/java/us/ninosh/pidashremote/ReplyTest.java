package us.ninosh.pidashremote;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertNull;
import static org.junit.Assert.assertSame;
import static org.junit.Assert.assertTrue;

import org.json.JSONArray;
import org.junit.Test;

public class ReplyTest {
    @Test
    public void readsTheValueOfARealEnvelope() throws Exception {
        Reply r = Reply.read(200, Fixtures.text("player.json"));
        assertTrue(r.ok());
        assertTrue(r.value instanceof org.json.JSONObject);
    }

    @Test
    public void aListValueStaysAList() throws Exception {
        Reply r = Reply.read(200, Fixtures.text("saved.json"));
        assertEquals("evening", ((JSONArray) r.value).getString(0));
    }

    @Test
    public void anErrorInTheEnvelopeIsTheServersTroubleAndKeepsNoValue() {
        Reply r = Reply.read(200, "{\"value\":{},\"error\":\"mpd: connection refused\"}");
        assertEquals(Reply.Kind.SERVER, r.kind);
        assertEquals("mpd: connection refused", r.error);
        assertNull(r.value);
    }

    @Test
    public void aJsonNullErrorIsNoError() {
        assertTrue(Reply.read(200, "{\"value\":[],\"error\":null}").ok());
    }

    @Test
    public void a401MeansTheLoginIsWanted() {
        assertEquals(Reply.Kind.UNAUTHORIZED, Reply.read(401, "Unauthorized").kind);
        assertEquals(Reply.Kind.UNAUTHORIZED, Reply.act(401, null).kind);
    }

    @Test
    public void aPageThatIsNotJsonIsNotTheDashboard() {
        assertEquals(Reply.Kind.SERVER, Reply.read(200, "<html>proxy</html>").kind);
        assertEquals(Reply.Kind.SERVER, Reply.read(502, "{\"value\":1}").kind);
    }

    @Test
    public void aPostThatWasDone() {
        assertTrue(Reply.act(204, "/").ok());
        assertTrue(Reply.act(204, "/bluetooth").ok());
    }

    @Test
    public void aPostTheDashboardRefusedCarriesItsWords() {
        Reply r = Reply.act(204, "/?err=delay%20above%203000%20ms");
        assertEquals(Reply.Kind.REFUSED, r.kind);
        assertEquals("delay above 3000 ms", r.error);
        assertEquals("no Bluetooth output named \"x\"",
                Reply.act(204, "/bluetooth?err=no%20Bluetooth%20output%20named%20%22x%22").error);
    }

    @Test
    public void aPostAnsweredWithAPageIsNotADone() {
        assertEquals(Reply.Kind.SERVER, Reply.act(303, "/").kind);
    }

    @Test
    public void coverBytesPassThrough() {
        byte[] data = {1, 2, 3};
        assertSame(data, Reply.image(200, data).value);
        assertEquals(Reply.Kind.SERVER, Reply.image(404, data).kind);
    }

    @Test
    public void onlyA200MeansTheSongIsThere() {
        assertTrue(Reply.have(200).ok());
        assertEquals(Reply.Kind.REFUSED, Reply.have(404).kind);
        assertEquals(Reply.Kind.REFUSED, Reply.have(500).kind);
        assertEquals(Reply.Kind.UNAUTHORIZED, Reply.have(401).kind);
    }
}
