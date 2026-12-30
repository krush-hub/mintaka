// SPDX-License-Identifier: GPL-3.0-or-later
package app.zorya.android.ui.deck

import app.zorya.android.core.Core
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class PcCameraTest {
    @Test
    fun cameraPageNeedsTheSwitchAndTheCapability() {
        val on = DefaultDeckPanelConfig.copy(cameraPage = true)
        val off = DefaultDeckPanelConfig.copy(cameraPage = false)
        assertTrue(cameraPageShown(on, hasCapability = true))
        assertFalse(cameraPageShown(on, hasCapability = false))
        assertFalse(cameraPageShown(off, hasCapability = true))
        assertFalse(cameraPageShown(off, hasCapability = false))
        // Both camera switches default to off.
        assertFalse(DefaultDeckPanelConfig.cameraPage)
        assertFalse(DefaultDeckPanelConfig.cameraThumbnail)
    }

    @Test
    fun thumbnailNeedsItsSwitchAndThePageToOpen() {
        val both = DefaultDeckPanelConfig.copy(cameraPage = true, cameraThumbnail = true)
        val thumbnailOnly = DefaultDeckPanelConfig.copy(cameraPage = false, cameraThumbnail = true)
        val pageOnly = DefaultDeckPanelConfig.copy(cameraPage = true, cameraThumbnail = false)
        assertTrue(cameraThumbnailShown(both, hasCapability = true))
        assertFalse(cameraThumbnailShown(both, hasCapability = false))
        // Tapping the thumbnail opens the camera page; without the page
        // there is nowhere to go, so the thumbnail stays out too.
        assertFalse(cameraThumbnailShown(thumbnailOnly, hasCapability = true))
        assertFalse(cameraThumbnailShown(pageOnly, hasCapability = true))
    }

    @Test
    fun pollingPacesThePageAndThumbnailAndRetriesSlowly() {
        assertEquals(500L, CAMERA_PAGE_INTERVAL_MS)
        assertEquals(2_000L, CAMERA_THUMBNAIL_INTERVAL_MS)
        assertEquals(
            CAMERA_PAGE_INTERVAL_MS,
            cameraPollDelayMs(Core.PcCameraResult.Ok, CAMERA_PAGE_INTERVAL_MS),
        )
        assertEquals(
            CAMERA_THUMBNAIL_INTERVAL_MS,
            cameraPollDelayMs(Core.PcCameraResult.Ok, CAMERA_THUMBNAIL_INTERVAL_MS),
        )
        // No camera, no access or an older PC: slow retry, so fixing it
        // on the PC brings the page to life without leaving it.
        for (result in listOf(
            Core.PcCameraResult.NoCamera,
            Core.PcCameraResult.Unsupported,
            Core.PcCameraResult.Denied,
        )) {
            assertEquals(5_000L, cameraPollDelayMs(result, CAMERA_PAGE_INTERVAL_MS))
        }
        assertEquals(2_000L, cameraPollDelayMs(Core.PcCameraResult.Failed, CAMERA_PAGE_INTERVAL_MS))
        assertEquals(2_000L, cameraPollDelayMs(Core.PcCameraResult.Offline, CAMERA_PAGE_INTERVAL_MS))
    }

    @Test
    fun placeholderSaysLoadingNoCameraDeniedOrError() {
        assertEquals(PcCameraPlaceholder.Loading, cameraPlaceholder(null, online = true))
        assertEquals(
            PcCameraPlaceholder.NoCamera,
            cameraPlaceholder(Core.PcCameraResult.NoCamera, online = true),
        )
        assertEquals(
            PcCameraPlaceholder.NoCamera,
            cameraPlaceholder(Core.PcCameraResult.Unsupported, online = true),
        )
        assertEquals(
            PcCameraPlaceholder.Denied,
            cameraPlaceholder(Core.PcCameraResult.Denied, online = true),
        )
        assertEquals(
            PcCameraPlaceholder.Error,
            cameraPlaceholder(Core.PcCameraResult.Failed, online = true),
        )
        assertEquals(
            PcCameraPlaceholder.Offline,
            cameraPlaceholder(Core.PcCameraResult.Failed, online = false),
        )
        assertEquals(PcCameraPlaceholder.Offline, cameraPlaceholder(null, online = false))
    }

    @Test
    fun frameAgeIsHonestOrAbsent() {
        assertEquals(5L, cameraFrameAgeSeconds(frameAtMs = 10_000, nowMs = 15_400))
        assertEquals(0L, cameraFrameAgeSeconds(frameAtMs = 10_000, nowMs = 10_900))
        // No timestamp, a frame from the future, or clocks an hour apart:
        // nothing honest to show.
        assertEquals(null, cameraFrameAgeSeconds(frameAtMs = 0, nowMs = 15_000))
        assertEquals(null, cameraFrameAgeSeconds(frameAtMs = 20_000, nowMs = 15_000))
        assertEquals(null, cameraFrameAgeSeconds(frameAtMs = 10_000, nowMs = 10_000 + 3_601_000))
    }

    @Test
    fun framesOutsideTheProtocolCapAreNotDecoded() {
        assertFalse(cameraFrameAcceptable(0))
        assertTrue(cameraFrameAcceptable(1))
        assertTrue(cameraFrameAcceptable(CAMERA_FRAME_MAX_BYTES))
        assertFalse(cameraFrameAcceptable(CAMERA_FRAME_MAX_BYTES + 1))
    }
}
