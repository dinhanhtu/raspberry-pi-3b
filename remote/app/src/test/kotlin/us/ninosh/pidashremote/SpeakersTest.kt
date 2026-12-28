package us.ninosh.pidashremote

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class SpeakersTest {
    @Test fun dbSaysBoostOrCutWithTheSign() {
        assertEquals("+3 dB", Steps.db(3))
        assertEquals("\u22122 dB", Steps.db(-2))
        assertEquals("0 dB", Steps.db(0))
    }

    @Test fun aPressNeverLeavesWhatThePiAccepts() {
        assertEquals(10, Steps.moved(9, 5, -10, 10))
        assertEquals(-10, Steps.moved(-9, -5, -10, 10))
        assertEquals(0, Steps.moved(50, -100, 0, 3000))
        assertEquals(130, Steps.moved(120, 10, 0, 3000))
    }

    @Test fun cardTintsCycleThroughTheLightsOfTheCombination() {
        val w = Combos.speakers
        assertEquals(listOf(w.accent, w.glow2, w.glow3, w.accent, w.glow2), (0..4).map(w::light))
    }

    @Test fun aBurstOfMovesLeavesOnlyTheNewestToSend() {
        val p = Pending()
        p.offer(10f)
        p.offer(42f)
        assertEquals(42f, p.take()!!, 0f)
        assertNull(p.take())
    }

    @Test fun fixtureSpeakerGetsItsBluetoothVolumeAndDelay() {
        val m = AudioModel(Fixtures.value("audio.json"))
        val hoco = m.sinks.first { it.label == "HOCO" }
        assertEquals("HOCO HC35 A2DP - A2DP", hoco.control)
        assertEquals(33, hoco.volume)
        assertEquals(350, hoco.delayMs)
        assertNull(m.sinks.first { it.label == "Desk" }.control)
    }
}
