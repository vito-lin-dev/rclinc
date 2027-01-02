package io.github.vito_lin_dev.rclinc

import android.app.Application
import android.content.ClipboardManager
import android.os.Build
import android.provider.Settings
import android.util.Log
import java.io.File

/** Runs the node as long as the process, whether or not there is a window. */
class RclincApp : Application() {
    internal lateinit var phone: Phone
        private set

    override fun onCreate() {
        super.onCreate()
        phone = Phone(this)
        val configuration = resources.configuration
        val chosen = Settings.Global.getString(contentResolver, Settings.Global.DEVICE_NAME)
        val problem = Native.start(
            phone = phone,
            // Backups leave this directory out, whatever they include (S32).
            directory = File(noBackupFilesDir, "rclinc").path,
            device = deviceName(chosen, Build.MODEL),
            locale = configuration.locales[0].toLanguageTag(),
            tablet = isTablet(configuration.smallestScreenWidthDp),
        )
        if (problem != null) {
            Log.e(TAG, problem)
        }
        phone.network.start()
        // Android only tells this while the app is in front.
        getSystemService(ClipboardManager::class.java)
            .addPrimaryClipChangedListener { Native.changed() }
    }
}
