package us.ninosh.pidashremote

import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp

/**
 * What a card looks like before its numbers have arrived: grey-free bars of the accent that breathe, and a line saying
 * what is being waited for, so the screen is never an empty hole and never a spinner on its own.
 */
@Composable
internal fun Skeleton(label: String, modifier: Modifier = Modifier, bars: Int = 3, tint: Color = LocalTint.current) {
    // Read only while drawing, so the pulse repaints the bars without recomposing the card.
    val pulse = rememberInfiniteTransition(label = "skeleton").animateFloat(0.14f, 0.34f, infiniteRepeatable(tween(1100), RepeatMode.Reverse), label = "pulse")
    GlassCard(modifier.fillMaxWidth().semantics { if (label.isNotEmpty()) contentDescription = label }, tint, raised = false) {
        Column(verticalArrangement = Arrangement.spacedBy(Space.m)) {
            for (i in 0 until bars) {
                val share = if (i == bars - 1) 0.55f else 1f
                Box(
                    Modifier.fillMaxWidth(share).height(if (i == 0) 22.dp else 14.dp)
                        .drawBehind { drawRoundRect(tint.copy(alpha = pulse.value), cornerRadius = CornerRadius(size.height / 2)) },
                )
            }
            if (label.isNotEmpty()) Text(label, style = Type.small, color = Ink.soft(tint))
        }
    }
}
