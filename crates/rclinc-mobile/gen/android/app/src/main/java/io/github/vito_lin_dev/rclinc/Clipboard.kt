package io.github.vito_lin_dev.rclinc

import android.content.ClipData
import android.content.ClipDescription
import android.content.ClipboardManager
import android.content.Context
import android.net.Uri
import android.os.PersistableBundle
import android.util.Log
import org.json.JSONObject

/** What `src/clipboard.rs` needs to know and do. Nothing here is ever logged. */
internal class Clipboard(private val context: Context) {
    private val manager = context.getSystemService(ClipboardManager::class.java)

    fun write(text: String, mark: String) {
        PictureProvider.forget()
        put(ClipData.newPlainText("rclinc", text), mark)
    }

    fun write(png: ByteArray, mark: String) {
        val address = PictureProvider.keep(png, "${context.packageName}.picture")
        put(ClipData("rclinc", arrayOf("image/png"), ClipData.Item(address)), mark)
    }

    private fun put(clip: ClipData, mark: String) {
        clip.description.extras = PersistableBundle().apply { putString(MARK, mark) }
        manager.setPrimaryClip(clip)
    }

    /** See `Glance` in `src/system.rs`. Android tells nobody about this, because it reads nothing. */
    fun glance(isVisible: Boolean, isFocused: Boolean): JSONObject {
        val about = if (isFocused) manager.primaryClipDescription else null
        val mark = about?.extras?.getString(MARK)
        if (about != null && mark == null) {
            PictureProvider.forget()
        }
        return JSONObject()
            .put("now", System.currentTimeMillis())
            .put("is_visible", isVisible)
            .put("is_focused", isFocused)
            .putOpt("clip", about?.kind())
            .putOpt("copied", about?.timestamp)
            .putOpt("mark", mark)
    }

    /** Reads it. Since Android 12, the system tells the user. */
    fun read(): Copied {
        // The tests look for this.
        Log.i(TAG, "the clipboard is read")
        val clip = manager.primaryClip
        val about = clip?.description
        val item = clip?.takeIf { it.itemCount > 0 }?.getItemAt(0)
        return Copied(
            kind = about?.kind(),
            text = item?.text?.toString(),
            picture = item?.uri,
            time = about?.timestamp,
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

/** One of the names of `rclinc_ui_model::Clip`. */
private fun ClipDescription.kind() = kind((0 until mimeTypeCount).map(::getMimeType), isPrivate())

/** What is in the clipboard. */
internal class Copied(
    val kind: String?,
    private val text: String?,
    private val picture: Uri?,
    val time: Long?,
) {
    /** Where the image is, if it is one and may be sent. */
    val image get() = picture.takeIf { kind == "Image" }

    /** See `Given` in `src/android.rs`. */
    fun parcel() = parcel(
        text = text.takeIf { kind != "Other" },
        isPrivate = kind == "Private",
        copied = time,
        other = kind?.let { "other" },
    )
}

/** The name in `rclinc_ui_model::Clip` for something with these types. */
internal fun kind(types: List<String>, isPrivate: Boolean) = when {
    isPrivate -> "Private"
    types.any { it == "text/plain" || it == "text/html" } -> "Sendable"
    types.any { it.startsWith("image/") } -> "Image"
    else -> "Other"
}

/** What the user wants to send. Without a [text], [other] says what there is instead. */
internal fun parcel(
    text: String?,
    isPrivate: Boolean = false,
    copied: Long? = null,
    other: String? = null,
): JSONObject = JSONObject()
    .putOpt("text", text)
    .putOpt("other", other)
    .put("is_private", isPrivate)
    .putOpt("copied", copied)
