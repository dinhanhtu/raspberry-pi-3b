package us.ninosh.pidashremote

import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.StartOffset
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp

/** Three bars that dance in the colour of the song on; a different speed each so they never move in step. */
@Composable
internal fun EqBars(color: Color, modifier: Modifier = Modifier) {
    val t = rememberInfiniteTransition(label = "eq")
    val heights = listOf(430, 610, 520).mapIndexed { i, ms ->
        t.animateFloat(0.25f, 1f, infiniteRepeatable(tween(ms, easing = LinearEasing), RepeatMode.Reverse, StartOffset(i * 120)), label = "bar$i")
    }
    Canvas(modifier.size(22.dp)) {
        val w = size.width / 5f
        heights.forEachIndexed { i, h ->
            val bar = size.height * h.value
            drawRoundRect(color, Offset(i * 2f * w, size.height - bar), Size(w, bar), CornerRadius(w / 2f))
        }
    }
}

/** A queue row: the song on is lit in its own colour with the bars; the rest show their place in the queue. */
@Composable
internal fun QueueRow(row: QueueRowData, current: Boolean, onPlay: () -> Unit, onRemove: () -> Unit, modifier: Modifier = Modifier) {
    val tint = LocalTint.current
    val color = row.color
    val shape = RoundedCornerShape(20.dp)
    Row(
        modifier.fillMaxWidth().heightIn(min = 64.dp)
            .then(if (current) Modifier.glass(color, 20.dp) else Modifier.clip(shape).background(tint.copy(alpha = 0.07f)))
            .clickable(onClick = onPlay).padding(start = 10.dp, end = 6.dp, top = 8.dp, bottom = 8.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(44.dp).background(color.copy(alpha = if (current) 0.26f else 0.14f), RoundedCornerShape(14.dp)), Alignment.Center) {
            if (current) EqBars(color) else Text((row.pos + 1).toString(), style = Type.number, color = color.mixed(Color.White, 0.45f))
        }
        Column(Modifier.weight(1f)) {
            Text(
                row.title, style = Type.body, color = Ink.text, fontWeight = if (current) FontWeight.Bold else FontWeight.Medium,
                maxLines = 1, overflow = TextOverflow.Ellipsis,
            )
            if (row.sub.isNotEmpty()) Text(row.sub, style = Type.small, color = if (current) color.mixed(Color.White, 0.5f) else Ink.soft(tint), maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        Box(Modifier.size(40.dp).background(tint.copy(alpha = 0.12f), CircleShape).pressable(onClick = onRemove), Alignment.Center) {
            GlyphIcon(Glyph.Close, Ink.soft(tint), size = 18.dp)
        }
    }
}

/** A saved queue: its name, a Restore chip that loads it and a bin that asks before forgetting it. */
@Composable
internal fun SavedRow(name: String, onRestore: () -> Unit, onForget: () -> Unit, modifier: Modifier = Modifier) {
    val tint = LocalTint.current
    Row(
        modifier.fillMaxWidth().glass(tint, 22.dp).padding(start = 18.dp, end = 10.dp, top = 10.dp, bottom = 10.dp),
        horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically,
    ) {
        GlyphIcon(Glyph.Queue, tint.mixed(Color.White, 0.3f), size = 22.dp)
        Text(name, Modifier.weight(1f), style = Type.body, color = Ink.text, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
        Chip("Restore", true, onRestore)
        Box(Modifier.size(38.dp).background(tint.copy(alpha = 0.12f), CircleShape).pressable(onClick = onForget), Alignment.Center) {
            GlyphIcon(Glyph.Trash, Ink.soft(tint), size = 18.dp)
        }
    }
}
