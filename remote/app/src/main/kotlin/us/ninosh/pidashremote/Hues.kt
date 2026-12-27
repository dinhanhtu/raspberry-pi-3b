package us.ninosh.pidashremote

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.lerp
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min

/** Colour maths by hand: android.graphics.Color is a stub under JVM unit tests, and these are worth testing. */

fun hsv(hue: Float, saturation: Float, value: Float): Color {
    val h = ((hue % 360f) + 360f) % 360f / 60f
    val c = value * saturation
    val x = c * (1f - abs(h % 2f - 1f))
    val m = value - c
    val (r, g, b) = when (h.toInt()) {
        0 -> Triple(c, x, 0f)
        1 -> Triple(x, c, 0f)
        2 -> Triple(0f, c, x)
        3 -> Triple(0f, x, c)
        4 -> Triple(x, 0f, c)
        else -> Triple(c, 0f, x)
    }
    return Color(r + m, g + m, b + m)
}

/** Hue in degrees (0 for a grey), saturation and value, each 0..1. */
fun Color.toHsv(): FloatArray {
    val hi = max(red, max(green, blue))
    val lo = min(red, min(green, blue))
    val d = hi - lo
    val hue = when {
        d == 0f -> 0f
        hi == red -> 60f * (((green - blue) / d) % 6f)
        hi == green -> 60f * ((blue - red) / d + 2f)
        else -> 60f * ((red - green) / d + 4f)
    }
    return floatArrayOf((hue + 360f) % 360f, if (hi == 0f) 0f else d / hi, hi)
}

fun Color.shiftHue(degrees: Float): Color {
    val (h, s, v) = toHsv()
    return hsv(h + degrees, s, v).copy(alpha = alpha)
}

fun Color.mixed(other: Color, t: Float): Color = lerp(this, other, t)

/** A glow colour for a track: the same file always gets the same one, bright enough to light a black screen. */
fun trackColor(key: String): Color = hsv((key.hashCode() and 0x7fffffff) % 360f, 0.62f, 0.95f)
