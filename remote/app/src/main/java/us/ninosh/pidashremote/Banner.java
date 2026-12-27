package us.ninosh.pidashremote;

import android.content.Context;
import android.os.Handler;
import android.os.Looper;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

/** A strip under the top edge for errors. Offline and server trouble stay until something succeeds; a refused command fades. */
final class Banner extends LinearLayout {
    private final TextView message;
    private final TextView button;
    private final Handler handler = new Handler(Looper.getMainLooper());
    private final Runnable hide = () -> setVisibility(GONE);
    private boolean sticky;

    Banner(Context c, Runnable retry) {
        super(c);
        Palette p = Ui.pal(c);
        setOrientation(HORIZONTAL);
        setBackgroundColor(Palette.mix(p.surface, p.bad, 0.25f));
        setVisibility(GONE);
        int pad = Ui.dp(c, 12);
        setPadding(pad, Ui.dp(c, 6), pad, Ui.dp(c, 6));
        setGravity(Gravity.CENTER_VERTICAL);
        message = Ui.text(c, "", 13, p.text);
        addView(message, new LayoutParams(0, LayoutParams.WRAP_CONTENT, 1));
        button = Ui.chip(c, "Retry", false, Palette.SPEAKERS);
        button.setOnClickListener(v -> {
            clear(true);
            retry.run();
        });
        addView(button);
    }

    void show(Reply r) {
        handler.removeCallbacks(hide);
        message.setText(r.error);
        sticky = r.kind == Reply.Kind.OFFLINE || r.kind == Reply.Kind.SERVER;
        button.setVisibility(sticky ? View.VISIBLE : View.GONE); // a refusal has nothing to retry
        setVisibility(View.VISIBLE);
        if (!sticky) handler.postDelayed(hide, 8000);
    }

    /** A success clears connection trouble, but not a refusal the person may still be reading. */
    void clear(boolean force) {
        if (!force && !sticky) return;
        handler.removeCallbacks(hide);
        setVisibility(GONE);
    }
}
