package us.ninosh.pidashremote

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.heightIn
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
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp

/**
 * A switch that says what it is: the word On or Off sits in the track opposite the knob, and the off track is
 * tinted and outlined, not grey, so the state reads from across the room. The track is 34 dp, the target 48.
 */
@Composable
fun PillSwitch(checked: Boolean, onChange: (Boolean) -> Unit, modifier: Modifier = Modifier, tint: Color = LocalTint.current) {
    val knob by animateDpAsState(if (checked) 42.dp else 4.dp, spring(Spring.DampingRatioMediumBouncy, Spring.StiffnessMedium), label = "knob")
    val track by animateColorAsState(if (checked) tint else tint.copy(alpha = 0.20f), label = "track")
    Box(
        modifier.defaultMinSize(minWidth = 76.dp, minHeight = Space.target)
            .semantics { role = Role.Switch; stateDescription = if (checked) "On" else "Off" }
            .pressable { onChange(!checked) },
        Alignment.Center,
    ) {
        Box(
            Modifier.size(width = 76.dp, height = 34.dp).drawBehind { if (checked) glow(tint, 0.45f, 0.7f) }
                .background(track, RoundedCornerShape(17.dp)).border(1.dp, tint.copy(alpha = if (checked) 0f else 0.5f), RoundedCornerShape(17.dp)),
        ) {
            Text(
                if (checked) "ON" else "OFF", style = Type.label, color = if (checked) Ink.on(tint) else Ink.soft(tint),
                modifier = Modifier.align(if (checked) Alignment.CenterStart else Alignment.CenterEnd).padding(horizontal = 13.dp),
            )
            Box(Modifier.offset { IntOffset(knob.roundToPx(), 4.dp.roundToPx()) }.size(26.dp).shadow(4.dp, CircleShape).background(Color.White, CircleShape))
        }
    }
}

/**
 * A choice among several: the chosen one is filled with the accent and glows, the others are outlined in it. The pill
 * is about 40 dp high; the target around it is 48.
 */
@Composable
fun Chip(text: String, selected: Boolean, onClick: () -> Unit, modifier: Modifier = Modifier, tint: Color = LocalTint.current) {
    val fill by animateColorAsState(if (selected) tint else tint.copy(alpha = 0.12f), label = "chip")
    val shape = RoundedCornerShape(50)
    Box(modifier.heightIn(min = Space.target).pressable(onClick = onClick), Alignment.Center) {
        Row(
            Modifier.then(if (selected) Modifier.shadow(8.dp, shape, clip = false, ambientColor = tint, spotColor = tint) else Modifier)
                .background(fill, shape).border(1.dp, tint.copy(alpha = if (selected) 0f else 0.5f), shape)
                .padding(horizontal = Space.l, vertical = Space.m - 1.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(text, style = Type.small.copy(fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium), color = if (selected) Ink.on(tint) else Ink.text)
        }
    }
}
