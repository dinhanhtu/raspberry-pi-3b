package us.ninosh.pidashremote;

/**
 * Notices an upload whose bytes stopped moving. A write into a dead 5G or VPN path can block for minutes before
 * Android gives up, and the batch sits at one percent meanwhile; the watcher drops such a connection so the retry runs.
 */
final class Stall {
    private final long limitMs;
    private volatile long last;

    Stall(long limitMs, long now) {
        this.limitMs = limitMs;
        this.last = now;
    }

    void moved(long now) {
        last = now;
    }

    boolean stuck(long now) {
        return now - last >= limitMs;
    }
}
