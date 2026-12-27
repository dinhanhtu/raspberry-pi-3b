package us.ninosh.pidashremote;

import android.app.AlertDialog;
import android.content.Context;
import android.text.InputType;
import android.widget.EditText;

import java.util.function.Consumer;

/** The two questions the app asks before it does something: "sure?" and "what name?". */
final class Ask {
    private Ask() {}

    static void confirm(Context c, String message, String yes, Runnable action) {
        new AlertDialog.Builder(c).setMessage(message)
                .setPositiveButton(yes, (d, w) -> action.run())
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
