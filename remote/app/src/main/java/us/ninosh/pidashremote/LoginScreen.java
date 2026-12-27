package us.ninosh.pidashremote;

import android.content.Context;
import android.text.InputType;
import android.view.Gravity;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.TextView;

/** Asks once for the user and password of the public name (pi-dash.ninosh.us); the phone keeps them after that. */
final class LoginScreen {
    interface Done {
        void login(String user, String password);
    }

    private LoginScreen() {}

    static LinearLayout view(Context c, String notice, Done done) {
        Palette p = Ui.pal(c);
        LinearLayout l = Ui.column(c);
        l.setGravity(Gravity.CENTER);
        l.setPadding(Ui.dp(c, 32), 0, Ui.dp(c, 32), 0);
        l.addView(Ui.text(c, notice, 16, p.text));
        EditText user = field(c, "User", InputType.TYPE_CLASS_TEXT);
        EditText password = field(c, "Password", InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_PASSWORD);
        l.addView(user, Ui.stack(c, 16));
        l.addView(password, Ui.stack(c, 8));
        TextView go = Ui.chip(c, "Sign in", true, Palette.PLAYER);
        go.setOnClickListener(v -> {
            String name = user.getText().toString().trim();
            if (!name.isEmpty()) done.login(name, password.getText().toString());
        });
        l.addView(go, Ui.after(c, 0));
        ((LinearLayout.LayoutParams) go.getLayoutParams()).topMargin = Ui.dp(c, 16);
        return l;
    }

    private static EditText field(Context c, String hint, int type) {
        Palette p = Ui.pal(c);
        EditText e = new EditText(c);
        e.setHint(hint);
        e.setSingleLine();
        e.setInputType(type);
        e.setTextColor(p.text);
        e.setHintTextColor(p.muted);
        e.setBackgroundTintList(android.content.res.ColorStateList.valueOf(p.tint(Palette.PLAYER)));
        return e;
    }
}
