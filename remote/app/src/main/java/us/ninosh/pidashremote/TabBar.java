package us.ninosh.pidashremote;

import android.content.Context;
import android.graphics.Typeface;
import android.view.Gravity;
import android.widget.LinearLayout;
import android.widget.TextView;

/** The bottom bar: one equal-width button per tab, the chosen one in its own tint. */
final class TabBar extends LinearLayout {
    interface Listener {
        void selected(int index);
    }

    private final TextView[] buttons;
    private final Palette palette;

    TabBar(Context c, String[] titles, Listener listener) {
        super(c);
        palette = Ui.pal(c);
        setOrientation(HORIZONTAL);
        setBackgroundColor(palette.surface);
        buttons = new TextView[titles.length];
        for (int i = 0; i < titles.length; i++) {
            TextView t = Ui.text(c, titles[i], 14, palette.muted);
            t.setGravity(Gravity.CENTER);
            t.setMinHeight(Ui.dp(c, 56));
            int index = i;
            t.setOnClickListener(v -> listener.selected(index));
            addView(t, new LayoutParams(0, LayoutParams.WRAP_CONTENT, 1));
            buttons[i] = t;
        }
    }

    /** Tab `index` is also the tint index: the four tabs and four tints line up. */
    void select(int index) {
        for (int i = 0; i < buttons.length; i++) {
            boolean on = i == index;
            buttons[i].setTextColor(on ? palette.heading(i) : palette.muted);
            buttons[i].setBackgroundColor(on ? palette.wash(i) : palette.surface);
            buttons[i].setTypeface(null, on ? Typeface.BOLD : Typeface.NORMAL);
        }
    }
}
