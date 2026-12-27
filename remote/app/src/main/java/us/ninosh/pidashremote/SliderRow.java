package us.ninosh.pidashremote;

import android.content.Context;
import android.os.SystemClock;
import android.widget.LinearLayout;
import android.widget.SeekBar;
import android.widget.TextView;

import java.util.function.IntFunction;

/** A titled slider with its current value as a number. While the finger is down, and for {@link Hold#MS} after it
 * lifts, a value from a poll is ignored, so the slider never snaps back to what the Pi had before the write landed. */
final class SliderRow implements Held {
    interface Send {
        /** `self` goes back to {@link Tab#send} so a refused write releases this slider. */
        void send(int value, Held self);
    }

    final LinearLayout view;
    private final SeekBar bar;
    private final TextView value;
    private final int step;
    private final IntFunction<String> label;
    private final Debounce debounce = new Debounce(150);
    private final Hold hold = new Hold();
    private boolean dragging;
    private boolean binding;

    /** The slider runs 0..max in `step`s; `live` also sends while dragging, otherwise only when the finger lifts. */
    SliderRow(Context c, String name, int tab, int max, int step, IntFunction<String> label, boolean live, Send send) {
        this.step = step;
        this.label = label;
        Palette p = Ui.pal(c);
        view = Ui.column(c);
        LinearLayout head = Ui.row(c);
        head.addView(Ui.text(c, name, 14, p.muted), Ui.weight(0));
        value = Ui.text(c, "", 15, p.heading(tab));
        head.addView(value);
        view.addView(head);
        bar = Ui.slider(c, max / step, tab);
        view.addView(bar);
        bar.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener() {
            @Override
            public void onProgressChanged(SeekBar s, int progress, boolean fromUser) {
                value.setText(label.apply(progress * step));
                if (live && fromUser && !binding) debounce.post(() -> send.send(progress * step, SliderRow.this));
            }

            @Override
            public void onStartTrackingTouch(SeekBar s) {
                dragging = true;
            }

            @Override
            public void onStopTrackingTouch(SeekBar s) {
                dragging = false;
                debounce.cancel();
                hold.start(SystemClock.uptimeMillis());
                send.send(s.getProgress() * step, SliderRow.this); // the final value always goes out, whatever the debounce had pending
            }
        });
    }

    /** Shows a value from the Pi unless the person is on this slider or has just moved it. */
    void set(int v) {
        if (dragging || hold.active(SystemClock.uptimeMillis())) return;
        binding = true;
        bar.setProgress(v / step);
        value.setText(label.apply(bar.getProgress() * step));
        binding = false;
    }

    /** A new range, e.g. the track changed so the seek bar has another length. */
    void setMax(int max) {
        if (bar.getMax() != max / step) bar.setMax(max / step);
    }

    @Override
    public void unhold() {
        hold.clear();
    }
}
