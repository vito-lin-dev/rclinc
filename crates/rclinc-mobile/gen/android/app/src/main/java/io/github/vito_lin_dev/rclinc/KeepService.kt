package io.github.vito_lin_dev.rclinc

import android.app.Service
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.IBinder
import android.util.Log

/**
 * Keeps the process running while another app is in front, if the user wants the phone to stay
 * connected (D88). The node itself does not know about this.
 */
class KeepService : Service() {
    private val phone get() = (application as RclincApp).phone

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == STOP) {
            Native.letGo()
            return START_STICKY
        }
        // Without an intent, the system has started this again after ending the process.
        try {
            startForeground(
                Notices.CONNECTION_ID,
                phone.notices.lasting(phone.keeping.notice),
                ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE,
            )
            phone.keeping.isKept = true
            phone.keeping.problem = null
            if (intent != null && phone.keeping.notice == null) {
                stopSelf()
            }
        } catch (problem: IllegalStateException) {
            giveUp(problem)
        } catch (problem: SecurityException) {
            giveUp(problem)
        }
        return START_STICKY
    }

    /** Opening the app tries it again. */
    private fun giveUp(problem: Exception) {
        Log.w(TAG, "cannot stay connected: $problem")
        phone.keeping.problem = problem.javaClass.simpleName
        stopSelf()
    }

    /** Only other kinds of services have a limit, but the system may think of something new. */
    override fun onTimeout(startId: Int, fgsType: Int) {
        phone.keeping.problem = "time limit"
        stopSelf()
    }

    override fun onDestroy() {
        phone.keeping.isKept = false
        super.onDestroy()
    }

    internal companion object {
        const val STOP = "stop"
    }
}
