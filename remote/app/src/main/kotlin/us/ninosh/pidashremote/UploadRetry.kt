package us.ninosh.pidashremote

/** How long to wait before each new try of a file the Pi could not be reached for; a phone moving between Wi-Fi and 5G needs a minute or two. */
private val RETRY_WAIT_MS = longArrayOf(2000, 4000, 8000, 15000, 30000, 30000, 30000, 30000)

/** The wait before try number `attempt` + 1, or null once the tries are used up. */
internal fun retryWaitMs(attempt: Int): Long? = RETRY_WAIT_MS.getOrNull(attempt)

internal fun retryLine(attempt: Int, name: String) = "Cannot reach the Pi, retrying ${attempt + 1} of ${RETRY_WAIT_MS.size}: $name"
