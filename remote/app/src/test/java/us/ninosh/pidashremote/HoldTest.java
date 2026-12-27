package us.ninosh.pidashremote;

import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import org.junit.Test;

public class HoldTest {
    @Test
    public void aControlJustSetIgnoresThePollForThreeSeconds() {
        Hold h = new Hold();
        assertFalse(h.active(1000));
        h.start(1000);
        assertTrue(h.active(1000));
        assertTrue(h.active(3999));
        assertFalse(h.active(4000));
    }

    @Test
    public void aFailedWriteLetsTheServerValueBack() {
        Hold h = new Hold();
        h.start(1000);
        h.clear();
        assertFalse(h.active(1001));
    }

    @Test
    public void aSecondSetExtendsTheHold() {
        Hold h = new Hold();
        h.start(0);
        h.start(2500);
        assertTrue(h.active(5000));
    }
}
