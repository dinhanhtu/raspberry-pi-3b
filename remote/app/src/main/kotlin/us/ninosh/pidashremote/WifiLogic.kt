package us.ninosh.pidashremote

/** Of four bars, how many to light for a link quality of 0-100 (NetworkManager's percentage, not dBm). */
internal fun signalBars(quality: Int): Int = when {
    quality >= 75 -> 4
    quality >= 50 -> 3
    quality >= 25 -> 2
    quality > 0 -> 1
    else -> 0
}

/** The scan results as the two lists the screen shows: the ones the Pi already knows (current first) and the rest, each strongest first. */
internal class Networks(val saved: List<WifiModel.Network>, val available: List<WifiModel.Network>) {
    companion object {
        fun of(all: List<WifiModel.Network>): Networks {
            val sorted = all.sortedWith(compareByDescending<WifiModel.Network> { it.active }.thenByDescending { it.signal })
            val (saved, rest) = sorted.partition { it.active || it.saved }
            return Networks(saved, rest)
        }
    }
}

/**
 * When the list on screen was taken. The count starts at the first read that holds networks after a scan finished, so
 * a scan that failed, or a read that came before the Pi had the list, never makes an empty list look fresh.
 */
internal class ScanClock {
    private var unread = false
    var scannedAt = 0L
        private set

    fun finished() { unread = true }

    fun read(hasNetworks: Boolean, now: Long) {
        if (unread && hasNetworks) { unread = false; scannedAt = now }
    }
}

/** "Scanned 5 s ago"; null before any scan has been read. */
internal fun scanAge(scannedAt: Long, now: Long): String? = if (scannedAt == 0L) null else "Scanned " + WifiModel.ago((now - scannedAt) / 1000)
