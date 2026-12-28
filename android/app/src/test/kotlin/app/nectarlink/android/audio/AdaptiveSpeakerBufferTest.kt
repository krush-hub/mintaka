// SPDX-License-Identifier: GPL-3.0-or-later
package app.nectarlink.android.audio

import org.junit.Assert.assertEquals
import org.junit.Test

class AdaptiveSpeakerBufferTest {
    @Test
    fun startsAtTheChosenBuffer() {
        assertEquals(40, AdaptiveSpeakerBuffer().effectiveMs)
        assertEquals(100, AdaptiveSpeakerBuffer(100).effectiveMs)
        assertEquals(200, AdaptiveSpeakerBuffer(200).effectiveMs)
    }

    @Test
    fun runningDryGrowsFastUpToTheCap() {
        val cushion = AdaptiveSpeakerBuffer(40)
        // One click already buys real headroom for music.
        assertEquals(80, cushion.onRanDry(1, nowMs = 0))
        assertEquals(120, cushion.onRanDry(1, nowMs = 1_000))
        assertEquals(180, cushion.onRanDry(1, nowMs = 2_000))
        assertEquals(250, cushion.onRanDry(1, nowMs = 3_000))
        // The cap bounds the delay adaptation can add.
        assertEquals(250, cushion.onRanDry(5, nowMs = 4_000))
    }

    @Test
    fun severalDryRunsAtOnceGrowSeveralSteps() {
        val cushion = AdaptiveSpeakerBuffer(40)
        assertEquals(120, cushion.onRanDry(2, nowMs = 0))
    }

    @Test
    fun aHighChoiceStillHasRoomToGrow() {
        val cushion = AdaptiveSpeakerBuffer(200)
        assertEquals(250, cushion.onRanDry(1, nowMs = 0))
    }

    @Test
    fun stableFlowEasesBackToTheFloorOneStepAtATime() {
        val cushion = AdaptiveSpeakerBuffer(40)
        cushion.onRanDry(4, nowMs = 0)
        assertEquals(250, cushion.effectiveMs)
        // Not yet: the quiet spell has to last.
        assertEquals(250, cushion.onFlowing(nowMs = AdaptiveSpeakerBuffer.STABLE_MS - 1))
        assertEquals(230, cushion.onFlowing(nowMs = AdaptiveSpeakerBuffer.STABLE_MS))
        // Each further step needs its own quiet spell.
        assertEquals(230, cushion.onFlowing(nowMs = AdaptiveSpeakerBuffer.STABLE_MS + 1))
        var now = AdaptiveSpeakerBuffer.STABLE_MS
        while (cushion.effectiveMs > 40) {
            now += AdaptiveSpeakerBuffer.STABLE_MS
            cushion.onFlowing(now)
        }
        // And never below the choice.
        assertEquals(40, cushion.onFlowing(now + AdaptiveSpeakerBuffer.STABLE_MS * 10))
    }

    @Test
    fun aFreshStallStopsTheReturnAndGrowsAgain() {
        val cushion = AdaptiveSpeakerBuffer(40)
        cushion.onRanDry(4, nowMs = 0)
        cushion.onFlowing(nowMs = AdaptiveSpeakerBuffer.STABLE_MS)
        assertEquals(230, cushion.effectiveMs)
        assertEquals(250, cushion.onRanDry(1, nowMs = AdaptiveSpeakerBuffer.STABLE_MS + 1))
        // The stability clock restarted with the stall.
        assertEquals(250, cushion.onFlowing(nowMs = AdaptiveSpeakerBuffer.STABLE_MS * 2))
    }

    @Test
    fun changingTheChoiceRestartsFromIt() {
        val cushion = AdaptiveSpeakerBuffer(40)
        cushion.onRanDry(4, nowMs = 0)
        assertEquals(250, cushion.effectiveMs)
        cushion.choose(100)
        assertEquals(100, cushion.floorMs)
        assertEquals(100, cushion.effectiveMs)
        // Growth has to be earned again from the new floor.
        assertEquals(150, cushion.onRanDry(1, nowMs = 1_000))
    }

    @Test
    fun resetReturnsToTheChoice() {
        val cushion = AdaptiveSpeakerBuffer(40)
        cushion.onRanDry(4, nowMs = 0)
        cushion.reset()
        assertEquals(40, cushion.effectiveMs)
    }
}
