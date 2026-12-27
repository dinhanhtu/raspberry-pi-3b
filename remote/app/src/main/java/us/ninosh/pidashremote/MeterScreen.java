package us.ninosh.pidashremote;

import android.app.Activity;
import android.view.View;
import android.view.ViewGroup;
import android.widget.FrameLayout;
import android.window.OnBackInvokedCallback;
import android.window.OnBackInvokedDispatcher;
import android.os.Build;
import android.widget.LinearLayout;
import android.widget.TextView;

/** The meter on the whole screen, over the tabs, with a button for each look and one to leave. It keeps the screen awake: it is a display to glance at. */
final class MeterScreen extends FrameLayout {
    private final Runnable closed;
    private final OnBackInvokedCallback back = this::close;

    private MeterScreen(Activity a, Remote remote, Runnable closed) {
        super(a);
        this.closed = closed;
        Prefs prefs = new Prefs(a);
        setBackground(Ui.backdrop(a));
        setKeepScreenOn(true);
        setClickable(true); // the tabs under it get no touches
        setOnApplyWindowInsetsListener((v, insets) -> {
            Ui.pad(v, insets);
            return insets;
        });
        MeterView meter = new MeterView(a, remote, true);
        Look[] look = {Look.of(prefs.meterLook())};
        meter.setLook(look[0]);
        LinearLayout column = Ui.column(a);
        SpectrumView spectrum = new SpectrumView(a, remote);
        FrameLayout stage = new FrameLayout(a); // one of the two is shown, and only a shown one asks the Pi
        stage.addView(meter, new LayoutParams(-1, -1));
        stage.addView(spectrum, new LayoutParams(-1, -1));
        show(look[0], meter, spectrum);
        column.addView(stage, new LinearLayout.LayoutParams(-1, 0, 1)); // the buttons take their own row, so the meter never draws under them
        addView(column, new LayoutParams(-1, -1));
        LinearLayout bar = Ui.row(a);
        TextView mode = Ui.chip(a, look[0].label, true, Palette.PLAYER);
        mode.setOnClickListener(v -> {
            look[0] = look[0].next();
            prefs.saveMeterLook(look[0].key);
            meter.setLook(look[0]);
            show(look[0], meter, spectrum);
            mode.setText(look[0].label);
        });
        TextView exit = Ui.chip(a, "Exit", false, Palette.PLAYER);
        exit.setOnClickListener(v -> close());
        bar.addView(mode, Ui.weight(0));
        LinearLayout.LayoutParams gap = Ui.weight(0);
        gap.leftMargin = Ui.dp(a, 12);
        bar.addView(exit, gap);
        bar.setPadding(Ui.dp(a, 20), Ui.dp(a, 12), Ui.dp(a, 20), Ui.dp(a, 16));
        column.addView(bar, new LinearLayout.LayoutParams(-1, -2));
    }

    private static void show(Look look, MeterView meter, SpectrumView spectrum) {
        meter.setVisibility(look == Look.SPECTRUM ? GONE : VISIBLE);
        spectrum.setVisibility(look == Look.SPECTRUM ? VISIBLE : GONE);
    }

    static void open(Activity a, Remote remote, Runnable closed) {
        MeterScreen s = new MeterScreen(a, remote, closed);
        a.addContentView(s, new ViewGroup.LayoutParams(-1, -1));
        s.requestApplyInsets();
    }

    private void close() {
        ((ViewGroup) getParent()).removeView(this);
    }

    /** The back gesture closes the screen; an app that targets Android 13 or later gets no back key, only callbacks, and only once the manifest opts in. */
    @Override
    protected void onAttachedToWindow() {
        super.onAttachedToWindow();
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            findOnBackInvokedDispatcher().registerOnBackInvokedCallback(OnBackInvokedDispatcher.PRIORITY_DEFAULT, back);
        }
    }

    @Override
    protected void onDetachedFromWindow() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            findOnBackInvokedDispatcher().unregisterOnBackInvokedCallback(back);
        }
        closed.run();
        super.onDetachedFromWindow();
    }
}
