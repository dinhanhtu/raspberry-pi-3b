package us.ninosh.pidashremote

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/**
 * A pane of tinted glass over the aurora: a wash of the accent under a faint white sheen, and a rim that is bright
 * at the top-left and fades, as light would catch it. The aurora behind is what gives it depth.
 */
fun Modifier.glass(tint: Color, radius: Dp = 28.dp): Modifier {
    val shape = RoundedCornerShape(radius)
    return this
        .clip(shape)
        .background(Brush.verticalGradient(listOf(tint.copy(alpha = 0.20f), tint.copy(alpha = 0.07f))))
        .background(Color.White.copy(alpha = 0.04f))
        .border(
            BorderStroke(1.dp, Brush.linearGradient(listOf(Color.White.copy(alpha = 0.30f), tint.copy(alpha = 0.16f), Color.White.copy(alpha = 0.05f)))),
            shape,
        )
}

@Composable
fun GlassCard(
    modifier: Modifier = Modifier,
    tint: Color = LocalTint.current,
    radius: Dp = 28.dp,
    content: @Composable ColumnScope.() -> Unit,
) {
    Column(modifier.fillMaxWidth().glass(tint, radius).padding(20.dp), horizontalAlignment = Alignment.Start, content = content)
}
