package us.ninosh.pidashremote

import android.os.SystemClock
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import kotlinx.coroutines.delay
import org.json.JSONArray
import org.json.JSONObject

private val LENGTHS = listOf(15, 30, 45, 60, 90)

/** Under the player: opens the sleep timer, and counts down while one runs on the Pi. */
@Composable
internal fun SleepTimerRow(pi: Pi, tint: Color) {
    val sleep by pi.poll("/native/sleep", 5000L) { SleepModel(it as JSONObject) }
    var open by remember { mutableStateOf(false) }
    val m = sleep
    // A fresh read restarts the local tick, so the count follows the Pi and only fills in between polls.
    val readAt = remember(m) { SystemClock.uptimeMillis() }
    var now by remember { mutableLongStateOf(readAt) }
    LaunchedEffect(m) { while (true) { now = SystemClock.uptimeMillis(); delay(1000) } }
    val label = if (m != null && m.active) "Sleeping in ${Fmt.clock(m.remainingAfter(now - readAt).toDouble())}" else "Sleep timer"
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(Space.m, Alignment.CenterHorizontally), Alignment.CenterVertically) {
        GlyphIcon(Glyph.Moon, Ink.soft(tint))
        Chip(label, m?.active == true, { open = true }, tint = tint)
    }
    if (open) SleepDialog(pi, m, tint) { open = false }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun SleepDialog(pi: Pi, m: SleepModel?, tint: Color, onClose: () -> Unit) {
    val active = m?.active == true
    var minutes by remember { mutableStateOf(m?.minutes?.takeIf { it in LENGTHS } ?: 30) }
    var off by remember { mutableStateOf(m?.switchesOff ?: false) }
    val switches by pi.poll("/native/switches", 5000L) { PowerSwitch.list(it as JSONArray) }
    DialogPane(onClose, tint) {
        Text("Sleep timer", style = Type.title, color = Ink.text)
        Text("The music fades out over the last 30 seconds, then pauses. The Pi keeps the time, so the phone can be put away.", style = Type.body, color = Ink.soft(tint))
        FlowRow(horizontalArrangement = Arrangement.spacedBy(Space.m)) {
            for (length in LENGTHS) Chip("$length min", length == minutes, { minutes = length }, tint = tint)
        }
        if (switches?.isNotEmpty() == true) {
            Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.CenterVertically) {
                Text("Also switch the power switches off", style = Type.body, color = Ink.text, modifier = Modifier.weight(1f))
                PillSwitch(off, { off = it }, tint = tint)
            }
        }
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(Space.m, Alignment.End)) {
            if (active) Chip("Stop timer", false, { pi.send("/act/sleep/cancel"); onClose() }, tint = tint)
            Chip(if (active) "Restart" else "Start", true, { pi.send("/act/sleep/start", "minutes", minutes.toString(), "off", if (off) "1" else "0"); onClose() }, tint = tint)
        }
    }
}
