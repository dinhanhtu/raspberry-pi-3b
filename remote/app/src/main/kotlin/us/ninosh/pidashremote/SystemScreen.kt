package us.ninosh.pidashremote

import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import org.json.JSONObject

/** The Pi itself: its vitals and reboot, Bluetooth, and Wi-Fi. Nothing here writes until a button is pressed. */
@Composable
internal fun SystemScreen(pi: Pi) {
    val vitals by pi.poll("/native/system", 5000) { Vitals.parse(it as JSONObject) }
    var question by remember { mutableStateOf<Question?>(null) }
    ScreenColumn("System") {
        val v = vitals
        if (v == null) Text("Reading the Pi\u2026", style = Type.body, color = Ink.soft(LocalTint.current))
        else {
            WarningCallout(v.model.warning)
            VitalsPanel(v)
        }
        RestartPanel { question = Question("Reboot the Pi?", "Reboot") { pi.send("/act/system/reboot", "confirm", "yes") } }
        SectionLabel("Bluetooth")
        BluetoothSection(pi)
        SectionLabel("Wi-Fi")
        WifiSection(pi)
    }
    AskDialog(question) { question = null }
}
