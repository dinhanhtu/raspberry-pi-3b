package us.ninosh.pidashremote

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.lerp
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min
import kotlin.math.pow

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

/** The same hue and saturation at another brightness: how a Wada colour is lifted or dimmed without changing which colour it is. */
fun Color.withValue(value: Float): Color {
    val (h, s) = toHsv()
    return hsv(h, s, value.coerceIn(0f, 1f)).copy(alpha = alpha)
}

fun Color.mixed(other: Color, t: Float): Color = lerp(this, other, t)

/** WCAG relative luminance of an opaque colour. */
fun Color.luminance(): Float {
    fun lin(c: Float) = if (c <= 0.03928f) c / 12.92f else ((c + 0.055f) / 1.055f).pow(2.4f)
    return 0.2126f * lin(red) + 0.7152f * lin(green) + 0.0722f * lin(blue)
}

/** WCAG contrast ratio, 1 (none) to 21 (black on white). */
fun contrastRatio(a: Color, b: Color): Float {
    val la = a.luminance()
    val lb = b.luminance()
    return (max(la, lb) + 0.05f) / (min(la, lb) + 0.05f)
}

/** This colour, with its own alpha, laid over an opaque `bg` in plain sRGB, the way the compositor does it. */
fun Color.over(bg: Color): Color =
    Color(bg.red + (red - bg.red) * alpha, bg.green + (green - bg.green) * alpha, bg.blue + (blue - bg.blue) * alpha)
