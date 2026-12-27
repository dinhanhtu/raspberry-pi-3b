package us.ninosh.pidashremote;

import android.content.Context;
import android.os.SystemClock;
import android.widget.LinearLayout;
import android.widget.TextView;

import java.util.ArrayList;
import java.util.List;

/** A titled row of chips, one of them lit: the sound profile, or one effect's settings. The chip pressed lights at
 * once and holds against a late poll for {@link Hold#MS}, like the sliders. */
final class ChoiceRow implements Held {
    interface Send {
        void send(String id, Held self);
    }

    final LinearLayout view;
    private final List<String> ids = new ArrayList<>();
    private final List<TextView> chips = new ArrayList<>();
    private final int tab;
    private final Hold hold = new Hold();

    ChoiceRow(Context c, String name, String hint, List<ToneModel.Choice> options, int tab, Send send) {
        this.tab = tab;
        Palette p = Ui.pal(c);
        view = Ui.column(c);
        view.addView(Ui.text(c, name, 14, p.muted));
        if (!hint.isEmpty()) view.addView(Ui.text(c, hint, 11, p.muted));
        for (ToneModel.Choice o : options) {
            TextView t = Ui.chip(c, o.label, false, tab);
            t.setPadding(Ui.dp(c, 12), 0, Ui.dp(c, 12), 0);
            t.setOnClickListener(v -> {
                mark(o.id);
                hold.start(SystemClock.uptimeMillis());
                send.send(o.id, this);
            });
            ids.add(o.id);
            chips.add(t);
        }
        view.addView(ChipRow.of(c, chips.toArray(new TextView[0])), Ui.stack(c, 4));
    }

    /** Shows the Pi's choice unless the person has just made one. An id no chip has lights none. */
    void set(String current) {
        if (!hold.active(SystemClock.uptimeMillis())) mark(current);
    }

    private void mark(String id) {
        for (int i = 0; i < chips.size(); i++) Ui.mark(chips.get(i), ids.get(i).equals(id), tab);
    }

    @Override
    public void unhold() {
        hold.clear();
    }
}
