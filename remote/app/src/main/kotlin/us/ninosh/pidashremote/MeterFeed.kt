package us.ninosh.pidashremote

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameMillis
import androidx.compose.ui.platform.LocalContext
import kotlin.coroutines.resume
import kotlin.math.exp
import kotlin.math.min
import kotlinx.coroutines.delay
import kotlinx.coroutines.suspendCancellableCoroutine
import org.json.JSONArray
import org.json.JSONObject

/** Between answers only: the next ask follows the last answer at once, so the rate is the network's, not a timer's. */
private const val POLL_MS = 30L
/** A failing Pi is asked less eagerly than a flowing one; a flickering meter must still not raise the banner. */
private const val RETRY_MS = 250L
private const val IDLE_MS = 50L

/** Levels (rms L, rms R, peak L, peak R) in sample units from a /native/meter value; missing data reads as silence. */
internal fun levelsOf(v: JSONObject?): IntArray {
    val rms: JSONArray? = v?.optJSONArray("rms")
    val peak: JSONArray? = v?.optJSONArray("peak")
    return IntArray(4) { i -> (if (i < 2) rms?.optInt(i, 0) else peak?.optInt(i - 2, 0)) ?: 0 }
}

/** The level in whole dB below full scale; silence has no number. */
internal fun readout(level: Float): String = if (level <= Ballistics.FLOOR_DB + 0.5f) "\u2013" else Math.round(level).toString()

/** How loud the music is, 0..1, for the aurora: the louder channel's bar. */
internal fun loudness(left: Float, right: Float): Float = maxOf(Ballistics.fraction(left), Ballistics.fraction(right))

/** One step of the aurora's swell: quick to rise, slow to settle, so it breathes instead of flickering. */
internal fun smoothEnergy(current: Float, target: Float, dtMs: Int): Float {
    val tau = if (target > current) 90f else 500f
    return current + (target - current) * (1f - exp(-dtMs / tau))
}

/**
 * The two channels as they move, and the frame counter a draw block reads to redraw. The Pi's answers only raise a
 * bar (dt 0); the sinking belongs to the frames, so it is smooth between answers.
 */
internal class MeterFeed {
    private val channel = arrayOf(Ballistics(), Ballistics())
    val lag = Lag<IntArray> { l -> for (i in 0..1) channel[i].step(Ballistics.db(l[i]), Ballistics.db(l[2 + i]), 0) }
    private var frame by mutableIntStateOf(0)
    var seq = 0L
        private set
    var moving = false
        private set
    var energy = 0f
        private set

    /** Reading the frame counter here makes a draw block that calls this redraw on every answer and frame. */
    fun read(): Array<Ballistics> {
        frame
        return channel
    }

    /** A null value (a failed ask) only lets the bars sink. The sequence moves on at once; the levels wait out the lag. */
    fun answer(value: JSONObject?) {
        if (value != null) {
            seq = value.optLong("seq", seq)
            lag.push(levelsOf(value))
        }
        moving = true
        frame++
    }

    fun fall(dtMs: Int) {
        lag.advance(dtMs)
        moving = lag.waiting
        for (b in channel) {
            b.step(Ballistics.FLOOR_DB, Ballistics.FLOOR_DB, dtMs)
            moving = moving || b.peak > Ballistics.FLOOR_DB
        }
        energy = if (moving) smoothEnergy(energy, loudness(channel[0].level, channel[1].level), dtMs) else 0f
        frame++
    }
}

/** Calls `step(dtMs)` once per display frame while `moving`, and idles cheaply when nothing is lit. */
internal suspend fun runFrames(moving: () -> Boolean, step: (Int) -> Unit) {
    var last = -1L
    while (true) {
        if (!moving()) {
            last = -1
            delay(IDLE_MS)
            continue
        }
        withFrameMillis { now ->
            step(if (last < 0) 0 else min(100L, now - last).toInt())
            last = now
        }
    }
}

internal suspend fun Remote.ask(path: String): Reply = suspendCancellableCoroutine { c -> read(path) { c.resume(it) } }

/**
 * The one feed of /native/meter, shared by the strip and the full screen. It asks one request at a time while the app
 * is in front (and `ask` is true), and drives the aurora through `pi.energy`.
 */
@Composable
internal fun rememberMeterFeed(pi: Pi, ask: Boolean): MeterFeed {
    val feed = remember { MeterFeed() }
    val resumed = rememberResumed()
    val prefs = Prefs(LocalContext.current)
    LaunchedEffect(pi) { pi.meterLag = prefs.meterLagMs(Lag.DEFAULT_MS) }
    LaunchedEffect(resumed, ask) {
        if (!resumed || !ask) return@LaunchedEffect
        while (true) {
            val reply = pi.remote.ask("/native/meter?since=${feed.seq}")
            feed.lag.lagMs = pi.meterLag
            feed.answer(if (reply.ok()) reply.value as? JSONObject else null)
            delay(if (reply.ok()) POLL_MS else RETRY_MS)
        }
    }
    LaunchedEffect(resumed) {
        if (!resumed) return@LaunchedEffect
        runFrames({ feed.moving }) { dt ->
            feed.fall(dt)
            pi.energy = feed.energy
        }
    }
    return feed
}
