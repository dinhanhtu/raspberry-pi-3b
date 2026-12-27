package us.ninosh.pidashremote

import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** The newest value not yet sent, so a burst of moves goes out once and leaving the screen cannot drop it. */
internal class Pending {
    private var value: Float? = null
    var job: Job? = null

    fun offer(v: Float) { value = v }

    fun take(): Float? = value.also { value = null }
}

/**
 * For a control whose write is costly (a Bluetooth speaker's own volume): [send] runs once the value has been still
 * for [ms], which a finger lifting also is, and at once if the screen goes away first.
 */
@Composable
internal fun rememberQuiet(ms: Long, send: (Float) -> Unit): (Float) -> Unit {
    val latest = rememberUpdatedState(send)
    val pending = remember { Pending() }
    val scope = rememberCoroutineScope()
    DisposableEffect(pending) { onDispose { pending.take()?.let(latest.value) } }
    return remember(pending) {
        { v ->
            pending.offer(v)
            pending.job?.cancel()
            pending.job = scope.launch { delay(ms); pending.take()?.let(latest.value) }
        }
    }
}
