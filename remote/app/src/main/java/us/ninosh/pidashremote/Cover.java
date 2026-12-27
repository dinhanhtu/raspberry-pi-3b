package us.ninosh.pidashremote;

import android.graphics.Bitmap;
import android.graphics.BitmapFactory;

/** Decodes the cover without holding a full-size picture in memory for a thumbnail-sized view. */
final class Cover {
    private Cover() {}

    /** Null when the bytes are not a bitmap: the Pi answers /art with a drawn SVG when a track has no cover. */
    static Bitmap decode(byte[] data, int maxPx) {
        BitmapFactory.Options bounds = new BitmapFactory.Options();
        bounds.inJustDecodeBounds = true;
        BitmapFactory.decodeByteArray(data, 0, data.length, bounds);
        if (bounds.outWidth <= 0) return null;
        BitmapFactory.Options opts = new BitmapFactory.Options();
        opts.inSampleSize = 1;
        while (Math.max(bounds.outWidth, bounds.outHeight) / (opts.inSampleSize * 2) >= maxPx) opts.inSampleSize *= 2;
        return BitmapFactory.decodeByteArray(data, 0, data.length, opts);
    }
}
