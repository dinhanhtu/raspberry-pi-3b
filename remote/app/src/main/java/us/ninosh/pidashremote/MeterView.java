package us.ninosh.pidashremote;

import android.app.Activity;
import android.content.Context;
import android.graphics.Canvas;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.view.View;

import org.json.JSONArray;
import org.json.JSONObject;

/**
 * The wired output's level meter. Small, it is the strip above the tab bar on every tab, and a tap opens
 * {@link MeterScreen}; full, it fills the screen in the chosen {@link Look}. It asks the Pi while it is on screen,
 * one request at a time, and a failed ask only lets the bars sink: a flickering meter must not raise the connection
 * banner. AirPlay never passes the Pi's delay stage, so it is not metered.
 */
final class MeterView extends View {
    /** Between answers only: the next ask follows the last answer at once, so the rate is the network's, not a timer's. */
    private static final long POLL_MS = 30;

    private final Remote remote;
    private final MeterDraw draw;
    private final boolean full;
    private final Ballistics[] channel = {new Ballistics(), new Ballistics()};
    private final Handler handler = new Handler(Looper.getMainLooper());
    private Look look = Look.BARS;
    private long seq;
    private long last;
    private boolean polling;
    private boolean inFlight;

    MeterView(Context c, Remote remote, boolean full) {
        super(c);
        this.remote = remote;
        this.full = full;
        draw = new MeterDraw(c);
        if (!full) {
            setMinimumHeight(Ui.dp(c, 34));
            openOnTap();
        }
    }

    void setLook(Look look) {
        this.look = look;
        invalidate();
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
        if (full) super.onMeasure(w, h);
        else setMeasuredDimension(getDefaultSize(0, w), getMinimumHeight());
    }

    /** Asking runs while the meter can be seen: not in the background, and not while the full screen covers the strip. */
    @Override
    public void onVisibilityAggregated(boolean visible) {
        super.onVisibilityAggregated(visible);
        if (visible) start();
        else stop();
    }

    @Override
    protected void onDetachedFromWindow() {
        stop();
        super.onDetachedFromWindow();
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
        if (full) draw.full(canvas, getWidth(), getHeight(), look, channel);
        else draw.strip(canvas, getWidth(), getHeight(), channel);
        if (moving && polling) postInvalidateOnAnimation();
    }

    /** The strip opens the full screen and steps aside while it is open, so only one of the two asks the Pi. */
    private void openOnTap() {
        setContentDescription("Open the full-screen meter");
        setOnClickListener(v -> {
            if (!(getContext() instanceof Activity)) return;
            setVisibility(INVISIBLE);
            MeterScreen.open((Activity) getContext(), remote, () -> setVisibility(VISIBLE));
        });
    }
}
