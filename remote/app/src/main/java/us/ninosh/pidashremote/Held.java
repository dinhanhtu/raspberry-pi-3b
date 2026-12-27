package us.ninosh.pidashremote;

/** A control that ignores the server for a moment after the person sets it. */
interface Held {
    /** The write failed, so the server's value is the truth again. */
    void unhold();
}
