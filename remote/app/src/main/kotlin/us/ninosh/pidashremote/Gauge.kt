package us.ninosh.pidashremote

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/** A three-quarter ring that fills to `fraction`, with the reading inside and its name under it. */
@Composable
fun RingGauge(fraction: Float, reading: String, name: String, modifier: Modifier = Modifier, tint: Color = LocalTint.current, size: Dp = 92.dp) {
    val filled by animateFloatAsState(fraction.coerceIn(0f, 1f), tween(700), label = "ring")
    val lit = tint.mixed(LocalWada.current.glow2, 0.4f)
    val sweep = remember(tint, lit) { Brush.sweepGradient(listOf(lit, tint, lit)) }
    Column(modifier, horizontalAlignment = Alignment.CenterHorizontally) {
        Box(Modifier.size(size), contentAlignment = Alignment.Center) {
            Canvas(Modifier.size(size)) {
                val w = 10.dp.toPx()
                val inset = w / 2
                val arc = Size(this.size.width - w, this.size.height - w)
                drawArc(tint.copy(alpha = 0.2f), 135f, 270f, false, Offset(inset, inset), arc, style = Stroke(w, cap = StrokeCap.Round))
                if (filled > 0f) {
                    drawArc(tint.copy(alpha = 0.22f), 135f, 270f * filled, false, Offset(inset, inset), arc, style = Stroke(w * 1.9f, cap = StrokeCap.Round))
                    drawArc(sweep, 135f, 270f * filled, false, Offset(inset, inset), arc, style = Stroke(w, cap = StrokeCap.Round))
                }
            }
            Text(reading, style = Type.title, color = Ink.text, textAlign = TextAlign.Center)
        }
        Text(name.uppercase(), style = Type.label, color = Ink.soft(tint))
    }
}
