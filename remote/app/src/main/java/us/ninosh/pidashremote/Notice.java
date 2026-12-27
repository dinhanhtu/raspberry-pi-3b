package us.ninosh.pidashremote;

import android.content.Context;
import android.view.Gravity;
import android.widget.LinearLayout;
import android.widget.TextView;

/** A full screen with one message and, optionally, one button: looking for the Pi, or not finding it. */
final class Notice {
    private Notice() {}

    static LinearLayout view(Context c, String message, String button, Runnable action) {
        Palette p = Ui.pal(c);
        LinearLayout l = Ui.column(c);
        l.setGravity(Gravity.CENTER);
        l.setPadding(Ui.dp(c, 32), 0, Ui.dp(c, 32), 0);
        TextView t = Ui.text(c, message, 17, p.text);
        t.setGravity(Gravity.CENTER);
        l.addView(t);
        if (button != null) {
            TextView b = Ui.chip(c, button, true, Palette.PLAYER);
            b.setOnClickListener(v -> action.run());
            l.addView(b, Ui.after(c, 0));
            ((LinearLayout.LayoutParams) b.getLayoutParams()).topMargin = Ui.dp(c, 20);
        }
        return l;
    }
}
