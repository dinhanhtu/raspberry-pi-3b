package us.ninosh.pidashremote;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import java.util.List;

import org.json.JSONObject;
import org.junit.Test;

/** The three host cards, read from the shapes the Pi's /native routes answer in. */
public class HostCardsTest {
    @Test
    public void vitalsAreWordedAsTheWebPageWordsThem() throws Exception {
        SystemModel m = new SystemModel(Fixtures.value("system.json"));
        assertEquals("52.6 \u00b0C", m.temperature);
        assertEquals("0.31 0.22 0.18", m.load);
        assertEquals("3d 4h", m.uptime);
        assertEquals("42% \u00b7 534 MB free", m.memory);
        assertEquals("27% \u00b7 10.1 GB free", m.disk);
        assertEquals("Has brown-out history since boot. Has throttled since boot.", m.warning);
    }

    @Test
    public void aMissingTemperatureAndNoThrottleReadQuietly() throws Exception {
        JSONObject v = Fixtures.value("system.json");
        v.getJSONObject("status").put("cpu_temp", JSONObject.NULL).put("throttled", JSONObject.NULL);
        SystemModel m = new SystemModel(v);
        assertEquals("\u2013", m.temperature);
        assertEquals("", m.warning);
    }

    @Test
    public void uptimeCutsOffWhereTheWebPageDoes() {
        assertEquals("42s", SystemModel.uptime(42));
        assertEquals("5m", SystemModel.uptime(300));
        assertEquals("2h 05m", SystemModel.uptime(7500));
        assertEquals("1d 0h", SystemModel.uptime(86400));
    }

    @Test
    public void bluetoothDevicesNameTheirStateAndFallBackToTheirAddress() throws Exception {
        BluetoothModel m = new BluetoothModel(Fixtures.value("bluetooth.json"));
        assertEquals("raspberrypi \u00b7 powered \u00b7 discovering", m.status());
        assertEquals("HOCO HC35", m.devices.get(0).title());
        assertEquals("connected \u00b7 trusted", m.devices.get(0).state());
        assertEquals("AA:BB:CC:DD:EE:01", m.devices.get(1).title());
        assertEquals("seen", m.devices.get(1).state());
    }

    @Test
    public void aDeviceThatConnectsRedrawsItsRow() throws Exception {
        JSONObject v = Fixtures.value("bluetooth.json");
        String before = new BluetoothModel(v).signature();
        v.getJSONObject("status").getJSONArray("devices").getJSONObject(0).put("connected", false);
        assertFalse(before.equals(new BluetoothModel(v).signature()));
    }

    @Test
    public void noControllerSaysWhatToCheck() {
        assertTrue(new BluetoothModel(new JSONObject()).status().contains("rfkill"));
    }

    @Test
    public void onlyANewSecuredNetworkAsksForAPassword() throws Exception {
        WifiModel m = new WifiModel(Fixtures.value("wifi.json"));
        assertTrue(m.connected());
        assertEquals("strong \u00b7 72%", m.link());
        assertFalse(m.networks.get(0).needsPassword()); // the one in use
        assertTrue(m.networks.get(1).needsPassword()); // secured, never joined
        assertFalse(m.networks.get(2).needsPassword()); // open
        assertFalse(m.networks.get(3).needsPassword()); // saved
        assertEquals("ok \u00b7 58% \u00b7 open", m.networks.get(2).detail());
    }

    @Test
    public void offTheNetworkTheLinkIsItsState() {
        JSONObject status = new JSONObject();
        try {
            status.put("status", new JSONObject().put("state", "disconnected").put("device", "wlan0"));
        } catch (Exception e) {
            throw new AssertionError(e);
        }
        WifiModel m = new WifiModel(status);
        assertFalse(m.connected());
        assertEquals("disconnected", m.link());
    }

    @Test
    public void anExpiredScanKeepsTheLastListUntilANewerOneArrives() throws Exception {
        List<WifiModel.Network> last = new WifiModel(Fixtures.value("wifi.json")).networks;
        JSONObject expired = new JSONObject().put("status", new JSONObject().put("state", "connected"));
        WifiModel m = new WifiModel(expired);
        m.keepScan(last);
        assertEquals(last.size(), m.networks.size());

        WifiModel fresh = new WifiModel(Fixtures.value("wifi.json"));
        fresh.networks.remove(0);
        fresh.keepScan(last);
        assertEquals(last.size() - 1, fresh.networks.size());
    }

    @Test
    public void theListSaysHowOldItIs() {
        assertEquals("just now", WifiModel.ago(2));
        assertEquals("40 s ago", WifiModel.ago(40));
        assertEquals("3 min ago", WifiModel.ago(200));
        assertEquals("2 h ago", WifiModel.ago(7300));
    }
}
