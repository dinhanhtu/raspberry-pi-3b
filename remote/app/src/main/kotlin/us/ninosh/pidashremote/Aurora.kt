package us.ninosh.pidashremote

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.translate
import kotlin.math.cos
import kotlin.math.sin

/** How bright each of the three lights gets at its centre when the music is loudest; the glass is built to stay legible under all three at once. */
internal object AuroraStyle {
    const val PEAK_1 = 0.50f
    const val PEAK_2 = 0.28f
    const val PEAK_3 = 0.30f
}

private const val TURN = 6.2832f
private const val DRIFT_SECONDS = 46f

/**
 * The backdrop: the deep base of the tab's Wada combination with three of its colours drifting over it as soft lights,
 * swelling with the music. Radial gradients, not a blur, so it costs almost nothing; they are built once per size and
 * colour and only moved each frame, and the drift stops while the app is not in front.
 */
@Composable
fun Aurora(wada: Wada, energy: () -> Float, modifier: Modifier = Modifier) {
    val fade = tween<Color>(900)
    val base = animateColorAsState(wada.base, fade, label = "base")
    val l1 = animateColorAsState(wada.accent, fade, label = "light1")
    val l2 = animateColorAsState(wada.glow2, fade, label = "light2")
    val l3 = animateColorAsState(wada.glow3, fade, label = "light3")
    val drift = remember { mutableFloatStateOf(0f) }
    val resumed = rememberResumed()
    LaunchedEffect(resumed) {
        if (!resumed) return@LaunchedEffect
        var last = 0L
        while (true) {
            withFrameNanos { now ->
                if (last != 0L) drift.floatValue = (drift.floatValue + (now - last) / 1e9f * TURN / DRIFT_SECONDS) % TURN
                last = now
            }
        }
    }
    Spacer(
        modifier.fillMaxSize().drawWithCache {
            val w = size.width
            val h = size.height
            val r1 = w * 0.95f
            val r2 = w * 0.85f
            val r3 = w * 0.9f
            val bg = base.value
            val b1 = light(l1.value, r1)
            val b2 = light(l2.value, r2)
            val b3 = light(l3.value, r3)
            onDrawBehind {
                val d = drift.floatValue
                val swell = 0.55f + 0.45f * energy().coerceIn(0f, 1f)
                drawRect(bg)
                translate(w * (0.25f + 0.18f * cos(d)), h * (0.18f + 0.08f * sin(d))) { drawCircle(b1, r1, Offset.Zero, AuroraStyle.PEAK_1 * swell) }
                translate(w * (0.85f + 0.10f * sin(d * 2f)), h * (0.50f + 0.12f * cos(d))) { drawCircle(b2, r2, Offset.Zero, AuroraStyle.PEAK_2 * swell) }
                translate(w * (0.15f + 0.12f * cos(d * 3f)), h * (0.88f + 0.06f * sin(d * 2f))) { drawCircle(b3, r3, Offset.Zero, AuroraStyle.PEAK_3 * swell) }
            }
        },
    )
}

private fun light(c: Color, radius: Float): Brush = Brush.radialGradient(listOf(c, Color.Transparent), Offset.Zero, radius)
