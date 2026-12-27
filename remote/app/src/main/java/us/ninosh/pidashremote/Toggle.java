package us.ninosh.pidashremote;

import android.content.Context;
import android.os.SystemClock;
import android.widget.TextView;

/** A button that looks on or off (shuffle, repeat) and keeps what the person chose for {@link Hold#MS} against a late poll. */
final class Toggle implements Held {
    interface Send {
        void send(boolean on, Held self);
    }

    final TextView view;
    private final int tab;
    private final Hold hold = new Hold();
    private boolean on;

    Toggle(Context c, String label, int tab, Send send) {
        this.tab = tab;
        view = Ui.chip(c, label, false, tab);
        view.setOnClickListener(v -> {
            on = !on;
            Ui.mark(view, on, tab);
            hold.start(SystemClock.uptimeMillis());
            send.send(on, this);
        });
    }

    void set(boolean value) {
        if (hold.active(SystemClock.uptimeMillis())) return;
        on = value;
        Ui.mark(view, on, tab);
    }

    @Override
    public void unhold() {
        hold.clear();
    }
}
