package us.ninosh.pidashremote;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.view.View;

import org.json.JSONArray;
import org.json.JSONObject;

/**
 * The wired output's level meter, pinned above the tab bar on every tab like the web page's LED bars. It asks the Pi
 * a few times a second while the window shows, one request at a time, and a failed ask only lets the bars sink:
 * a flickering meter must not raise the connection banner. AirPlay never passes the Pi's delay stage, so it is not metered.
 */
final class MeterStrip extends View {
    /** Between answers only: the next ask follows the last answer at once, so the rate is the network's, not a timer's. */
    private static final long POLL_MS = 30;
    private static final int SEGMENTS = 36;

    private final Remote remote;
    private final Palette p;
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Ballistics[] channel = {new Ballistics(), new Ballistics()};
    private final Handler handler = new Handler(Looper.getMainLooper());
    private long seq;
    private long last;
    private boolean polling;
    private boolean inFlight;

    MeterStrip(Context c, Remote remote) {
        super(c);
        this.remote = remote;
        p = Ui.pal(c);
        setMinimumHeight(Ui.dp(c, 34));
    }

    /** Levels (rms, peak) per channel from a /native/meter value, in sample units; missing data reads as silence. */
    static int[] levels(JSONObject v) {
        int[] out = new int[4];
        JSONArray rms = v == null ? null : v.optJSONArray("rms");
        JSONArray peak = v == null ? null : v.optJSONArray("peak");
        for (int i = 0; i < 2; i++) {
            out[i] = rms == null ? 0 : rms.optInt(i, 0);
            out[2 + i] = peak == null ? 0 : peak.optInt(i, 0);
        }
        return out;
    }

    @Override
    protected void onMeasure(int w, int h) {
        setMeasuredDimension(getDefaultSize(0, w), getMinimumHeight());
    }

    @Override
    protected void onAttachedToWindow() {
        super.onAttachedToWindow();
        start();
    }

    @Override
    protected void onDetachedFromWindow() {
        stop();
        super.onDetachedFromWindow();
    }

    /** The window is hidden while the app is in the background: no asking then. */
    @Override
    protected void onWindowVisibilityChanged(int visibility) {
        super.onWindowVisibilityChanged(visibility);
        if (visibility == VISIBLE) start();
        else stop();
    }

    private void start() {
        if (polling) return;
        polling = true;
        last = SystemClock.uptimeMillis();
        handler.post(this::ask);
    }

    private void stop() {
        polling = false;
        inFlight = false;
        handler.removeCallbacksAndMessages(null);
    }

    private void ask() {
        if (!polling || inFlight) return;
        inFlight = true;
        remote.read("/native/meter?since=" + seq, reply -> {
            inFlight = false;
            if (!polling) return;
            int[] l = {0, 0, 0, 0};
            if (reply.ok()) {
                JSONObject v = (JSONObject) reply.value;
                l = levels(v);
                seq = v.optLong("seq", seq);
            }
            // dt 0: an answer only raises; the fall belongs to the frames, so it is smooth between answers.
            for (int i = 0; i < 2; i++) channel[i].step(Ballistics.db(l[i]), Ballistics.db(l[2 + i]), 0);
            invalidate();
            handler.postDelayed(this::ask, POLL_MS);
        });
    }

    @Override
    protected void onDraw(Canvas canvas) {
        long now = SystemClock.uptimeMillis();
        int dt = (int) Math.min(100, now - last);
        last = now;
        boolean moving = false;
        for (Ballistics b : channel) {
            b.step(Ballistics.FLOOR_DB, Ballistics.FLOOR_DB, dt);
            moving |= b.peak > Ballistics.FLOOR_DB;
        }
        if (moving && polling) postInvalidateOnAnimation();
        float pad = Ui.dp(getContext(), 12), gap = Ui.dp(getContext(), 2);
        float row = (getHeight() - pad - gap) / 2, label = Ui.dp(getContext(), 14);
        float w = getWidth() - 2 * pad - label;
        float seg = w / SEGMENTS;
        for (int ch = 0; ch < 2; ch++) {
            float top = pad / 2 + ch * (row + gap);
            paint.setColor(p.muted);
            paint.setTextSize(row);
            canvas.drawText(ch == 0 ? "L" : "R", pad, top + row - 1, paint);
            int lit = Math.round(Ballistics.fraction(channel[ch].level) * SEGMENTS);
            int pk = Math.min(SEGMENTS - 1, Math.round(Ballistics.fraction(channel[ch].peak) * SEGMENTS) - 1);
            for (int i = 0; i < SEGMENTS; i++) {
                int color = zone(i);
                paint.setColor(i < lit || i == pk ? color : Palette.mix(p.surface, color, 0.22f));
                float x = pad + label + i * seg;
                canvas.drawRect(x, top, x + seg - gap, top + row, paint);
            }
        }
    }

    /** The zone colours are the tints: sea green, orange yellow, peach red. */
    private int zone(int segment) {
        float db = Ballistics.FLOOR_DB - Ballistics.FLOOR_DB * (segment + 1) / SEGMENTS;
        return p.tint(db > Ballistics.RED_DB ? Palette.SPEAKERS : db > Ballistics.AMBER_DB ? Palette.QUEUE : Palette.PLAYER);
    }
}
