package us.ninosh.pidashremote

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color

/** What the last scan found, the networks the Pi knows first; each unconnected one has the button that joins it. */
@Composable
internal fun NetworkList(networks: Networks, busy: Busy, scannedAt: Long, onJoin: (WifiModel.Network) -> Unit, onForget: (WifiModel.Network) -> Unit) {
    val tint = LocalTint.current
    GlassCard {
        if (networks.saved.isEmpty() && networks.available.isEmpty()) {
            Text("Nothing found yet \u2014 scanning when this tab opens; press Scan networks to retry.", style = Type.small, color = Ink.soft(tint))
            return@GlassCard
        }
        ScanAge(scannedAt)
        if (networks.saved.isNotEmpty()) Group("Saved", networks.saved, busy, onJoin, onForget)
        if (networks.available.isNotEmpty()) Group("Available", networks.available, busy, onJoin, onForget)
    }
}

@Composable
private fun Group(name: String, list: List<WifiModel.Network>, busy: Busy, onJoin: (WifiModel.Network) -> Unit, onForget: (WifiModel.Network) -> Unit) {
    Text(name.uppercase(), style = Type.label, color = Ink.soft(LocalTint.current), modifier = Modifier.padding(top = Space.m, bottom = Space.xs))
    for (n in list) NetworkRow(n, busy.has("join" + n.ssid), { onJoin(n) }) { onForget(n) }
}

@Composable
private fun NetworkRow(n: WifiModel.Network, joining: Boolean, onJoin: () -> Unit, onForget: () -> Unit) {
    val tint = LocalTint.current
    Row(Modifier.fillMaxWidth().padding(vertical = Space.xs), Arrangement.spacedBy(Space.l), Alignment.CenterVertically) {
        SignalBars(n.signal)
        Column(Modifier.weight(1f)) {
            Text(n.ssid, style = Type.body, color = Ink.text)
            Text(n.detail() + if (n.active) " \u00b7 connected" else "", style = Type.small, color = if (n.active) tint.mixed(Color.White, 0.3f) else Ink.soft(tint))
        }
        if (n.saved && !n.active) Chip("Forget", false, onForget)
        if (!n.active) Chip(if (joining) "Connecting\u2026" else "Connect", joining, onJoin)
    }
}
