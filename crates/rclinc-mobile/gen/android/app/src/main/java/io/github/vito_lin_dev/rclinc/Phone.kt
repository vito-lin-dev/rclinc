package io.github.vito_lin_dev.rclinc

import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.os.Build
import android.provider.Settings
import android.util.Log
import androidx.annotation.Keep
import androidx.core.net.toUri
import androidx.webkit.WebViewCompat
import java.lang.ref.WeakReference
import java.security.GeneralSecurityException
import java.security.ProviderException
import org.json.JSONObject

/**
 * What the part in Rust needs from the system: `src/system.rs`. It calls these functions from any
 * thread. They return what has gone wrong, or nothing.
 */
@Keep
class Phone(private val context: Context) {
    internal val network = NetworkWatch(context, Native::changed)
    internal val ears = Ears(context)
    internal val permits = Permits(context)

    /** Shows what only a window can show, while there is one. */
    @Volatile
    private var window = WeakReference<MainActivity>(null)

    /** The user has the app in front. */
    internal fun appear(activity: MainActivity) {
        window = WeakReference(activity)
        ears.open()
        Native.changed()
    }

    internal fun disappear() {
        window.clear()
        ears.close()
    }

    fun writeText(text: String): String? = attempt {
        val clipboard = context.getSystemService(ClipboardManager::class.java)
        clipboard.setPrimaryClip(ClipData.newPlainText("rclinc", text))
    }

    @Suppress("UNUSED_PARAMETER")
    fun showNotice(title: String, body: String): String? = "not yet"

    fun openDownloads(): String? = attempt {
        val page = Intent(Intent.ACTION_VIEW, DOWNLOADS.toUri())
        context.startActivity(page.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }

    /** What the user lets this app do. */
    fun openSettings(): String? = attempt {
        val page = Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS)
        page.data = "package:${context.packageName}".toUri()
        context.startActivity(page.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }

    /** Lets the system ask for the [Permit] with this key. */
    fun ask(key: String): String? = attempt {
        val permit = Permit.entries.first { it.key == key }
        val window = checkNotNull(window.get()) { "there is no window" }
        window.runOnUiThread { window.ask(permit) }
    }

    /** Lets the user scan a QR code. The system may ask about the camera before. */
    fun scan(hint: String, cancel: String): String? = attempt {
        val window = checkNotNull(window.get()) { "there is no window" }
        val scanner = ScanActivity.intent(window, hint, cancel)
        window.runOnUiThread { window.askAndOpen(Permit.CAMERA, scanner) }
    }

    /** See `Facts` in `src/system.rs`. */
    fun facts(): String = JSONObject()
        .put("android", Build.VERSION.RELEASE)
        .put("api", Build.VERSION.SDK_INT)
        .put("model", "${Build.MANUFACTURER} ${Build.MODEL}")
        .put("webview", WebViewCompat.getCurrentWebViewPackage(context)?.versionName ?: "")
        .put("key", KeyVault.level())
        .putOpt("network", network.describe())
        .put("camera", ScanActivity.last)
        .put("listens", ears.areOpen)
        .put("permits", permits.describe())
        .toString()

    fun seal(secret: ByteArray): ByteArray = convert { KeyVault.seal(secret) }

    fun unseal(sealed: ByteArray): ByteArray = convert { KeyVault.unseal(sealed) }

    /** Marks the result, or the reason why there is none. */
    private fun convert(work: () -> ByteArray): ByteArray = try {
        "+".toByteArray() + work()
    } catch (problem: KeyVault.Lost) {
        "!${problem.message}".toByteArray()
    } catch (problem: GeneralSecurityException) {
        "?$problem".toByteArray()
    } catch (problem: ProviderException) {
        "?$problem".toByteArray()
    }

    fun log(line: String): String? {
        Log.i(TAG, line)
        return null
    }

    private fun attempt(work: () -> Unit): String? = try {
        work()
        null
    } catch (problem: SecurityException) {
        problem.toString()
    } catch (problem: ActivityNotFoundException) {
        problem.toString()
    } catch (problem: IllegalStateException) {
        problem.toString()
    }

    private companion object {
        /** The only page this app ever opens (S24). */
        const val DOWNLOADS = "https://github.com/vito-lin-dev/rclinc/releases/latest"
    }
}
