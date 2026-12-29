package us.ninosh.pidashremote

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.graphics.drawable.Icon
import android.net.wifi.WifiManager
import android.os.Build
import android.os.IBinder
import android.os.PowerManager
import android.os.SystemClock

/**
 * Keeps the process, the network and the Wi-Fi radio awake while songs are sent, so a batch survives the screen
 * turning off or the app being left. The sending itself stays in [Uploads]; this only holds the locks and shows the
 * notification (with Cancel) that Android requires of a long-running service.
 */
class UploadService : Service() {
    private var wake: PowerManager.WakeLock? = null
    private var wifi: WifiManager.WifiLock? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == CANCEL) {
            cancel?.invoke()
            return START_NOT_STICKY
        }
        val first = notice(this, "Uploading", "", 0f)
        // The type argument is API 29; before it the manifest's type is all there is.
        if (Build.VERSION.SDK_INT >= 29) startForeground(ONGOING, first, ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC)
        else startForeground(ONGOING, first)
        hold()
        return START_NOT_STICKY
    }

    /** Android ends a data-sync service after six hours; stopping the batch cleanly beats a crash. */
    override fun onTimeout(startId: Int, fgsType: Int) {
        cancel?.invoke()
        stopSelf()
    }

    override fun onDestroy() {
        wake?.takeIf { it.isHeld }?.release()
        wifi?.takeIf { it.isHeld }?.release()
        super.onDestroy()
    }

    private fun hold() {
        if (wake != null) return
        // The limit is a backstop: the service stops the locks itself when the batch ends.
        wake = (getSystemService(POWER_SERVICE) as PowerManager).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "pidash:upload")
            .apply { acquire(LOCK_LIMIT_MS) }
        wifi = (applicationContext.getSystemService(WIFI_SERVICE) as WifiManager)
            .createWifiLock(if (Build.VERSION.SDK_INT >= 29) WifiManager.WIFI_MODE_FULL_LOW_LATENCY else WifiManager.WIFI_MODE_FULL_HIGH_PERF, "pidash:upload")
            .apply { acquire() }
    }

    companion object {
        private const val CHANNEL = "uploads"
        private const val ONGOING = 1
        private const val SUMMARY = 2
        private const val CANCEL = "us.ninosh.pidashremote.CANCEL_UPLOAD"
        private const val LOCK_LIMIT_MS = 6 * 3600 * 1000L
        private const val EVERY_MS = 1000L

        /** What the notification's Cancel runs; set while a batch is running. */
        @Volatile private var cancel: (() -> Unit)? = null
        private var last = 0L

        fun start(context: Context, onCancel: () -> Unit) {
            cancel = onCancel
            context.startForegroundService(Intent(context, UploadService::class.java))
        }

        /** Once a second at most: the notification shade does not need every chunk. */
        fun update(context: Context, text: String, detail: String, fraction: Float) {
            val now = SystemClock.uptimeMillis()
            if (now - last < EVERY_MS) return
            last = now
            manager(context).notify(ONGOING, notice(context, text, detail, fraction))
        }

        /** Ends the service and leaves a plain notification saying what the batch came to. */
        fun stop(context: Context, summary: String) {
            cancel = null
            context.stopService(Intent(context, UploadService::class.java))
            val done = Notification.Builder(context, CHANNEL).setSmallIcon(android.R.drawable.stat_sys_upload_done)
                .setContentTitle("Upload finished").setContentText(summary).setAutoCancel(true).setContentIntent(open(context)).build()
            manager(context).notify(SUMMARY, done)
        }

        private fun manager(context: Context): NotificationManager {
            val m = context.getSystemService(NotificationManager::class.java)
            m.createNotificationChannel(NotificationChannel(CHANNEL, "Uploads", NotificationManager.IMPORTANCE_LOW))
            return m
        }

        private fun open(context: Context) = PendingIntent.getActivity(
            context, 0, Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )

        private fun notice(context: Context, text: String, detail: String, fraction: Float): Notification {
            manager(context)
            val stop = PendingIntent.getService(
                context, 1, Intent(context, UploadService::class.java).setAction(CANCEL),
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
            )
            return Notification.Builder(context, CHANNEL).setSmallIcon(android.R.drawable.stat_sys_upload)
                .setContentTitle("Uploading to the Pi").setContentText(text).setSubText(detail.ifEmpty { null })
                .setOngoing(true).setOnlyAlertOnce(true).setProgress(100, (fraction * 100).toInt(), false).setContentIntent(open(context))
                .addAction(Notification.Action.Builder(Icon.createWithResource(context, android.R.drawable.ic_menu_close_clear_cancel), "Cancel", stop).build())
                .build()
        }
    }
}
