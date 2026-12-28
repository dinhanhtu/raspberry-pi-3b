package us.ninosh.pidashremote

import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp

/** A screen with nothing to show: a big tinted glyph breathing in a glow, one line, and what to do about it. */
@Composable
internal fun GlyphEmptyState(glyph: Glyph, title: String, hint: String, modifier: Modifier = Modifier, tint: Color = LocalTint.current) {
    val breath by rememberInfiniteTransition(label = "empty").animateFloat(
        0.75f, 1f, infiniteRepeatable(tween(2200), RepeatMode.Reverse), label = "breath",
    )
    Column(modifier.fillMaxWidth().glass(tint, Radii.l).padding(vertical = Space.xxl, horizontal = Space.xl), Arrangement.spacedBy(Space.xs), Alignment.CenterHorizontally) {
        Box(
            Modifier.size(120.dp)
                .drawBehind { drawCircle(Brush.radialGradient(listOf(tint.copy(alpha = 0.40f * breath), Color.Transparent), center, size.minDimension * 0.5f), size.minDimension * 0.5f) }
                .padding(28.dp),
            Alignment.Center,
        ) {
            Box(Modifier.size(64.dp).background(tint.copy(alpha = 0.16f), CircleShape), Alignment.Center) {
                GlyphIcon(glyph, tint.mixed(Color.White, 0.35f).copy(alpha = breath), size = 34.dp)
            }
        }
        Text(title, style = Type.title, color = Ink.text, textAlign = TextAlign.Center)
        if (hint.isNotEmpty()) Text(hint, style = Type.body, color = Ink.soft(tint), textAlign = TextAlign.Center)
    }
}
