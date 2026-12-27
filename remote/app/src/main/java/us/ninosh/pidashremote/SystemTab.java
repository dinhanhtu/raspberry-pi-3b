package us.ninosh.pidashremote;

import android.widget.LinearLayout;

/** The Pi itself: its vitals and reboot, Bluetooth, and Wi-Fi, as the web dashboard's System, Bluetooth and Wi-Fi pages. */
final class SystemTab extends Tab {
    private final LinearLayout root;
    private final VitalsCard vitals;
    private final BluetoothCard bluetooth;
    private final WifiCard wifi;

    SystemTab(Host host) {
        super(host, Palette.SYSTEM, 5000);
        root = Ui.column(ctx);
        vitals = new VitalsCard(this);
        bluetooth = new BluetoothCard(this);
        wifi = new WifiCard(this);
    }

    @Override
    LinearLayout content() {
        return root;
    }

    /** A titled card at the end of the page. */
    LinearLayout section(String name) {
        root.addView(Ui.heading(ctx, name, tint));
        LinearLayout c = Ui.card(ctx, tint);
        root.addView(c);
        return c;
    }

    /** Nothing lists networks until the Pi has scanned, so the list would sit empty on every visit. */
    @Override
    void shown() {
        wifi.scan();
    }

    @Override
    void refresh() {
        vitals.refresh();
        bluetooth.refresh();
        wifi.refresh();
    }
}
