package us.ninosh.pidashremote;

import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;

/** GET /native/bluetooth: the adapter and the devices bluez knows. */
final class BluetoothModel {
    static final class Device {
        final String mac;
        final String name;
        final boolean paired;
        final boolean connected;
        final boolean trusted;

        private Device(JSONObject o) {
            mac = Json.str(o, "mac");
            name = Json.str(o, "name");
            paired = o.optBoolean("paired");
            connected = o.optBoolean("connected");
            trusted = o.optBoolean("trusted");
        }

        String title() {
            return name.isEmpty() ? mac : name;
        }

        /** The word the web page puts beside a device. */
        String state() {
            return (connected ? "connected" : paired ? "paired" : "seen") + (trusted ? " \u00b7 trusted" : "");
        }
    }

    final boolean available;
    final boolean powered;
    final boolean discovering;
    final boolean discoverable;
    final String adapter;
    final List<Device> devices = new ArrayList<>();

    BluetoothModel(JSONObject v) {
        JSONObject s = v.optJSONObject("status");
        JSONObject c = s == null ? null : s.optJSONObject("controller");
        if (c == null) c = new JSONObject();
        available = c.optBoolean("available");
        powered = c.optBoolean("powered");
        discovering = c.optBoolean("discovering");
        discoverable = c.optBoolean("discoverable");
        adapter = Json.str(c, "name");
        if (s != null) for (JSONObject o : Json.objects(s, "devices")) devices.add(new Device(o));
    }

    String status() {
        if (!available) return "No Bluetooth controller answered \u2014 check the bluez package and rfkill.";
        StringBuilder b = new StringBuilder(adapter.isEmpty() ? "Adapter" : adapter).append(powered ? " \u00b7 powered" : " \u00b7 off");
        if (discovering) b.append(" \u00b7 discovering");
        if (discoverable) b.append(" \u00b7 discoverable");
        return b.toString();
    }

    /** Equal when the device rows would read and act the same; a button's meaning follows these flags. */
    String signature() {
        StringBuilder s = new StringBuilder();
        for (Device d : devices) s.append(d.mac).append(d.title()).append(d.state()).append('|');
        return s.toString();
    }
}
