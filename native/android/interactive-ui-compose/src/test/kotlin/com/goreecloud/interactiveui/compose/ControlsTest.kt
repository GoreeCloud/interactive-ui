package com.goreecloud.interactiveui.compose

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ControlsTest {
    @Test
    fun numbersAreReadAsPeopleTypeThem() {
        assertEquals(12L, parseNumber(" 12 ", whole = true))
        assertEquals(12.0, parseNumber("12", whole = false))
        assertEquals(-0.5, parseNumber("-,5", whole = false))
        assertEquals(1.0, parseNumber("1.", whole = false))
        // The core refuses a fraction for a whole number and says why.
        assertEquals(1.5, parseNumber("1.5", whole = true))
    }

    @Test
    fun incompleteAndUnusualTextIsNotANumber() {
        for (text in listOf("", "-", ".", "1,000.5", "1.2.3", "1e5", "0x10", "NaN", "Infinity", "12f", "٣")) {
            assertNull(text, parseNumber(text, whole = false))
        }
    }

    @Test
    fun progressAmountsAreShortAndNeverRoundUp() {
        assertEquals(223.4, shorten(223.4375, 100.0), 0.0)
        assertEquals(99.9, shorten(99.96, 100.0), 0.0)
        assertEquals(16.4, shorten(16.4, 100.0), 0.0)
        assertEquals(12.0, shorten(12.0, 100.0), 0.0)
        // A small range needs all of its decimals.
        assertEquals(0.4375, shorten(0.4375, 1.0), 0.0)
    }

    @Test
    fun sliderPositionsKeepToTheirSteps() {
        assertEquals(512.0, snap(500.0, 64.0, 2048.0, 64.0), 0.0)
        assertEquals(0.3, snap(0.31, 0.0, 1.0, 0.1), 0.0)
        assertEquals(0.31, snap(0.31, 0.0, 1.0, null), 0.0)
        // The last step ends before the maximum.
        assertEquals(9.0, snap(10.0, 0.0, 10.0, 3.0), 0.0)
        assertEquals(8.0, snap(10.0, 0.0, 10.0, 4.0), 0.0)
        assertEquals(1.0, snap(-5.0, 1.0, 10.0, 1.0), 0.0)
        assertEquals(2.0, snap(3.0, 2.0, 5.0, 10.0), 0.0)
    }
}
