package us.ninosh.pidashremote

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test

class UploadRetryTest {
    @Test
    fun waitsGrowThenTheTriesRunOut() {
        assertEquals(2000L, retryWaitMs(0))
        assertNotNull(retryWaitMs(7))
        assertNull(retryWaitMs(8))
    }

    @Test
    fun theLineSaysWhichTryIsComing() {
        assertEquals("Cannot reach the Pi, retrying 1 of 8: a.mp3", retryLine(0, "a.mp3"))
    }
}
