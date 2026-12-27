package us.ninosh.pidashremote

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class BluetoothActionsTest {
    private val devices = BluetoothModel(Fixtures.value("bluetooth.json")).devices

    @Test fun aConnectedPairedTrustedDeviceCanBeDisconnectedUntrustedAndRemoved() {
        assertEquals(listOf("disconnect", "untrust", "remove"), deviceActions(devices[0]).map { it.action })
    }

    @Test fun anUnpairedDeviceCanBePaired() {
        assertEquals(listOf("connect", "pair", "trust", "remove"), deviceActions(devices[1]).map { it.action })
    }

    @Test fun onlyRemovingAsksFirstAndNamesTheDevice() {
        val asks = deviceActions(devices[0]).filter { it.confirm != null }
        assertEquals(listOf("Remove"), asks.map { it.label })
        assertEquals("Forget HOCO HC35?", asks[0].confirm)
        assertEquals("Forget AA:BB:CC:DD:EE:01?", deviceActions(devices[1]).last().confirm)
        assertNull(deviceActions(devices[1]).first().confirm)
    }

    @Test fun scansOfferThePagesLengths() {
        assertEquals(listOf(5, 10, 15), SCAN_SECONDS)
    }
}
