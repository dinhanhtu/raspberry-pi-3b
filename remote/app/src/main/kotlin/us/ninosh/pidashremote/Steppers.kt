package us.ninosh.pidashremote

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.roundToInt

/** Number handling for the steppers, apart from the screen so it can be tested. */
internal object Steps {
    /** "+3 dB", "\u22122 dB", "0 dB": the sign is what says boost or cut. */
    fun db(v: Int): String = (if (v > 0) "+$v" else if (v < 0) "\u2212${-v}" else "0") + " dB"

    fun ms(v: Int): String = "$v ms"

    /** One press, kept inside what the Pi accepts, so the app never offers a step it would refuse. */
    fun moved(shown: Int, by: Int, lo: Int, hi: Int): Int = (shown + by).coerceIn(lo, hi)
}

/**
 * The number a stepper shows and the press that moves it. Each press moves the number the person sees, so two quick
 * presses add up, and a poll that lands before the Pi has applied them is ignored for [Settle.MS].
 */
@Composable
private fun rememberStepper(server: Int, lo: Int, hi: Int, send: (Int, () -> Unit) -> Unit): Pair<Int, (Int) -> Unit> {
    val setting = rememberSetting()
    val shown = setting.shown(server.toFloat()).roundToInt()
    return shown to { by ->
        val from = setting.shown(server.toFloat()).roundToInt()
        val to = Steps.moved(from, by, lo, hi)
        if (to != from) {
            setting.release(to.toFloat())
            send(to) { setting.fail() }
        }
    }
}

@Composable
private fun StepPill(text: String, onClick: () -> Unit) {
    val tint = LocalTint.current
    Box(
        Modifier.background(tint.copy(alpha = 0.20f), RoundedCornerShape(50)).pressable(onClick = onClick)
            .defaultMinSize(minWidth = 52.dp).heightIn(min = 46.dp).padding(horizontal = 14.dp),
        Alignment.Center,
    ) { Text(text, style = Type.title, color = Ink.text) }
}

/** The wired stage's or a speaker's delay: the number big, a fine step either side and a coarse pair below. */
@Composable
internal fun DelayStepper(server: Int, max: Int, send: (Int, () -> Unit) -> Unit) {
    val tint = LocalTint.current
    val (shown, step) = rememberStepper(server, 0, max, send)
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        FieldLabel("Delay")
        Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.CenterVertically) {
            StepPill("\u221210") { step(-10) }
            Text(
                Steps.ms(shown), style = Type.hero.copy(fontSize = 34.sp, fontWeight = FontWeight.Bold, fontFeatureSettings = "tnum"),
                color = tint.mixed(androidx.compose.ui.graphics.Color.White, 0.25f), textAlign = TextAlign.Center, maxLines = 1,
            )
            StepPill("+10") { step(10) }
        }
        Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween) {
            Chip("\u2212100 ms", false, { step(-100) })
            Chip("+100 ms", false, { step(100) })
        }
    }
}

/** One band of an output's tone, in whole dB either way. */
@Composable
internal fun DbStepper(name: String, range: String, server: Int, max: Int, send: (Int, () -> Unit) -> Unit) {
    val tint = LocalTint.current
    val (shown, step) = rememberStepper(server, -max, max, send)
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text(name, style = Type.body, color = Ink.text, maxLines = 1)
            Text(range, style = Type.number, color = Ink.faint(tint), maxLines = 1)
        }
        StepPill("\u2212") { step(-1) }
        Text(Steps.db(shown), style = Type.title, color = Ink.soft(tint), textAlign = TextAlign.Center, maxLines = 1, modifier = Modifier.width(78.dp))
        StepPill("+") { step(1) }
    }
}
