package us.ninosh.pidashremote;

import android.text.Editable;
import android.text.InputType;
import android.text.TextWatcher;
import android.view.View;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.TextView;
import android.widget.Toast;

import org.json.JSONObject;

/** The music library: search, or walk the folders, and add a folder or a song to the queue or play it now. */
final class LibraryTab extends Tab {
    private final LinearLayout root;
    private final TextView where;
    private final LinearLayout rows;
    private final Debounce typing = new Debounce(400);
    private String path = "";
    private String query = "";
    private String drawn = "";

    LibraryTab(Host host) {
        super(host, Palette.LIBRARY, 30000);
        Palette p = Ui.pal(ctx);
        root = Ui.column(ctx);
        root.addView(Ui.heading(ctx, "Library", tint));
        LinearLayout card = Ui.card(ctx, tint);
        root.addView(card);
        EditText search = new EditText(ctx);
        search.setHint("Search songs");
        search.setSingleLine();
        search.setInputType(InputType.TYPE_CLASS_TEXT);
        search.setTextColor(p.text);
        search.setHintTextColor(p.muted);
        search.setBackgroundTintList(android.content.res.ColorStateList.valueOf(p.tint(tint)));
        search.addTextChangedListener(new TextWatcher() {
            @Override
            public void beforeTextChanged(CharSequence s, int a, int b, int c) {}

            @Override
            public void onTextChanged(CharSequence s, int a, int b, int c) {}

            @Override
            public void afterTextChanged(Editable s) {
                typing.post(() -> {
                    query = s.toString().trim();
                    refresh();
                });
            }
        });
        card.addView(search);
        where = Ui.text(ctx, "", 13, p.muted);
        card.addView(where, Ui.stack(ctx, 6));
        rows = Ui.column(ctx);
        card.addView(rows);
    }

    @Override
    LinearLayout content() {
        return root;
    }

    private String ask() {
        return query.isEmpty() ? "/native/browse?path=" + Form.encode(path) : "/native/search?q=" + Form.encode(query);
    }

    @Override
    void refresh() {
        String asked = ask();
        // The person may have typed or navigated on while this was in flight.
        read(asked, v -> {
            if (asked.equals(ask())) bind(new BrowseModel((JSONObject) v));
        });
    }

    private void bind(BrowseModel m) {
        boolean searching = !query.isEmpty();
        StringBuilder sig = new StringBuilder(searching ? "?" : m.path).append('|').append(m.parent);
        for (BrowseModel.Item i : m.items) sig.append('|').append(i.path);
        if (sig.toString().equals(drawn)) return;
        drawn = sig.toString();
        where.setText(searching ? m.items.size() + " found" : m.path.isEmpty() ? "All music" : m.path);
        rows.removeAllViews();
        if (!searching && m.parent != null) {
            TextView up = Ui.chip(ctx, "\u2191 Up", false, tint);
            up.setOnClickListener(v -> open(m.parent));
            rows.addView(up, Ui.after(ctx, 0));
        }
        if (m.items.isEmpty()) rows.addView(Ui.text(ctx, searching ? "No songs match." : "Nothing here.", 14, Ui.pal(ctx).muted));
        for (BrowseModel.Item i : m.items) rows.addView(row(i), Ui.stack(ctx, 4));
    }

    private void open(String folder) {
        path = folder;
        refresh();
    }

    private View row(BrowseModel.Item item) {
        Palette p = Ui.pal(ctx);
        LinearLayout row = Ui.row(ctx);
        row.setMinimumHeight(Ui.dp(ctx, 52));
        LinearLayout words = Ui.column(ctx);
        words.addView(Ui.text(ctx, (item.dir ? "\u25b8 " : "") + item.title, 15, item.dir ? p.heading(tint) : p.text));
        if (!item.sub.isEmpty()) words.addView(Ui.text(ctx, item.sub, 12, p.muted));
        row.addView(words, Ui.weight(0));
        if (item.dir) words.setOnClickListener(v -> open(item.path));
        row.addView(action("Add", item, false));
        row.addView(action("Play", item, true), Ui.after(ctx, 6));
        return row;
    }

    /** Play replaces the queue and starts the item; Add appends it. A folder goes through the same route as a song. */
    private TextView action(String label, BrowseModel.Item item, boolean now) {
        TextView t = Ui.chip(ctx, label, now, tint);
        t.setOnClickListener(v -> host.remote().write("/act/player/add", reply -> {
            if (host.check(reply)) Toast.makeText(ctx, (now ? "Playing " : "Added ") + item.title, Toast.LENGTH_SHORT).show();
        }, now ? new String[] {"path", item.path, "replace", "1"} : new String[] {"path", item.path}));
        return t;
    }
}
