package us.ninosh.pidashremote;

import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

import org.json.JSONObject;

/** The adapter's power and scan, and one row per known device with the buttons its state allows. */
final class BluetoothCard {
    private final SystemTab tab;
    private final TextView status;
    private final SwitchRow power;
    private final LinearLayout devices;
    private final TextView empty;
    private String drawn;

    BluetoothCard(SystemTab tab) {
        this.tab = tab;
        LinearLayout c = tab.section("Bluetooth");
        status = Ui.text(tab.ctx, "", 13, Ui.pal(tab.ctx).muted);
        c.addView(status);
        power = new SwitchRow(tab.ctx, "Powered", tab.tint, (on, self) -> tab.send("/act/bluetooth/power", self, "on", on ? "1" : "0"));
        c.addView(power.view);
        TextView[] scans = new TextView[3];
        int[] seconds = {5, 10, 15};
        for (int i = 0; i < scans.length; i++) {
            String name = "Scan " + seconds[i] + " s";
            String length = String.valueOf(seconds[i]);
            TextView t = Ui.chip(tab.ctx, name, false, tab.tint);
            t.setOnClickListener(v -> busy(t, name, "/act/bluetooth/scan", "seconds", length));
            scans[i] = t;
        }
        c.addView(ChipRow.of(tab.ctx, scans), Ui.stack(tab.ctx, 6));
        empty = Ui.text(tab.ctx, "No devices known. Power on the adapter and scan.", 13, Ui.pal(tab.ctx).muted);
        c.addView(empty, Ui.stack(tab.ctx, 8));
        devices = Ui.column(tab.ctx);
        c.addView(devices);
    }

    /** A slow action (a scan runs for seconds, pairing can take longer) shows its chip as working until the Pi answers. */
    private void busy(TextView chip, String name, String path, String... pairs) {
        chip.setText("Working\u2026");
        tab.sendSlow(path, () -> chip.setText(name), pairs);
    }

    void refresh() {
        tab.read("/native/bluetooth", v -> {
            BluetoothModel m = new BluetoothModel((JSONObject) v);
            status.setText(m.status());
            power.set(m.powered);
            if (!m.signature().equals(drawn)) {
                drawn = m.signature();
                devices.removeAllViews();
                for (BluetoothModel.Device d : m.devices) devices.addView(row(d), Ui.stack(tab.ctx, 12));
            }
            empty.setVisibility(m.devices.isEmpty() ? View.VISIBLE : View.GONE);
        });
    }

    private LinearLayout row(BluetoothModel.Device d) {
        Palette p = Ui.pal(tab.ctx);
        LinearLayout r = Ui.column(tab.ctx);
        r.addView(Ui.text(tab.ctx, d.title(), 15, p.text));
        r.addView(Ui.text(tab.ctx, d.mac + " \u00b7 " + d.state(), 12, d.connected ? p.heading(tab.tint) : p.muted));
        TextView link = action(d, d.connected ? "disconnect" : "connect", d.connected ? "Disconnect" : "Connect");
        TextView trust = action(d, d.trusted ? "untrust" : "trust", d.trusted ? "Untrust" : "Trust");
        TextView remove = Ui.chip(tab.ctx, "Remove", false, tab.tint);
        remove.setOnClickListener(v -> Ask.confirm(tab.ctx, "Forget " + d.title() + "?", "Remove",
                () -> tab.sendSlow("/act/bluetooth/action", null, "mac", d.mac, "action", "remove")));
        TextView[] chips = d.paired ? new TextView[] {link, trust, remove} : new TextView[] {link, action(d, "pair", "Pair"), trust, remove};
        r.addView(ChipRow.of(tab.ctx, chips), Ui.stack(tab.ctx, 4));
        return r;
    }

    private TextView action(BluetoothModel.Device d, String action, String label) {
        TextView t = Ui.chip(tab.ctx, label, false, tab.tint);
        t.setOnClickListener(v -> busy(t, label, "/act/bluetooth/action", "mac", d.mac, "action", action));
        return t;
    }
}
