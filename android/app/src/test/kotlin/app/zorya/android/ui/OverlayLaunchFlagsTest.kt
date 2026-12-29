// SPDX-License-Identifier: GPL-3.0-or-later
package app.zorya.android.ui

import android.content.Intent
import app.zorya.android.elevated.PairingCodeActivity
import app.zorya.android.mic.MicStartActivity
import app.zorya.android.mirror.MirrorRequests
import app.zorya.android.widget.WidgetMenuActivity
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Translucent and standalone-task helper screens must always exclude themselves
 * from Recents when launched (#1146, #1170) so launchers like MIUI/HyperOS don't
 * leave blank ghost cards behind.
 */
class OverlayLaunchFlagsTest {
    @Test
    fun helperActivitiesExcludeFromRecents() {
        val cases = listOf(
            "MirrorConsentActivity" to MirrorRequests.CONSENT_INTENT_FLAGS,
            "MicStartActivity" to MicStartActivity.LAUNCH_FLAGS,
            "PairingCodeActivity" to PairingCodeActivity.LAUNCH_FLAGS,
            "WidgetMenuActivity" to WidgetMenuActivity.LAUNCH_FLAGS,
            "RingActivity" to RingActivity.LAUNCH_FLAGS,
        )
        for ((name, flags) in cases) {
            assertTrue("$name must set FLAG_ACTIVITY_NEW_TASK", (flags and Intent.FLAG_ACTIVITY_NEW_TASK) != 0)
            assertTrue(
                "$name must set FLAG_ACTIVITY_EXCLUDE_FROM_RECENTS",
                (flags and Intent.FLAG_ACTIVITY_EXCLUDE_FROM_RECENTS) != 0,
            )
        }
    }
}
