// SPDX-License-Identifier: GPL-3.0-or-later
package app.zorya.android.ui.deck

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class DeckShowPageTest {
    @Test
    fun namedPagesLandWhereTheySitInThePager() {
        val kinds = listOf("panel", "processes", "camera")
        assertEquals(0, deckShowPageIndex("panel", kinds, tilePageCount = 2))
        assertEquals(1, deckShowPageIndex("processes", kinds, tilePageCount = 2))
        // A motion alert's destination, even from the panel page.
        assertEquals(2, deckShowPageIndex("camera", kinds, tilePageCount = 2))
        // Buttons are the first tile page, after the panel kinds.
        assertEquals(3, deckShowPageIndex("buttons", kinds, tilePageCount = 2))
        assertEquals(0, deckShowPageIndex("buttons", emptyList(), tilePageCount = 1))
    }

    @Test
    fun noDestinationOrMissingPageGoesNowhere() {
        val kinds = listOf("panel", "processes")
        assertNull(deckShowPageIndex("", kinds, tilePageCount = 1))
        assertNull(deckShowPageIndex("elsewhere", kinds, tilePageCount = 1))
        // The camera page isn't in this pager yet: the ask waits for it
        // instead of landing on a wrong page.
        assertNull(deckShowPageIndex("camera", kinds, tilePageCount = 1))
        assertNull(deckShowPageIndex("buttons", kinds, tilePageCount = 0))
    }
}
