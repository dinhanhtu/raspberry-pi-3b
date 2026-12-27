package us.ninosh.pidashremote;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNotEquals;
import static org.junit.Assert.assertNull;
import static org.junit.Assert.assertTrue;

import org.json.JSONArray;
import org.json.JSONObject;
import org.junit.Test;

/** The models against what a running pi-dash answered (src/test/resources). */
public class ModelsTest {
    @Test
    public void playerFromTheServer() throws Exception {
        Player p = Player.parse(Fixtures.value("player.json"), 1000);
        assertTrue(p.playing());
        assertEquals("Neon Sky", p.title);
        assertEquals("The Lamps", p.artist);
        assertEquals("Night Drive", p.album);
        assertEquals(100, p.volume);
        assertTrue(p.random);
        assertFalse(p.repeat);
        assertEquals(240.0, p.duration, 0);
    }

    @Test
    public void elapsedRunsBetweenPollsAndStopsAtTheEnd() throws Exception {
        Player p = Player.parse(Fixtures.value("player.json"), 1000);
        assertEquals(9.061, p.elapsedAt(1000), 1e-9);
        assertEquals(11.061, p.elapsedAt(3000), 1e-9);
        assertEquals(240.0, p.elapsedAt(1000 + 10_000_000), 0);
    }

    @Test
    public void elapsedStandsStillWhenPaused() throws Exception {
        JSONObject v = Fixtures.value("player.json").put("state", "pause");
        assertEquals(9.061, Player.parse(v, 0).elapsedAt(60_000), 1e-9);
    }

    @Test
    public void aTrackWithoutATitleShowsItsFileName() throws Exception {
        JSONObject v = Fixtures.value("player.json");
        v.getJSONObject("track").put("title", "");
        assertEquals("Neon Sky", Player.parse(v, 0).title);
    }

    @Test
    public void nothingPlayingIsStopped() throws Exception {
        JSONObject v = Fixtures.value("player.json").put("state", "stop").put("track", new JSONObject());
        assertTrue(Player.parse(v, 0).stopped());
    }

    @Test
    public void queueFromTheServer() throws Exception {
        QueueModel q = new QueueModel(Fixtures.value("queue.json"));
        assertEquals(3, q.entries.size());
        assertEquals(0, q.current);
        assertEquals(3, q.length);
        assertEquals("Gravel Road", q.entries.get(2).title);
        assertEquals("Dust Choir \u00b7 4:00", q.entries.get(2).sub());
    }

    @Test
    public void queueSignatureChangesWhenTheCurrentSongDoes() throws Exception {
        JSONObject a = Fixtures.value("queue.json");
        String before = new QueueModel(a).signature();
        assertEquals(before, new QueueModel(Fixtures.value("queue.json")).signature());
        assertNotEquals(before, new QueueModel(a.put("pos", 1)).signature());
    }

    @Test
    public void savedQueueNames() throws Exception {
        JSONArray a = (JSONArray) Reply.read(200, Fixtures.text("saved.json")).value;
        assertEquals(java.util.Collections.singletonList("evening"), Json.strings(a));
    }

    @Test
    public void browseAFolderHasAParentEvenAtTheTopLevel() throws Exception {
        BrowseModel b = new BrowseModel(Fixtures.value("browse.json"));
        assertEquals("Rock", b.path);
        assertEquals("", b.parent);
        assertEquals(3, b.items.size());
        assertFalse(b.items.get(0).dir);
        assertEquals("Rock/Neon Sky.mp3", b.items.get(0).path);
        assertEquals("The Lamps \u00b7 4:00", b.items.get(0).sub);
    }

    @Test
    public void browseTheTopHasNoParentAndListsFoldersFirst() throws Exception {
        BrowseModel b = new BrowseModel(Fixtures.value("browse_root.json"));
        assertNull(b.parent);
        assertTrue(b.items.get(0).dir);
        assertEquals("Jazz", b.items.get(0).path);
        assertEquals("Rock", b.items.get(1).title);
        assertEquals("Loose Track", b.items.get(2).title);
        assertEquals("Loose.mp3", b.items.get(2).path);
    }

    @Test
    public void searchResultsAreFiles() throws Exception {
        BrowseModel b = new BrowseModel(Fixtures.value("search.json"));
        assertEquals(1, b.items.size());
        assertEquals("Blue Hour", b.items.get(0).title);
    }

    @Test
    public void audioFromTheServer() throws Exception {
        AudioModel a = new AudioModel(Fixtures.value("audio.json"));
        assertEquals("null", a.outputs.get(0).name);
        assertTrue(a.outputs.get(0).enabled);
        assertFalse(a.outputs.get(1).enabled);
        assertEquals(80, a.stageLevel);
        assertEquals(120, a.stageDelayMs);
        assertEquals(3000, a.maxDelayMs);
        assertEquals("PCM", a.cardControl);
        assertEquals(55, a.cardLevel);
        assertTrue(a.cardMuted);
        assertTrue(a.stageNote.contains("card.pcm"));
    }

    @Test
    public void eachSpeakerFindsItsOwnVolume() throws Exception {
        AudioModel a = new AudioModel(Fixtures.value("audio.json"));
        AudioModel.Sink hoco = a.sinks.get(0);
        assertEquals("HOCO", hoco.label);
        assertTrue(hoco.enabled);
        assertEquals(350, hoco.delayMs);
        assertEquals("HOCO HC35 A2DP - A2DP", hoco.control);
        assertEquals(33, hoco.volume);
        AudioModel.Sink desk = a.sinks.get(1);
        assertFalse(desk.enabled);
        assertNull(desk.control);
        assertEquals(-1, desk.volume);
    }

    @Test
    public void aReadyStageHasNoNote() throws Exception {
        JSONObject v = Fixtures.value("audio.json");
        v.getJSONObject("stage").put("ready", true);
        assertEquals("", new AudioModel(v).stageNote);
    }

    @Test
    public void speakerMatchIsCaseInsensitiveBothWays() {
        assertTrue(AudioModel.speaksFor("hoco hc35", "HOCO"));
        assertTrue(AudioModel.speaksFor("Desk", "Desk speaker"));
        assertFalse(AudioModel.speaksFor("HOCO", ""));
        assertFalse(AudioModel.speaksFor("HOCO", "Desk"));
    }

    @Test
    public void audioSignatureIgnoresValuesButNotNames() throws Exception {
        String sig = new AudioModel(Fixtures.value("audio.json")).signature();
        JSONObject moved = Fixtures.value("audio.json").put("max_delay_ms", 3000);
        moved.getJSONArray("sinks").getJSONObject(0).put("delay_ms", 10);
        assertEquals(sig, new AudioModel(moved).signature());
        moved.getJSONArray("outputs").getJSONObject(1).put("name", "Den");
        assertNotEquals(sig, new AudioModel(moved).signature());
    }
}
