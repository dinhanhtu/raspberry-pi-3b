package us.ninosh.pidashremote;

import android.content.Context;
import android.os.SystemClock;
import android.widget.Switch;

/** A switch that shows the Pi's value, and keeps what the person set for {@link Hold#MS} against a late poll. */
final class SwitchRow implements Held {
    interface Send {
        void send(boolean on, Held self);
    }

    final Switch view;
    private final Hold hold = new Hold();
    private boolean binding;

    SwitchRow(Context c, String label, int tab, Send send) {
        view = Ui.toggle(c, label, tab);
        view.setOnCheckedChangeListener((b, on) -> {
            if (binding) return;
            hold.start(SystemClock.uptimeMillis());
            send.send(on, this);
        });
    }

    void set(boolean on) {
        if (hold.active(SystemClock.uptimeMillis())) return;
        binding = true;
        view.setChecked(on);
        binding = false;
    }

    @Override
    public void unhold() {
        hold.clear();
    }
}
