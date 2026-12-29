// SPDX-License-Identifier: GPL-3.0-or-later
package app.zorya.android.ui.theme

import androidx.compose.ui.graphics.Color
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** Zorya, the default look: its night palette as drawn, and Pure black never over it. */
class ZoryaThemeTest {

    @Test
    fun `a fresh install starts in Zorya`() {
        assertEquals("zorya", Appearance().theme)
    }

    @Test
    fun `the night palette is the desktop's, navy and teal`() {
        val p = Tokens.zoryaNight
        assertEquals(Color(0xFF02040B), p.surface)
        assertEquals(Color(0xFF070D1E), p.surfaceContainer)
        assertEquals(Color(0xFF0C1428), p.surfaceContainerHigh)
        assertEquals(Color(0xFF2FD8C8), p.primary)
        assertEquals(Color(0xFFF2F7FF), p.onSurface)
        // Navy, not black: blue above red on every surface.
        for (c in listOf(p.surface, p.surfaceContainerLow, p.surfaceContainer, p.surfaceContainerHigh)) {
            assertTrue("$c is navy", c.blue > c.red)
        }
    }

    @Test
    fun `Pure black never covers Zorya, and the other looks keep theirs`() {
        assertFalse(pureBlack("zorya", dark = true, amoled = true, isBlackSwatch = false))
        assertFalse(pureBlack("zorya", dark = true, amoled = true, isBlackSwatch = true))
        // Graphite and the Black colour keep the generic override, as before.
        assertTrue(pureBlack("graphite", dark = true, amoled = true, isBlackSwatch = false))
        assertTrue(pureBlack("bloom", dark = true, amoled = true, isBlackSwatch = true))
        assertTrue(pureBlack("glass", dark = true, amoled = true, isBlackSwatch = true))
        assertFalse(pureBlack("bloom", dark = true, amoled = true, isBlackSwatch = false))
        assertFalse(pureBlack("graphite", dark = false, amoled = true, isBlackSwatch = false))
        assertFalse(pureBlack("graphite", dark = true, amoled = false, isBlackSwatch = false))
    }
}
