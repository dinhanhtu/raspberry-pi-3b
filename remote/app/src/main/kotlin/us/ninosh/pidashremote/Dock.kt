package us.ninosh.pidashremote

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

private val TABS = listOf("Player" to Glyph.Play, "Queue" to Glyph.Queue, "Library" to Glyph.Library, "Speakers" to Glyph.Speaker, "System" to Glyph.System)

private val NAME = TextStyle(fontSize = 11.sp, lineHeight = 13.sp, fontWeight = FontWeight.SemiBold, letterSpacing = 0.2.sp)

/**
 * The floating bar of five places. One capsule in the accent of the tab you are in slides to the tab you pick, with a
 * glow of that colour around it; every tab keeps its icon and its name, so nothing rests on colour alone.
 */
@Composable
fun Dock(selected: Int, onSelect: (Int) -> Unit, modifier: Modifier = Modifier) {
    val wada = Combos.of(selected)
    val accent by animateColorAsState(wada.accent, label = "dockAccent")
    val deep by animateColorAsState(wada.base, label = "dockBase")
    BoxWithConstraints(
        modifier.fillMaxWidth().height(64.dp).glass(accent, Radii.bar, raised = true, scrim = 0.9f).padding(Space.xs + 2.dp),
    ) {
        val slot = maxWidth / TABS.size
        val x by animateDpAsState(slot * selected, spring(Spring.DampingRatioLowBouncy, Spring.StiffnessMediumLow), label = "dockPill")
        Box(
            Modifier.offset { IntOffset(x.roundToPx(), 0) }.width(slot).fillMaxHeight()
                .drawBehind { drawCircle(Brush.radialGradient(listOf(accent.copy(alpha = 0.55f), Color.Transparent), center, size.width * 0.95f), size.width * 0.95f, center) }
                .background(Brush.verticalGradient(listOf(accent, accent.mixed(deep, 0.28f))), RoundedCornerShape(Radii.bar - 6.dp)),
        )
        Row(Modifier.fillMaxWidth().fillMaxHeight(), Arrangement.SpaceBetween) {
            TABS.forEachIndexed { i, (name, glyph) -> DockItem(name, glyph, i == selected, accent, Modifier.width(slot)) { onSelect(i) } }
        }
    }
}

@Composable
private fun DockItem(name: String, glyph: Glyph, on: Boolean, accent: Color, modifier: Modifier, onClick: () -> Unit) {
    val ink by animateColorAsState(if (on) Ink.on(accent) else Ink.soft(accent), label = "dockInk")
    Column(
        modifier.fillMaxHeight().semantics { role = Role.Tab; this.selected = on }.pressable(dip = 0.9f, onClick = onClick).padding(top = Space.xs),
        Arrangement.Center, Alignment.CenterHorizontally,
    ) {
        GlyphIcon(glyph, ink, size = 22.dp)
        Text(name, style = NAME, color = ink, maxLines = 1, modifier = Modifier.padding(top = 3.dp))
    }
}
