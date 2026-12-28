package us.ninosh.pidashremote

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp

/** Power or heat trouble, loud on purpose: a weak supply is the usual reason a Pi drops audio or Wi-Fi. */
@Composable
internal fun WarningCallout(text: String) {
    val lines = warningLines(text)
    if (lines.isEmpty()) return
    val hot = Combos.hot
    Row(Modifier.fillMaxWidth().glass(hot, Radii.l, raised = true).padding(Space.l), Arrangement.spacedBy(Space.l - 2.dp), Alignment.CenterVertically) {
        Box(Modifier.size(40.dp).background(hot, CircleShape), Alignment.Center) { GlyphIcon(Glyph.Warning, Ink.on(hot), size = 24.dp) }
        Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
            Text("POWER OR HEAT", style = Type.label, color = Ink.soft(hot))
            for (line in lines) Text(line, style = Type.body, color = Ink.text)
        }
    }
}

/** The clock and day, four gauges that warm toward the accent of the speakers as they near trouble, and the small facts. */
@Composable
internal fun VitalsPanel(v: Vitals) {
    val tint = LocalTint.current
    val m = v.model
    GlassCard {
        Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.Bottom) {
            Text(m.clock, style = Type.hero, color = Ink.text)
            Text(m.day, style = Type.title, color = Ink.soft(tint))
        }
        Spacer(Modifier.height(Space.l))
        Row(Modifier.fillMaxWidth()) { GaugeCell(v.temperature, "Temp"); GaugeCell(v.load, "Load") }
        Spacer(Modifier.height(Space.l - 2.dp))
        Row(Modifier.fillMaxWidth()) { GaugeCell(v.memory, "Memory"); GaugeCell(v.disk, "Disk") }
        Spacer(Modifier.height(Space.l - 2.dp))
        InfoLine("Uptime", m.uptime)
        InfoLine("Address", m.address)
        Text(
            listOf(m.board, m.kernel, m.hostname).filter { it.isNotEmpty() }.joinToString(" \u00b7 "),
            style = Type.small, color = Ink.faint(tint), modifier = Modifier.padding(top = 6.dp),
        )
    }
}

@Composable
private fun RowScope.GaugeCell(r: Reading, name: String) {
    val tint = LocalTint.current.heated(Combos.hot, r.heat)
    Column(Modifier.weight(1f), horizontalAlignment = Alignment.CenterHorizontally) {
        RingGauge(r.fraction, r.text, name, tint = tint, size = 104.dp)
        Text(r.detail, style = Type.small, color = Ink.soft(tint), maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.padding(top = 4.dp))
    }
}

/** Reboot, one tap away from a "sure?"; the caller owns the question so nothing is sent from here. */
@Composable
internal fun RestartPanel(onReboot: () -> Unit) {
    val hot = Combos.hot
    GlassCard(tint = hot) {
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(Space.m), Alignment.CenterVertically) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text("Restart", style = Type.title, color = Ink.text)
                Text("Music and this app drop for about a minute.", style = Type.small, color = Ink.soft(hot))
            }
            Chip("Reboot", false, onReboot, tint = hot)
        }
    }
}
