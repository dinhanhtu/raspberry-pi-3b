package us.ninosh.pidashremote

import android.os.SystemClock
import androidx.compose.animation.Crossfade
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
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
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay

private val DARK = Color(0xFF0A0C0F)

/** Now playing: the cover glowing in the track's colour, the wave seek bar, the transport, volume and the two modes. */
@Composable
internal fun PlayerScreen(pi: Pi, player: Player?) {
    val tint = LocalTint.current
    var now by remember { mutableLongStateOf(SystemClock.uptimeMillis()) }
    LaunchedEffect(Unit) { while (true) { now = SystemClock.uptimeMillis(); delay(250) } }
    val p = player
    val file = p?.file.orEmpty()
    val art = rememberCover(pi, file)
    val glow = if (file.isEmpty()) tint else trackColor(file).mixed(tint, 0.35f)
    Column(
        Modifier.fillMaxWidth().statusBarsPadding().verticalScroll(rememberScrollState()).padding(start = 24.dp, end = 24.dp, top = 16.dp, bottom = 150.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text("NOW PLAYING", style = Type.label, color = Ink.soft(tint), modifier = Modifier.fillMaxWidth())
        Spacer(Modifier.height(18.dp))
        CoverArt(
            art, glow, 36.dp,
            Modifier.widthIn(max = 340.dp).fillMaxWidth().aspectRatio(1f)
                .drawBehind { drawCircle(Brush.radialGradient(listOf(glow.copy(alpha = 0.55f), Color.Transparent), center, size.minDimension * 0.85f), size.minDimension * 0.85f) },
        )
        Spacer(Modifier.height(24.dp))
        Text(p?.title.takeUnless { it.isNullOrEmpty() } ?: "Nothing playing", style = Type.hero, color = Ink.text, maxLines = 2, overflow = TextOverflow.Ellipsis, textAlign = TextAlign.Center)
        if (!p?.artist.isNullOrEmpty()) Text(p!!.artist, style = Type.title, color = glow.mixed(Color.White, 0.4f), maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.padding(top = 4.dp))
        if (!p?.album.isNullOrEmpty()) Text(p!!.album, style = Type.body, color = Ink.soft(tint), maxLines = 1, overflow = TextOverflow.Ellipsis)
        Spacer(Modifier.height(22.dp))
        val total = (p?.duration ?: 0.0).toFloat()
        val elapsed = p?.elapsedAt(now)?.toFloat() ?: 0f
        WaveSlider(elapsed, maxOf(total, 1f), p?.playing() == true, { pi.send("/act/player/seek", "seconds", it.toInt().toString()) }, tint = glow)
        Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween) {
            Text(Fmt.clock(elapsed.toDouble()), style = Type.number, color = Ink.soft(tint))
            Text(if (total > 0) "-" + Fmt.clock((total - elapsed).toDouble()) else "", style = Type.number, color = Ink.soft(tint))
        }
        Spacer(Modifier.height(14.dp))
        Transport(pi, p, glow)
        Spacer(Modifier.height(22.dp))
        if (p != null && p.volume >= 0) PillSlider(
            p.volume.toFloat(), 100f, "${p.volume}%", { pi.send("/act/player/volume", "level", it.toInt().toString()) }, glyph = Glyph.Volume, tint = glow,
        )
    }
}

@Composable
private fun Transport(pi: Pi, p: Player?, tint: Color) {
    val playing = p?.playing() == true
    fun command(c: String) = pi.send("/act/player/command", "command", c)
    Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.CenterVertically) {
        Mode(pi, Glyph.Shuffle, "Shuffle", "random", p?.random == true, tint)
        RoundButton(Glyph.Prev, 56.dp, tint) { command("previous") }
        Box(
            Modifier.size(84.dp).drawBehind { drawCircle(Brush.radialGradient(listOf(tint.copy(alpha = 0.45f), Color.Transparent), center, size.minDimension * 0.9f), size.minDimension * 0.9f) }
                .background(Brush.linearGradient(listOf(tint, tint.shiftHue(40f))), CircleShape)
                .pressable { command(if (playing) "pause" else "play") },
            Alignment.Center,
        ) {
            Crossfade(playing, label = "playPause") { GlyphIcon(if (it) Glyph.Pause else Glyph.Play, DARK, size = 40.dp) }
        }
        RoundButton(Glyph.Next, 56.dp, tint) { command("next") }
        Mode(pi, Glyph.Repeat, "Repeat", "repeat", p?.repeat == true, tint)
    }
}

@Composable
private fun RoundButton(glyph: Glyph, size: androidx.compose.ui.unit.Dp, tint: Color, onClick: () -> Unit) {
    Box(Modifier.size(size).background(tint.copy(alpha = 0.18f), CircleShape).pressable(onClick = onClick), Alignment.Center) {
        GlyphIcon(glyph, Ink.text, size = 26.dp)
    }
}

/** Shuffle and repeat: lit in the accent with the word ON under them when set, dim and OFF when not. */
@Composable
private fun Mode(pi: Pi, glyph: Glyph, name: String, key: String, server: Boolean, tint: Color) {
    val setting = rememberSetting()
    val on = setting.shown(if (server) 1f else 0f) > 0.5f
    Column(horizontalAlignment = Alignment.CenterHorizontally) {
        Box(
            Modifier.size(46.dp).background(if (on) tint else tint.copy(alpha = 0.14f), CircleShape).pressable {
                setting.release(if (on) 0f else 1f)
                pi.send("/act/queue/mode", "mode", key, "on", if (on) "0" else "1", failed = { setting.fail() })
            },
            Alignment.Center,
        ) { GlyphIcon(glyph, if (on) DARK else Ink.soft(tint), size = 22.dp) }
        Text(if (on) "ON" else "OFF", style = Type.label.copy(fontSize = 9.sp), color = if (on) tint else Ink.faint(tint), modifier = Modifier.padding(top = 4.dp))
    }
}
