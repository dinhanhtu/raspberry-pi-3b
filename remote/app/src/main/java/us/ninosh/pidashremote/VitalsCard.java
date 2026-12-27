package us.ninosh.pidashremote;

import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

import org.json.JSONObject;

/** The Pi's vitals, and the reboot button behind a "sure?". */
final class VitalsCard {
    private final SystemTab tab;
    private final TextView clock;
    private final TextView warning;
    private final TextView footer;
    private final KeyValue[] stats = new KeyValue[6];

    VitalsCard(SystemTab tab) {
        this.tab = tab;
        LinearLayout c = tab.section("System");
        Palette p = Ui.pal(tab.ctx);
        clock = Ui.text(tab.ctx, "", 15, p.heading(tab.tint));
        c.addView(clock);
        warning = Ui.text(tab.ctx, "", 13, p.bad);
        c.addView(warning, Ui.stack(tab.ctx, 6));
        String[] names = {"Temperature", "Load", "Uptime", "Memory", "Disk", "Address"};
        for (int i = 0; i < names.length; i++) stats[i] = new KeyValue(tab.ctx, c, names[i]);
        footer = Ui.text(tab.ctx, "", 12, p.muted);
        c.addView(footer, Ui.stack(tab.ctx, 8));

        LinearLayout r = tab.section("Restart");
        r.addView(Ui.text(tab.ctx, "Music and this app drop for about a minute.", 12, p.muted));
        TextView reboot = Ui.chip(tab.ctx, "Reboot", false, tab.tint);
        reboot.setOnClickListener(v -> Ask.confirm(tab.ctx, "Reboot the Pi?", "Reboot",
                () -> tab.send("/act/system/reboot", null, "confirm", "yes")));
        r.addView(reboot, Ui.stack(tab.ctx, 8));
    }

    void refresh() {
        tab.read("/native/system", v -> {
            SystemModel m = new SystemModel((JSONObject) v);
            clock.setText(m.clock + "  \u00b7  " + m.day);
            warning.setText(m.warning);
            warning.setVisibility(m.warning.isEmpty() ? View.GONE : View.VISIBLE);
            String[] values = {m.temperature, m.load, m.uptime, m.memory, m.disk, m.address};
            for (int i = 0; i < values.length; i++) stats[i].set(values[i]);
            footer.setText(m.board + " \u00b7 " + m.kernel + " \u00b7 " + m.hostname);
        });
    }
}
