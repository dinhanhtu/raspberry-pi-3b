package us.ninosh.pidashremote;

import android.content.Context;
import android.widget.LinearLayout;

/** One output's bass, mid and treble, added to the sound profile: the same three bands and ranges as the web page. */
final class ToneControls {
    interface Send {
        void send(String band, int value, Held self);
    }

    private static final String[][] BANDS = {
        {"bass", "Sub bass", "31\u201363 Hz"},
        {"mid", "Mid", "250 Hz\u20134 kHz"},
        {"treble", "Super treble", "16 kHz"},
    };

    private final String output;
    private final Stepper[] steppers = new Stepper[BANDS.length];

    ToneControls(Context c, LinearLayout into, int tab, String output, int max, Send send) {
        this.output = output;
        for (int i = 0; i < BANDS.length; i++) {
            String band = BANDS[i][0];
            steppers[i] = new Stepper(c, BANDS[i][1], BANDS[i][2], tab, max, (v, self) -> send.send(band, v, self));
            into.addView(steppers[i].view, Ui.stack(c, 6));
        }
    }

    void bind(ToneModel m) {
        int[] t = m.trim(output);
        if (t == null) return;
        for (int i = 0; i < steppers.length; i++) steppers[i].set(t[i]);
    }
}
