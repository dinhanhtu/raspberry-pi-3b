package us.ninosh.pidashremote

import org.junit.Assert.assertEquals
import org.junit.Test

class UploadSummaryTest {
    @Test
    fun saysWhatWasAddedAndWhatWasNot() {
        assertEquals("Added 1 song to Uploads", uploadSummary(1, 0, 0, "Uploads"))
        assertEquals("Added 3 songs to Rock, 1 already there, 2 failed", uploadSummary(3, 1, 2, "Rock"))
        assertEquals("1 already there", uploadSummary(0, 1, 0, "Rock"))
        assertEquals("Nothing uploaded", uploadSummary(0, 0, 0, "Rock"))
        assertEquals("Added 2 songs to Rock, cancelled", uploadSummary(2, 0, 0, "Rock", true))
        assertEquals("Cancelled", uploadSummary(0, 0, 0, "Rock", true))
    }
}
