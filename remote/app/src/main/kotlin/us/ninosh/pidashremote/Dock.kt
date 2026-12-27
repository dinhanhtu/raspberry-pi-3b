package us.ninosh.pidashremote

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.animateContentSize
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.spring
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp

private val TABS = listOf("Player" to Glyph.Play, "Queue" to Glyph.Queue, "Library" to Glyph.Library, "Speakers" to Glyph.Speaker, "System" to Glyph.System)

/** The floating bar of five places: the one you are in opens into a coloured capsule with its name, the rest are icons. */
@Composable
fun Dock(selected: Int, onSelect: (Int) -> Unit, modifier: Modifier = Modifier) {
    val accent = LocalTint.current
    Row(
        modifier.fillMaxWidth().height(58.dp)
            .background(Color(0xFF12161A).copy(alpha = 0.86f), RoundedCornerShape(32.dp))
            .glass(accent, 32.dp)
            .padding(horizontal = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        TABS.forEachIndexed { i, (name, glyph) ->
            DockItem(name, glyph, i == selected, if (i == selected) accent else Tint.of(i)) { onSelect(i) }
            if (i < TABS.lastIndex) Spacer(Modifier.weight(1f).width(0.dp))
        }
    }
}

@Composable
private fun DockItem(name: String, glyph: Glyph, on: Boolean, tint: Color, onClick: () -> Unit) {
    val ink by animateColorAsState(if (on) Color(0xFF0A0C0F) else Ink.soft(tint), label = "dockInk")
    Row(
        Modifier
            .animateContentSize(spring(Spring.DampingRatioLowBouncy, Spring.StiffnessMediumLow))
            .height(42.dp)
            .background(if (on) Brush.horizontalGradient(listOf(tint, tint.shiftHue(28f))) else Brush.horizontalGradient(listOf(Color.Transparent, Color.Transparent)), RoundedCornerShape(23.dp))
            .pressable(onClick = onClick)
            .padding(horizontal = if (on) 16.dp else 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        GlyphIcon(glyph, ink, size = 22.dp)
        if (on) {
            Spacer(Modifier.width(7.dp))
            Text(name, style = Type.small.copy(fontWeight = androidx.compose.ui.text.font.FontWeight.Bold), color = ink, maxLines = 1)
        }
    }
}
