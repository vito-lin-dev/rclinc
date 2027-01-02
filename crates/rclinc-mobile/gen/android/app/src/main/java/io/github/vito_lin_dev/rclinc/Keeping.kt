package io.github.vito_lin_dev.rclinc

import android.app.ActivityManager
import android.app.usage.UsageStatsManager
import android.content.Context
import android.content.Intent
import android.os.PowerManager
import org.json.JSONObject

/** Starts and ends [KeepService]. */
internal class Keeping(private val context: Context, private val notices: Notices) {
    /** What it shows, as long as the user wants it. */
    @Volatile
    var notice: Notice? = null
        private set

    @Volatile
    var isKept = false

    /** Why the system has refused it. */
    @Volatile
    var problem: String? = null

    /** Since Android 12, only an app that the user can see may start it. */
    fun start(notice: Notice, isVisible: Boolean) {
        this.notice = notice
        if (isKept) {
            notices.update(notice)
        } else if (isVisible) {
            appear()
        }
    }

    /** The user can see the app. */
    fun appear() {
        if (notice != null && !isKept) {
            context.startForegroundService(Intent(context, KeepService::class.java))
        }
    }

    fun stop() {
        notice = null
        problem = null
        // A service that has only just been started ends itself. The system would end the whole app
        // if somebody else did that before it has shown its notification.
        if (isKept) {
            context.stopService(Intent(context, KeepService::class.java))
        }
    }

    /** See `Background` in `src/system.rs`. */
    fun describe(): JSONObject {
        val activities = context.getSystemService(ActivityManager::class.java)
        val power = context.getSystemService(PowerManager::class.java)
        val usage = context.getSystemService(UsageStatsManager::class.java)
        return JSONObject()
            .put("kept", isKept)
            .putOpt("problem", problem)
            .put("restricted", activities.isBackgroundRestricted)
            .put("unlimited", power.isIgnoringBatteryOptimizations(context.packageName))
            .put("bucket", bucket(usage.appStandbyBucket))
    }
}

/** How often the system thinks that the app is used. The less, the less it may do. */
internal fun bucket(number: Int) = when {
    number <= UsageStatsManager.STANDBY_BUCKET_ACTIVE -> "now"
    number <= UsageStatsManager.STANDBY_BUCKET_WORKING_SET -> "often"
    number <= UsageStatsManager.STANDBY_BUCKET_FREQUENT -> "sometimes"
    number <= UsageStatsManager.STANDBY_BUCKET_RARE -> "rarely"
    else -> "almost never"
}
