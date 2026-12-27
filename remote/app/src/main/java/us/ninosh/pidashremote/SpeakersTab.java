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
        card = null;
        mute = null;
        if (!m.outputs.isEmpty()) {
            LinearLayout c = section("Outputs");
            for (AudioModel.Output o : m.outputs) {
                outputs.add(toggle(c, o.name, (on, self) -> send("/act/audio/output", self, "name", o.name, "on", on ? "1" : "0")));
            }
        }
        LinearLayout wired = section("Wired output");
        note = Ui.text(ctx, "", 12, Ui.pal(ctx).muted);
        wired.addView(note);
        level = slider(wired, "Level", 100, 1, "%", true, (v, self) -> send("/act/audio/level", self, "level", String.valueOf(v)));
        delay = slider(wired, "Delay", m.maxDelayMs, 10, " ms", false, (v, self) -> send("/act/audio/delay", self, "delay_ms", String.valueOf(v)));
        if (m.cardControl != null) {
            card = slider(wired, "Card volume (" + m.cardControl + ")", 100, 1, "%", true, (v, self) -> send("/act/audio/volume", self, "level", String.valueOf(v)));
            mute = toggle(wired, "Mute the card", (on, self) -> send("/act/audio/mute", self, "muted", on ? "1" : "0"));
        }
        for (AudioModel.Sink s : m.sinks) {
            SinkRows r = new SinkRows();
            LinearLayout c = section("Speaker: " + s.label);
            r.on = toggle(c, "In the AirPlay mix", (on, self) -> send("/act/audio/sink", self, "label", s.label, "enabled", on ? "1" : "0"));
            r.delay = slider(c, "Delay", m.maxDelayMs, 10, " ms", false, (v, self) -> send("/act/audio/sink", self, "label", s.label, "delay_ms", String.valueOf(v)));
            if (s.control != null) {
                r.volume = slider(c, "Speaker volume", 100, 1, "%", false, (v, self) -> send("/act/bluetooth/volume", self, "control", s.control, "level", String.valueOf(v)));
            }
            sinks.add(r);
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
    }
}
