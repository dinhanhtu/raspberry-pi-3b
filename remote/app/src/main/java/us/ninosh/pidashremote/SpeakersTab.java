package us.ninosh.pidashremote;

import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;

/** Where the sound goes: MPD outputs, the wired stage and card, and each Bluetooth speaker in the AirPlay mix. */
final class SpeakersTab extends Tab {
    private static final class SinkRows {
        SwitchRow on;
        SliderRow delay;
        SliderRow volume; // null while the speaker has no volume control of its own
    }

    private final LinearLayout root;
    private final List<SwitchRow> outputs = new ArrayList<>();
    private final List<SinkRows> sinks = new ArrayList<>();
    private final List<ToneControls> tones = new ArrayList<>();
    private final List<ChoiceRow> effects = new ArrayList<>();
    private ChoiceRow profile;
    private TextView toneNote;
    private SliderRow level;
    private SliderRow delay;
    private SliderRow card;
    private SwitchRow mute;
    private TextView note;
    private String drawn;

    SpeakersTab(Host host) {
        super(host, Palette.SPEAKERS, 3000);
        root = Ui.column(ctx);
    }

    @Override
    LinearLayout content() {
        return root;
    }

    @Override
    void refresh() {
        read("/native/audio", v -> {
            AudioModel m = new AudioModel((JSONObject) v);
            if (!m.signature().equals(drawn)) build(m);
            bind(m);
        });
    }

    private SliderRow slider(LinearLayout into, String name, int max, int step, String unit, boolean live, SliderRow.Send send) {
        SliderRow row = new SliderRow(ctx, name, tint, max, step, v -> v + unit, live, send);
        into.addView(row.view, Ui.stack(ctx, 6));
        return row;
    }

    private SwitchRow toggle(LinearLayout into, String name, SwitchRow.Send send) {
        SwitchRow row = new SwitchRow(ctx, name, tint, send);
        into.addView(row.view);
        return row;
    }

    private LinearLayout section(String name) {
        root.addView(Ui.heading(ctx, name, tint));
        LinearLayout c = Ui.card(ctx, tint);
        root.addView(c);
        return c;
    }

    /** The rows follow what the Pi has. They are drawn once per set of names and values are bound on every poll,
     * so a poll never rebuilds a control (and any finger on it). */
    private void build(AudioModel m) {
        drawn = m.signature();
        root.removeAllViews();
        outputs.clear();
        sinks.clear();
        tones.clear();
        effects.clear();
        profile = null;
        card = null;
        mute = null;
        if (!m.outputs.isEmpty()) {
            LinearLayout c = section("Outputs");
            for (AudioModel.Output o : m.outputs) {
                outputs.add(toggle(c, o.name, (on, self) -> send("/act/audio/output", self, "name", o.name, "on", on ? "1" : "0")));
            }
        }
        if (m.tone.installed) buildSound(m.tone);
        LinearLayout wired = section("Wired output");
        note = Ui.text(ctx, "", 12, Ui.pal(ctx).muted);
        wired.addView(note);
        level = slider(wired, "Level", 100, 1, "%", true, (v, self) -> send("/act/audio/level", self, "level", String.valueOf(v)));
        delay = slider(wired, "Delay", m.maxDelayMs, 10, " ms", false, (v, self) -> send("/act/audio/delay", self, "delay_ms", String.valueOf(v)));
        if (m.cardControl != null) {
            card = slider(wired, "Card volume (" + m.cardControl + ")", 100, 1, "%", true, (v, self) -> send("/act/audio/volume", self, "level", String.valueOf(v)));
            mute = toggle(wired, "Mute the card", (on, self) -> send("/act/audio/mute", self, "muted", on ? "1" : "0"));
        }
        tone(wired, "card", m);
        for (AudioModel.Sink s : m.sinks) {
            SinkRows r = new SinkRows();
            LinearLayout c = section("Speaker: " + s.label);
            r.on = toggle(c, "In the AirPlay mix", (on, self) -> send("/act/audio/sink", self, "label", s.label, "enabled", on ? "1" : "0"));
            r.delay = slider(c, "Delay", m.maxDelayMs, 10, " ms", false, (v, self) -> send("/act/audio/sink", self, "label", s.label, "delay_ms", String.valueOf(v)));
            if (s.control != null) {
                r.volume = slider(c, "Speaker volume", 100, 1, "%", false, (v, self) -> send("/act/bluetooth/volume", self, "control", s.control, "level", String.valueOf(v)));
            }
            tone(c, s.label, m);
            sinks.add(r);
        }
    }

    /** The profile and effects apply to every output, so they sit apart from the per-output tone. */
    private void buildSound(ToneModel t) {
        LinearLayout c = section("Sound");
        profile = choice(c, "Sound profile", "", t.profiles, (id, self) -> send("/act/audio/profile", self, "profile", id));
        for (ToneModel.Effect e : t.effects) {
            effects.add(choice(c, e.label, e.hint, e.options, (id, self) -> send("/act/audio/fx", self, "effect", e.key, "choice", id)));
        }
        toneNote = Ui.text(ctx, "Reverb and Enhance take the place of the sound profile and tone. Pick a profile or move a tone to switch them off; Spatial works with all of them.", 12, Ui.pal(ctx).muted);
        c.addView(toneNote, Ui.stack(ctx, 8));
    }

    private ChoiceRow choice(LinearLayout into, String name, String hint, List<ToneModel.Choice> options, ChoiceRow.Send send) {
        ChoiceRow row = new ChoiceRow(ctx, name, hint, options, tint, send);
        into.addView(row.view, Ui.stack(ctx, 8));
        return row;
    }

    private void tone(LinearLayout into, String output, AudioModel m) {
        if (m.tone.installed && m.tone.trim(output) != null) {
            tones.add(new ToneControls(ctx, into, tint, output, m.tone.maxTrim,
                    (band, v, self) -> send("/act/audio/trim", self, "output", output, band, String.valueOf(v))));
        }
    }

    private void bind(AudioModel m) {
        for (int i = 0; i < outputs.size(); i++) outputs.get(i).set(m.outputs.get(i).enabled);
        note.setText(m.stageNote);
        note.setVisibility(m.stageNote.isEmpty() ? View.GONE : View.VISIBLE);
        level.set(m.stageLevel);
        delay.set(m.stageDelayMs);
        if (card != null) {
            card.set(m.cardLevel);
            mute.set(m.cardMuted);
        }
        for (int i = 0; i < sinks.size(); i++) {
            AudioModel.Sink s = m.sinks.get(i);
            SinkRows r = sinks.get(i);
            r.on.set(s.enabled);
            r.delay.set(s.delayMs);
            if (r.volume != null && s.volume >= 0) r.volume.set(s.volume);
        }
        if (profile != null) {
            profile.set(m.tone.profile);
            for (int i = 0; i < effects.size(); i++) effects.get(i).set(m.tone.effects.get(i).current);
            toneNote.setVisibility(m.tone.replacesProfile() ? View.VISIBLE : View.GONE);
        }
        for (ToneControls t : tones) t.bind(m.tone);
    }
}
