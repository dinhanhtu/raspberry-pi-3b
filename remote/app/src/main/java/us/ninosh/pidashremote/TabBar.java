package us.ninosh.pidashremote;

import android.content.Context;
import android.graphics.Typeface;
import android.view.Gravity;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

/** The bottom bar: one equal-width button per tab, a glyph over its name, the chosen one in its own tint on a pill. */
final class TabBar extends LinearLayout {
    interface Listener {
        void selected(int index);
    }

    /** One glyph per tab, in tab order. */
    private static final Icon.Kind[] GLYPHS = {Icon.Kind.PLAY, Icon.Kind.QUEUE, Icon.Kind.LIBRARY, Icon.Kind.SPEAKERS, Icon.Kind.SYSTEM};

    private final LinearLayout[] cells;
    private final Icon[] icons;
    private final TextView[] labels;
    private final Palette palette;

    TabBar(Context c, String[] titles, Listener listener) {
        super(c);
        palette = Ui.pal(c);
        setOrientation(HORIZONTAL);
        setBackgroundColor(palette.surface);
        setPadding(Ui.dp(c, 4), Ui.dp(c, 4), Ui.dp(c, 4), Ui.dp(c, 4));
        cells = new LinearLayout[titles.length];
        icons = new Icon[titles.length];
        labels = new TextView[titles.length];
        for (int i = 0; i < titles.length; i++) {
            LinearLayout cell = Ui.column(c);
            cell.setGravity(Gravity.CENTER);
            cell.setPadding(0, Ui.dp(c, 6), 0, Ui.dp(c, 6));
            icons[i] = new Icon(GLYPHS[i], palette.muted);
            ImageView glyph = new ImageView(c);
            glyph.setImageDrawable(icons[i]);
            cell.addView(glyph, new LayoutParams(Ui.dp(c, 24), Ui.dp(c, 24)));
            labels[i] = Ui.text(c, titles[i], 11, palette.muted);
            labels[i].setGravity(Gravity.CENTER);
            cell.addView(labels[i]);
            int index = i;
            cell.setOnClickListener(v -> listener.selected(index));
            LayoutParams lp = new LayoutParams(0, LayoutParams.WRAP_CONTENT, 1);
            lp.setMargins(Ui.dp(c, 3), 0, Ui.dp(c, 3), 0);
            addView(cell, lp);
            cells[i] = cell;
        }
    }

    /** Tab `index` is also the tint index: the tabs and the tints line up. */
    void select(int index) {
        for (int i = 0; i < cells.length; i++) {
            boolean on = i == index;
            int color = on ? palette.heading(i) : palette.muted;
            icons[i].setColor(color);
            labels[i].setTextColor(color);
            labels[i].setTypeface(null, on ? Typeface.BOLD : Typeface.NORMAL);
            cells[i].setBackground(on ? Ui.round(palette.wash(i), 18, getContext()) : null);
        }
    }
}
