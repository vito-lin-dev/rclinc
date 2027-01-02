package io.github.vito_lin_dev.rclinc.tester

import android.app.Activity
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.os.PersistableBundle
import android.util.Log
import java.io.IOException
import java.security.MessageDigest
import kotlin.concurrent.thread

/**
 * Does one thing that another app could do, and writes the result to the log of the system, but
 * never what was copied.
 *
 * `am start -n .../.TesterActivity --es do paste`
 */
class TesterActivity : Activity() {
    private val clipboard get() = getSystemService(ClipboardManager::class.java)
    private val address get() = Uri.parse(intent.getStringExtra("address"))
    private var isDone = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        isDone = savedInstanceState != null
    }

    // Only the app in front may read the clipboard.
    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (!hasFocus || isDone) {
            return
        }
        isDone = true
        when (val what = intent.getStringExtra("do")) {
            "copy" -> copy(ClipData.newPlainText("", intent.getStringExtra("text")))
            "copy_image" -> thread { copy(ClipData.newUri(contentResolver, "", offer())) }
            "paste" -> paste()
            "probe" -> probe()
            "share_image" -> thread { share(offer()) }
            "select" -> select()
            else -> say("does not know $what")
        }
    }

    private fun say(text: String) = Log.i("tester", text)

    private fun copy(clip: ClipData) {
        clip.description.extras = PersistableBundle().apply {
            putBoolean(
                "android.content.extra.IS_SENSITIVE",
                intent.getBooleanExtra("private", false),
            )
        }
        clipboard.setPrimaryClip(clip)
        say("copied")
        finish()
    }

    /** Makes an image and returns its address. */
    private fun offer(): Uri {
        val picture = Picture.make(intent.getStringExtra("kind") ?: "small")
        say("offers ${picture.hash()} ${picture.type}")
        return TesterProvider.offer(picture)
    }

    private fun paste() {
        val item = clipboard.primaryClip?.getItemAt(0)
        val uri = item?.uri
        when {
            uri != null -> thread {
                val bytes = contentResolver.openInputStream(uri)!!.use { it.readBytes() }
                say("pastes an image ${hash(bytes)} from $uri")
                finish()
            }
            item != null -> {
                say("pastes a text ${hash(item.text.toString().toByteArray())}")
                finish()
            }
            else -> say("finds nothing")
        }
    }

    /** Tries to read an address that nobody has given to this app. */
    private fun probe() {
        try {
            val stream = contentResolver.openInputStream(address)
            say(if (stream == null) "is refused: nothing" else "HAS READ IT")
        } catch (problem: SecurityException) {
            say("is refused: ${problem.javaClass.simpleName}")
        } catch (problem: IOException) {
            say("is refused: ${problem.javaClass.simpleName}")
        }
        finish()
    }

    private fun share(image: Uri) {
        val share = Intent(Intent.ACTION_SEND)
            .setClassName(RCLINC, "$RCLINC.SendActivity")
            .setType(contentResolver.getType(image))
            .putExtra(Intent.EXTRA_STREAM, image)
            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        startActivity(share)
    }

    /** Like the menu of a selected text. Some apps take what comes back instead of the text. */
    private fun select() {
        val select = Intent(Intent.ACTION_PROCESS_TEXT)
            .setClassName(RCLINC, "$RCLINC.SendActivity")
            .setType("text/plain")
            .putExtra(Intent.EXTRA_PROCESS_TEXT, intent.getStringExtra("text"))
        startActivityForResult(select, 1)
    }

    @Deprecated("The replacement needs AndroidX.")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        say(if (resultCode == RESULT_CANCELED && data == null) "got nothing back" else "GOT SOMETHING")
        finish()
    }

    private companion object {
        const val RCLINC = "io.github.vito_lin_dev.rclinc"
    }
}

internal fun hash(bytes: ByteArray) =
    MessageDigest.getInstance("SHA-256").digest(bytes).joinToString("") { "%02x".format(it) }
