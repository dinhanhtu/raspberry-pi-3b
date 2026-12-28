package us.ninosh.pidashremote

import android.os.SystemClock
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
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
import kotlinx.coroutines.delay
import org.json.JSONObject

/** The link the Pi is on, a scan, and the networks the scan found. */
@Composable
internal fun WifiSection(pi: Pi) {
    val tint = LocalTint.current
    val wifi by pi.poll("/native/wifi", 5000) { WifiModel(it as JSONObject) }
    val busy = remember { Busy() }
    val clock = remember { ScanClock() }
    var scannedAt by remember { mutableLongStateOf(0L) }
    // The Pi forgets a scan after three minutes; the list on screen stays until a newer scan replaces it.
    var kept by remember { mutableStateOf<List<WifiModel.Network>>(emptyList()) }
    var question by remember { mutableStateOf<Question?>(null) }
    var password by remember { mutableStateOf<WifiModel.Network?>(null) }

    fun scan() = busy.run(pi, "scan", "/act/wifi/scan", "scan", "1") { clock.finished() }
    fun join(n: WifiModel.Network, secret: String?) {
        val pairs = if (secret == null) arrayOf("ssid", n.ssid) else arrayOf("ssid", n.ssid, "password", secret)
        busy.run(pi, "join" + n.ssid, "/act/wifi/connect", *pairs)
    }
    // Nothing lists networks until the Pi has scanned, so the list would sit empty on every visit.
    LaunchedEffect(Unit) { scan() }
    LaunchedEffect(wifi) {
        val w = wifi ?: return@LaunchedEffect
        clock.read(w.networks.isNotEmpty(), SystemClock.uptimeMillis())
        scannedAt = clock.scannedAt
        if (w.networks.isNotEmpty()) kept = w.networks
    }
    val m = wifi
    val networks = Networks.of(m?.networks?.ifEmpty { kept } ?: kept)

    Column(verticalArrangement = Arrangement.spacedBy(Space.l)) {
        GlassCard {
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(Space.l), Alignment.CenterVertically) {
                SignalBars(if (m?.connected() == true) m.signal else 0)
                Column(Modifier.weight(1f)) {
                    Text(m?.let { it.ssid.ifEmpty { it.state } } ?: "Reading\u2026", style = Type.title, color = Ink.text)
                    if (m?.connected() == true) Text(m.link(), style = Type.small, color = Ink.soft(tint))
                }
            }
            InfoLine("Address", m?.ip.orEmpty(), Modifier.padding(top = Space.s))
            Row(Modifier.padding(top = Space.s), Arrangement.spacedBy(Space.xs)) {
                Chip(if (busy.has("scan")) "Scanning\u2026" else "Scan networks", busy.has("scan"), { scan() })
                if (m?.connected() == true) Chip("Disconnect", false, {
                    question = Question("Disconnect the Pi from this network? If this app reaches it over Wi-Fi, it loses the Pi until it is joined again.", "Disconnect") {
                        pi.sendSlow("/act/wifi/disconnect")
                    }
                })
            }
            Text("Scanning briefly drops the link.", style = Type.small, color = Ink.soft(tint), modifier = Modifier.padding(top = Space.xs))
        }
        SectionLabel("Networks")
        NetworkList(networks, busy, scannedAt, { n -> if (n.needsPassword()) password = n else join(n, null) }, { n ->
            question = Question("Forget ${n.ssid}? Its saved password is deleted and the Pi will not join it by itself again.", "Forget") {
                busy.run(pi, "forget" + n.ssid, "/act/wifi/forget", "ssid", n.ssid)
            }
        })
    }
    AskDialog(question) { question = null }
    password?.let { n -> PasswordDialog(n.ssid, { join(n, it) }) { password = null } }
}

/** Ticks on its own so only the age line redraws each second, not the whole section. */
@Composable
internal fun ScanAge(scannedAt: Long) {
    var now by remember { mutableLongStateOf(SystemClock.uptimeMillis()) }
    LaunchedEffect(Unit) { while (true) { delay(1000); now = SystemClock.uptimeMillis() } }
    scanAge(scannedAt, now)?.let { Text(it, style = Type.small, color = Ink.faint(LocalTint.current)) }
}
