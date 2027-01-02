package io.github.vito_lin_dev.rclinc

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class AboutTest {
    @Test
    fun theNameOfTheUserCounts() {
        assertEquals("My phone", deviceName(" My phone ", "ASUS_AI2202"))
        for (nothing in listOf(null, "", "  ")) {
            assertEquals("ASUS_AI2202", deviceName(nothing, "ASUS_AI2202"))
        }
    }

    @Test
    fun aPhoneIsNoTablet() {
        assertFalse(isTablet(411))
        assertFalse(isTablet(599))
        assertTrue(isTablet(600))
    }
}
