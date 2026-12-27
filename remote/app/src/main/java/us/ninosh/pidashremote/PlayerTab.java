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
    private final ImageView play;
    private final Icon playIcon;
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
        showCover(null);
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
        transport.setGravity(Gravity.CENTER);
        transport.addView(button(Icon.Kind.PREV, 52, false, "previous"));
        play = button(Icon.Kind.PLAY, 72, true, "");
        playIcon = (Icon) play.getDrawable();
        transport.addView(play);
        transport.addView(button(Icon.Kind.NEXT, 52, false, "next"));
        transport.addView(button(Icon.Kind.STOP, 52, false, "stop"));
        card.addView(transport, Ui.stack(ctx, 10));
        volume = new SliderRow(ctx, "Volume", tint, 100, 1, v -> v + "%", true,
                (v, self) -> send("/act/player/volume", self, "level", String.valueOf(v)));
        card.addView(volume.view, Ui.stack(ctx, 8));
        shuffle = new Toggle(ctx, "Shuffle", tint, (on, self) -> mode("random", on, self));
        repeat = new Toggle(ctx, "Repeat", tint, (on, self) -> mode("repeat", on, self));
        LinearLayout modes = Ui.row(ctx);
        modes.addView(shuffle.view, Ui.weight(0));
        LinearLayout.LayoutParams second = Ui.weight(0);
        second.leftMargin = Ui.dp(ctx, 8);
        modes.addView(repeat.view, second);
        card.addView(modes, Ui.stack(ctx, 6));
    }

    /** A round transport button: a glyph on a disc, the main one larger and in the tint. */
    private ImageView button(Icon.Kind kind, int sizeDp, boolean main, String command) {
        Palette p = Ui.pal(ctx);
        ImageView b = new ImageView(ctx);
        int pad = Ui.dp(ctx, sizeDp / 4f);
        b.setPadding(pad, pad, pad, pad);
        b.setImageDrawable(new Icon(kind, main ? 0xFF111314 : p.heading(tint)));
        b.setBackground(Ui.round(main ? p.tint(tint) : p.off(tint), sizeDp / 2f, ctx));
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(Ui.dp(ctx, sizeDp), Ui.dp(ctx, sizeDp));
        lp.setMargins(Ui.dp(ctx, 6), 0, Ui.dp(ctx, 6), 0);
        b.setLayoutParams(lp);
        b.setOnClickListener(v -> send("/act/player/command", null, "command",
                command.isEmpty() ? (last != null && last.playing() ? "pause" : "play") : command));
        return b;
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
        playIcon.setKind(p.playing() ? Icon.Kind.PAUSE : Icon.Kind.PLAY);
        if (!p.file.equals(coverOf)) {
            coverOf = p.file;
            fetchCover(p.file);
        }
    }

    /** A note stands in where there is no cover; a real one fills the block. */
    private void showCover(Bitmap b) {
        int pad = b == null ? Ui.dp(ctx, 70) : 0;
        cover.setPadding(pad, pad, pad, pad);
        if (b != null) cover.setImageBitmap(b);
        else cover.setImageDrawable(new Icon(Icon.Kind.NOTE, Ui.pal(ctx).heading(tint)));
    }

    private void fetchCover(String file) {
        host.remote().image("/art", reply -> {
            if (!file.equals(coverOf)) return; // the track moved on while this was loading
            Bitmap b = reply.ok() ? Cover.decode((byte[]) reply.value, cover.getWidth() > 0 ? cover.getWidth() : 600) : null;
            showCover(b);
        });
    }
}
