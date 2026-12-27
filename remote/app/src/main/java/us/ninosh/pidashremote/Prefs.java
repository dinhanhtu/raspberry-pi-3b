package us.ninosh.pidashremote;

import android.content.Context;
import android.content.SharedPreferences;

/** The last Wi-Fi address that answered, the public name's password and the meter's look, in private storage. */
final class Prefs {
    private static final String FILE = "pidash_remote";

    private final SharedPreferences prefs;

    Prefs(Context ctx) {
        prefs = ctx.getSharedPreferences(FILE, Context.MODE_PRIVATE);
    }

    String lan() {
        return prefs.getString("lan", null);
    }

    void saveLan(String origin) {
        prefs.edit().putString("lan", origin).apply();
    }

    String user() {
        return prefs.getString("user", null);
    }

    String password() {
        return prefs.getString("password", null);
    }

    boolean hasLogin() {
        return user() != null && password() != null;
    }

    void saveLogin(String user, String password) {
        prefs.edit().putString("user", user).putString("password", password).apply();
    }

    /** The Pi refused the login: forget it so the next start asks again. */
    void clearLogin() {
        prefs.edit().remove("user").remove("password").apply();
    }

    String meterLook() {
        return prefs.getString("meter_look", null);
    }

    void saveMeterLook(String key) {
        prefs.edit().putString("meter_look", key).apply();
    }

    /** How long the meter holds a reading back so it lands with the sound; `fallback` until the person has set it. */
    int meterLagMs(int fallback) {
        return prefs.getInt("meter_lag_ms", fallback);
    }

    void saveMeterLagMs(int ms) {
        prefs.edit().putInt("meter_lag_ms", ms).apply();
    }
}
