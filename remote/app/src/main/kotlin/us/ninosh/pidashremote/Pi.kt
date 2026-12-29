package us.ninosh.pidashremote

import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalLifecycleOwner
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import kotlinx.coroutines.delay

/**
 * The connection to one Pi, as state the screens read: what went wrong last, the music's loudness (the aurora
 * swells with it), and the helpers every screen uses to read and write.
 */
internal class Pi(val remote: Remote, context: android.content.Context) {
    /** Songs on their way to the Pi; kept here so a batch outlives the screen it was started from. */
    val uploads = Uploads(this, context.applicationContext)
    /** The last failed answer, shown in the banner; null when the link is fine. */
    var problem by mutableStateOf<Reply?>(null)
        private set
    var meterOpen by mutableStateOf(false)
    /** How long the meters hold a reading back so the bars land with the sound; the person sets it. */
    var meterLag by mutableIntStateOf(Lag.DEFAULT_MS)
    /** 0..1, set by the meter while it runs. */
    var energy by mutableFloatStateOf(0f)
    /** Bumped when a write has had time to land, so every poll reads again at once. */
    var nudge by mutableIntStateOf(0)
        private set

    /** True when the answer was OK; a failure is shown, and an OK clears connection trouble but not a refusal being read. */
    fun check(reply: Reply): Boolean {
        if (!reply.ok()) { problem = reply; return false }
        if (problem?.kind.let { it == Reply.Kind.OFFLINE || it == Reply.Kind.SERVER }) problem = null
        return true
    }

    fun dismiss() { problem = null }

    fun read(path: String, apply: (Any) -> Unit) = remote.read(path) { if (check(it) && it.value != null) apply(it.value!!) }

    /** One form post. `failed` runs when the Pi did not take it, so a control can drop what it was holding. */
    fun send(path: String, vararg pairs: String, failed: () -> Unit = {}) {
        remote.write(path, { if (!check(it)) failed(); later() }, *pairs)
    }

    /** A write the Pi takes seconds over (a scan, joining a network): it has its own thread so sliders keep working. */
    fun sendSlow(path: String, vararg pairs: String, done: () -> Unit = {}) {
        remote.writeSlow(path, { check(it); done(); later() }, *pairs)
    }

    /** Reads everything again shortly: for a change that did not go through `send`. */
    fun later() {
        android.os.Handler(android.os.Looper.getMainLooper()).postDelayed({ nudge++ }, 800)
    }
}

/** True while the app is in the foreground: polling stops in the background. */
@Composable
fun rememberResumed(): Boolean {
    val owner = LocalLifecycleOwner.current
    var resumed by remember { mutableStateOf(owner.lifecycle.currentState.isAtLeast(Lifecycle.State.RESUMED)) }
    DisposableEffect(owner) {
        val watch = LifecycleEventObserver { _, _ -> resumed = owner.lifecycle.currentState.isAtLeast(Lifecycle.State.RESUMED) }
        owner.lifecycle.addObserver(watch)
        onDispose { owner.lifecycle.removeObserver(watch) }
    }
    return resumed
}

/** Reads `path` every `periodMs` while the screen is on and the app is in front, and again right after any write. */
@Composable
internal fun <T : Any> Pi.poll(path: String, periodMs: Long, parse: (Any) -> T): State<T?> {
    val out = remember(path) { mutableStateOf<T?>(null) }
    val resumed = rememberResumed()
    LaunchedEffect(path, nudge, resumed) {
        if (!resumed) return@LaunchedEffect
        while (true) {
            read(path) { out.value = parse(it) }
            delay(periodMs)
        }
    }
    return out
}
