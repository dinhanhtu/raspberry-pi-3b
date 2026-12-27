package us.ninosh.pidashremote

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp

private const val STRIP_SEGMENTS = 36

/** The one feed of the meter and the look picked, shared by the strip and the full screen so the Pi is asked once. */
internal class MeterState(val feed: MeterFeed, val look: Look, val pick: (Look) -> Unit)

@Composable
internal fun rememberMeter(pi: Pi): MeterState {
    val context = LocalContext.current
    val prefs = remember { Prefs(context) }
    var look by remember { mutableStateOf(Look.of(prefs.meterLook())) }
    // The spectrum look asks for bands instead, so the level is not read while it is the one on screen.
    val feed = rememberMeterFeed(pi, !(pi.meterOpen && look == Look.SPECTRUM))
    return MeterState(feed, look) { look = it; prefs.saveMeterLook(it.key) }
}

/** The live level strip above the dock; a tap opens the full screen. */
@Composable
internal fun MeterStrip(pi: Pi, meter: MeterState, modifier: Modifier = Modifier) {
    val feed = meter.feed
    val tint = LocalTint.current
    val m = rememberTextMeasurer(cacheSize = 8)
    val soft = Ink.soft(tint)
    Row(
        modifier.padding(bottom = 6.dp).fillMaxWidth().height(38.dp)
            .background(Color(0xFF12161A).copy(alpha = 0.86f), RoundedCornerShape(22.dp))
            .glass(tint, 22.dp)
            .semantics(mergeDescendants = true) { contentDescription = "Open the full-screen meter"; role = Role.Button }
            .pressable { pi.meterOpen = true }.padding(horizontal = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        GlyphIcon(Glyph.Bars, soft, size = 18.dp)
        Spacer(Modifier.width(12.dp))
        Canvas(Modifier.weight(1f).fillMaxHeight().padding(vertical = 7.dp)) {
            val ch = feed.read()
            val dp = density
            val gap = 3 * dp
            val row = (size.height - gap) / 2
            val name = 14 * dp
            for (i in 0..1) {
                val y = i * (row + gap)
                label(m, if (i == 0) "L" else "R", 0f, y + row, row * 1.05f, soft, TextAlign.Left, FontWeight.Bold)
                segments(
                    Offset(name, y), Size(size.width - name, row), false, STRIP_SEGMENTS, 2 * dp,
                    Ballistics.fraction(ch[i].level), Ballistics.fraction(ch[i].peak), true, 1.5f * dp,
                )
            }
        }
    }
}
