package us.ninosh.pidashremote;

import android.content.Context;
import android.content.res.ColorStateList;
import android.content.res.Configuration;
import android.graphics.Insets;
import android.graphics.Typeface;
import android.os.Build;
import android.graphics.drawable.GradientDrawable;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.SeekBar;
import android.widget.Switch;
import android.widget.TextView;

import java.util.Locale;

/** The few widgets every screen builds the same way, since there are no XML layouts. Colours come from the
 * {@link Palette} of the system's day or night mode, and each tab passes its own tint index. */
final class Ui {
    private Ui() {}

    static Palette pal(Context c) {
        int mode = c.getResources().getConfiguration().uiMode & Configuration.UI_MODE_NIGHT_MASK;
        return Palette.of(mode == Configuration.UI_MODE_NIGHT_YES);
    }

    static int dp(Context c, float v) {
        return Math.round(v * c.getResources().getDisplayMetrics().density);
    }

    static GradientDrawable round(int color, float radiusDp, Context c) {
        GradientDrawable d = new GradientDrawable();
        d.setColor(color);
        d.setCornerRadius(dp(c, radiusDp));
        return d;
    }

    static GradientDrawable backdrop(Context c) {
        return new GradientDrawable(GradientDrawable.Orientation.TL_BR, pal(c).backdrop());
    }

    static TextView text(Context c, CharSequence s, float sp, int color) {
        TextView t = new TextView(c);
        t.setText(s);
        t.setTextSize(sp);
        t.setTextColor(color);
        return t;
    }

    static TextView heading(Context c, CharSequence s, int tab) {
        TextView t = text(c, s.toString().toUpperCase(Locale.ROOT), 12, pal(c).heading(tab));
        t.setTypeface(Typeface.DEFAULT_BOLD);
        t.setLetterSpacing(0.08f);
        t.setPadding(dp(c, 4), dp(c, 16), 0, dp(c, 6));
        return t;
    }

    static LinearLayout card(Context c, int tab) {
        Palette p = pal(c);
        LinearLayout l = column(c);
        // A livelier top fades into the wash, so the card reads as a lit surface and not a flat block.
        GradientDrawable d = new GradientDrawable(GradientDrawable.Orientation.TOP_BOTTOM,
                new int[] {Palette.mix(p.wash(tab), p.tint(tab), 0.12f), p.wash(tab)});
        d.setCornerRadius(dp(c, 22));
        d.setStroke(dp(c, 1), p.edge(tab));
        l.setBackground(d);
        int pad = dp(c, 14);
        l.setPadding(pad, dp(c, 14), pad, dp(c, 14));
        return l;
    }

    static LinearLayout.LayoutParams stack(Context c, int topDp) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        lp.topMargin = dp(c, topDp);
        return lp;
    }

    /** A rounded, touch-sized button; {@link #mark} switches its look between on and off. */
    static TextView chip(Context c, CharSequence label, boolean on, int tab) {
        TextView t = text(c, label, 14, 0);
        t.setGravity(Gravity.CENTER);
        t.setMinHeight(dp(c, 44));
        t.setPadding(dp(c, 14), 0, dp(c, 14), 0);
        mark(t, on, tab);
        return t;
    }

    static void mark(TextView chip, boolean on, int tab) {
        Context c = chip.getContext();
        Palette p = pal(c);
        chip.setBackground(round(on ? p.tint(tab) : p.off(tab), 22, c));
        chip.setTextColor(on ? 0xFF111314 : p.text);
        chip.setTypeface(null, on ? Typeface.BOLD : Typeface.NORMAL);
    }

    static SeekBar slider(Context c, int max, int tab) {
        Palette p = pal(c);
        SeekBar s = new SeekBar(c);
        s.setMax(max);
        s.setPadding(dp(c, 16), dp(c, 10), dp(c, 16), dp(c, 10));
        s.setProgressTintList(ColorStateList.valueOf(p.tint(tab)));
        s.setThumbTintList(ColorStateList.valueOf(p.tint(tab)));
        s.setProgressBackgroundTintList(ColorStateList.valueOf(p.off(tab)));
        return s;
    }

    static Switch toggle(Context c, CharSequence label, int tab) {
        Palette p = pal(c);
        int[][] states = {{android.R.attr.state_checked}, {}};
        Switch s = new Switch(c);
        s.setText(label);
        s.setTextColor(p.text);
        s.setTextSize(15);
        s.setMinHeight(dp(c, 48));
        s.setThumbTintList(new ColorStateList(states, new int[] {p.tint(tab), Palette.mix(p.tint(tab), p.wash(tab), 0.45f)}));
        s.setTrackTintList(new ColorStateList(states, new int[] {Palette.mix(p.wash(tab), p.tint(tab), 0.45f), p.off(tab)}));
        return s;
    }

    static ScrollView scroll(Context c, View content) {
        ScrollView s = new ScrollView(c);
        int p = dp(c, 12);
        content.setPadding(p, 0, p, p);
        s.addView(content, new ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        return s;
    }

    static LinearLayout column(Context c) {
        LinearLayout l = new LinearLayout(c);
        l.setOrientation(LinearLayout.VERTICAL);
        return l;
    }

    static LinearLayout row(Context c) {
        LinearLayout l = new LinearLayout(c);
        l.setOrientation(LinearLayout.HORIZONTAL);
        l.setGravity(Gravity.CENTER_VERTICAL);
        return l;
    }

    /** Wrap-content parameters with a gap on the left, for the second button of a row. */
    static LinearLayout.LayoutParams after(Context c, int leftDp) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        lp.leftMargin = dp(c, leftDp);
        return lp;
    }

    static LinearLayout.LayoutParams weight(int width) {
        return new LinearLayout.LayoutParams(width, LinearLayout.LayoutParams.WRAP_CONTENT, 1);
    }

    /** Targeting API 35+ draws behind the system bars; keep content clear of them, and of the keyboard. */
    @SuppressWarnings("deprecation")
    static void pad(View v, WindowInsets insets) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            Insets i = insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime());
            v.setPadding(i.left, i.top, i.right, i.bottom);
        } else {
            v.setPadding(insets.getSystemWindowInsetLeft(), insets.getSystemWindowInsetTop(),
                    insets.getSystemWindowInsetRight(), insets.getSystemWindowInsetBottom());
        }
    }
}
