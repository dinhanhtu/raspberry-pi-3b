package us.ninosh.pidashremote

import android.os.SystemClock
import androidx.compose.animation.Crossfade
import androidx.compose.foundation.background
import androidx.compose.foundation.border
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
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay

/** Now playing: the cover glowing in a colour of the tab's combo, and one glass pane holding seek, transport and volume. */
@Composable
internal fun PlayerScreen(pi: Pi, player: Player?) {
    val wada = LocalWada.current
    var now by remember { mutableLongStateOf(SystemClock.uptimeMillis()) }
    LaunchedEffect(Unit) { while (true) { now = SystemClock.uptimeMillis(); delay(250) } }
    val p = player
    val file = p?.file.orEmpty()
    val art = rememberCover(pi, file)
    val glow = if (file.isEmpty()) wada.accent else wada.pick(file)
    Column(
        Modifier.fillMaxWidth().statusBarsPadding().verticalScroll(rememberScrollState())
            .padding(start = Space.xl, end = Space.xl, top = Space.l, bottom = LocalStackHeight.current - Space.xl),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        SectionLabel("Now playing", Modifier.fillMaxWidth())
        Spacer(Modifier.height(Space.l))
        CoverArt(
            art, glow, wada.glow2, Radii.l + Space.xs,
            Modifier.widthIn(max = 236.dp).fillMaxWidth().aspectRatio(1f)
                .drawBehind { drawCircle(Brush.radialGradient(listOf(glow.copy(alpha = 0.55f), Color.Transparent), center, size.minDimension * 0.85f), size.minDimension * 0.85f) },
        )
        Spacer(Modifier.height(Space.xl))
        Text(p?.title.takeUnless { it.isNullOrEmpty() } ?: "Nothing playing", style = Type.hero, color = Ink.text, maxLines = 2, overflow = TextOverflow.Ellipsis, textAlign = TextAlign.Center)
        if (!p?.artist.isNullOrEmpty()) Text(p!!.artist, style = Type.title, color = Ink.soft(glow), maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.padding(top = Space.xs))
        if (!p?.album.isNullOrEmpty()) Text(p!!.album, style = Type.body, color = Ink.faint(glow), maxLines = 1, overflow = TextOverflow.Ellipsis)
        Spacer(Modifier.height(Space.xl))
        GlassCard(Modifier.fillMaxWidth(), glow) {
            val total = (p?.duration ?: 0.0).toFloat()
            val elapsed = p?.elapsedAt(now)?.toFloat() ?: 0f
            WaveSlider(elapsed, maxOf(total, 1f), p?.playing() == true, { pi.send("/act/player/seek", "seconds", it.toInt().toString()) }, tint = glow)
            Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween) {
                Text(Fmt.clock(elapsed.toDouble()), style = Type.number, color = Ink.soft(glow))
                Text(if (total > 0) "\u2212" + Fmt.clock((total - elapsed).toDouble()) else "", style = Type.number, color = Ink.soft(glow))
            }
            Spacer(Modifier.height(Space.m))
            Transport(pi, p, glow)
            if (p != null && p.volume >= 0) {
                Spacer(Modifier.height(Space.l))
                PillSlider(
                    p.volume.toFloat(), 100f, "${p.volume}%", { pi.send("/act/player/volume", "level", it.toInt().toString()) }, glyph = Glyph.Volume, tint = glow,
                )
            }
        }
        Spacer(Modifier.height(Space.l))
        SleepTimerRow(pi, glow)
    }
}

@Composable
private fun Transport(pi: Pi, p: Player?, tint: Color) {
    val playing = p?.playing() == true
    fun command(c: String) = pi.send("/act/player/command", "command", c)
    Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.CenterVertically) {
        Mode(pi, Glyph.Shuffle, "Shuffle", "random", p?.random == true, tint)
        RoundButton(Glyph.Prev, "Previous track", { command("previous") }, primary = true, circle = 52.dp, tint = tint)
        Box(
            Modifier.size(88.dp).semantics { contentDescription = if (playing) "Pause" else "Play"; role = Role.Button }
                .pressable(primary = true) { command(if (playing) "pause" else "play") },
            Alignment.Center,
        ) {
            Box(
                Modifier.size(76.dp).drawBehind { glow(tint, 0.5f, 1.0f) }
                    .background(Brush.linearGradient(listOf(tint, tint.mixed(Ink.base, 0.3f))), CircleShape),
                Alignment.Center,
            ) {
                Crossfade(playing, label = "playPause") { GlyphIcon(if (it) Glyph.Pause else Glyph.Play, Ink.on(tint), size = 38.dp) }
            }
        }
        RoundButton(Glyph.Next, "Next track", { command("next") }, primary = true, circle = 52.dp, tint = tint)
        Mode(pi, Glyph.Repeat, "Repeat", "repeat", p?.repeat == true, tint)
    }
}

/** Shuffle and repeat: lit in the accent with the word ON under them when set, dim and OFF when not. */
@Composable
private fun Mode(pi: Pi, glyph: Glyph, name: String, key: String, server: Boolean, tint: Color) {
    val setting = rememberSetting()
    val on = setting.shown(if (server) 1f else 0f) > 0.5f
    Column(horizontalAlignment = Alignment.CenterHorizontally) {
        Box(
            Modifier.size(Space.target).semantics { contentDescription = name; role = Role.Switch; stateDescription = if (on) "On" else "Off" }.pressable {
                setting.release(if (on) 0f else 1f)
                pi.send("/act/queue/mode", "mode", key, "on", if (on) "0" else "1", failed = { setting.fail() })
            },
            Alignment.Center,
        ) {
            Box(
                Modifier.size(42.dp).background(if (on) tint else tint.copy(alpha = 0.14f), CircleShape).border(1.dp, tint.copy(alpha = if (on) 0f else 0.45f), CircleShape),
                Alignment.Center,
            ) { GlyphIcon(glyph, if (on) Ink.on(tint) else Ink.soft(tint), size = 22.dp) }
        }
        Text(if (on) "ON" else "OFF", style = Type.label.copy(fontSize = 10.sp), color = if (on) tint.mixed(Color.White, 0.3f) else Ink.faint(tint), modifier = Modifier.padding(top = 2.dp))
    }
}
