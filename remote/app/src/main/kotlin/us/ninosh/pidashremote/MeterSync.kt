package us.ninosh.pidashremote

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp

/** One press of the delay, kept inside what the meter holds. */
internal fun lagMoved(now: Int, by: Int): Int = (now + by).coerceIn(0, Lag.MAX_MS)

/** The person's own fix for "the meter is not with the sound": the right delay depends on which speaker they are listening to. */
@Composable
internal fun MeterSync(pi: Pi, modifier: Modifier = Modifier) {
    val prefs = Prefs(LocalContext.current)
    val tint = LocalTint.current
    fun move(by: Int) {
        pi.meterLag = lagMoved(pi.meterLag, by)
        prefs.saveMeterLagMs(pi.meterLag)
    }
    Row(modifier.fillMaxWidth().padding(horizontal = 12.dp), Arrangement.spacedBy(4.dp, Alignment.CenterHorizontally), Alignment.CenterVertically) {
        Text("Meter delay", style = Type.label, color = Ink.soft(tint))
        Chip("\u2212${Lag.STEP_MS}", false, { move(-Lag.STEP_MS) })
        Text(Steps.ms(pi.meterLag), style = Type.title, color = Ink.text)
        Chip("+${Lag.STEP_MS}", false, { move(Lag.STEP_MS) })
    }
}
