package us.ninosh.pidashremote

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.text.rememberTextMeasurer
import kotlin.math.abs
import kotlin.math.ln
import kotlin.math.min
import kotlinx.coroutines.delay
import org.json.JSONObject

private const val POLL_MS = 30L
private const val RETRY_MS = 250L
private const val SEGMENTS = 22
private val MARKS = floatArrayOf(100f, 1000f, 10000f)

/** The scale's mark for a frequency: "100", "1k", "10k". */
internal fun hzLabel(hz: Float): String = if (hz >= 1000f) "${(hz / 1000f).toInt()}k" else hz.toInt().toString()

/** The band that sits nearest a mark, or -1 when no band is within half a band of it on the log axis. */
internal fun bandAt(hz: Float, n: Int): Int {
    val half = ln(Spectrum.HIGH_HZ / Spectrum.LOW_HZ) / n / 2
    return (0 until n).firstOrNull { abs(ln(Spectrum.centre(it, n) / hz)) <= half } ?: -1
}

/** The bands as they move, with the frame counter a draw block reads, like [MeterFeed] for the level. */
internal class SpectrumFeed {
    private val spectrum = Spectrum()
    val lag = Lag<IntArray> { spectrum.answer(it) }
    private var frame by mutableIntStateOf(0)
    var moving = false
        private set

    fun read(): Array<Ballistics> {
        frame
        return spectrum.band
    }

    fun answer(value: JSONObject?) {
        if (value == null) spectrum.answer(IntArray(0)) else lag.push(Spectrum.amplitudes(value))
        moving = true
        frame++
    }

    fun fall(dtMs: Int) {
        lag.advance(dtMs)
        moving = spectrum.fall(dtMs) || lag.waiting
        frame++
    }
}

/** The wired output's spectrum: 24 bands on a log axis. Only this look asks /native/spectrum, and only while it is on screen. */
@Composable
internal fun SpectrumLook(pi: Pi, modifier: Modifier = Modifier) {
    val feed = remember { SpectrumFeed() }
    val resumed = rememberResumed()
    LaunchedEffect(resumed) {
        if (!resumed) return@LaunchedEffect
        while (true) {
            val reply = pi.remote.ask("/native/spectrum")
            feed.lag.lagMs = pi.meterLag
            feed.answer(if (reply.ok()) reply.value as? JSONObject else null)
            delay(if (reply.ok()) POLL_MS else RETRY_MS)
        }
    }
    LaunchedEffect(resumed) { if (resumed) runFrames({ feed.moving }) { feed.fall(it) } }
    val m = rememberTextMeasurer(cacheSize = 16)
    val soft = Ink.soft(LocalTint.current)
    val zones = LocalWada.current.zones
    Canvas(modifier.fillMaxSize()) {
        val bands = feed.read()
        val n = bands.size
        val side = 16 * density
        val labels = 30 * density
        val top = 24 * density
        val step = (size.width - 2 * side) / n
        val gap = min(4 * density, step * 0.25f)
        val height = size.height - top - labels
        for (i in 0 until n) {
            segments(
                Offset(side + i * step, top), Size(step - gap, height), true, SEGMENTS, gap,
                Ballistics.fraction(bands[i].level), Ballistics.fraction(bands[i].peak), false, 2 * density, zones, glow = false,
            )
        }
        for (hz in MARKS) {
            val i = bandAt(hz, n)
            if (i >= 0) label(m, hzLabel(hz), side + (i + 0.5f) * step - gap / 2, size.height - 8 * density, 12 * density, soft)
        }
    }
}
