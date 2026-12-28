package us.ninosh.pidashremote

import android.os.SystemClock
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlin.math.sin

/** A value the person is setting against a server that keeps reporting the old one; see [Settle]. */
class Setting(private val settle: Settle, private val bump: () -> Unit, private val later: (Long) -> Unit) {
    fun shown(server: Float): Float = settle.shown(server, SystemClock.uptimeMillis())
    fun drag(v: Float) { settle.drag(v); bump() }
    fun release(v: Float) { settle.release(v, SystemClock.uptimeMillis()); bump(); later(Settle.MS + 50) }
    fun fail() { settle.fail(); bump() }
}

@Composable
fun rememberSetting(): Setting {
    val settle = remember { Settle() }
    var version by remember { mutableIntStateOf(0) }
    val scope = rememberCoroutineScope()
    // Keyed on the version so the reader redraws when a hold ends.
    return remember(settle, version) { Setting(settle, { version++ }, { ms -> scope.launch { delay(ms); version++ } }) }
}

/** The horizontal position of a touch as a fraction of the width, clamped. */
private fun fraction(x: Float, width: Int): Float = if (width <= 0) 0f else (x / width).coerceIn(0f, 1f)

/**
 * The seek bar: the part played is a wave that rolls while the music plays and flattens when it stops, with a soft
 * glow along it; the rest is a plain line. A tap or a drag sets the position, sent when the finger lifts. The thumb is
 * a bar with a halo; the whole 48 dp height takes the finger.
 */
@Composable
fun WaveSlider(value: Float, max: Float, playing: Boolean, onSeek: (Float) -> Unit, modifier: Modifier = Modifier, tint: Color = LocalTint.current) {
    val setting = rememberSetting()
    var width by remember { mutableIntStateOf(0) }
    val shown = setting.shown(value).coerceIn(0f, max)
    val phase by rememberInfiniteTransition(label = "wave").animateFloat(
        0f, 6.2832f, infiniteRepeatable(tween(1400, easing = LinearEasing), RepeatMode.Restart), label = "phase",
    )
    val amplitude by animateFloatAsState(if (playing) 1f else 0f, tween(500), label = "amp")
    val wave = remember { Path() }
    val lit = LocalWada.current.glow2
    val line = remember(tint, lit, width) { Brush.horizontalGradient(listOf(tint, tint.mixed(lit, 0.45f)), 0f, width.toFloat().coerceAtLeast(1f)) }
    Canvas(
        modifier.fillMaxWidth().height(Space.target).onSizeChanged { width = it.width }
            .pointerInput(max) { detectTapGestures { setting.release(fraction(it.x, width) * max); onSeek(fraction(it.x, width) * max) } }
            .pointerInput(max) {
                var at = 0f
                detectHorizontalDragGestures(
                    onDragStart = { at = fraction(it.x, width) * max; setting.drag(at) },
                    onHorizontalDrag = { change, _ -> at = fraction(change.position.x, width) * max; setting.drag(at) },
                    onDragEnd = { setting.release(at); onSeek(at) },
                    onDragCancel = { setting.fail() },
                )
            },
    ) {
        val mid = size.height / 2
        val stroke = 4.dp.toPx()
        val x = size.width * (if (max > 0) shown / max else 0f)
        drawLine(tint.copy(alpha = 0.30f), Offset(x, mid), Offset(size.width, mid), stroke, StrokeCap.Round)
        wave.rewind()
        wave.moveTo(0f, mid)
        var px = 0f
        val period = 11.dp.toPx()
        val swing = 3.5.dp.toPx() * amplitude
        while (px <= x) { wave.lineTo(px, mid + sin(px / period - phase) * swing); px += 3f }
        drawPath(wave, tint.copy(alpha = 0.25f), style = Stroke(stroke * 2.6f, cap = StrokeCap.Round))
        drawPath(wave, line, style = Stroke(stroke, cap = StrokeCap.Round))
        val halo = 22.dp.toPx()
        drawCircle(Brush.radialGradient(listOf(tint.copy(alpha = 0.6f), Color.Transparent), Offset(x, mid), halo), halo, Offset(x, mid))
        drawRoundRect(Color.White, Offset(x - 3.dp.toPx(), mid - 13.dp.toPx()), Size(6.dp.toPx(), 26.dp.toPx()), CornerRadius(3.dp.toPx()))
    }
}

/**
 * A control-centre slider: a glyph, a track whose filled part glows in the accent with a round white thumb, and the
 * value in plain text on the right. The whole 48 dp row takes the finger, a tap sets, a drag moves. It sends while the
 * finger moves (at most every 150 ms, so a drag is heard live) and once more when it lifts.
 */
@Composable
fun PillSlider(
    value: Float,
    max: Float,
    text: String,
    onSet: (Float) -> Unit,
    modifier: Modifier = Modifier,
    glyph: Glyph? = null,
    tint: Color = LocalTint.current,
) {
    val setting = rememberSetting()
    var width by remember { mutableIntStateOf(0) }
    val shown = setting.shown(value).coerceIn(0f, max)
    val share = animateFloatAsState(if (max > 0) shown / max else 0f, tween(120), label = "share")
    var sentAt by remember { mutableLongStateOf(0L) }
    fun move(x: Float, final: Boolean) {
        val v = fraction(x, width) * max
        if (final) { setting.release(v); onSet(v); return }
        setting.drag(v)
        val now = SystemClock.uptimeMillis()
        if (now - sentAt >= 150) { sentAt = now; onSet(v) }
    }
    val lit = LocalWada.current.glow2
    Row(modifier.fillMaxWidth().height(Space.target), verticalAlignment = Alignment.CenterVertically) {
        if (glyph != null) { GlyphIcon(glyph, Ink.soft(tint), size = 22.dp); Spacer(Modifier.width(Space.m)) }
        Box(
            Modifier.weight(1f).fillMaxHeight().onSizeChanged { width = it.width }
                .pointerInput(max) { detectTapGestures { move(it.x, true) } }
                .pointerInput(max) {
                    var last = 0f
                    detectHorizontalDragGestures(
                        onDragStart = { last = it.x; move(it.x, false) },
                        onHorizontalDrag = { change, _ -> last = change.position.x; move(last, false) },
                        onDragEnd = { move(last, true) },
                        onDragCancel = { setting.fail() },
                    )
                }
                .drawWithCache {
                    val thick = 10.dp.toPx()
                    val knob = 11.dp.toPx()
                    val top = (size.height - thick) / 2
                    val fill = Brush.horizontalGradient(listOf(tint.copy(alpha = 0.8f), tint, tint.mixed(lit, 0.35f)), 0f, size.width)
                    onDrawBehind {
                        val x = (size.width * share.value).coerceIn(knob, size.width - knob)
                        drawRoundRect(tint.copy(alpha = 0.22f), Offset(0f, top), Size(size.width, thick), CornerRadius(thick / 2))
                        drawRoundRect(tint.copy(alpha = 0.28f), Offset(0f, top - 3.dp.toPx()), Size(x, thick + 6.dp.toPx()), CornerRadius(thick))
                        drawRoundRect(fill, Offset(0f, top), Size(x, thick), CornerRadius(thick / 2))
                        val c = Offset(x, size.height / 2)
                        drawCircle(Brush.radialGradient(listOf(tint.copy(alpha = 0.55f), Color.Transparent), c, knob * 2.4f), knob * 2.4f, c)
                        drawCircle(Color.White, knob, c)
                        drawCircle(tint, knob * 0.42f, c)
                    }
                },
        )
        Spacer(Modifier.width(Space.m))
        Text(text, style = Type.number.copy(fontWeight = FontWeight.Bold), color = Ink.text, textAlign = TextAlign.End, maxLines = 1, modifier = Modifier.width(52.dp))
    }
}
