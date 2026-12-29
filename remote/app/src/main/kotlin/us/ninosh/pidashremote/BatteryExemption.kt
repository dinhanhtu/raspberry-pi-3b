package us.ninosh.pidashremote

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.PowerManager
import android.provider.Settings

private const val FILE = "pidash-battery"
private const val ASKED = "asked"

/**
 * Phone makers (HyperOS above all) slow a background app's network even while its foreground service runs, so an upload
 * freezes when the app is left. The system's own "let it run in the background" prompt is the way out; it is shown once,
 * so a person who says no is not asked again at every upload.
 */
internal fun askToRunInBackground(context: Context) {
    val prefs = context.getSharedPreferences(FILE, Context.MODE_PRIVATE)
    val power = context.getSystemService(PowerManager::class.java)
    if (prefs.getBoolean(ASKED, false) || power.isIgnoringBatteryOptimizations(context.packageName)) return
    prefs.edit().putBoolean(ASKED, true).apply()
    val ask = Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, Uri.parse("package:" + context.packageName))
    try {
        context.startActivity(ask.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    } catch (e: ActivityNotFoundException) {
        // A phone without that screen has nothing to ask.
    }
}
