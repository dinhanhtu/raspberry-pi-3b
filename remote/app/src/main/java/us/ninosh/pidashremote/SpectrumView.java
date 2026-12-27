package us.ninosh.pidashremote;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.view.View;

import org.json.JSONObject;

/**
 * The wired output's spectrum on the whole screen. Like {@link MeterView} it asks the Pi one request at a time while
 * it can be seen, and a failed ask only lets the bars sink. Only audio that passes the Pi's delay stage shows.
 */
final class SpectrumView extends View {
    private static final long POLL_MS = 30;
    private static final int SEGMENTS = 22;
    private static final float[] LABELS = {100f, 1000f, 10000f};

    private final Remote remote;
    private final Palette p;
    private final float dp;
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Handler handler = new Handler(Looper.getMainLooper());
    private final Spectrum spectrum = new Spectrum();
    private long last;
    private boolean polling;
    private boolean inFlight;

    SpectrumView(Context c, Remote remote) {
        super(c);
        this.remote = remote;
        p = Ui.pal(c);
        dp = Ui.dp(c, 1);
    }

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
        remote.read("/native/spectrum", reply -> {
            inFlight = false;
            if (!polling) return;
            spectrum.answer(reply.ok() ? Spectrum.amplitudes((JSONObject) reply.value) : new int[0]);
            invalidate();
            handler.postDelayed(this::ask, POLL_MS);
        });
    }

    @Override
    protected void onDraw(Canvas cv) {
        long now = SystemClock.uptimeMillis();
        int dt = (int) Math.min(100, now - last);
        last = now;
        boolean moving = spectrum.fall(dt);
        draw(cv, getWidth(), getHeight());
        if (moving && polling) postInvalidateOnAnimation();
    }

    private void draw(Canvas cv, int w, int h) {
        int n = spectrum.band.length;
        float side = 16 * dp, label = 30 * dp, top = 24 * dp;
        float step = (w - 2 * side) / n, gap = Math.min(4 * dp, step * 0.25f);
        float height = h - top - label, seg = height / SEGMENTS;
        paint.setStyle(Paint.Style.FILL);
        for (int i = 0; i < n; i++) {
            Ballistics b = spectrum.band[i];
            int lit = Math.round(Ballistics.fraction(b.level) * SEGMENTS);
            int pk = Math.min(SEGMENTS - 1, Math.round(Ballistics.fraction(b.peak) * SEGMENTS) - 1);
            float x = side + i * step;
            for (int s = 0; s < SEGMENTS; s++) {
                int color = zone(s);
                boolean on = s < lit || s == pk;
                paint.setColor(on ? color : Palette.mix(p.surface, color, 0.2f));
                float bottom = top + height - s * seg;
                cv.drawRect(x, bottom - seg + Math.min(gap, seg * 0.3f), x + step - gap, bottom, paint);
            }
        }
        paint.setTextSize(12 * dp);
        paint.setTextAlign(Paint.Align.CENTER);
        paint.setColor(p.muted);
        for (float hz : LABELS) {
            for (int i = 0; i < n; i++) {
                if (Math.abs(Math.log(Spectrum.centre(i, n) / hz)) > Math.log(Spectrum.HIGH_HZ / Spectrum.LOW_HZ) / n / 2) continue;
                cv.drawText(hz >= 1000 ? (int) (hz / 1000) + "k" : String.valueOf((int) hz), side + (i + 0.5f) * step - gap / 2, h - 8 * dp, paint);
            }
        }
    }

    /** Segments take the meter's zones, so the loud top of a band reads amber then red. */
    private int zone(int segment) {
        float db = Ballistics.FLOOR_DB - Ballistics.FLOOR_DB * (segment + 1) / SEGMENTS;
        return p.tint(db > Ballistics.RED_DB ? Palette.SPEAKERS : db > Ballistics.AMBER_DB ? Palette.QUEUE : Palette.PLAYER);
    }
}
