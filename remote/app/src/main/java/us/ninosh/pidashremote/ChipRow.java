package us.ninosh.pidashremote;

import android.content.Context;
import android.widget.HorizontalScrollView;
import android.widget.LinearLayout;
import android.widget.TextView;

/** Chips side by side that scroll sideways instead of clipping when a phone is too narrow for them. */
final class ChipRow {
    private ChipRow() {}

    static HorizontalScrollView of(Context c, TextView... chips) {
        LinearLayout row = Ui.row(c);
        for (int i = 0; i < chips.length; i++) row.addView(chips[i], Ui.after(c, i == 0 ? 0 : 6));
        HorizontalScrollView scroll = new HorizontalScrollView(c);
        scroll.setHorizontalScrollBarEnabled(false);
        scroll.addView(row);
        return scroll;
    }
}
