package us.ninosh.pidashremote

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class WifiLogicTest {
    private val wifi = WifiModel(Fixtures.value("wifi.json"))

    @Test fun barsFollowTheLinkQualityPercentage() {
        assertEquals(listOf(0, 1, 1, 2, 2, 3, 3, 4, 4), listOf(0, 1, 24, 25, 49, 50, 74, 75, 100).map { signalBars(it) })
    }

    @Test fun savedNetworksComeFirstCurrentOneAtTheTopThenStrongest() {
        val n = Networks.of(wifi.networks)
        assertEquals(listOf("Nizosh", "Tqxiem"), n.saved.map { it.ssid })
        assertEquals(listOf("Cafe", "Lola 2"), n.available.map { it.ssid })
    }

    @Test fun anEmptyScanGivesEmptyLists() {
        val n = Networks.of(emptyList())
        assertEquals(0, n.saved.size + n.available.size)
    }

    @Test fun theAgeStartsAtTheFirstReadWithNetworksAfterAScan() {
        val c = ScanClock()
        c.read(true, 1000)
        assertEquals(0L, c.scannedAt)
        c.finished()
        c.read(false, 2000)
        assertEquals(0L, c.scannedAt)
        c.read(true, 3000)
        assertEquals(3000L, c.scannedAt)
        c.read(true, 9000)
        assertEquals(3000L, c.scannedAt)
    }

    @Test fun ageWordsMatchThePage() {
        assertNull(scanAge(0, 5000))
        assertEquals("Scanned just now", scanAge(1000, 3000))
        assertEquals("Scanned 12 s ago", scanAge(1000, 13_000))
        assertEquals("Scanned 3 min ago", scanAge(1000, 181_000))
    }
}
