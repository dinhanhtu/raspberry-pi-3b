package us.ninosh.pidashremote;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.RectF;

/** Draws the levels: the strip, and the full screen in each {@link Look}. Colours are the dashboard's tints, as on the web page. */
final class MeterDraw {
    private static final int STRIP_SEGMENTS = 36;
    private static final int BAR_SEGMENTS = 24;
    private static final int TALL_SEGMENTS = 30;
    /** The needle sweeps 80 degrees about straight up; canvas angles run clockwise from the right. */
    private static final float ARC_START = 230f, ARC_SWEEP = 80f;
    private static final int[] TICKS = {-36, -24, -12, -6, 0};

    private final Palette p;
    private final float dp;
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final RectF box = new RectF();

    MeterDraw(Context c) {
        p = Ui.pal(c);
        dp = Ui.dp(c, 1);
    }

    /** Two thin rows above the tab bar; the peak is a lit segment. */
    void strip(Canvas cv, int w, int h, Ballistics[] ch) {
        float pad = 12 * dp, gap = 2 * dp, label = 14 * dp;
        float row = (h - pad - gap) / 2;
        for (int i = 0; i < 2; i++) {
            float top = pad / 2 + i * (row + gap);
            text(cv, i == 0 ? "L" : "R", pad, top + row - dp, row, p.muted, Paint.Align.LEFT, false);
            bar(cv, pad + label, top, w - 2 * pad - label, row, ch[i], false, STRIP_SEGMENTS, gap, false);
        }
    }

    void full(Canvas cv, int w, int h, Look look, Ballistics[] ch) {
        switch (look) {
            case NEEDLE: needles(cv, w, h, ch); break;
            case TALL: tall(cv, w, h, ch); break;
            default: bars(cv, w, h, ch);
        }
    }

    private void bars(Canvas cv, int w, int h, Ballistics[] ch) {
        float side = 20 * dp, name = 40 * dp, num = 72 * dp;
        float row = Math.min(h * 0.24f, 130 * dp), gap = Math.min(h * 0.08f, 40 * dp);
        float top = (h - 2 * row - gap) / 2;
        for (int i = 0; i < 2; i++) {
            float y = top + i * (row + gap);
            text(cv, i == 0 ? "L" : "R", side + name / 2, y + row * 0.64f, row * 0.46f, p.muted, Paint.Align.CENTER, true);
            bar(cv, side + name, y, w - 2 * side - name - num, row, ch[i], false, BAR_SEGMENTS, 3 * dp, true);
            text(cv, readout(ch[i]), w - side, y + row * 0.62f, row * 0.36f, p.text, Paint.Align.RIGHT, false);
        }
    }

    private void tall(Canvas cv, int w, int h, Ballistics[] ch) {
        float colW = Math.min(w * 0.3f, 150 * dp), gap = Math.min(w * 0.12f, 60 * dp);
        float head = 56 * dp, foot = 56 * dp, top = h * 0.08f;
        float height = h - top - head - foot - h * 0.06f;
        float left = (w - 2 * colW - gap) / 2;
        for (int i = 0; i < 2; i++) {
            float x = left + i * (colW + gap);
            text(cv, i == 0 ? "L" : "R", x + colW / 2, top + head * 0.8f, head * 0.8f, p.muted, Paint.Align.CENTER, true);
            bar(cv, x, top + head, colW, height, ch[i], true, TALL_SEGMENTS, 3 * dp, true);
            text(cv, readout(ch[i]), x + colW / 2, top + head + height + foot * 0.8f, foot * 0.7f, p.text, Paint.Align.CENTER, false);
        }
    }

    /** Two gauges: stacked on a tall screen, side by side on a wide one. */
    private void needles(Canvas cv, int w, int h, Ballistics[] ch) {
        boolean wide = w > h;
        float cw = wide ? w / 2f : w, chh = wide ? h : h / 2f;
        for (int i = 0; i < 2; i++) gauge(cv, wide ? i * cw : 0, wide ? 0 : i * chh, cw, chh, i == 0 ? "L" : "R", ch[i]);
    }

    private void gauge(Canvas cv, float x, float y, float cw, float chh, String name, Ballistics b) {
        float r = Math.min(cw * 0.6f, chh * 0.42f);
        float cx = x + cw / 2, cy = y + chh * 0.24f + r;
        float band = r * 0.1f;
        box.set(cx - r, cy - r, cx + r, cy + r);
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(band);
        float[] cuts = {0, Ballistics.fraction(Ballistics.AMBER_DB), Ballistics.fraction(Ballistics.RED_DB), 1};
        int[] zones = {Palette.PLAYER, Palette.QUEUE, Palette.SPEAKERS};
        for (int z = 0; z < 3; z++) {
            paint.setColor(p.tint(zones[z]));
            cv.drawArc(box, ARC_START + ARC_SWEEP * cuts[z], ARC_SWEEP * (cuts[z + 1] - cuts[z]), false, paint);
        }
        paint.setStyle(Paint.Style.FILL);
        for (int t : TICKS) {
            double a = Math.toRadians(angle(Ballistics.fraction(t)));
            text(cv, String.valueOf(t), cx + (float) Math.cos(a) * r * 1.16f, cy + (float) Math.sin(a) * r * 1.16f + r * 0.05f,
                    r * 0.13f, p.muted, Paint.Align.CENTER, false);
        }
        double pk = Math.toRadians(angle(Ballistics.fraction(b.peak)));
        paint.setColor(p.text);
        cv.drawCircle(cx + (float) Math.cos(pk) * r, cy + (float) Math.sin(pk) * r, band * 0.45f, paint);
        double a = Math.toRadians(angle(Ballistics.fraction(b.level)));
        paint.setStrokeWidth(Math.max(2 * dp, r * 0.025f));
        paint.setStrokeCap(Paint.Cap.ROUND);
        cv.drawLine(cx, cy, cx + (float) Math.cos(a) * r * 0.92f, cy + (float) Math.sin(a) * r * 0.92f, paint);
        paint.setStrokeCap(Paint.Cap.BUTT);
        cv.drawCircle(cx, cy, r * 0.06f, paint);
        text(cv, readout(b), cx, cy + r * 0.42f, r * 0.26f, p.text, Paint.Align.CENTER, false);
        text(cv, name, x + cw * 0.12f, cy + r * 0.2f, r * 0.2f, p.muted, Paint.Align.CENTER, true);
    }

    private static float angle(float fraction) {
        return ARC_START + ARC_SWEEP * fraction;
    }

    /** Segments from the floor up, or from the left; lit up to the level, dim beyond. `tick` marks the peak with a line, else with a lit segment. */
    private void bar(Canvas cv, float x, float y, float w, float h, Ballistics b, boolean vertical, int n, float gap, boolean tick) {
        float level = Ballistics.fraction(b.level), peak = Ballistics.fraction(b.peak);
        int lit = Math.round(level * n);
        int pk = Math.min(n - 1, Math.round(peak * n) - 1);
        float step = (vertical ? h : w) / n;
        gap = Math.min(gap, step * 0.3f);
        paint.setStyle(Paint.Style.FILL);
        for (int i = 0; i < n; i++) {
            int color = zone(i, n);
            boolean on = i < lit || (!tick && i == pk);
            paint.setColor(on ? color : Palette.mix(p.surface, color, 0.22f));
            if (vertical) {
                float bottom = y + h - i * step;
                cv.drawRect(x, bottom - step + gap, x + w, bottom, paint);
            } else {
                cv.drawRect(x + i * step, y, x + (i + 1) * step - gap, y + h, paint);
            }
        }
        if (!tick || peak <= 0) return;
        paint.setColor(p.text);
        float t = 3 * dp;
        if (vertical) {
            float at = y + h - peak * h;
            cv.drawRect(x - 4 * dp, at - t / 2, x + w + 4 * dp, at + t / 2, paint);
        } else {
            float at = x + peak * w;
            cv.drawRect(at - t / 2, y - 4 * dp, at + t / 2, y + h + 4 * dp, paint);
        }
    }

    /** The zone a segment tops out in: green, then amber, then red. */
    private int zone(int segment, int n) {
        float db = Ballistics.FLOOR_DB - Ballistics.FLOOR_DB * (segment + 1) / n;
        return p.tint(db > Ballistics.RED_DB ? Palette.SPEAKERS : db > Ballistics.AMBER_DB ? Palette.QUEUE : Palette.PLAYER);
    }

    /** The level in whole dB below full scale; silence has no number. */
    static String readout(Ballistics b) {
        return b.level <= Ballistics.FLOOR_DB + 0.5f ? "\u2013" : String.valueOf(Math.round(b.level));
    }

    private void text(Canvas cv, String s, float x, float baseline, float size, int color, Paint.Align align, boolean bold) {
        paint.setStyle(Paint.Style.FILL);
        paint.setColor(color);
        paint.setTextSize(size);
        paint.setTextAlign(align);
        paint.setFakeBoldText(bold);
        cv.drawText(s, x, baseline, paint);
        paint.setFakeBoldText(false);
    }
}
