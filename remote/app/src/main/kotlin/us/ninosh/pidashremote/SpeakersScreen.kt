package us.ninosh.pidashremote

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import org.json.JSONObject

private const val POLL_MS = 3000L

/** Where the sound goes: the MPD outputs, the sound profile, the wired stage and card, and each Bluetooth speaker in the AirPlay mix. */
@Composable
internal fun SpeakersScreen(pi: Pi) {
    val audio by pi.poll("/native/audio", POLL_MS) { AudioModel(it as JSONObject) }
    val m = audio
    val tint = LocalTint.current
    ScreenColumn("Speakers") {
        if (m == null) {
            Text("Reading the speakers\u2026", style = Type.body, color = Ink.soft(tint))
            return@ScreenColumn
        }
        // Cards take their tint by position, so a card that is absent does not leave a gap in the palette.
        var n = 0
        fun next(): Color = tint.shiftHue(hueStep(n++))
        if (m.outputs.isNotEmpty()) OutputsCard(pi, m, next())
        if (m.tone.installed) SoundCard(pi, m.tone, next())
        WiredCard(pi, m, next())
        for (s in m.sinks) key(s.label) { SinkCard(pi, m, s, next()) }
    }
}

@Composable
private fun OutputsCard(pi: Pi, m: AudioModel, tint: Color) {
    SpeakerCard(tint, "Outputs", Glyph.Bars) {
        for (o in m.outputs) key(o.name) {
            SwitchLine(o.name, o.enabled) { on, fail -> pi.send("/act/audio/output", "name", o.name, "on", flag(on), failed = fail) }
        }
    }
}

/** The profile and effects apply to every output, so they sit apart from the per-output tone. */
@Composable
private fun SoundCard(pi: Pi, t: ToneModel, tint: Color) {
    SpeakerCard(tint, "Sound", Glyph.Tune) {
        ChoiceBlock("Sound profile", "", t.profiles, t.profile) { id, fail -> pi.send("/act/audio/profile", "profile", id, failed = fail) }
        for (e in t.effects) key(e.key) {
            ChoiceBlock(e.label, e.hint, e.options, e.current) { id, fail -> pi.send("/act/audio/fx", "effect", e.key, "choice", id, failed = fail) }
        }
        if (t.replacesProfile()) {
            Hint("Reverb and Enhance take the place of the sound profile and tone. Pick a profile or move a tone to switch them off; Spatial works with all of them.")
        }
    }
}

@Composable
private fun WiredCard(pi: Pi, m: AudioModel, tint: Color) {
    SpeakerCard(tint, "Wired output", Glyph.Speaker) {
        if (m.stageNote.isNotEmpty()) Text(m.stageNote, style = Type.small, color = tint.mixed(Color.White, 0.55f))
        LevelLine("Level", Glyph.Volume, m.stageLevel) { pi.send("/act/audio/level", "level", it.toString()) }
        DelayStepper(m.stageDelayMs, m.maxDelayMs) { v, fail -> pi.send("/act/audio/delay", "delay_ms", v.toString(), failed = fail) }
        if (m.cardControl != null) {
            LevelLine("Card volume (${m.cardControl})", Glyph.Speaker, m.cardLevel) { pi.send("/act/audio/volume", "level", it.toString()) }
            SwitchLine("Mute the card", m.cardMuted) { on, fail -> pi.send("/act/audio/mute", "muted", flag(on), failed = fail) }
        }
        ToneSection(pi, m.tone, "card")
    }
}

@Composable
private fun SinkCard(pi: Pi, m: AudioModel, s: AudioModel.Sink, tint: Color) {
    SpeakerCard(tint, s.label, Glyph.Speaker) {
        SwitchLine("In the AirPlay mix", s.enabled) { on, fail -> pi.send("/act/audio/sink", "label", s.label, "enabled", flag(on), failed = fail) }
        DelayStepper(s.delayMs, m.maxDelayMs) { v, fail -> pi.send("/act/audio/sink", "label", s.label, "delay_ms", v.toString(), failed = fail) }
        val control = s.control
        if (control != null) SpeakerVolume(pi, control, maxOf(s.volume, 0))
        ToneSection(pi, m.tone, s.label)
    }
}

/** Over Bluetooth each write is slow, so it goes out when the finger rests, not on every move. */
@Composable
private fun SpeakerVolume(pi: Pi, control: String, server: Int) {
    val send = rememberQuiet(300) { pi.send("/act/bluetooth/volume", "control", control, "level", it.toInt().toString()) }
    LevelLine("Speaker volume", Glyph.Volume, server) { send(it.toFloat()) }
}

/** bass, mid and treble of one output, added to the sound profile: the same three bands and ranges as the web page. */
@Composable
private fun ToneSection(pi: Pi, t: ToneModel, output: String) {
    val trim = t.trim(output)
    if (!t.installed || trim == null) return
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        FieldLabel("Tone")
        BANDS.forEachIndexed { i, b ->
            DbStepper(b.name, b.range, trim[i], t.maxTrim) { v, fail -> pi.send("/act/audio/trim", "output", output, b.key, v.toString(), failed = fail) }
        }
    }
}

private class Band(val key: String, val name: String, val range: String)

private val BANDS = listOf(
    Band("bass", "Sub bass", "31\u201363 Hz"),
    Band("mid", "Mid", "250 Hz\u20134 kHz"),
    Band("treble", "Super treble", "16 kHz"),
)

private fun flag(on: Boolean) = if (on) "1" else "0"
