package us.ninosh.pidashremote;

import android.content.Context;
import android.os.Handler;
import android.os.Looper;
import android.view.View;
import android.widget.LinearLayout;

/** One screen of the bar. It refreshes itself on a timer while visible; the controls hold their own values against it. */
abstract class Tab {
    final Host host;
    final Context ctx;
    /** Index into the palette's tints: each tab has its colour, as each card of the web dashboard has. */
    final int tint;
    private final Handler handler = new Handler(Looper.getMainLooper());
    private final long periodMs;
    private boolean visible;
    private View scroll;
    private final Runnable tick = new Runnable() {
        @Override
        public void run() {
            if (!visible) return;
            refresh();
            handler.postDelayed(this, periodMs);
        }
    };

    Tab(Host host, int tint, long periodMs) {
        this.host = host;
        this.ctx = host.context();
        this.tint = tint;
        this.periodMs = periodMs;
    }

    /** The column of cards this tab fills; {@link #view} wraps it in a scroll view once. */
    abstract LinearLayout content();

    final View view() {
        if (scroll == null) scroll = Ui.scroll(ctx, content());
        return scroll;
    }

    /** Fetch and show the current state. */
    abstract void refresh();

    /** Called when the tab shows, before the first refresh; most tabs have nothing to do. */
    void shown() {}

    void show() {
        visible = true;
        shown();
        handler.removeCallbacks(tick);
        handler.post(tick);
    }

    void hide() {
        visible = false;
        handler.removeCallbacks(tick);
    }

    /** Refresh once a write has had time to land, then carry on with the timer. */
    final void refreshSoon() {
        if (visible) handler.postDelayed(this::refresh, 800);
    }

    /** One form post (`control` may be null). A failure shows in the banner and releases `control`, so the Pi's real value comes back. */
    final void send(String path, Held control, String... pairs) {
        host.remote().write(path, reply -> {
            if (!host.check(reply) && control != null) control.unhold();
            refreshSoon();
        }, pairs);
    }

    /** A write the Pi takes seconds over (a scan, joining a network, pairing): it has its own thread so the sliders keep
     * working meanwhile, and `done` (may be null) runs when the Pi answers. */
    final void sendSlow(String path, Runnable done, String... pairs) {
        host.remote().writeSlow(path, reply -> {
            host.check(reply);
            if (done != null) done.run();
            refreshSoon();
        }, pairs);
    }

    /** A GET that fills the tab; a failed or errored read leaves what is shown. */
    final void read(String path, java.util.function.Consumer<Object> apply) {
        host.remote().read(path, reply -> {
            if (host.check(reply)) apply.accept(reply.value);
        });
    }
}
