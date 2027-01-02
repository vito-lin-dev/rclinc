package io.github.vito_lin_dev.rclinc

import android.content.ClipDescription
import android.content.ContentProvider
import android.content.ContentValues
import android.database.Cursor
import android.database.MatrixCursor
import android.net.Uri
import android.os.ParcelFileDescriptor
import android.provider.OpenableColumns
import java.io.FileNotFoundException
import java.io.IOException
import java.security.SecureRandom

/**
 * Gives the image that rclinc has put into the clipboard to the app in which the user pastes it.
 * Android lets that one read it, and nobody else: this is not exported. There is only ever one
 * image, in memory, at an address that nobody can guess (S35, S37).
 */
class PictureProvider : ContentProvider() {
    override fun onCreate() = true

    override fun getType(uri: Uri): String? = find(uri)?.let { PNG }

    override fun getStreamTypes(uri: Uri, filter: String): Array<String>? =
        if (ClipDescription.compareMimeTypes(PNG, filter) && find(uri) != null) arrayOf(PNG) else null

    override fun openFile(uri: Uri, mode: String): ParcelFileDescriptor {
        if (mode != "r") {
            throw FileNotFoundException("only for reading")
        }
        val picture = find(uri) ?: throw FileNotFoundException("not in the clipboard any more")
        return openPipeHelper(uri, PNG, null, picture.bytes) { output, _, _, _, bytes ->
            try {
                ParcelFileDescriptor.AutoCloseOutputStream(output).use { it.write(bytes) }
            } catch (_: IOException) {
                // The other app has read as much as it wants.
            }
        }
    }

    /** Some apps ask for the name and the size before they read anything. */
    override fun query(
        uri: Uri,
        projection: Array<String>?,
        selection: String?,
        selectionArgs: Array<String>?,
        sortOrder: String?,
    ): Cursor? {
        val picture = find(uri) ?: return null
        val columns = projection ?: arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE)
        return MatrixCursor(columns).apply {
            addRow(
                columns.map {
                    when (it) {
                        OpenableColumns.DISPLAY_NAME -> "rclinc.png"
                        OpenableColumns.SIZE -> picture.bytes.size
                        else -> null
                    }
                },
            )
        }
    }

    override fun insert(uri: Uri, values: ContentValues?): Uri? = null

    override fun update(
        uri: Uri,
        values: ContentValues?,
        selection: String?,
        selectionArgs: Array<String>?,
    ) = 0

    override fun delete(uri: Uri, selection: String?, selectionArgs: Array<String>?) = 0

    private class Picture(val address: Uri, val bytes: ByteArray)

    internal companion object {
        private const val PNG = "image/png"

        @Volatile
        private var current: Picture? = null

        private fun find(uri: Uri) = current?.takeIf { it.address == uri }

        /** Keeps the image instead of the one before. Returns its address. */
        fun keep(bytes: ByteArray, authority: String): Uri {
            val secret = ByteArray(16).also { SecureRandom().nextBytes(it) }
            val name = secret.joinToString("") { "%02x".format(it) }
            val address = Uri.Builder().scheme("content").authority(authority).path(name).build()
            current = Picture(address, bytes)
            return address
        }

        /** Something else is in the clipboard now. */
        fun forget() {
            current = null
        }
    }
}
