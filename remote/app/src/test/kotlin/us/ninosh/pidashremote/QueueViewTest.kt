package us.ninosh.pidashremote

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Test

class QueueViewTest {
    private fun fixture() = QueueView.parse(Fixtures.value("queue.json"))

    @Test fun rowsKeepTheirFileSoTheColourMatchesThePlayer() {
        val q = fixture()
        assertEquals(listOf("Rock/Neon Sky.mp3", "Rock/Static.mp3", "Rock/Gravel Road.mp3"), q.rows.map { it.file })
        assertEquals(trackColor("Rock/Neon Sky.mp3"), q.rows[0].color)
        assertEquals("The Lamps \u00b7 4:00", q.rows[0].sub)
        assertEquals(0, q.current)
    }

    @Test fun aSongWithoutAFileIsColouredByItsTitle() {
        assertEquals(trackColor("Neon Sky"), QueueRowData(0, "", "Neon Sky", "", 0).color)
    }

    @Test fun wholeQueueHeaderCountsAndAddsUp() {
        assertEquals("3 tracks" to "12 min", fixture().header())
    }

    @Test fun aWindowOfALongerQueueSaysWhichTracks() {
        val v = Fixtures.value("queue.json").put("length", 120)
        assertEquals("120 tracks" to "Tracks 1\u20133 \u00b7 12 min", QueueView.parse(v).header())
    }

    @Test fun oneTrackIsNotPlural() {
        val one = QueueView(listOf(QueueRowData(0, "a.mp3", "A", "", 61)), 0, 1)
        assertEquals("1 track" to "1 min", one.header())
    }

    @Test fun anUnchangedPollComparesEqualSoNothingIsDrawnAgain() {
        assertEquals(fixture(), fixture())
        assertNotEquals(fixture(), QueueView.parse(Fixtures.value("queue.json").put("pos", 1)))
    }

    @Test fun anEmptyQueueHasNoRows() {
        val q = QueueView.parse(JSONObject("{\"entries\":[],\"pos\":-1,\"length\":0}"))
        assertEquals(0, q.rows.size)
        assertEquals(-1, q.current)
    }

    @Test fun runtimeReadsAsALength() {
        assertEquals("45 s", runtime(45))
        assertEquals("12 min", runtime(720))
        assertEquals("1 h", runtime(3600))
        assertEquals("1 h 12 min", runtime(4320))
        assertEquals("2 min", runtime(90))
    }
}
