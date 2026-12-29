package us.ninosh.pidashremote

import org.junit.Assert.assertEquals
import org.junit.Test

class UploadRateTest {
    @Test
    fun speedFollowsTheRecentWindowNotTheWholeRun() {
        val rate = Rate(windowMs = 4000)
        assertEquals(0.0, rate.perSecond(), 0.0)
        rate.add(0, 0)
        rate.add(1000, 1_000_000)
        assertEquals(1_000_000.0, rate.perSecond(), 1.0)
        // Ten seconds of a slow link: the fast first second has left the window.
        for (s in 2..10) rate.add(s * 1000L, 1_000_000L + (s - 1) * 100_000L)
        assertEquals(100_000.0, rate.perSecond(), 1.0)
    }

    @Test
    fun sayingSpeedAndTimeLeft() {
        assertEquals("1.5 MB/s · 40 s left", uploadDetail(1_500_000.0, 60_000_000))
        assertEquals("250 kB/s · 4 min left", uploadDetail(250_000.0, 55_000_000))
        assertEquals("250 kB/s", uploadDetail(250_000.0, -1))
        assertEquals("", uploadDetail(0.0, 1000))
        assertEquals("1 h 2 min left", timeLeftText(3700))
    }
}
