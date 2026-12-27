package us.ninosh.pidashremote;

import android.graphics.Bitmap;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.view.Gravity;
import android.view.View;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

import org.json.JSONObject;

/** Now playing: cover, title, seek bar, transport, volume, shuffle and repeat. */
final class PlayerTab extends Tab {
    private final LinearLayout root;
    private final ImageView cover;
    private final TextView title;
    private final TextView artist;
    private final TextView album;
    private final SliderRow seek;
    private final SliderRow volume;
    private final TextView play;
    private final Toggle shuffle;
    private final Toggle repeat;
    private final Handler clock = new Handler(Looper.getMainLooper());
    private double total;
    private Player last;
    private String coverOf = "";
    private final Runnable run = this::tickClock;

    PlayerTab(Host host) {
        super(host, Palette.PLAYER, 1500);
        Palette p = Ui.pal(ctx);
        root = Ui.column(ctx);
        root.addView(Ui.heading(ctx, "Now playing", tint));
        LinearLayout card = Ui.card(ctx, tint);
        root.addView(card);
        cover = new ImageView(ctx);
        cover.setScaleType(ImageView.ScaleType.CENTER_CROP);
        cover.setBackground(Ui.round(p.off(tint), 12, ctx));
        cover.setClipToOutline(true);
        int side = Math.min(Ui.dp(ctx, 260), ctx.getResources().getDisplayMetrics().widthPixels - Ui.dp(ctx, 88));
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(side, side);
        lp.gravity = Gravity.CENTER_HORIZONTAL;
        lp.topMargin = Ui.dp(ctx, 6);
        card.addView(cover, lp);
        title = Ui.text(ctx, "", 20, p.text);
        title.setTypeface(null, android.graphics.Typeface.BOLD);
        title.setGravity(Gravity.CENTER);
        card.addView(title, Ui.stack(ctx, 12));
        artist = Ui.text(ctx, "", 15, p.heading(tint));
        artist.setGravity(Gravity.CENTER);
        card.addView(artist);
        album = Ui.text(ctx, "", 13, p.muted);
        album.setGravity(Gravity.CENTER);
        card.addView(album);
        seek = new SliderRow(ctx, "Position", tint, 1, 1, v -> Fmt.clock(v) + " / " + Fmt.clock(total), false,
                (v, self) -> send("/act/player/seek", self, "seconds", String.valueOf(v)));
        card.addView(seek.view, Ui.stack(ctx, 10));
        LinearLayout transport = Ui.row(ctx);
        transport.addView(button("Prev", "previous"), Ui.weight(0));
        play = button("Play", "");
        transport.addView(play, Ui.weight(0));
        transport.addView(button("Next", "next"), Ui.weight(0));
        transport.addView(button("Stop", "stop"), Ui.weight(0));
        card.addView(transport, Ui.stack(ctx, 6));
        volume = new SliderRow(ctx, "Volume", tint, 100, 1, v -> v + "%", true,
                (v, self) -> send("/act/player/volume", self, "level", String.valueOf(v)));
        card.addView(volume.view, Ui.stack(ctx, 8));
        shuffle = new Toggle(ctx, "Shuffle", tint, (on, self) -> mode("random", on, self));
        repeat = new Toggle(ctx, "Repeat", tint, (on, self) -> mode("repeat", on, self));
        LinearLayout modes = Ui.row(ctx);
        modes.addView(shuffle.view, Ui.weight(0));
        modes.addView(repeat.view, Ui.weight(0));
        card.addView(modes, Ui.stack(ctx, 6));
    }

    private TextView button(String label, String command) {
        TextView t = Ui.chip(ctx, label, false, tint);
        LinearLayout.LayoutParams lp = Ui.weight(0);
        lp.setMargins(Ui.dp(ctx, 3), 0, Ui.dp(ctx, 3), 0);
        t.setLayoutParams(lp);
        t.setOnClickListener(v -> send("/act/player/command", null, "command",
                command.isEmpty() ? (last != null && last.playing() ? "pause" : "play") : command));
        return t;
    }

    private void mode(String name, boolean on, Held control) {
        send("/act/queue/mode", control, "mode", name, "on", on ? "1" : "0");
    }

    /** Moves the bar between polls: the Pi's elapsed time plus what has passed since it was read. */
    private void tickClock() {
        if (last != null) seek.set((int) last.elapsedAt(SystemClock.uptimeMillis()));
        clock.postDelayed(run, 500);
    }

    @Override
    LinearLayout content() {
        return root;
    }

    @Override
    void shown() {
        clock.removeCallbacks(run);
        clock.post(run);
    }

    @Override
    void hide() {
        super.hide();
        clock.removeCallbacks(run);
    }

    @Override
    void refresh() {
        read("/native/player", v -> bind(Player.parse((JSONObject) v, SystemClock.uptimeMillis())));
    }

    private void bind(Player p) {
        last = p;
        title.setText(p.stopped() ? "Nothing playing" : p.title);
        artist.setText(p.artist);
        album.setText(p.album);
        total = p.duration;
        seek.setMax((int) Math.max(1, Math.round(p.duration)));
        seek.set((int) p.elapsedAt(SystemClock.uptimeMillis()));
        volume.view.setVisibility(p.volume < 0 ? View.GONE : View.VISIBLE); // MPD reports -1 when it has no mixer
        volume.set(p.volume);
        shuffle.set(p.random);
        repeat.set(p.repeat);
        play.setText(p.playing() ? "Pause" : "Play");
        Ui.mark(play, p.playing(), tint);
        if (!p.file.equals(coverOf)) {
            coverOf = p.file;
            fetchCover(p.file);
        }
    }

    private void fetchCover(String file) {
        host.remote().image("/art", reply -> {
            if (!file.equals(coverOf)) return; // the track moved on while this was loading
            Bitmap b = reply.ok() ? Cover.decode((byte[]) reply.value, cover.getWidth() > 0 ? cover.getWidth() : 600) : null;
            cover.setImageBitmap(b);
        });
    }
}
