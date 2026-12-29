// SPDX-License-Identifier: GPL-3.0-or-later
package app.nectarlink.android.ui.deck

import app.nectarlink.core.PcProcessLoad
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class PcPanelTest {
    private fun proc(pid: Int, name: String, cpu: Float?, mb: Long) = PcProcessLoad(
        pid = pid.toUInt(),
        name = name,
        cpuPercent = cpu,
        memBytes = (mb * 1_048_576).toULong(),
    )

    @Test
    fun sameNameProcessesFoldIntoOneRow() {
        val groups = groupProcesses(
            listOf(
                proc(1, "Google Chrome", 1.5f, 2_000),
                proc(2, "Google Chrome", 1.0f, 1_600),
                proc(3, "Mintaka", 0.0f, 339),
            ),
        )
        val chrome = groups.single { it.name == "Google Chrome" }
        assertEquals(2, chrome.instances)
        assertEquals(2.5f, chrome.cpuPercent!!, 0.001f)
        assertEquals(3_600L * 1_048_576, chrome.memBytes)
        assertEquals(1, groups.single { it.name == "Mintaka" }.instances)
    }

    @Test
    fun firstReadingHasNoCpuToSum() {
        val groups = groupProcesses(listOf(proc(1, "svchost", null, 100)))
        assertNull(groups.single().cpuPercent)
    }

    @Test
    fun durationsAndSizesReadLikeThePanel() {
        assertEquals("28:50", formatDuration(28 * 60_000L + 50_000L))
        assertEquals("1:02:03", formatDuration(3_723_000L))
        assertEquals("339 MB", formatBytes(339L * 1_048_576))
        // Locale decimal separator aside, GB keeps one decimal: "9.2 GB".
        assertEquals(6, formatBytes(9_882_116_044L).length)
    }

    @Test
    fun mediaPositionMovesOnlyWhilePlaying() {
        assertEquals(
            65_000L,
            mediaPositionMs(
                position = 60_000,
                atElapsedMs = 1_000,
                playing = true,
                durationMs = 120_000,
                nowElapsedMs = 6_000,
            ),
        )
        assertEquals(
            60_000L,
            mediaPositionMs(
                position = 60_000,
                atElapsedMs = 1_000,
                playing = false,
                durationMs = 120_000,
                nowElapsedMs = 6_000,
            ),
        )
        // Never past the end, never negative.
        assertEquals(
            120_000L,
            mediaPositionMs(
                position = 119_000,
                atElapsedMs = 0,
                playing = true,
                durationMs = 120_000,
                nowElapsedMs = 60_000,
            ),
        )
    }
}
