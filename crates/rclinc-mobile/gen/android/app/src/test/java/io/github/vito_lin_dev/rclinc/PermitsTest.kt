package io.github.vito_lin_dev.rclinc

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class PermitsTest {
    @Test
    fun theNamesAreThoseOfTheModel() {
        assertEquals("given", grant(isGiven = true, isRefused = true))
        assertEquals("refused", grant(isGiven = false, isRefused = true))
        assertEquals("open", grant(isGiven = false, isRefused = false))
    }

    @Test
    fun onlyTheSecondNoIsFinal() {
        val slow = 2_000L
        assertFalse(isFinal(isGiven = false, before = false, after = true, took = slow))
        assertTrue(isFinal(isGiven = false, before = true, after = false, took = slow))
        assertFalse(isFinal(isGiven = true, before = true, after = false, took = slow))
    }

    @Test
    fun anAnswerThatNobodyGaveIsFinal() {
        assertTrue(isFinal(isGiven = false, before = false, after = false, took = 50))
        // The question was put away without an answer.
        assertFalse(isFinal(isGiven = false, before = false, after = false, took = 2_000))
    }
}
