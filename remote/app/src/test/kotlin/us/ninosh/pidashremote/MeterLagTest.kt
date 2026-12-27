package us.ninosh.pidashremote

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class MeterLagTest {
    @Test fun aReadingIsShownOnlyOnceTheLagHasPassed() {
        val shown = mutableListOf<Int>()
        val lag = Lag<Int> { shown += it }
        lag.lagMs = 200
        lag.push(1)
        lag.advance(199)
        assertTrue(shown.isEmpty())
        assertTrue(lag.waiting)
        lag.advance(1)
        assertEquals(listOf(1), shown)
        assertFalse(lag.waiting)
    }

    @Test fun readingsComeOutInOrderEachAtItsOwnTime() {
        val shown = mutableListOf<Int>()
        val lag = Lag<Int> { shown += it }
        lag.lagMs = 100
        lag.push(1)
        lag.advance(60)
        lag.push(2)
        lag.advance(40)
        assertEquals(listOf(1), shown)
        lag.advance(60)
        assertEquals(listOf(1, 2), shown)
    }

    @Test fun noLagShowsAtOnce() {
        val shown = mutableListOf<Int>()
        val lag = Lag<Int> { shown += it }
        lag.push(7)
        assertEquals(listOf(7), shown)
    }

    @Test fun theBarsStayDarkUntilTheLagHasPassedAndTheFeedKeepsRunningMeanwhile() {
        val feed = MeterFeed()
        feed.lag.lagMs = 150
        feed.answer(Fixtures.value("meter.json"))
        assertEquals(Ballistics.FLOOR_DB, feed.read()[1].level, 0f)
        assertEquals(7L, feed.seq)
        feed.fall(100)
        assertTrue("held readings must keep the frame loop alive", feed.moving)
        assertEquals(Ballistics.FLOOR_DB, feed.read()[1].level, 0f)
        feed.fall(50)
        assertTrue(feed.read()[1].level > Ballistics.FLOOR_DB)
    }

    @Test fun theDelayMovesInStepsAndStaysInsideWhatTheMeterHolds() {
        assertEquals(175, lagMoved(150, Lag.STEP_MS))
        assertEquals(0, lagMoved(10, -Lag.STEP_MS))
        assertEquals(Lag.MAX_MS, lagMoved(Lag.MAX_MS, Lag.STEP_MS))
    }
}
