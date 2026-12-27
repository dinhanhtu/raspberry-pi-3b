package us.ninosh.pidashremote;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import org.junit.Test;

public class AddressesTest {
    @Test
    public void thePublicNameIsLastAndTheOnlyOneThatNeedsAPassword() {
        String[] all = Addresses.CANDIDATES;
        assertEquals("https://" + Addresses.PUBLIC_HOST, all[all.length - 1]);
        for (int i = 0; i < all.length - 1; i++) assertFalse(all[i], Addresses.needsPassword(all[i]));
        assertTrue(Addresses.needsPassword(all[all.length - 1]));
    }

    @Test
    public void passwordIsForTheHostNotForALookalike() {
        assertTrue(Addresses.needsPassword("https://PI-DASH.ninosh.us/health"));
        assertFalse(Addresses.needsPassword("https://pi-dash.ninosh.us.evil.example"));
        assertFalse(Addresses.needsPassword("http://10.0.0.5:8080"));
        assertFalse(Addresses.needsPassword("not a url"));
    }

    @Test
    public void basicAuthIsBase64OfUserColonPassword() {
        assertEquals("Basic dHJhdmlzOnMzY3JldA==", Auth.basic("travis", "s3cret"));
        assertEquals("Basic " + java.util.Base64.getEncoder().encodeToString("\u00e9:p".getBytes(java.nio.charset.StandardCharsets.UTF_8)),
                Auth.basic("\u00e9", "p"));
    }
}
