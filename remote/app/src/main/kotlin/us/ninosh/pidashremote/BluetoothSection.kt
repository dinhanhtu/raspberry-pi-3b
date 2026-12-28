package us.ninosh.pidashremote

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import org.json.JSONObject

/** The adapter's power, the devices that are paired, and a pairing card with the scan and whatever it has seen. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun BluetoothSection(pi: Pi) {
    val tint = LocalTint.current
    val m by pi.poll("/native/bluetooth", 5000) { BluetoothModel(it as JSONObject) }
    val busy = remember { Busy() }
    var question by remember { mutableStateOf<Question?>(null) }
    val power = rememberSetting()
    val model = m
    Column(verticalArrangement = Arrangement.spacedBy(Space.l)) {
        GlassCard {
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(Space.m), Alignment.CenterVertically) {
                GlyphIcon(Glyph.Bluetooth, tint, size = 28.dp)
                Column(Modifier.weight(1f)) {
                    Text("Powered", style = Type.title, color = Ink.text)
                    Text(model?.status() ?: "Reading\u2026", style = Type.small, color = Ink.soft(tint))
                }
                val on = power.shown(if (model?.powered == true) 1f else 0f) > 0.5f
                PillSwitch(on, { want ->
                    power.release(if (want) 1f else 0f)
                    pi.send("/act/bluetooth/power", "on", if (want) "1" else "0", failed = { power.fail() })
                })
            }
        }
        val (paired, seen) = model?.devices.orEmpty().partition { it.paired }
        for (d in paired) DeviceCard(pi, d, busy) { question = it }
        GlassCard {
            Text("PAIRING", style = Type.label, color = Ink.soft(tint))
            Text("Put the speaker in pairing mode, then scan.", style = Type.small, color = Ink.soft(tint), modifier = Modifier.padding(top = Space.xs, bottom = Space.m))
            FlowRow(horizontalArrangement = Arrangement.spacedBy(Space.xs), verticalArrangement = Arrangement.spacedBy(0.dp)) {
                for (s in SCAN_SECONDS) {
                    val key = "scan$s"
                    Chip(if (busy.has(key)) "Working\u2026" else "Scan $s s", busy.has(key), { busy.run(pi, key, "/act/bluetooth/scan", "seconds", s.toString()) })
                }
            }
            if (model != null && model.devices.isEmpty()) {
                Text("No devices known. Power on the adapter and scan.", style = Type.small, color = Ink.soft(tint), modifier = Modifier.padding(top = Space.m))
            }
        }
        for (d in seen) DeviceCard(pi, d, busy) { question = it }
    }
    AskDialog(question) { question = null }
}

/** A connected device takes the combination's second light, and its state is spelled out, so the one playing stands out. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun DeviceCard(pi: Pi, d: BluetoothModel.Device, busy: Busy, ask: (Question) -> Unit) {
    val tint = if (d.connected) LocalWada.current.glow2 else LocalTint.current
    GlassCard(tint = tint) {
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(Space.m), Alignment.CenterVertically) {
            GlyphIcon(Glyph.Bluetooth, if (d.connected) tint.mixed(Color.White, 0.3f) else Ink.faint(tint), size = 24.dp)
            Column(Modifier.weight(1f)) {
                Text(d.title(), style = Type.body, color = Ink.text)
                Text(d.mac + " \u00b7 " + d.state(), style = Type.small, color = Ink.soft(tint))
            }
        }
        FlowRow(Modifier.padding(top = Space.m), Arrangement.spacedBy(Space.xs), Arrangement.spacedBy(0.dp)) {
            for (a in deviceActions(d)) {
                val key = d.mac + a.action
                val send = { busy.run(pi, key, "/act/bluetooth/action", "mac", d.mac, "action", a.action) }
                Chip(if (busy.has(key)) "Working\u2026" else a.label, false, { if (a.confirm == null) send() else ask(Question(a.confirm, a.label) { send() }) }, tint = tint)
            }
        }
    }
}
