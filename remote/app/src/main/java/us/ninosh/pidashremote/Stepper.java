package us.ninosh.pidashremote;

import android.content.Context;
import android.os.SystemClock;
import android.view.Gravity;
import android.widget.LinearLayout;
import android.widget.TextView;

/** A whole-dB control with a minus and a plus, as the web page has: each press moves the number the person sees, so
 * two quick presses add up, and a poll that lands before the Pi has applied them is ignored for {@link Hold#MS}. */
final class Stepper implements Held {
    interface Send {
        void send(int value, Held self);
    }

    final LinearLayout view;
    private final TextView value;
    private final int max;
    private final Send send;
    private final Hold hold = new Hold();
    private int shown;

    Stepper(Context c, String name, String range, int tab, int max, Send send) {
        this.max = max;
        this.send = send;
        Palette p = Ui.pal(c);
        view = Ui.row(c);
        LinearLayout names = Ui.column(c);
        names.addView(Ui.text(c, name, 14, p.text));
        names.addView(Ui.text(c, range, 11, p.muted));
        view.addView(names, Ui.weight(0));
        TextView minus = button(c, "\u2212", tab, -1);
        value = Ui.text(c, "", 15, p.heading(tab));
        value.setGravity(Gravity.CENTER);
        value.setMinWidth(Ui.dp(c, 64));
        view.addView(minus);
        view.addView(value);
        view.addView(button(c, "+", tab, 1));
        show();
    }

    private TextView button(Context c, String sign, int tab, int by) {
        TextView t = Ui.chip(c, sign, false, tab);
        t.setMinWidth(Ui.dp(c, 48));
        t.setOnClickListener(v -> step(by));
        return t;
    }

    void step(int by) {
        int to = Math.max(-max, Math.min(max, shown + by));
        if (to == shown) return;
        shown = to;
        show();
        hold.start(SystemClock.uptimeMillis());
        send.send(to, this);
    }

    /** Shows the Pi's value unless the person has just moved this one. */
    void set(int v) {
        if (hold.active(SystemClock.uptimeMillis())) return;
        shown = v;
        show();
    }

    int shown() {
        return shown;
    }

    private void show() {
        value.setText(db(shown));
    }

    /** "+3 dB", "\u22122 dB", "0 dB": the sign is what says boost or cut. */
    static String db(int v) {
        return (v > 0 ? "+" + v : v < 0 ? "\u2212" + -v : "0") + " dB";
    }

    @Override
    public void unhold() {
        hold.clear();
    }
}
