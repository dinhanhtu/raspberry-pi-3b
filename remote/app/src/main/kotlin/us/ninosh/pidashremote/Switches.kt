package us.ninosh.pidashremote

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp

/**
 * A switch that says what it is: the word On or Off sits in the track opposite the knob, and the off track is
 * tinted, not grey, so the state reads from across the room.
 */
@Composable
fun PillSwitch(checked: Boolean, onChange: (Boolean) -> Unit, modifier: Modifier = Modifier, tint: Color = LocalTint.current) {
    val knob by animateDpAsState(if (checked) 42.dp else 4.dp, spring(Spring.DampingRatioMediumBouncy, Spring.StiffnessMedium), label = "knob")
    val track by animateColorAsState(if (checked) tint else tint.copy(alpha = 0.24f), label = "track")
    Box(
        modifier.size(width = 76.dp, height = 34.dp)
            .background(if (checked) Brush.horizontalGradient(listOf(tint.shiftHue(-25f), track)) else Brush.horizontalGradient(listOf(track, track)), RoundedCornerShape(17.dp))
            .pressable { onChange(!checked) },
    ) {
        Text(
            if (checked) "ON" else "OFF", style = Type.label, color = if (checked) Color.White else Ink.soft(tint),
            modifier = Modifier.align(if (checked) Alignment.CenterStart else Alignment.CenterEnd).padding(horizontal = 13.dp),
        )
        Box(Modifier.offset(x = knob, y = 4.dp).size(26.dp).shadow(4.dp, CircleShape).background(Color.White, CircleShape))
    }
}

/** A choice among several: the chosen one is filled with the accent, the others outlined in it. */
@Composable
fun Chip(text: String, selected: Boolean, onClick: () -> Unit, modifier: Modifier = Modifier, tint: Color = LocalTint.current) {
    val fill by animateColorAsState(if (selected) tint else tint.copy(alpha = 0.10f), label = "chip")
    Row(
        modifier.background(fill, RoundedCornerShape(50)).border(1.dp, tint.copy(alpha = if (selected) 0f else 0.45f), RoundedCornerShape(50))
            .pressable(onClick = onClick).padding(horizontal = 16.dp, vertical = 9.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(text, style = Type.small, color = if (selected) Color(0xFF0A0C0F) else Ink.text)
    }
}
