package us.ninosh.pidashremote;

import android.os.Handler;
import android.os.Looper;

/** Collapses a burst of slider moves (or keystrokes) into one send after the last one. */
final class Debounce {
    private final Handler handler = new Handler(Looper.getMainLooper());
    private final long delayMs;
    private Runnable pending;

    Debounce(long delayMs) {
        this.delayMs = delayMs;
    }

    void post(Runnable r) {
        cancel();
        pending = r;
        handler.postDelayed(r, delayMs);
    }

    void cancel() {
        if (pending != null) handler.removeCallbacks(pending);
        pending = null;
    }
}
