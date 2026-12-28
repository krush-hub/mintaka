// SPDX-License-Identifier: GPL-3.0-or-later
package app.nectarlink.android.audio

/**
 * The PC-speaker cushion, adapted to the link as it behaves right now.
 *
 * The Settings choice (40/100/200 ms, #321) is the floor: playback starts
 * there and never goes below it, so the manual setting keeps meaning what
 * it meant. The low choice is tuned for latency, though, and music over a
 * jittery link (a USB tunnel, busy Wi-Fi) runs the track dry in small
 * clicks. Each time the track runs dry the cushion grows — quickly at
 * first, up to [MAX_MS] — so the refill after a stall gathers more sound
 * and the next small delay is absorbed instead of clicking again. While
 * nothing runs dry it eases back toward the floor a step at a time, so a
 * bad patch costs some delay for a few minutes, not for the session.
 *
 * Pure logic with the clock passed in, so it is unit-testable; calls come
 * from the settings thread, the frame-arrival thread and the audio worker,
 * hence the synchronization.
 */
internal class AdaptiveSpeakerBuffer(floorMs: Int = DEFAULT_FLOOR_MS) {
    /** The Settings choice: where playback starts and the lowest it goes. */
    @Volatile
    var floorMs: Int = floorMs.coerceIn(MIN_MS, MAX_MS)
        private set

    /** The cushion in force right now, in ms. */
    @Volatile
    var effectiveMs: Int = this.floorMs
        private set

    /** When the cushion last grew or eased back; the stability clock. */
    private var lastChangeMs: Long = Long.MIN_VALUE / 2

    /**
     * A new Settings choice takes over at once: the cushion restarts from
     * it and has to earn any growth again.
     */
    @Synchronized
    fun choose(ms: Int) {
        floorMs = ms.coerceIn(MIN_MS, MAX_MS)
        effectiveMs = floorMs
        lastChangeMs = Long.MIN_VALUE / 2
    }

    /** Back to the chosen floor, e.g. when playback stops for good. */
    @Synchronized
    fun reset() {
        effectiveMs = floorMs
        lastChangeMs = Long.MIN_VALUE / 2
    }

    /**
     * The track ran dry [times] times since last seen: grow the cushion.
     * Growth is multiplicative with a minimum step, so one click already
     * buys real headroom (40 → 80 ms) and repeated clicks reach the cap
     * in a handful of stalls instead of dozens.
     */
    @Synchronized
    fun onRanDry(times: Int, nowMs: Long): Int {
        repeat(times.coerceAtLeast(1)) {
            if (effectiveMs >= MAX_MS) return@repeat
            effectiveMs = maxOf(effectiveMs + MIN_GROW_STEP_MS, effectiveMs * 3 / 2)
                .coerceAtMost(MAX_MS)
        }
        lastChangeMs = nowMs
        return effectiveMs
    }

    /**
     * Sound is flowing. After [STABLE_MS] with no dry run, ease the
     * cushion one step back toward the floor and restart the clock, so
     * the return is gradual and a fresh stall stops it immediately.
     */
    @Synchronized
    fun onFlowing(nowMs: Long): Int {
        if (effectiveMs > floorMs && nowMs - lastChangeMs >= STABLE_MS) {
            effectiveMs = maxOf(floorMs, effectiveMs - DECAY_STEP_MS)
            lastChangeMs = nowMs
        }
        return effectiveMs
    }

    companion object {
        const val DEFAULT_FLOOR_MS = 40

        /** Never below the lowest Settings choice. */
        const val MIN_MS = 40

        /** The most cushion adaptation may add: enough for music, bounded delay. */
        const val MAX_MS = 250

        private const val MIN_GROW_STEP_MS = 40
        private const val DECAY_STEP_MS = 20

        /** Quiet time before each step back toward the floor. */
        const val STABLE_MS = 20_000L
    }
}
