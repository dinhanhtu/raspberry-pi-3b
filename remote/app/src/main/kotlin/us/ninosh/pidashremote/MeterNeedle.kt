package us.ninosh.pidashremote

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import kotlin.math.cos
import kotlin.math.min
import kotlin.math.sin

/** The needle sweeps 80 degrees about straight up; canvas angles run clockwise from the right. */
private const val ARC_START = 230f
private const val ARC_SWEEP = 80f
private val TICKS = intArrayOf(-36, -24, -12, -6, 0)

/** The angle in degrees of a 0..1 level on the dial. */
internal fun dialAngle(fraction: Float): Float = ARC_START + ARC_SWEEP * fraction

/** Two dials: stacked on a tall screen, side by side on a wide one. */
@Composable
internal fun NeedleLook(feed: MeterFeed, modifier: Modifier = Modifier) {
    val m = rememberTextMeasurer(cacheSize = 32)
    val soft = Ink.soft(LocalTint.current)
    val zones = LocalWada.current.zones
    Canvas(modifier.fillMaxSize()) {
        val ch = feed.read()
        val wide = size.width > size.height
        val cw = if (wide) size.width / 2 else size.width
        val chh = if (wide) size.height else size.height / 2
        for (i in 0..1) {
            val origin = if (wide) Offset(i * cw, 0f) else Offset(0f, i * chh)
            dial(m, origin, Size(cw, chh), if (i == 0) "L" else "R", ch[i], soft, zones)
        }
    }
}

private fun DrawScope.dial(m: TextMeasurer, at: Offset, box: Size, name: String, b: Ballistics, soft: Color, zones: List<Color>) {
    val r = min(box.width * 0.6f, box.height * 0.42f)
    val cx = at.x + box.width / 2
    val cy = at.y + box.height * 0.24f + r
    val band = r * 0.1f
    val level = Ballistics.fraction(b.level)
    val cuts = floatArrayOf(0f, Ballistics.fraction(Ballistics.AMBER_DB), Ballistics.fraction(Ballistics.RED_DB), 1f)
    val arcAt = Offset(cx - r, cy - r)
    val arcSize = Size(2 * r, 2 * r)
    for (z in 0..2) {
        // The scale is always there, dim; the part the level has reached is lit.
        val span = cuts[z + 1] - cuts[z]
        drawArc(zones[z].copy(alpha = 0.22f), dialAngle(cuts[z]), ARC_SWEEP * span, false, arcAt, arcSize, style = Stroke(band))
        val lit = (level - cuts[z]).coerceIn(0f, span)
        if (lit > 0f) drawArc(zones[z], dialAngle(cuts[z]), ARC_SWEEP * lit, false, arcAt, arcSize, style = Stroke(band))
    }
    for (t in TICKS) {
        val a = Math.toRadians(dialAngle(Ballistics.fraction(t.toFloat())).toDouble())
        label(m, t.toString(), cx + cos(a).toFloat() * r * 1.16f, cy + sin(a).toFloat() * r * 1.16f + r * 0.05f, r * 0.13f, soft)
    }
    val tipColor = zones[if (level > cuts[2]) 2 else if (level > cuts[1]) 1 else 0]
    val pk = Math.toRadians(dialAngle(Ballistics.fraction(b.peak)).toDouble())
    drawCircle(Ink.text, band * 0.45f, Offset(cx + cos(pk).toFloat() * r, cy + sin(pk).toFloat() * r))
    val a = Math.toRadians(dialAngle(level).toDouble())
    val tip = Offset(cx + cos(a).toFloat() * r * 0.92f, cy + sin(a).toFloat() * r * 0.92f)
    drawCircle(Brush.radialGradient(listOf(tipColor.copy(alpha = 0.5f), Color.Transparent), tip, r * 0.35f), r * 0.35f, tip)
    drawLine(tipColor.copy(alpha = 0.30f), Offset(cx, cy), tip, band * 0.8f, StrokeCap.Round)
    drawLine(Ink.text, Offset(cx, cy), tip, (r * 0.025f).coerceAtLeast(2 * density), StrokeCap.Round)
    drawCircle(Ink.text, r * 0.06f, Offset(cx, cy))
    label(m, readout(b.level), cx, cy + r * 0.42f, r * 0.26f, Ink.text)
    label(m, name, at.x + box.width * 0.12f, cy + r * 0.2f, r * 0.2f, soft, weight = FontWeight.Bold)
}
