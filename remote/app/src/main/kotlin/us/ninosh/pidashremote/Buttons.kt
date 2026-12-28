package us.ninosh.pidashremote

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/**
 * A round button with a glyph. The circle may be smaller than a finger, the touch target around it never is: it is
 * 48 dp whatever the circle. `filled` is the accent with a glow (the action of the row), else a tinted ring.
 */
@Composable
fun RoundButton(
    glyph: Glyph,
    description: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    filled: Boolean = false,
    primary: Boolean = false,
    circle: Dp = 40.dp,
    tint: Color = LocalTint.current,
    enabled: Boolean = true,
) {
    Box(
        modifier.defaultMinSize(Space.target, Space.target).semantics { contentDescription = description; role = Role.Button }
            .pressable(enabled, primary, onClick = onClick),
        Alignment.Center,
    ) {
        val face = if (filled) Modifier.drawBehind { glow(tint, 0.5f) }.background(Brush.verticalGradient(listOf(tint, tint.mixed(Ink.base, 0.25f))), CircleShape)
        else Modifier.background(tint.copy(alpha = 0.16f), CircleShape).border(1.dp, tint.copy(alpha = 0.45f), CircleShape)
        Box(Modifier.size(circle).then(face), Alignment.Center) {
            GlyphIcon(glyph, if (filled) Ink.on(tint) else Ink.text, size = circle * 0.55f)
        }
    }
}

/** A soft halo of `tint` around the middle of what is being drawn, wider than it, which is how an active control glows. */
internal fun androidx.compose.ui.graphics.drawscope.DrawScope.glow(tint: Color, alpha: Float, reach: Float = 0.9f) {
    val r = size.maxDimension * reach
    drawCircle(Brush.radialGradient(listOf(tint.copy(alpha = alpha), Color.Transparent), center, r), r, center)
}
