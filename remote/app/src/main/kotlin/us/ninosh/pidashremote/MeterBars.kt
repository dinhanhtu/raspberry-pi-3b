package us.ninosh.pidashremote

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.rememberTextMeasurer
import kotlin.math.min
import kotlin.math.roundToInt

/** The zone a segment tops out in: quiet, then loud, then too loud, each a colour of the screen's combination (`zones`, quiet first). */
internal fun zoneColor(zones: List<Color>, segment: Int, n: Int): Color {
    val db = Ballistics.FLOOR_DB - Ballistics.FLOOR_DB * (segment + 1) / n
    return if (db > Ballistics.RED_DB) zones[2] else if (db > Ballistics.AMBER_DB) zones[1] else zones[0]
}

/** How lit segment `i` is, 0..1: the one at the tip fades in and out with the level, so a bar moves smoothly. */
internal fun litAmount(i: Int, fraction: Float, n: Int): Float = (fraction * n - i).coerceIn(0f, 1f)

/**
 * Segments from the floor up (vertical) or from the left, lit up to `level`, tinted dim beyond; `tick` marks the peak
 * with a line across the bar, else with a lit segment. A soft glow sits on the tip of the lit part.
 */
internal fun DrawScope.segments(
    origin: Offset, size: Size, vertical: Boolean, n: Int, gap: Float,
    level: Float, peak: Float, tick: Boolean, radius: Float, zones: List<Color>, glow: Boolean = true,
) {
    val length = if (vertical) size.height else size.width
    val across = if (vertical) size.width else size.height
    val step = length / n
    val g = min(gap, step * 0.3f)
    val peakSegment = min(n - 1, (peak * n).roundToInt() - 1)
    for (i in 0 until n) {
        val zone = zoneColor(zones, i, n)
        val lit = if (!tick && i == peakSegment) 1f else litAmount(i, level, n)
        val color = lerp(zone.copy(alpha = 0.16f), zone, lit)
        if (vertical) {
            val bottom = origin.y + size.height - i * step
            drawRoundRect(color, Offset(origin.x, bottom - step + g), Size(size.width, step - g), CornerRadius(radius))
        } else {
            drawRoundRect(color, Offset(origin.x + i * step, origin.y), Size(step - g, size.height), CornerRadius(radius))
        }
    }
    if (glow && level > 0.02f) {
        val at = level * length
        val tip = if (vertical) Offset(origin.x + across / 2, origin.y + size.height - at) else Offset(origin.x + at, origin.y + across / 2)
        val r = across * 1.3f
        val c = zoneColor(zones, min(n - 1, (level * n).toInt()), n)
        drawCircle(Brush.radialGradient(listOf(c.copy(alpha = 0.40f), Color.Transparent), tip, r), r, tip)
    }
    if (tick && peak > 0f) {
        val t = (across * 0.12f).coerceIn(2f, 8f)
        val over = across * 0.14f
        val color = Ink.text.copy(alpha = 0.92f)
        if (vertical) {
            val y = origin.y + size.height - peak * length
            drawRoundRect(color, Offset(origin.x - over, y - t / 2), Size(size.width + 2 * over, t), CornerRadius(t / 2))
        } else {
            val x = origin.x + peak * length
            drawRoundRect(color, Offset(x - t / 2, origin.y - over), Size(t, size.height + 2 * over), CornerRadius(t / 2))
        }
    }
}

/** Two wide horizontal bars, left over right, with the level in dB at the end of each. */
@Composable
internal fun BarsLook(feed: MeterFeed, modifier: Modifier = Modifier) {
    val m = rememberTextMeasurer(cacheSize = 32)
    val soft = Ink.soft(LocalTint.current)
    val zones = LocalWada.current.zones
    Canvas(modifier.fillMaxSize()) {
        val ch = feed.read()
        val dp = density
        val side = 20 * dp
        val name = 40 * dp
        val num = 72 * dp
        val row = min(size.height * 0.24f, 130 * dp)
        val gap = min(size.height * 0.08f, 40 * dp)
        val top = (size.height - 2 * row - gap) / 2
        for (i in 0..1) {
            val y = top + i * (row + gap)
            label(m, if (i == 0) "L" else "R", side + name / 2, y + row * 0.64f, row * 0.46f, soft, weight = FontWeight.Bold)
            segments(
                Offset(side + name, y), Size(size.width - 2 * side - name - num, row), false, 24, 3 * dp,
                Ballistics.fraction(ch[i].level), Ballistics.fraction(ch[i].peak), true, 4 * dp, zones,
            )
            label(m, readout(ch[i].level), size.width - side, y + row * 0.62f, row * 0.36f, Ink.text, TextAlign.Right)
        }
    }
}

/** Two tall columns side by side, for a phone held upright. */
@Composable
internal fun TallLook(feed: MeterFeed, modifier: Modifier = Modifier) {
    val m = rememberTextMeasurer(cacheSize = 32)
    val soft = Ink.soft(LocalTint.current)
    val zones = LocalWada.current.zones
    Canvas(modifier.fillMaxSize()) {
        val ch = feed.read()
        val dp = density
        val colW = min(size.width * 0.3f, 150 * dp)
        val gap = min(size.width * 0.12f, 60 * dp)
        val head = 56 * dp
        val foot = 56 * dp
        val top = size.height * 0.08f
        val height = size.height - top - head - foot - size.height * 0.06f
        val left = (size.width - 2 * colW - gap) / 2
        for (i in 0..1) {
            val x = left + i * (colW + gap)
            label(m, if (i == 0) "L" else "R", x + colW / 2, top + head * 0.8f, head * 0.8f, soft, weight = FontWeight.Bold)
            segments(
                Offset(x, top + head), Size(colW, height), true, 30, 3 * dp,
                Ballistics.fraction(ch[i].level), Ballistics.fraction(ch[i].peak), true, 4 * dp, zones,
            )
            label(m, readout(ch[i].level), x + colW / 2, top + head + height + foot * 0.8f, foot * 0.7f, Ink.text)
        }
    }
}
