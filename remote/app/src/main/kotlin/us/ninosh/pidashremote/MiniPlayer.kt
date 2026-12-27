package us.ninosh.pidashremote

import android.os.SystemClock
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay

/** The track on, as a small pill above the dock on every other tab: tap to open the player, or pause from here. */
@Composable
internal fun MiniPlayer(pi: Pi, player: Player, onOpen: () -> Unit, modifier: Modifier = Modifier) {
    val tint = LocalTint.current
    val glow = trackColor(player.file).mixed(Tint.player, 0.35f)
    var now by remember { mutableLongStateOf(SystemClock.uptimeMillis()) }
    LaunchedEffect(Unit) { while (true) { now = SystemClock.uptimeMillis(); delay(500) } }
    val share = if (player.duration > 0) (player.elapsedAt(now) / player.duration).toFloat().coerceIn(0f, 1f) else 0f
    Row(
        modifier.fillMaxWidth().height(60.dp).background(Color(0xFF12161A).copy(alpha = 0.86f), androidx.compose.foundation.shape.RoundedCornerShape(30.dp))
            .glass(glow, 30.dp)
            .drawBehind { drawLine(glow, Offset(28.dp.toPx(), size.height - 1.5.dp.toPx()), Offset(28.dp.toPx() + (size.width - 56.dp.toPx()) * share, size.height - 1.5.dp.toPx()), 2.dp.toPx()) }
            .pressable(onClick = onOpen).padding(start = 10.dp, end = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        CoverArt(null, glow, 18.dp, Modifier.size(40.dp))
        Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f)) {
            Text(player.title, style = Type.small.copy(fontWeight = androidx.compose.ui.text.font.FontWeight.Bold), color = Ink.text, maxLines = 1, overflow = TextOverflow.Ellipsis)
            if (player.artist.isNotEmpty()) Text(player.artist, style = Type.small, color = Ink.soft(tint), maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        Box(
            Modifier.size(42.dp).background(glow, CircleShape).pressable { pi.send("/act/player/command", "command", if (player.playing()) "pause" else "play") },
            Alignment.Center,
        ) { GlyphIcon(if (player.playing()) Glyph.Pause else Glyph.Play, Color(0xFF0A0C0F), size = 22.dp) }
    }
}
