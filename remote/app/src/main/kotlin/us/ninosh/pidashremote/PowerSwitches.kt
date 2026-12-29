package us.ninosh.pidashremote

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import org.json.JSONArray

/** The Wi-Fi power switches the Pi can reach: one on/off line each, found by a scan or added by address. */
@Composable
internal fun PowerSwitchCard(pi: Pi, tint: Color) {
    val list by pi.poll("/native/switches", 4000L) { PowerSwitch.list(it as JSONArray) }
    var adding by remember { mutableStateOf(false) }
    var removing by remember { mutableStateOf<Question?>(null) }
    var scanning by remember { mutableStateOf(false) }
    SpeakerCard(tint, "Power switches", Glyph.Power) {
        val switches = list
        if (switches == null) Hint("Reading the switches\u2026")
        else if (switches.isEmpty()) Hint("No switches yet. Scan looks for CozyLife switches on the Pi's Wi-Fi; or add one by its address.")
        for (s in switches.orEmpty()) key(s.ip) {
            Column(verticalArrangement = Arrangement.spacedBy(Space.xs)) {
                SwitchLine(if (s.reachable) s.name else "${s.name} (not answering)", s.on) { on, fail ->
                    pi.send("/act/switch/set", "ip", s.ip, "on", if (on) "1" else "0", failed = fail)
                }
                Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.CenterVertically) {
                    Text(s.ip, style = Type.number, color = Ink.soft(tint))
                    Chip("Remove", false, { removing = Question("Remove ${s.name} from the list?", "Remove") { pi.send("/act/switch/remove", "ip", s.ip) } })
                }
            }
        }
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(Space.m)) {
            Chip(if (scanning) "Scanning\u2026" else "Scan", false, {
                if (!scanning) { scanning = true; pi.sendSlow("/act/switch/scan", done = { scanning = false }) }
            })
            Chip("Add by address", false, { adding = true })
        }
    }
    AskDialog(removing, tint) { removing = null }
    if (adding) AddSwitchDialog(tint, { ip, name -> pi.send("/act/switch/add", "ip", ip, "name", name) }) { adding = false }
}

@Composable
private fun AddSwitchDialog(tint: Color, onAdd: (String, String) -> Unit, onClose: () -> Unit) {
    var ip by remember { mutableStateOf("") }
    var name by remember { mutableStateOf("") }
    fun add() { if (ip.isNotBlank()) { onAdd(ip.trim(), name.trim()); onClose() } }
    DialogPane(onClose, tint) {
        Text("Add a switch", style = Type.title, color = Ink.text)
        TextBox(ip, { ip = it }, "Address, like 192.168.1.20", tint, KeyboardType.Decimal, ImeAction.Next)
        TextBox(name, { name = it }, "Name", tint, KeyboardType.Text, ImeAction.Done)
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(Space.m, Alignment.End)) {
            Chip("Cancel", false, onClose, tint = tint)
            Chip("Add", ip.isNotBlank(), { add() }, tint = if (ip.isNotBlank()) tint else tint.copy(alpha = 0.35f))
        }
    }
}

@Composable
private fun TextBox(value: String, onChange: (String) -> Unit, hint: String, tint: Color, type: KeyboardType, ime: ImeAction) {
    BasicTextField(
        value, onChange, Modifier.fillMaxWidth().background(tint.copy(alpha = 0.14f), RoundedCornerShape(Radii.s)).padding(Space.l),
        singleLine = true, textStyle = Type.body.copy(color = Ink.text), cursorBrush = SolidColor(tint),
        keyboardOptions = KeyboardOptions(keyboardType = type, imeAction = ime),
        decorationBox = { field -> Box { if (value.isEmpty()) Text(hint, style = Type.body, color = Ink.soft(tint)); field() } },
    )
}
