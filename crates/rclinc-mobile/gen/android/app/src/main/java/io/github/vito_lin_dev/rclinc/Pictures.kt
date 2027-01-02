package io.github.vito_lin_dev.rclinc

import android.content.ContentResolver
import android.graphics.Bitmap
import android.graphics.ColorSpace
import android.graphics.ImageDecoder
import android.net.Uri
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.io.InputStream
import kotlin.math.sqrt

/** An image as rclinc can share it, or why there is none. */
internal sealed interface Loaded {
    /** A PNG file within the limits. */
    class Png(val bytes: ByteArray) : Loaded

    data object TooLarge : Loaded

    data object Unreadable : Loaded
}

/** Reads images of other apps. Everything stays in memory and nothing is ever written (S37). */
internal class Pictures(private val resolver: ContentResolver) {
    /** Files in the format PNG stay as they are if they fit. Everything else becomes one. */
    fun load(uri: Uri, shrink: Boolean): Loaded = try {
        when {
            // Another app could name a file that only rclinc may read.
            uri.scheme != ContentResolver.SCHEME_CONTENT -> Loaded.Unreadable
            shrink -> convert(uri, true)
            else -> asItIs(uri) ?: convert(uri, false)
        }
    } catch (_: IOException) {
        Loaded.Unreadable
    } catch (_: SecurityException) {
        Loaded.Unreadable
    } catch (_: IllegalArgumentException) {
        // That is how the system passes on other problems of the app it is from.
        Loaded.Unreadable
    } catch (_: IllegalStateException) {
        Loaded.Unreadable
    } catch (_: OutOfMemoryError) {
        Loaded.TooLarge
    }

    private fun asItIs(uri: Uri): Loaded? {
        if (resolver.getType(uri) != "image/png") {
            return null
        }
        val bytes = resolver.openInputStream(uri)?.use(::readLimited) ?: return Loaded.TooLarge
        return if (Native.fits(bytes)) Loaded.Png(bytes) else null
    }

    private fun convert(uri: Uri, shrink: Boolean): Loaded {
        var isTooLarge = false
        val source = ImageDecoder.createSource(resolver, uri)
        // This also turns photos as the camera was held.
        val decoded = ImageDecoder.decodeBitmap(source) { decoder, info, _ ->
            decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
            decoder.setTargetColorSpace(ColorSpace.get(ColorSpace.Named.SRGB))
            val (width, height) = info.size.width to info.size.height
            if (shrink) {
                val (smallWidth, smallHeight) = smaller(width, height, ALWAYS_FITS)
                decoder.setTargetSize(smallWidth, smallHeight)
            } else if (width.toLong() * height > MAX_PIXELS || maxOf(width, height) > MAX_SIDE) {
                isTooLarge = true
                decoder.setTargetSize(1, 1)
            }
        }
        if (isTooLarge) {
            return Loaded.TooLarge
        }
        val bitmap = when (decoded.config) {
            Bitmap.Config.ARGB_8888 -> decoded
            else -> decoded.copy(Bitmap.Config.ARGB_8888, false) ?: return Loaded.Unreadable
        }
        val png = Limited()
        val isComplete = bitmap.compress(Bitmap.CompressFormat.PNG, 100, png)
        bitmap.recycle()
        return when {
            png.isFull -> Loaded.TooLarge
            isComplete -> Loaded.Png(png.toByteArray())
            else -> Loaded.Unreadable
        }
    }

    internal companion object {
        /** `MAX_IMAGE_BYTES` and `MAX_IMAGE_SIDE` of `rclinc-core`. */
        const val MAX_BYTES = 16 * 1024 * 1024
        private const val MAX_SIDE = 16_384

        /** Photos with more would need more memory than some phones give, only to be too large. */
        private const val MAX_PIXELS = 24_000_000

        /** So many pixels fit in any case, even if they cannot be compressed at all. */
        private const val ALWAYS_FITS = 4_000_000
    }
}

/** Everything in it, or nothing if that is too much. */
internal fun readLimited(stream: InputStream): ByteArray? {
    val bytes = Limited()
    stream.copyTo(bytes)
    return if (bytes.isFull) null else bytes.toByteArray()
}

/** Keeps as much as rclinc can share and remembers whether there was more. */
private class Limited : ByteArrayOutputStream() {
    var isFull = false
        private set

    override fun write(byte: Int) = write(byteArrayOf(byte.toByte()), 0, 1)

    override fun write(bytes: ByteArray, offset: Int, length: Int) {
        if (isFull || size() + length > Pictures.MAX_BYTES) {
            isFull = true
        } else {
            super.write(bytes, offset, length)
        }
    }
}

/** The largest size of the same shape with at most so many pixels. */
internal fun smaller(width: Int, height: Int, pixels: Int): Pair<Int, Int> {
    val factor = minOf(1.0, sqrt(pixels.toDouble() / (width.toDouble() * height)))
    return maxOf(1, (width * factor).toInt()) to maxOf(1, (height * factor).toInt())
}
