package us.ninosh.pidash;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNull;
import static org.junit.Assert.assertTrue;

import org.junit.Test;

public class AddressesTest {
    private static final String TAILNET = "https://pi.tail.ts.net";
    private static final String LAN = "http://10.0.0.5:8080";

    @Test
    public void theMostPreferredAddressThatAnsweredWins() {
        String[] all = {TAILNET, LAN, "http://100.1.1.1:8080"};
        assertEquals(TAILNET, Addresses.firstReachable(all, new boolean[] {true, true, true}));
        assertEquals(LAN, Addresses.firstReachable(all, new boolean[] {false, true, true}));
        assertNull(Addresses.firstReachable(all, new boolean[] {false, false, false}));
    }

    @Test
    public void onlyTheSameSchemeHostAndPortStaysInTheApp() {
        assertTrue(Addresses.sameOrigin(TAILNET, TAILNET + "/library?x=1"));
        assertTrue(Addresses.sameOrigin(TAILNET, "https://PI.tail.ts.net:443/system")); // case and the default port
        assertFalse(Addresses.sameOrigin(TAILNET, "http://pi.tail.ts.net/"));
        assertFalse(Addresses.sameOrigin(LAN, "http://10.0.0.5:9090/"));
        assertFalse(Addresses.sameOrigin(LAN, "http://elsewhere.example/"));
        assertFalse(Addresses.sameOrigin(LAN, "not a url"));
    }

    @Test
    public void aKeptPageIsAPageNotAReadOrAFile() {
        assertEquals("/library", Addresses.pageOf(TAILNET, TAILNET + "/library"));
        assertEquals("/browse?path=Rock", Addresses.pageOf(TAILNET, TAILNET + "/browse?path=Rock"));
        assertNull(Addresses.pageOf(TAILNET, TAILNET + "/"));
        assertNull(Addresses.pageOf(TAILNET, TAILNET));
        assertNull(Addresses.pageOf(TAILNET, TAILNET + "/api/panel_audio123"));
        assertNull(Addresses.pageOf(TAILNET, TAILNET + "/act/audio/delay"));
        assertNull(Addresses.pageOf(TAILNET, TAILNET + "/style.css"));
        assertNull(Addresses.pageOf(TAILNET, "https://other.example/library"));
    }

    @Test
    public void aKeptPageOpensOnWhicheverAddressAnswered() {
        assertEquals(LAN + "/system", Addresses.openAt(LAN, "/system"));
        assertEquals(LAN + "/", Addresses.openAt(LAN, null));
        assertEquals(LAN + "/", Addresses.openAt(LAN, "//evil.example/x")); // never another host
        assertEquals(LAN + "/", Addresses.openAt(LAN, "library"));
    }
}
