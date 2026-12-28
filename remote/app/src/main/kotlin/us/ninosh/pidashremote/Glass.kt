package us.ninosh.pidashremote

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/**
 * What a pane is made of, bottom to top. The dark scrim is what keeps text legible when the brightest light of the
 * aurora sits right behind it; the rest is only look.
 */
internal object GlassStyle {
    const val SCRIM = 0.68f
    const val WASH_TOP = 0.20f
    const val WASH_BOTTOM = 0.08f
    const val SHEEN = 0.10f
    const val WHITE = 0.04f
}

/**
 * A pane of tinted glass over the aurora: a dark scrim, a wash of the accent, a faint sheen down from the top edge, a
 * rim that is bright at the top-left and fades as light would catch it, and a thin highlight along the top inside.
 * `raised` panes also cast a soft glow of the accent below them. The brushes are built once per size, not per frame.
 * `scrim` is raised for floating bars, which scrolling content passes under.
 */
fun Modifier.glass(tint: Color, radius: Dp = Radii.l, raised: Boolean = false, scrim: Float = GlassStyle.SCRIM): Modifier {
    val shape = RoundedCornerShape(radius)
    return this.then(if (raised) Modifier.halo(tint, radius) else Modifier).clip(shape).drawWithCache {
        val w = size.width
        val h = size.height
        val r = radius.toPx()
        val line = 1.dp.toPx()
        val scrimColor = Ink.base.copy(alpha = scrim)
        val wash = Brush.verticalGradient(listOf(tint.copy(alpha = GlassStyle.WASH_TOP), tint.copy(alpha = GlassStyle.WASH_BOTTOM)))
        val sheen = Brush.verticalGradient(listOf(Color.White.copy(alpha = GlassStyle.SHEEN), Color.Transparent), 0f, h * 0.45f)
        val rim = Brush.linearGradient(listOf(Color.White.copy(alpha = 0.50f), tint.copy(alpha = 0.26f), Color.White.copy(alpha = 0.06f)), Offset.Zero, Offset(w, h))
        val edge = Brush.horizontalGradient(listOf(Color.Transparent, Color.White.copy(alpha = 0.55f), Color.Transparent), r, w - r)
        onDrawWithContent {
            drawRect(scrimColor)
            drawRect(wash)
            drawRect(Color.White.copy(alpha = GlassStyle.WHITE))
            drawRect(sheen)
            drawContent()
            drawRoundRect(rim, Offset(line / 2, line / 2), Size(w - line, h - line), CornerRadius(r - line / 2), style = Stroke(line))
            drawLine(edge, Offset(r, line * 1.5f), Offset(w - r, line * 1.5f), line)
        }
    }
}

/**
 * A soft glow of the accent around and a little below a pane, drawn as rings outside its edge only. A real elevation
 * shadow would also show through the translucent glass as a hard dark box, so it is not used.
 */
private fun Modifier.halo(tint: Color, radius: Dp): Modifier = drawWithCache {
    val step = 3.dp.toPx()
    val stroke = Stroke(step)
    val drop = Offset(0f, 2.dp.toPx())
    val r = radius.toPx()
    onDrawBehind {
        for (i in 1..HALO_RINGS) {
            val grow = step * (i - 0.5f)
            drawRoundRect(
                tint.copy(alpha = 0.16f * (1f - (i - 1f) / HALO_RINGS) * (1f - (i - 1f) / HALO_RINGS)),
                Offset(-grow, -grow) + drop, Size(size.width + grow * 2, size.height + grow * 2), CornerRadius(r + grow), style = stroke,
            )
        }
    }
}

private const val HALO_RINGS = 6

@Composable
fun GlassCard(
    modifier: Modifier = Modifier,
    tint: Color = LocalTint.current,
    radius: Dp = Radii.l,
    raised: Boolean = true,
    content: @Composable ColumnScope.() -> Unit,
) {
    Column(modifier.fillMaxWidth().glass(tint, radius, raised).padding(Space.xl), horizontalAlignment = Alignment.Start, content = content)
}
