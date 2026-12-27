package us.ninosh.pidashremote

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import kotlin.math.abs

/** The look a swipe or a step moves to, wrapping round the four. */
internal fun Look.shifted(by: Int): Look {
    val all = Look.values()
    return all[((ordinal + by) % all.size + all.size) % all.size]
}

/** Each look has its own accent, which tints the backdrop, the labels and its chip. */
internal fun lookTint(look: Look): Color = Tint.of(look.ordinal)

/**
 * The meter on the whole screen over everything, over the whole app; it draws from the strip's feed
 * (or asks for the spectrum itself), so there is still one ask at a time. It keeps the screen awake: it is a display to
 * glance at.
 */
@Composable
internal fun MeterFull(pi: Pi, meter: MeterState) {
    val feed = meter.feed
    val look = meter.look
    val close = { pi.meterOpen = false }
    val direction = remember { mutableIntStateOf(1) }
    fun pick(to: Look, by: Int) {
        direction.intValue = by
        meter.pick(to)
    }
    run {
        BackHandler(onBack = close)
        val view = LocalView.current
        DisposableEffect(view) {
            view.keepScreenOn = true
            onDispose { view.keepScreenOn = false }
        }
        CompositionLocalProvider(LocalTint provides lookTint(look)) {
            Box(Modifier.fillMaxSize().background(Ink.base).pointerInput(Unit) { detectTapGestures { } }) {
                Aurora(lookTint(look), { pi.energy })
                Box(Modifier.fillMaxSize().background(Color.Black.copy(alpha = 0.55f)))
                Column(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.systemBars)) {
                    TopBar(look, close)
                    AnimatedContent(
                        look,
                        Modifier.weight(1f).fillMaxWidth().swipes { pick(look.shifted(it), it) },
                        transitionSpec = {
                            val d = direction.intValue
                            (fadeIn(tween(240)) + slideInHorizontally(tween(300)) { d * it / 6 }) togetherWith
                                (fadeOut(tween(140)) + slideOutHorizontally(tween(300)) { -d * it / 6 })
                        },
                        label = "look",
                    ) { l ->
                        CompositionLocalProvider(LocalTint provides lookTint(l)) {
                            when (l) {
                                Look.BARS -> BarsLook(feed)
                                Look.NEEDLE -> NeedleLook(feed)
                                Look.TALL -> TallLook(feed)
                                Look.SPECTRUM -> SpectrumLook(pi)
                            }
                        }
                    }
                    Row(
                        Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 14.dp),
                        Arrangement.spacedBy(6.dp, Alignment.CenterHorizontally),
                    ) {
                        for (l in Look.values()) Chip(l.label, l == look, { pick(l, if (l.ordinal > look.ordinal) 1 else -1) }, tint = lookTint(l))
                    }
                    MeterSync(pi, Modifier.padding(bottom = Space.m))
                }
            }
        }
    }
}

@Composable
private fun TopBar(look: Look, close: () -> Unit) {
    val tint = LocalTint.current
    Row(Modifier.fillMaxWidth().padding(start = 22.dp, end = 14.dp, top = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(look.label.uppercase(), Modifier.weight(1f), style = Type.label, color = Ink.soft(tint))
        Box(
            Modifier.size(44.dp).glass(tint, 22.dp).semantics { contentDescription = "Close the meter" }.pressable(onClick = close),
            Alignment.Center,
        ) { GlyphIcon(Glyph.Close, Ink.text, size = 20.dp) }
    }
}

/** Calls `step(+1)` after a swipe left and `step(-1)` after one right, once the finger has gone far enough. */
private fun Modifier.swipes(step: (Int) -> Unit): Modifier = pointerInput(step) {
    var total = 0f
    val reach = 72.dp.toPx()
    detectHorizontalDragGestures(
        onDragStart = { total = 0f },
        onDragCancel = { total = 0f },
        onDragEnd = { if (abs(total) > reach) step(if (total < 0) 1 else -1) },
    ) { _, d -> total += d }
}
