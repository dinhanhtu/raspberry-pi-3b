package us.ninosh.pidashremote

import org.junit.Assert.assertEquals
import org.junit.Test

class SettleTest {
    @Test fun followsTheServerWhenUntouched() {
        assertEquals(40f, Settle().shown(40f, 0), 0f)
    }

    @Test fun holdsTheFingerValueWhileDragging() {
        val s = Settle()
        s.drag(75f)
        assertEquals(75f, s.shown(40f, 1_000_000), 0f)
    }

    @Test fun holdsAfterReleaseUntilTheWindowEnds() {
        val s = Settle()
        s.release(75f, 1000)
        assertEquals(75f, s.shown(40f, 1000 + Settle.MS - 1), 0f)
        assertEquals(40f, s.shown(40f, 1000 + Settle.MS), 0f)
    }

    @Test fun aFailedWriteReturnsToTheServerAtOnce() {
        val s = Settle()
        s.release(75f, 1000)
        s.fail()
        assertEquals(40f, s.shown(40f, 1001), 0f)
    }
}
