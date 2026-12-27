package us.ninosh.pidashremote

/**
 * What a control shows: its own value while the finger is on it and for [MS] after, so a poll that lands before the
 * Pi has applied the change cannot pull it back; the server's value otherwise. The clock is passed in so tests need
 * no sleep.
 */
class Settle {
    private var local = 0f
    private var until = Long.MIN_VALUE
    private var dragging = false

    fun drag(value: Float) {
        local = value
        dragging = true
    }

    fun release(value: Float, now: Long) {
        local = value
        dragging = false
        until = now + MS
    }

    /** The write failed: the server's value is the truth again. */
    fun fail() {
        dragging = false
        until = Long.MIN_VALUE
    }

    fun shown(server: Float, now: Long): Float = if (dragging || now < until) local else server

    companion object {
        const val MS = 3000L
    }
}
