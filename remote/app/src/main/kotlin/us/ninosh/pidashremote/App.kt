package us.ninosh.pidashremote

import android.os.SystemClock
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import org.json.JSONObject

/** Scrolling cards pass under the floating stack, so a strip of the screen's own base colour behind it fades them out. */
private fun Modifier.fadeTo(base: Color, top: Boolean): Modifier = drawBehind {
    drawRect(
        if (top) Brush.verticalGradient(listOf(base.copy(alpha = 0.94f), base.copy(alpha = 0.7f), Color.Transparent))
        else Brush.verticalGradient(0f to Color.Transparent, 0.13f to base.copy(alpha = 0.94f), 0.8f to base.copy(alpha = 0.97f), 1f to base),
    )
}

/** The running app: the aurora, the screen of the chosen tab, and the dock with the mini player and meter above it. */
@Composable
internal fun App(pi: Pi, onRetry: () -> Unit) {
    val meter = rememberMeter(pi)
    val density = LocalDensity.current
    var stack by remember { mutableStateOf(190.dp) }
    var tab by rememberSaveable { mutableIntStateOf(0) }
    val player by pi.poll("/native/player", 1500) { Player.parse(it as JSONObject, SystemClock.uptimeMillis()) }
    val track = player?.takeUnless { it.stopped() }
    val wada = Combos.of(tab).let { if (tab == 0 && track != null) it.withTrack(it.pick(track.file)) else it }
    val base by animateColorAsState(wada.base, tween(900), label = "base")
    Box(Modifier.fillMaxSize()) {
        Aurora(wada, { pi.energy })
        AnimatedContent(
            tab,
            transitionSpec = {
                (fadeIn(tween(260)) + slideInHorizontally(tween(320)) { if (targetState > initialState) it / 8 else -it / 8 }) togetherWith fadeOut(tween(140))
            },
            label = "tab",
        ) { t ->
            CompositionLocalProvider(LocalWada provides Combos.of(t), LocalTint provides Combos.of(t).accent, LocalStackHeight provides stack) { Screen(t, pi, player) }
        }
        // Scrolling cards pass under the glass, so the strip behind it fades them out rather than letting text show through.
        Column(
            Modifier.align(Alignment.BottomCenter).onSizeChanged { stack = with(density) { it.height.toDp() } }.fillMaxWidth().fadeTo(base, false).navigationBarsPadding()
                .padding(start = Space.l - 2.dp, end = Space.l - 2.dp, top = Space.xxl + Space.xs, bottom = Space.s),
        ) {
            CompositionLocalProvider(LocalWada provides wada, LocalTint provides wada.accent) {
                if (tab != 0 && track != null) {
                    MiniPlayer(pi, track, { tab = 0 })
                    Spacer(Modifier.height(Space.s))
                }
                UploadStrip(pi.uploads)
                MeterStrip(pi, meter)
                Dock(tab, { tab = it })
            }
        }
        Box(Modifier.align(Alignment.TopCenter).fillMaxWidth().fadeTo(base, true).statusBarsPadding().height(14.dp))
        if (pi.meterOpen) MeterFull(pi, meter)
        ProblemBanner(pi, onRetry, Modifier.align(Alignment.TopCenter).statusBarsPadding().padding(horizontal = 14.dp, vertical = 8.dp))
    }
}

@Composable
private fun Screen(tab: Int, pi: Pi, player: Player?) {
    when (tab) {
        0 -> PlayerScreen(pi, player)
        1 -> QueueScreen(pi)
        2 -> LibraryScreen(pi)
        3 -> SpeakersScreen(pi)
        else -> SystemScreen(pi)
    }
}
