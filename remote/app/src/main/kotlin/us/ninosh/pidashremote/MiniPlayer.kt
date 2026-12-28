package us.ninosh.pidashremote

import android.os.SystemClock
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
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
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay

/** The track on, as a small glass pill above the dock on every other tab: tap to open the player, or pause from here. */
@Composable
internal fun MiniPlayer(pi: Pi, player: Player, onOpen: () -> Unit, modifier: Modifier = Modifier) {
    val wada = LocalWada.current
    val tint = wada.accent
    val glow = wada.pick(player.file)
    var now by remember { mutableLongStateOf(SystemClock.uptimeMillis()) }
    LaunchedEffect(Unit) { while (true) { now = SystemClock.uptimeMillis(); delay(500) } }
    val share = if (player.duration > 0) (player.elapsedAt(now) / player.duration).toFloat().coerceIn(0f, 1f) else 0f
    Row(
        modifier.fillMaxWidth().height(Space.target + Space.l).glass(glow, Radii.bar, raised = true, scrim = 0.88f)
            .drawBehind {
                val inset = Radii.bar.toPx()
                val y = size.height - 2.dp.toPx()
                drawLine(glow.copy(alpha = 0.25f), Offset(inset, y), Offset(size.width - inset, y), 2.dp.toPx(), StrokeCap.Round)
                if (share > 0f) drawLine(glow, Offset(inset, y), Offset(inset + (size.width - 2 * inset) * share, y), 2.dp.toPx(), StrokeCap.Round)
            }
            .semantics(mergeDescendants = false) { contentDescription = "Open the player: ${player.title}"; role = Role.Button }
            .pressable(onClick = onOpen).padding(start = Space.m, end = Space.xs),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        CoverArt(null, glow, wada.glow2, 14.dp, Modifier.size(40.dp))
        Spacer(Modifier.width(Space.m))
        Column(Modifier.weight(1f)) {
            Text(player.title, style = Type.small.copy(fontWeight = FontWeight.Bold), color = Ink.text, maxLines = 1, overflow = TextOverflow.Ellipsis)
            if (player.artist.isNotEmpty()) Text(player.artist, style = Type.small, color = Ink.soft(tint), maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        val playing = player.playing()
        RoundButton(
            if (playing) Glyph.Pause else Glyph.Play, if (playing) "Pause" else "Play",
            { pi.send("/act/player/command", "command", if (playing) "pause" else "play") }, filled = true, primary = true, tint = glow,
        )
    }
}
