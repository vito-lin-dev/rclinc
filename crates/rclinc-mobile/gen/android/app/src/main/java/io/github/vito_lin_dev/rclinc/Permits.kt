package io.github.vito_lin_dev.rclinc

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import android.os.SystemClock
import android.util.Log
import androidx.core.content.edit
import org.json.JSONObject

/** Something the system asks the user about, if it is at least version [since]. */
internal enum class Permit(val key: String, val permission: String, val since: Int) {
    LOCAL_NETWORK("local_network", "android.permission.ACCESS_LOCAL_NETWORK", 37),
    CAMERA("camera", Manifest.permission.CAMERA, 0),
    NOTIFICATIONS("notifications", "android.permission.POST_NOTIFICATIONS", 33),
}

/** What the user has allowed. */
internal class Permits(private val context: Context) {
    /** For which of them the system does not ask any more. Android does not tell that directly. */
    private val refused = context.getSharedPreferences("refused", Context.MODE_PRIVATE)
    private var asked = 0L
    private var wouldExplain = false

    fun describe(): JSONObject {
        val all = JSONObject()
        for (permit in Permit.entries.filter { Build.VERSION.SDK_INT >= it.since }) {
            all.put(permit.key, grant(isGiven(permit), refused.getBoolean(permit.key, false)))
        }
        return all
    }

    fun isGiven(permit: Permit) =
        context.checkSelfPermission(permit.permission) == PackageManager.PERMISSION_GRANTED

    /** Right before the system asks. */
    fun beforeAsking(explains: Boolean) {
        asked = SystemClock.elapsedRealtime()
        wouldExplain = explains
    }

    /** With the answer of the user, or without one. */
    fun afterAsking(permit: Permit, isGiven: Boolean, explains: Boolean) {
        val took = SystemClock.elapsedRealtime() - asked
        Log.i(TAG, "${permit.key}: given $isGiven, explains $wouldExplain $explains, $took ms")
        refused.edit {
            putBoolean(permit.key, isFinal(isGiven, wouldExplain, explains, took))
        }
    }
}

/** The names that `rclinc_ui_model::Grant` has. */
internal fun grant(isGiven: Boolean, isRefused: Boolean) = when {
    isGiven -> "given"
    isRefused -> "refused"
    else -> "open"
}

/** No person answers a question faster, so the system has not even asked. */
private const val TOO_FAST = 300L

/**
 * Whether the system will not ask again. It wants an explanation ([before], [after]) from the first
 * "no" to the second one, and not any more after that.
 */
internal fun isFinal(isGiven: Boolean, before: Boolean, after: Boolean, took: Long) =
    !isGiven && !after && (before || took < TOO_FAST)
