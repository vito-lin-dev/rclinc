package io.github.vito_lin_dev.rclinc

import java.io.ByteArrayInputStream
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class PicturesTest {
    @Test
    fun aSmallerCopyKeepsItsShape() {
        assertEquals(640 to 480, smaller(640, 480, 4_000_000))
        val (width, height) = smaller(8_160, 6_144, 4_000_000)
        assertTrue(width.toLong() * height <= 4_000_000)
        assertEquals(8_160.0 / 6_144, width.toDouble() / height, 0.01)
        // Nothing disappears, however narrow it is.
        assertEquals(1, smaller(100_000, 1, 1_000).second)
    }

    @Test
    fun onlyWhatRclincCanShareIsKept() {
        val most = ByteArray(Pictures.MAX_BYTES)
        assertEquals(most.size, readLimited(ByteArrayInputStream(most))?.size)
        assertNull(readLimited(ByteArrayInputStream(ByteArray(most.size + 1))))
    }

    @Test
    fun theTypesSayWhatCanBeSent() {
        assertEquals("Sendable", kind(listOf("text/html", "text/plain"), false))
        assertEquals("Image", kind(listOf("image/jpeg"), false))
        // Apps that copy both mean the text.
        assertEquals("Sendable", kind(listOf("image/png", "text/plain"), false))
        assertEquals("Other", kind(listOf("text/uri-list"), false))
        assertEquals("Private", kind(listOf("text/plain"), true))
    }
}
