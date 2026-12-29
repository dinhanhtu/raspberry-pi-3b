package us.ninosh.pidashremote;

import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import org.junit.Test;

public class StallTest {
    @Test
    public void isStuckOnlyAfterTheLimitWithoutAByte() {
        Stall stall = new Stall(30000, 1000);
        assertFalse(stall.stuck(30999));
        assertTrue(stall.stuck(31000));
    }

    @Test
    public void aByteRestartsTheCount() {
        Stall stall = new Stall(30000, 1000);
        stall.moved(25000);
        assertFalse(stall.stuck(54000));
        assertTrue(stall.stuck(55000));
    }
}
