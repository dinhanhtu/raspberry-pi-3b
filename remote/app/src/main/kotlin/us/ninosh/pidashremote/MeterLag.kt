package us.ninosh.pidashremote

/**
 * Holds each reading back by `lagMs` before it is shown. The Pi meters the audio as it is handed to the card, and
 * the speaker plays it later (the card's buffer, or a Bluetooth link), so an undelayed bar moves ahead of the sound.
 * Time here is the frames' own, so a held reading is released by the same clock that sinks the bars.
 */
internal class Lag<T>(private val show: (T) -> Unit) {
    var lagMs = 0
    private val held = ArrayDeque<Pair<Long, T>>()
    private var clock = 0L

    /** True while a reading has not been shown yet, so the frame loop must keep running to release it. */
    val waiting: Boolean get() = held.isNotEmpty()

    fun push(value: T) {
        held.addLast(clock + lagMs to value)
        release()
    }

    fun advance(dtMs: Int) {
        clock += dtMs
        release()
    }

    private fun release() {
        while (held.isNotEmpty() && held.first().first <= clock) show(held.removeFirst().second)
    }

    internal companion object {
        const val DEFAULT_MS = 250
        const val STEP_MS = 25
        const val MAX_MS = 1000
    }
}
