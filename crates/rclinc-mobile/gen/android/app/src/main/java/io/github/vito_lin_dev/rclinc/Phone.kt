package io.github.vito_lin_dev.rclinc

import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.util.Log
import androidx.annotation.Keep
import androidx.core.net.toUri

/**
 * What the part in Rust needs from the system: `src/system.rs`. It calls these functions from any
 * thread. They return what has gone wrong, or nothing.
 */
@Keep
class Phone(private val context: Context) {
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
