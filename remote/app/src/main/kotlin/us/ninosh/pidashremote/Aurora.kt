package us.ninosh.pidashremote

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import kotlin.math.cos
import kotlin.math.sin

/**
 * The backdrop: three soft lights of the accent and its neighbours on the colour wheel, drifting slowly, and swelling
 * with the music. It is drawn with radial gradients, which cost almost nothing, instead of a blur.
 */
@Composable
fun Aurora(accent: Color, energy: () -> Float, modifier: Modifier = Modifier) {
    val color by animateColorAsState(accent, tween(900), label = "aurora")
    val drift by rememberInfiniteTransition(label = "drift").animateFloat(
        0f, 6.2832f, infiniteRepeatable(tween(46000, easing = LinearEasing), RepeatMode.Restart), label = "angle",
    )
    Canvas(modifier.fillMaxSize()) {
        drawRect(Ink.base)
        val swell = 0.55f + 0.45f * energy().coerceIn(0f, 1f)
        val w = size.width
        val h = size.height
        light(color, Offset(w * (0.25f + 0.18f * cos(drift)), h * (0.18f + 0.08f * sin(drift))), w * 0.95f, 0.62f * swell)
        light(color.shiftHue(55f), Offset(w * (0.85f + 0.10f * sin(drift * 2f)), h * (0.50f + 0.12f * cos(drift))), w * 0.85f, 0.32f * swell)
        light(color.shiftHue(-70f), Offset(w * (0.15f + 0.12f * cos(drift * 3f)), h * (0.88f + 0.06f * sin(drift * 2f))), w * 0.9f, 0.36f * swell)
    }
}

private fun androidx.compose.ui.graphics.drawscope.DrawScope.light(c: Color, at: Offset, radius: Float, alpha: Float) {
    drawCircle(Brush.radialGradient(listOf(c.copy(alpha = alpha), Color.Transparent), at, radius), radius, at)
}
