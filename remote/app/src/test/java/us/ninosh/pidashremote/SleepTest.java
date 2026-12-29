package us.ninosh.pidashremote;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import org.json.JSONArray;
import org.json.JSONObject;
import org.junit.Test;

import java.util.List;

public class SleepTest {
    @Test
    public void theCountdownTicksBetweenPollsAndStopsAtZero() throws Exception {
        SleepModel m = new SleepModel(new JSONObject("{\"active\":true,\"remaining_s\":90,\"minutes\":30,\"switches_off\":true}"));
        assertTrue(m.active && m.switchesOff);
        assertEquals(30, m.minutes);
        assertEquals(90, m.remainingAfter(0));
        assertEquals(60, m.remainingAfter(30_900));
        assertEquals(0, m.remainingAfter(500_000));
    }

    @Test
    public void noTimerReadsAsIdle() throws Exception {
        SleepModel m = new SleepModel(new JSONObject("{\"active\":false,\"remaining_s\":0,\"minutes\":0,\"switches_off\":false}"));
        assertFalse(m.active);
    }

    @Test
    public void aSwitchThatDidNotAnswerHasNoStateNotAnOffState() throws Exception {
        List<PowerSwitch> list = PowerSwitch.list(new JSONArray(
                "[{\"ip\":\"192.168.1.20\",\"name\":\"Left\",\"on\":true},"
                + "{\"ip\":\"192.168.1.21\",\"name\":\"Right\",\"on\":false},"
                + "{\"ip\":\"192.168.1.22\",\"name\":\"Gone\",\"on\":null}]"));
        assertEquals(3, list.size());
        assertTrue(list.get(0).reachable && list.get(0).on);
        assertTrue(list.get(1).reachable && !list.get(1).on);
        assertFalse(list.get(2).reachable);
        assertFalse(list.get(2).on);
    }
}
