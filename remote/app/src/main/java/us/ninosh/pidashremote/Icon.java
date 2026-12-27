package us.ninosh.pidashremote;

import android.graphics.Canvas;
import android.graphics.ColorFilter;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.PixelFormat;
import android.graphics.RectF;
import android.graphics.drawable.Drawable;

/** The few glyphs the app needs, drawn on a 24-unit grid so they stay sharp at any size and take any colour; there is no icon font or image to ship. */
final class Icon extends Drawable {
    enum Kind { PLAY, PAUSE, PREV, NEXT, STOP, QUEUE, LIBRARY, SPEAKERS, SYSTEM, NOTE }

    private Kind kind;
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Path path = new Path();
    private final RectF box = new RectF();

    Icon(Kind kind, int color) {
        this.kind = kind;
        paint.setColor(color);
        paint.setStrokeCap(Paint.Cap.ROUND);
        paint.setStrokeJoin(Paint.Join.ROUND);
    }

    void setKind(Kind kind) {
        this.kind = kind;
        invalidateSelf();
    }

    void setColor(int color) {
        paint.setColor(color);
        invalidateSelf();
    }

    @Override
    public void draw(Canvas c) {
        c.save();
        c.translate(getBounds().left, getBounds().top);
        c.scale(getBounds().width() / 24f, getBounds().height() / 24f);
        switch (kind) {
            case PLAY: poly(c, 8, 5, 8, 19, 19, 12); break;
            case PAUSE: bar(c, 7, 5, 10.5f, 19); bar(c, 13.5f, 5, 17, 19); break;
            case PREV: bar(c, 6, 5, 8.5f, 19); poly(c, 18, 5, 18, 19, 9, 12); break;
            case NEXT: bar(c, 15.5f, 5, 18, 19); poly(c, 6, 5, 6, 19, 15, 12); break;
            case STOP: bar(c, 6.5f, 6.5f, 17.5f, 17.5f); break;
            case QUEUE: queue(c); break;
            case LIBRARY: poly(c, 3, 6, 9.5f, 6, 12, 9, 21, 9, 21, 19, 3, 19); break;
            case SPEAKERS: speakers(c); break;
            case SYSTEM: system(c); break;
            default: note(c);
        }
        c.restore();
    }

    private void poly(Canvas c, float... xy) {
        path.rewind();
        path.moveTo(xy[0], xy[1]);
        for (int i = 2; i < xy.length; i += 2) path.lineTo(xy[i], xy[i + 1]);
        path.close();
        paint.setStyle(Paint.Style.FILL);
        c.drawPath(path, paint);
    }

    private void bar(Canvas c, float l, float t, float r, float b) {
        paint.setStyle(Paint.Style.FILL);
        box.set(l, t, r, b);
        c.drawRoundRect(box, 1.2f, 1.2f, paint);
    }

    private void queue(Canvas c) {
        paint.setStyle(Paint.Style.FILL);
        for (float y : new float[] {7, 12, 17}) {
            c.drawCircle(5, y, 1.6f, paint);
            bar(c, 9, y - 1, 21, y + 1);
        }
    }

    private void speakers(Canvas c) {
        poly(c, 4, 9, 8, 9, 13, 5, 13, 19, 8, 15, 4, 15);
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(2);
        box.set(8, 7, 19, 17);
        c.drawArc(box, -50, 100, false, paint);
        box.set(3, 2.5f, 21.5f, 21.5f);
        c.drawArc(box, -40, 80, false, paint);
    }

    /** A chip: the die, its core, and a pin on each side. */
    private void system(Canvas c) {
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(2);
        box.set(6, 6, 18, 18);
        c.drawRoundRect(box, 2, 2, paint);
        for (float t : new float[] {10, 14}) {
            c.drawLine(t, 3, t, 6, paint);
            c.drawLine(t, 18, t, 21, paint);
            c.drawLine(3, t, 6, t, paint);
            c.drawLine(18, t, 21, t, paint);
        }
        bar(c, 10, 10, 14, 14);
    }

    private void note(Canvas c) {
        paint.setStyle(Paint.Style.FILL);
        c.drawCircle(8.5f, 17, 3.2f, paint);
        bar(c, 10.5f, 5, 12.5f, 17);
        poly(c, 12.5f, 5, 19, 8, 19, 11, 12.5f, 8);
    }

    @Override
    public void setAlpha(int alpha) {
        paint.setAlpha(alpha);
    }

    @Override
    public void setColorFilter(ColorFilter filter) {
        paint.setColorFilter(filter);
    }

    @Override
    @SuppressWarnings("deprecation")
    public int getOpacity() {
        return PixelFormat.TRANSLUCENT;
    }
}
