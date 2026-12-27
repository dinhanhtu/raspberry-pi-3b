package us.ninosh.pidashremote;

import static org.junit.Assert.assertTrue;

import org.junit.Test;

public class FinderTest {
    @Test
    public void theReportNamesEveryAddressAndWhatItDid() {
        String[] notes = {"UnknownHostException", "SocketTimeoutException", "HTTP 502"};
        String text = Finder.report(false, notes);
        assertTrue(text, text.contains("not on Wi-Fi"));
        assertTrue(text, text.contains("raspberrypi-1.tail433491.ts.net: UnknownHostException"));
        assertTrue(text, text.contains("100.89.17.83:8080: SocketTimeoutException"));
        assertTrue(text, text.contains("pi-dash.ninosh.us: HTTP 502"));
    }

    @Test
    public void onWifiTheReportSaysNothingAnsweredThere() {
        String text = Finder.report(true, new String[] {"x", "y", "z"});
        assertTrue(text, text.contains("no Pi answered on this network"));
    }
}
