package us.ninosh.pidashremote;

import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;

/** The link the Pi is on, a scan, and the networks the scan found, each with the button that joins it. */
final class WifiCard {
    private final SystemTab tab;
    private final KeyValue network;
    private final KeyValue address;
    private final KeyValue signal;
    private final TextView disconnect;
    private final TextView scan;
    private final LinearLayout list;
    private final TextView empty;
    private String drawn;
    private boolean scanning;
    private long scannedAt;
    /** A scan finished and its result has not been read yet; the age counts from that read, never from a failed scan. */
    private boolean unread;
    private List<WifiModel.Network> last = new ArrayList<>();
    private final TextView age;

    WifiCard(SystemTab tab) {
        this.tab = tab;
        Palette p = Ui.pal(tab.ctx);
        LinearLayout c = tab.section("Wi-Fi");
        network = new KeyValue(tab.ctx, c, "Network");
        address = new KeyValue(tab.ctx, c, "Address");
        signal = new KeyValue(tab.ctx, c, "Signal");
        scan = Ui.chip(tab.ctx, "Scan networks", false, tab.tint);
        scan.setOnClickListener(v -> scan());
        disconnect = Ui.chip(tab.ctx, "Disconnect", false, tab.tint);
        disconnect.setOnClickListener(v -> Ask.confirm(tab.ctx, "Disconnect the Pi from this network? If this app reaches it over Wi-Fi, it loses the Pi until it is joined again.",
                "Disconnect", () -> tab.sendSlow("/act/wifi/disconnect", null)));
        c.addView(ChipRow.of(tab.ctx, scan, disconnect), Ui.stack(tab.ctx, 8));
        c.addView(Ui.text(tab.ctx, "Scanning briefly drops the link.", 12, p.muted), Ui.stack(tab.ctx, 4));

        LinearLayout n = tab.section("Networks");
        empty = Ui.text(tab.ctx, "Nothing found yet \u2014 scanning when this tab opens; press Scan networks to retry.", 13, p.muted);
        n.addView(empty);
        age = Ui.text(tab.ctx, "", 12, p.muted);
        age.setVisibility(View.GONE);
        n.addView(age, Ui.stack(tab.ctx, 8));
        list = Ui.column(tab.ctx);
        n.addView(list);
    }

    /** One scan at a time: a tap during the opening scan would only drop the link twice. */
    void scan() {
        if (scanning) return;
        scanning = true;
        scan.setText("Scanning\u2026");
        tab.sendSlow("/act/wifi/scan", () -> {
            scanning = false;
            unread = true;
            scan.setText("Scan networks");
        }, "scan", "1");
    }

    void refresh() {
        tab.read("/native/wifi", v -> {
            WifiModel m = new WifiModel((JSONObject) v);
            if (unread && !m.networks.isEmpty()) {
                unread = false;
                scannedAt = System.currentTimeMillis();
            }
            m.keepScan(last);
            last = m.networks;
            age.setVisibility(scannedAt == 0 || m.networks.isEmpty() ? View.GONE : View.VISIBLE);
            age.setText("Scanned " + WifiModel.ago((System.currentTimeMillis() - scannedAt) / 1000));
            network.set(m.ssid.isEmpty() ? m.state : m.ssid);
            address.set(m.ip.isEmpty() ? "\u2013" : m.ip);
            signal.set(m.link());
            disconnect.setVisibility(m.connected() ? View.VISIBLE : View.GONE);
            empty.setVisibility(m.networks.isEmpty() ? View.VISIBLE : View.GONE);
            if (!m.signature().equals(drawn)) {
                drawn = m.signature();
                list.removeAllViews();
                for (WifiModel.Network x : m.networks) list.addView(row(x), Ui.stack(tab.ctx, 12));
            }
        });
    }

    private LinearLayout row(WifiModel.Network n) {
        Palette p = Ui.pal(tab.ctx);
        LinearLayout r = Ui.column(tab.ctx);
        r.addView(Ui.text(tab.ctx, n.ssid, 15, p.text));
        String tag = n.active ? " \u00b7 connected" : n.saved ? " \u00b7 saved" : "";
        r.addView(Ui.text(tab.ctx, n.detail() + tag, 12, n.active ? p.heading(tab.tint) : p.muted));
        if (!n.active) {
            TextView join = Ui.chip(tab.ctx, "Connect", false, tab.tint);
            join.setOnClickListener(v -> {
                if (n.needsPassword()) Ask.password(tab.ctx, n.ssid, pw -> connect(join, n, pw));
                else connect(join, n, null);
            });
            r.addView(join, Ui.after(tab.ctx, 0));
        }
        return r;
    }

    private void connect(TextView chip, WifiModel.Network n, String password) {
        chip.setText("Connecting\u2026");
        Runnable done = () -> chip.setText("Connect");
        if (password == null) tab.sendSlow("/act/wifi/connect", done, "ssid", n.ssid);
        else tab.sendSlow("/act/wifi/connect", done, "ssid", n.ssid, "password", password);
    }
}
