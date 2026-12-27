package us.ninosh.pidashremote;

import android.graphics.Typeface;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.List;

/** The queue: tap a track to play it, remove one, clear, and keep named copies. */
final class QueueTab extends Tab {
    private final LinearLayout root;
    private final TextView summary;
    private final LinearLayout rows;
    private final LinearLayout saved;
    private String drawn = "";
    private String savedDrawn = "";

    QueueTab(Host host) {
        super(host, Palette.QUEUE, 2500);
        Palette p = Ui.pal(ctx);
        root = Ui.column(ctx);
        root.addView(Ui.heading(ctx, "Queue", tint));
        LinearLayout card = Ui.card(ctx, tint);
        root.addView(card);
        summary = Ui.text(ctx, "", 13, p.muted);
        card.addView(summary);
        rows = Ui.column(ctx);
        card.addView(rows);
        LinearLayout actions = Ui.row(ctx);
        TextView clear = action("Clear", () -> Ask.confirm(ctx, "Clear the whole queue?", "Clear",
                () -> send("/act/queue/clear", null)));
        TextView save = action("Save as\u2026", () -> Ask.name(ctx, "Save the queue as",
                name -> send("/act/queue/save", null, "name", name)));
        actions.addView(clear, Ui.weight(0));
        actions.addView(save, Ui.weight(0));
        card.addView(actions, Ui.stack(ctx, 8));
        root.addView(Ui.heading(ctx, "Saved queues", tint));
        saved = Ui.card(ctx, tint);
        root.addView(saved);
    }

    private TextView action(String label, Runnable run) {
        TextView t = Ui.chip(ctx, label, false, tint);
        LinearLayout.LayoutParams lp = Ui.weight(0);
        lp.setMargins(Ui.dp(ctx, 3), 0, Ui.dp(ctx, 3), 0);
        t.setLayoutParams(lp);
        t.setOnClickListener(v -> run.run());
        return t;
    }

    @Override
    LinearLayout content() {
        return root;
    }

    @Override
    void refresh() {
        read("/native/queue", v -> bindQueue(new QueueModel((JSONObject) v)));
        read("/native/saved", v -> bindSaved(Json.strings((JSONArray) v)));
    }

    private void bindQueue(QueueModel q) {
        if (q.signature().equals(drawn)) return;
        drawn = q.signature();
        int first = q.entries.isEmpty() ? 0 : q.entries.get(0).pos + 1;
        int last = q.entries.isEmpty() ? 0 : q.entries.get(q.entries.size() - 1).pos + 1;
        summary.setText(q.length == 0 ? "The queue is empty."
                : q.entries.size() < q.length ? "Tracks " + first + "\u2013" + last + " of " + q.length
                : q.length + (q.length == 1 ? " track" : " tracks"));
        rows.removeAllViews();
        for (QueueModel.Entry e : q.entries) rows.addView(row(e, e.pos == q.current), Ui.stack(ctx, 4));
    }

    /** The song on is washed in the tint and bold, so it is found at a glance. */
    private View row(QueueModel.Entry e, boolean current) {
        Palette p = Ui.pal(ctx);
        LinearLayout row = Ui.row(ctx);
        row.setMinimumHeight(Ui.dp(ctx, 52));
        row.setPadding(Ui.dp(ctx, 10), Ui.dp(ctx, 4), Ui.dp(ctx, 4), Ui.dp(ctx, 4));
        if (current) row.setBackground(Ui.round(Palette.mix(p.wash(tint), p.tint(tint), 0.35f), 10, ctx));
        LinearLayout words = Ui.column(ctx);
        TextView title = Ui.text(ctx, (current ? "\u25b6 " : "") + e.title, 15, p.text);
        title.setTypeface(null, current ? Typeface.BOLD : Typeface.NORMAL);
        words.addView(title);
        String sub = e.sub();
        if (!sub.isEmpty()) words.addView(Ui.text(ctx, sub, 12, current ? p.text : p.muted));
        row.addView(words, Ui.weight(0));
        TextView remove = Ui.chip(ctx, "\u00d7", false, tint);
        remove.setOnClickListener(v -> send("/act/queue/remove", null, "pos", String.valueOf(e.pos)));
        row.addView(remove);
        row.setOnClickListener(v -> send("/act/player/play", null, "pos", String.valueOf(e.pos)));
        return row;
    }

    private void bindSaved(List<String> names) {
        String sig = String.join("\n", names);
        if (sig.equals(savedDrawn)) return;
        savedDrawn = sig;
        saved.removeAllViews();
        Palette p = Ui.pal(ctx);
        if (names.isEmpty()) saved.addView(Ui.text(ctx, "None saved yet.", 13, p.muted));
        for (String name : names) {
            LinearLayout row = Ui.row(ctx);
            row.addView(Ui.text(ctx, name, 15, p.text), Ui.weight(0));
            TextView restore = Ui.chip(ctx, "Restore", false, tint);
            restore.setOnClickListener(v -> send("/act/queue/restore", null, "name", name));
            TextView forget = Ui.chip(ctx, "Forget", false, tint);
            forget.setOnClickListener(v -> Ask.confirm(ctx, "Forget the saved queue \"" + name + "\"?", "Forget",
                    () -> send("/act/queue/forget", null, "name", name)));
            row.addView(restore);
            row.addView(forget, Ui.after(ctx, 6));
            saved.addView(row, Ui.stack(ctx, 4));
        }
    }
}
