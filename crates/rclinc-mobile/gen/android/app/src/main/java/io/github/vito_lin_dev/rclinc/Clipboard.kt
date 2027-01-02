package io.github.vito_lin_dev.rclinc

import android.content.ClipData
import android.content.ClipDescription
import android.content.ClipboardManager
import android.content.Context
import android.os.PersistableBundle
import android.util.Log
import org.json.JSONObject

/** What `src/clipboard.rs` needs to know and do. Nothing here is ever logged. */
internal class Clipboard(private val context: Context) {
    private val manager = context.getSystemService(ClipboardManager::class.java)

    fun write(text: String, mark: String) {
        val clip = ClipData.newPlainText("rclinc", text)
        clip.description.extras = PersistableBundle().apply { putString(MARK, mark) }
        manager.setPrimaryClip(clip)
    }

    /** Copies like another app would. Only for tests. */
    fun copyAsOther(text: String, isPrivate: Boolean) {
        val clip = ClipData.newPlainText("", text)
        clip.description.extras = PersistableBundle().apply { putBoolean(SENSITIVE, isPrivate) }
        manager.setPrimaryClip(clip)
    }

    /** See `Glance` in `src/system.rs`. Android tells nobody about this, because it reads nothing. */
    fun glance(isVisible: Boolean, isFocused: Boolean): JSONObject {
        val about = if (isFocused) manager.primaryClipDescription else null
        return JSONObject()
            .put("now", System.currentTimeMillis())
            .put("is_visible", isVisible)
            .put("is_focused", isFocused)
            .putOpt("clip", about?.let { kind(it.isPrivate(), it.hasText()) })
            .putOpt("copied", about?.timestamp)
            .putOpt("mark", about?.extras?.getString(MARK))
    }

    /** Reads it. Since Android 12, the system tells the user. See `Parcel` in `src/send.rs`. */
    fun read(): JSONObject {
        // The tests look for this.
        Log.i(TAG, "the clipboard is read")
        val clip = manager.primaryClip
        return parcel(
            text = clip?.takeIf { it.itemCount > 0 }?.getItemAt(0)?.text?.toString(),
            isPrivate = clip?.description?.isPrivate() == true,
            copied = clip?.description?.timestamp,
            hasOther = clip != null,
        )
    }

    private companion object {
        /** Makes what rclinc has written known again. It says nothing about the content. */
        const val MARK = "io.github.vito_lin_dev.rclinc.mark"
    }
}

/** `ClipDescription.EXTRA_IS_SENSITIVE`, which apps also use before Android 13. */
private const val SENSITIVE = "android.content.extra.IS_SENSITIVE"

/** Whether the app it is from wants nobody to keep it (S5). */
internal fun ClipDescription.isPrivate() = extras?.getBoolean(SENSITIVE) == true

private fun ClipDescription.hasText() = (0 until mimeTypeCount).any {
    ClipDescription.compareMimeTypes(getMimeType(it), "text/*")
}

/** The names that `rclinc_ui_model::Clip` has. */
internal fun kind(isPrivate: Boolean, canBeSent: Boolean) = when {
    isPrivate -> "Private"
    canBeSent -> "Sendable"
    else -> "Other"
}

/** What the user wants to send. */
internal fun parcel(
    text: String?,
    isPrivate: Boolean,
    copied: Long?,
    hasOther: Boolean,
): JSONObject = JSONObject()
    .putOpt("text", text)
    .put("has_other", hasOther)
    .put("is_private", isPrivate)
    .putOpt("copied", copied)
