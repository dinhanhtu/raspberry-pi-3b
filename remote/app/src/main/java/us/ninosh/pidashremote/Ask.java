package us.ninosh.pidashremote;

import android.app.AlertDialog;
import android.content.Context;
import android.text.InputType;
import android.widget.EditText;

import java.util.function.Consumer;

/** The questions the app asks before it does something: "sure?", "what name?" and "what password?". */
final class Ask {
    private Ask() {}

    static void confirm(Context c, String message, String yes, Runnable action) {
        new AlertDialog.Builder(c).setMessage(message)
                .setPositiveButton(yes, (d, w) -> action.run())
                .setNegativeButton("Cancel", null).show();
    }

    static void password(Context c, String network, Consumer<String> done) {
        EditText input = new EditText(c);
        input.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_PASSWORD);
        input.setSingleLine();
        new AlertDialog.Builder(c).setTitle("Password for " + network).setView(input)
                .setPositiveButton("Connect", (d, w) -> {
                    String password = input.getText().toString();
                    if (!password.isEmpty()) done.accept(password);
                })
                .setNegativeButton("Cancel", null).show();
    }

    static void name(Context c, String title, Consumer<String> done) {
        EditText input = new EditText(c);
        input.setInputType(InputType.TYPE_CLASS_TEXT);
        input.setSingleLine();
        new AlertDialog.Builder(c).setTitle(title).setView(input)
                .setPositiveButton("Save", (d, w) -> {
                    String name = input.getText().toString().trim();
                    if (!name.isEmpty()) done.accept(name);
                })
                .setNegativeButton("Cancel", null).show();
    }
}
