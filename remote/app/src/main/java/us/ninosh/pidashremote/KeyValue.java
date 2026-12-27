package us.ninosh.pidashremote;

import android.content.Context;
import android.view.Gravity;
import android.widget.LinearLayout;
import android.widget.TextView;

/** One line of a card: a muted name on the left, its current value on the right. */
final class KeyValue {
    private final TextView value;

    KeyValue(Context c, LinearLayout into, String name) {
        Palette p = Ui.pal(c);
        LinearLayout row = Ui.row(c);
        row.addView(Ui.text(c, name, 14, p.muted), Ui.weight(0));
        value = Ui.text(c, "", 15, p.text);
        value.setGravity(Gravity.END);
        row.addView(value, Ui.weight(0));
        into.addView(row, Ui.stack(c, 6));
    }

    void set(String text) {
        value.setText(text);
    }
}
