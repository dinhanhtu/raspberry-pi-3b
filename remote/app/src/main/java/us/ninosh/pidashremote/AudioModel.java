package us.ninosh.pidashremote;

import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;

/** GET /native/audio: the MPD outputs, the wired stage and card, and the Bluetooth speakers in the AirPlay mix. */
final class AudioModel {
    static final class Output {
        final String name;
        final boolean enabled;

        private Output(JSONObject o) {
            name = Json.str(o, "name");
            enabled = o.optBoolean("enabled");
        }
    }

    static final class Sink {
        final String label;
        final boolean enabled;
        final int delayMs;
        /** The speaker's own volume over AVRCP: its control name and level, or null/-1 while its link is closed. */
        String control;
        int volume = -1;

        private Sink(JSONObject o) {
            label = Json.str(o, "label");
            enabled = o.optBoolean("enabled");
            delayMs = Json.num(o, "delay_ms", 0);
        }
    }

    final List<Output> outputs = new ArrayList<>();
    final List<Sink> sinks = new ArrayList<>();
    final int stageLevel;
    final int stageDelayMs;
    final int maxDelayMs;
    /** Why the wired delay stage is not running (empty when it is); the sliders still show what is set. */
    final String stageNote;
    /** The card mixer control ("PCM"), or null when the active card has none. */
    final String cardControl;
    final int cardLevel;
    final boolean cardMuted;
    final ToneModel tone;

    AudioModel(JSONObject v) {
        tone = new ToneModel(v.optJSONObject("tone"));
        for (JSONObject o : Json.objects(v, "outputs")) outputs.add(new Output(o));
        for (JSONObject o : Json.objects(v, "sinks")) sinks.add(new Sink(o));
        JSONObject status = v.optJSONObject("stage");
        stageNote = status == null || status.optBoolean("ready", true) ? ""
                : Fmt.firstNonEmpty(Json.str(status, "error"), "The wired delay stage is not running.");
        JSONObject stage = status == null ? null : status.optJSONObject("stage");
        stageLevel = stage == null ? 100 : Json.num(stage, "level", 100);
        stageDelayMs = stage == null ? 0 : Json.num(stage, "delay_ms", 0);
        maxDelayMs = Json.num(v, "max_delay_ms", 3000);
        JSONObject card = v.optJSONObject("status");
        cardControl = card == null ? null : Json.strOrNull(card, "control");
        cardLevel = card == null ? 0 : Json.num(card, "level", 0);
        cardMuted = card != null && card.optBoolean("muted");
        for (JSONObject o : Json.objects(v, "levels")) {
            String name = Json.str(o, "name");
            for (Sink s : sinks) {
                if (s.control == null && speaksFor(name, s.label)) {
                    s.control = name;
                    s.volume = Json.num(o, "level", -1);
                }
            }
        }
    }

    /** Whether a Bluetooth volume control belongs to a sink: the control is named after the device ("HOCO HC35
     * A2DP") and the sink after the alias the router was given ("HOCO"). The same rule as the web panel. */
    static boolean speaksFor(String control, String label) {
        String c = control.toLowerCase(java.util.Locale.ROOT);
        String l = label.toLowerCase(java.util.Locale.ROOT);
        return !l.isEmpty() && (c.contains(l) || l.contains(c));
    }

    /** Equal when it would draw the same rows; the values are bound separately. */
    String signature() {
        StringBuilder s = new StringBuilder().append(cardControl).append('/').append(maxDelayMs);
        for (Output o : outputs) s.append('|').append(o.name);
        for (Sink k : sinks) s.append('|').append(k.label).append(k.control);
        return s.append('#').append(tone.signature()).toString();
    }
}
