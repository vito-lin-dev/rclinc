package io.github.vito_lin_dev.rclinc.tester

import android.content.ContentProvider
import android.content.ContentValues
import android.graphics.Bitmap
import android.net.Uri
import android.os.ParcelFileDescriptor
import java.io.ByteArrayOutputStream
import java.io.IOException
import kotlin.random.Random

internal class Picture(val bytes: ByteArray, val type: String) {
    fun hash() = hash(bytes)

    companion object {
        /** Something that no compression makes small, and that is different each time. */
        fun make(kind: String): Picture {
            val (width, height) = when (kind) {
                "small" -> 320 to 240
                "photo" -> 1600 to 1200
                "large" -> 4000 to 3000
                else -> error("does not know $kind")
            }
            val pixels = IntArray(width * height) { Random.nextInt() or (0xff shl 24) }
            val bitmap = Bitmap.createBitmap(pixels, width, height, Bitmap.Config.ARGB_8888)
            val format = when (kind) {
                "small" -> Bitmap.CompressFormat.PNG
                else -> Bitmap.CompressFormat.JPEG
            }
            val bytes = ByteArrayOutputStream()
            bitmap.compress(format, 90, bytes)
            val type = if (kind == "small") "image/png" else "image/jpeg"
            return Picture(bytes.toByteArray(), type)
        }
    }
}

/** Gives the last image to those who were allowed to read it. */
class TesterProvider : ContentProvider() {
    override fun onCreate() = true

    override fun getType(uri: Uri) = current?.type

    override fun openFile(uri: Uri, mode: String): ParcelFileDescriptor {
        val picture = checkNotNull(current)
        return openPipeHelper(uri, picture.type, null, picture.bytes) { output, _, _, _, bytes ->
            try {
                ParcelFileDescriptor.AutoCloseOutputStream(output).use { it.write(bytes) }
            } catch (_: IOException) {
                // Nobody reads any more.
            }
        }
    }

    override fun query(
        uri: Uri,
        projection: Array<String>?,
        selection: String?,
        selectionArgs: Array<String>?,
        sortOrder: String?,
    ) = null

    override fun insert(uri: Uri, values: ContentValues?) = null

    override fun update(
        uri: Uri,
        values: ContentValues?,
        selection: String?,
        selectionArgs: Array<String>?,
    ) = 0

    override fun delete(uri: Uri, selection: String?, selectionArgs: Array<String>?) = 0

    internal companion object {
        @Volatile
        private var current: Picture? = null

        fun offer(picture: Picture): Uri {
            current = picture
            return Uri.parse("content://${TesterProvider::class.java.`package`!!.name}/image")
        }
    }
}
