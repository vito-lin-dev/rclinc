package io.github.vito_lin_dev.rclinc

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Build

/** Title, text and button of a notification. They never say what was copied (S34). */
internal data class Notice(val title: String, val body: String, val button: String)

/** All notifications of this app. */
internal class Notices(private val context: Context) {
    private val manager = context.getSystemService(NotificationManager::class.java)

    /** About devices, such as a new one. A later one takes the place of the one before. */
    fun tell(title: String, body: String) {
        val notice = builder(DEVICES, title, body).setAutoCancel(true).build()
        manager.notify(DEVICES_ID, notice)
    }

    /** Something has arrived that only the user can put into the clipboard. */
    fun offer(notice: Notice) {
        val copy = window(Intent(context, ClipActivity::class.java).setAction(ClipActivity.COPY), 1)
        val shown = builder(ARRIVED, notice.title, notice.body)
            .setContentIntent(copy)
            .setAutoCancel(true)
            .addAction(Notification.Action.Builder(null, notice.button, copy).build())
            .build()
        manager.notify(ARRIVED_ID, shown)
    }

    fun withdraw() = manager.cancel(ARRIVED_ID)

    /** What is there as long as the phone stays connected. Nothing is known right after a start. */
    fun lasting(notice: Notice?): Notification {
        val builder = builder(CONNECTION, notice?.title ?: "rclinc", notice?.body.orEmpty())
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setShowWhen(false)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            builder.setForegroundServiceBehavior(Notification.FOREGROUND_SERVICE_IMMEDIATE)
        }
        notice?.let {
            val stop = Intent(context, KeepService::class.java).setAction(KeepService.STOP)
            val stopping = PendingIntent.getService(context, 0, stop, PendingIntent.FLAG_IMMUTABLE)
            builder.addAction(Notification.Action.Builder(null, it.button, stopping).build())
        }
        return builder.build()
    }

    fun update(notice: Notice) = manager.notify(CONNECTION_ID, lasting(notice))

    private fun builder(channel: Int, title: String, body: String): Notification.Builder {
        val name = context.getString(channel)
        val importance = when (channel) {
            CONNECTION -> NotificationManager.IMPORTANCE_LOW
            else -> NotificationManager.IMPORTANCE_DEFAULT
        }
        val id = context.resources.getResourceEntryName(channel)
        manager.createNotificationChannel(
            NotificationChannel(id, name, importance).apply { setShowBadge(false) },
        )
        return Notification.Builder(context, id)
            .setSmallIcon(R.drawable.ic_small)
            .setColor(context.getColor(R.color.icon_background))
            .setContentTitle(title)
            .setContentText(body)
            .setStyle(Notification.BigTextStyle().bigText(body))
            .setContentIntent(window(Intent(context, MainActivity::class.java), 0))
            // Otherwise, the system puts all of them into one, which hides the buttons and only opens
            // the app.
            .setGroup(id)
    }

    private fun window(intent: Intent, number: Int) =
        PendingIntent.getActivity(context, number, intent, PendingIntent.FLAG_IMMUTABLE)

    internal companion object {
        const val CONNECTION_ID = 1
        private const val ARRIVED_ID = 2
        private const val DEVICES_ID = 3
        private val CONNECTION = R.string.channel_connection
        private val ARRIVED = R.string.channel_arrived
        private val DEVICES = R.string.channel_devices
    }
}
