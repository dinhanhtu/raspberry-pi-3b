package us.ninosh.pidashremote;

/** How long a control the person just set ignores the server: a poll that lands before the Pi has applied the
 * change would otherwise pull the control back under their finger. The clock is passed in so tests need no sleep. */
final class Hold {
    static final long MS = 3000;

    private long until;

    void start(long now) {
        until = now + MS;
    }

    boolean active(long now) {
        return now < until;
    }

    /** The write failed: let the next poll put the real value back. */
    void clear() {
        until = 0;
    }
}
