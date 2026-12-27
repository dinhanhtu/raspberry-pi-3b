package us.ninosh.pidashremote

import android.os.SystemClock
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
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
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import org.json.JSONObject

private val TOP_FADE = Brush.verticalGradient(listOf(Ink.base.copy(alpha = 0.94f), Ink.base.copy(alpha = 0.7f), Color.Transparent))
private val FADE = Brush.verticalGradient(0f to Color.Transparent, 0.13f to Ink.base.copy(alpha = 0.94f), 1f to Ink.base.copy(alpha = 0.97f))

/** The running app: the aurora, the screen of the chosen tab, and the dock with the mini player and meter above it. */
@Composable
internal fun App(pi: Pi, onRetry: () -> Unit) {
    val meter = rememberMeter(pi)
    val density = LocalDensity.current
    var stack by remember { mutableStateOf(190.dp) }
    var tab by rememberSaveable { mutableIntStateOf(0) }
    val player by pi.poll("/native/player", 1500) { Player.parse(it as JSONObject, SystemClock.uptimeMillis()) }
    val track = player?.takeUnless { it.stopped() }
    val accent = if (tab == 0 && track != null) trackColor(track.file).mixed(Tint.player, 0.35f) else Tint.of(tab)
    Box(Modifier.fillMaxSize()) {
        Aurora(accent, { pi.energy })
        AnimatedContent(
            tab,
            transitionSpec = {
                (fadeIn(tween(260)) + slideInHorizontally(tween(320)) { if (targetState > initialState) it / 8 else -it / 8 }) togetherWith fadeOut(tween(140))
            },
            label = "tab",
        ) { t ->
            CompositionLocalProvider(LocalTint provides if (t == 0) accent else Tint.of(t), LocalStackHeight provides stack) { Screen(t, pi, player) }
        }
        // Scrolling cards pass under the glass, so the strip behind it fades them out rather than letting text show through.
        Column(
            Modifier.align(Alignment.BottomCenter).onSizeChanged { stack = with(density) { it.height.toDp() } }.fillMaxWidth().background(FADE).navigationBarsPadding()
                .padding(start = 14.dp, end = 14.dp, top = 32.dp, bottom = 8.dp),
        ) {
            CompositionLocalProvider(LocalTint provides accent) {
                if (tab != 0 && track != null) {
                    MiniPlayer(pi, track, { tab = 0 })
                    Spacer(Modifier.height(6.dp))
                }
                MeterStrip(pi, meter)
                Dock(tab, { tab = it })
            }
        }
        Box(Modifier.align(Alignment.TopCenter).fillMaxWidth().background(TOP_FADE).statusBarsPadding().height(14.dp))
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
