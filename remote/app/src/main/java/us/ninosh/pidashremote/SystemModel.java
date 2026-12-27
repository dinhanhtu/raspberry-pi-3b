package us.ninosh.pidashremote;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/** GET /native/system: the Pi's vitals and its own clock, worded as the web page words them. */
final class SystemModel {
    final String clock;
    final String day;
    final String hostname;
    final String address;
    final String kernel;
    final String board;
    final String temperature;
    final String load;
    final String uptime;
    final String memory;
    final String disk;
    /** What the power supply or heat did to the CPU; empty when nothing did. */
    final String warning;

    SystemModel(JSONObject v) {
        clock = Json.str(v, "clock");
        day = Json.str(v, "day");
        JSONObject s = v.optJSONObject("status");
        if (s == null) s = new JSONObject();
        hostname = Json.str(s, "hostname");
        address = Json.str(s, "ip");
        kernel = Json.str(s, "kernel");
        board = Json.str(s, "model");
        temperature = s.isNull("cpu_temp") ? "\u2013" : String.format(Locale.ROOT, "%.1f \u00b0C", s.optDouble("cpu_temp"));
        JSONArray l = s.optJSONArray("load");
        load = l == null || l.length() < 3 ? "\u2013"
                : String.format(Locale.ROOT, "%.2f %.2f %.2f", l.optDouble(0), l.optDouble(1), l.optDouble(2));
        uptime = uptime(s.optDouble("uptime", 0));
        JSONObject m = s.optJSONObject("memory");
        memory = m == null ? "\u2013" : used(m.optLong("used"), m.optLong("total"), m.optLong("available"));
        JSONObject d = s.optJSONObject("disk");
        disk = d == null ? "\u2013" : used(d.optLong("used"), d.optLong("total"), d.optLong("free"));
        warning = words(s.optJSONObject("throttled"));
    }

    private static String used(long used, long total, long free) {
        long percent = total == 0 ? 0 : Math.round(used * 100.0 / total);
        return percent + "% \u00b7 " + bytes(free) + " free";
    }

    /** "3d 4h", "2h 05m", "5m", "42s": the same cut-offs as the web page. */
    static String uptime(double seconds) {
        long t = (long) Math.max(0, seconds);
        long days = t / 86_400, hours = t % 86_400 / 3600, minutes = t % 3600 / 60;
        if (days > 0) return days + "d " + hours + "h";
        if (hours > 0) return String.format(Locale.ROOT, "%dh %02dm", hours, minutes);
        if (minutes > 0) return minutes + "m";
        return t % 60 + "s";
    }

    static String bytes(long value) {
        String[] units = {"B", "KB", "MB", "GB", "TB"};
        double size = Math.max(0, value);
        int unit = 0;
        while (size >= 1024 && unit + 1 < units.length) {
            size /= 1024;
            unit++;
        }
        if (unit == 0) return String.format(Locale.ROOT, "%.0f B", size);
        String format = size < 10 ? "%.2f %s" : size < 100 ? "%.1f %s" : "%.0f %s";
        return String.format(Locale.ROOT, format, size, units[unit]);
    }

    private static String words(JSONObject t) {
        if (t == null) return "";
        List<String> out = new ArrayList<>();
        if (t.optBoolean("undervoltage_now")) out.add("Under-voltage right now \u2014 the PSU is too weak.");
        if (t.optBoolean("freq_capped_now")) out.add("CPU frequency is capped right now.");
        if (t.optBoolean("throttled_now")) out.add("CPU is throttle-capped right now.");
        if (t.optBoolean("undervoltage_ever")) out.add("Has brown-out history since boot.");
        if (t.optBoolean("throttled_ever")) out.add("Has throttled since boot.");
        return String.join(" ", out);
    }
}
