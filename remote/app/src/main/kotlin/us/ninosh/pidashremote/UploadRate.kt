package us.ninosh.pidashremote

/**
 * Speed over the last few seconds of a batch, from (time, bytes so far) samples. A window, not the whole run, so the
 * figure follows a Wi-Fi that slows down or speeds up instead of averaging it away.
 */
internal class Rate(private val windowMs: Long = WINDOW_MS) {
    private val samples = ArrayDeque<Pair<Long, Long>>()

    fun add(nowMs: Long, bytes: Long) {
        samples.addLast(nowMs to bytes)
        while (samples.size > 2 && nowMs - samples.first().first > windowMs) samples.removeFirst()
    }

    /** Bytes per second; 0 until two samples are apart in time. */
    fun perSecond(): Double {
        if (samples.size < 2) return 0.0
        val (t0, b0) = samples.first()
        val (t1, b1) = samples.last()
        return if (t1 > t0) (b1 - b0) * 1000.0 / (t1 - t0) else 0.0
    }

    private companion object { const val WINDOW_MS = 5000L }
}

internal fun speedText(bytesPerSecond: Double): String = when {
    bytesPerSecond >= 1_000_000 -> "%.1f MB/s".format(bytesPerSecond / 1_000_000)
    else -> "${(bytesPerSecond / 1000).toInt()} kB/s"
}

/** Whole seconds under a minute, minutes (rounded up) under an hour, then hours and minutes: coarser as it gets longer, so it does not flicker. */
internal fun timeLeftText(seconds: Long): String = when {
    seconds < 60 -> "$seconds s left"
    seconds < 3600 -> "${(seconds + 59) / 60} min left"
    else -> "${seconds / 3600} h ${(seconds % 3600 + 59) / 60} min left"
}

/** The strip's second line; empty until a speed is known. The time is left out when the phone does not know every size. */
internal fun uploadDetail(bytesPerSecond: Double, bytesLeft: Long): String {
    if (bytesPerSecond < 1) return ""
    val speed = speedText(bytesPerSecond)
    return if (bytesLeft < 0) speed else speed + " · " + timeLeftText((bytesLeft / bytesPerSecond).toLong())
}
