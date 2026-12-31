// SPDX-License-Identifier: GPL-3.0-or-later
package app.zorya.android.ui.deck

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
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
        // Both camera switches default to off: no page, and the
        // thumbnail never appears unasked.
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
    fun statusDotIsGreenOnlyForRenderedLiveVideo() {
        assertTrue(cameraLiveIndicatorOn(true, true, PcCameraVideoStatus.Live))
        assertFalse(cameraLiveIndicatorOn(false, true, PcCameraVideoStatus.Live))
        assertFalse(cameraLiveIndicatorOn(true, false, PcCameraVideoStatus.Live))
        assertFalse(cameraLiveIndicatorOn(true, true, PcCameraVideoStatus.Failed))
        assertFalse(cameraLiveIndicatorOn(true, true, PcCameraVideoStatus.Connecting))
    }

    @Test
    fun thumbnailOffsetClampsInsideThePanel() {
        // Default center beside the cards.
        val (x, y) = cameraThumbnailOffset(764f, 340f, 176f, 99f, 885, 650)
        assertEquals(588f, x, 0.01f)
        assertEquals(171.5f, y, 0.01f)
        // Dragged to a corner: the whole thumbnail stays on the panel.
        assertEquals(0f to 0f, cameraThumbnailOffset(764f, 340f, 176f, 99f, 0, 0))
        assertEquals(588f to 241f, cameraThumbnailOffset(764f, 340f, 176f, 99f, 1000, 1000))
        assertEquals(588f to 241f, cameraThumbnailOffset(764f, 340f, 176f, 99f, 4000, 4000))
    }

    @Test
    fun freeWidgetLayoutMergesOverDefaultsAndClamps() {
        val defaults = defaultPanelWidgets(cameraShown = true)
        assertEquals(7, defaults.size)
        assertEquals(WIDGET_CAMERA, defaults.last().id.toInt())
        // Camera on: cards narrow so the camera stands beside them.
        assertEquals(175, defaults.first { it.id.toInt() == 0 }.width.toInt())
        assertEquals(235, defaultPanelWidgets(cameraShown = false)
            .first { it.id.toInt() == 0 }.width.toInt())
        val moved = defaults.last().copy(x = 100u.toUShort(), y = 100u.toUShort())
        val merged = mergedPanelWidgets(
            DefaultDeckPanelConfig.copy(panelWidgets = listOf(moved)),
            cameraShown = true,
        )
        assertEquals(100, merged.last().x.toInt())
        assertEquals(430, merged.first { it.id.toInt() == WIDGET_CLOCK }.width.toInt())
        // Out-of-stage geometry clamps inside.
        val rect = panelWidgetRect(800f, 320f, moved.copy(
            x = 950u.toUShort(), y = 950u.toUShort(),
            width = 240u.toUShort(), height = 450u.toUShort(),
        ))
        assertEquals(608f, rect[0], 0.01f)
        assertEquals(176f, rect[1], 0.01f)
        assertEquals(192f, rect[2], 0.01f)
        assertEquals(144f, rect[3], 0.01f)
    }

    @Test
    fun placeholderSaysConnectingNoCameraUnsupportedDeniedOrError() {
        assertEquals(
            PcCameraPlaceholder.Connecting,
            cameraPlaceholder(PcCameraVideoStatus.Connecting, online = true),
        )
        assertEquals(
            PcCameraPlaceholder.NoCamera,
            cameraPlaceholder(PcCameraVideoStatus.NoCamera, online = true),
        )
        assertEquals(
            PcCameraPlaceholder.Unsupported,
            cameraPlaceholder(PcCameraVideoStatus.Unsupported, online = true),
        )
        assertEquals(
            PcCameraPlaceholder.Denied,
            cameraPlaceholder(PcCameraVideoStatus.Denied, online = true),
        )
        assertEquals(
            PcCameraPlaceholder.Error,
            cameraPlaceholder(PcCameraVideoStatus.Failed, online = true),
        )
        assertEquals(
            PcCameraPlaceholder.Offline,
            cameraPlaceholder(PcCameraVideoStatus.Failed, online = false),
        )
        assertEquals(
            PcCameraPlaceholder.Offline,
            cameraPlaceholder(PcCameraVideoStatus.Connecting, online = false),
        )
    }

    @Test
    fun endedStreamsRetrySlowlyWhenThePcCannotAnswer() {
        // No camera, no access or no video yet: slow retry, so fixing
        // it on the PC brings the page to life without leaving it.
        for (status in listOf(
            PcCameraVideoStatus.NoCamera,
            PcCameraVideoStatus.Unsupported,
            PcCameraVideoStatus.Denied,
        )) {
            assertEquals(5_000L, cameraVideoRetryDelayMs(status))
        }
        assertEquals(2_000L, cameraVideoRetryDelayMs(PcCameraVideoStatus.Failed))
        assertEquals(2_000L, cameraVideoRetryDelayMs(PcCameraVideoStatus.Offline))
    }

    private fun unit(
        keyFrame: Boolean,
        size: Int = 16,
        width: Int = 1280,
        height: Int = 720,
    ) = PcCameraAccessUnit(ByteArray(size), ptsUs = 0, keyFrame, width, height)

    @Test
    fun decodingStartsAndResyncsOnlyFromAKeyframe() {
        val gate = PcCameraAuGate()
        // Inter frames before the first keyframe are dropped.
        assertFalse(gate.accept(unit(keyFrame = false)))
        assertTrue(gate.accept(unit(keyFrame = true)))
        assertTrue(gate.accept(unit(keyFrame = false)))
        // After an overflow the gate waits for a keyframe again.
        gate.awaitKeyframe()
        assertFalse(gate.accept(unit(keyFrame = false)))
        assertTrue(gate.accept(unit(keyFrame = true)))
    }

    @Test
    fun oversizedOrImpossibleUnitsNeverReachTheDecoder() {
        val gate = PcCameraAuGate(maxBytes = 1024)
        assertFalse(gate.accept(unit(keyFrame = true, size = 0)))
        assertFalse(gate.accept(unit(keyFrame = true, size = 1025)))
        assertFalse(gate.accept(unit(keyFrame = true, width = CAMERA_VIDEO_MAX_SIDE + 1)))
        assertFalse(gate.accept(unit(keyFrame = true, height = -1)))
        // Refused units do not open the gate for inter frames.
        assertFalse(gate.accept(unit(keyFrame = false)))
        assertTrue(gate.accept(unit(keyFrame = true, size = 1024)))
    }

    @Test
    fun codecConfigSplitsOffAKeyframe() {
        val sps = byteArrayOf(0, 0, 0, 1, 0x67, 0x42, 0x00)
        val pps = byteArrayOf(0, 0, 1, 0x68, 0xCE.toByte())
        val idr = byteArrayOf(0, 0, 0, 1, 0x65, 0x88.toByte(), 0x84.toByte())
        val split = splitH264CodecConfig(sps + pps + idr)
        assertArrayEquals(sps + pps, split!!.first)
        assertArrayEquals(idr, split.second)
        // No parameter sets, or only one of them: fed as it arrived.
        assertNull(splitH264CodecConfig(idr))
        assertNull(splitH264CodecConfig(sps + idr))
        assertNull(splitH264CodecConfig(ByteArray(0)))
    }

    @Test
    fun pageFitsWithoutCroppingAndThumbnailCropFills() {
        // 16:9 video in a tall page: full width, letterboxed height.
        val (fitWidth, fitHeight) = cameraFitSize(1080f, 2400f, 1280, 720)
        assertEquals(1080f, fitWidth, 0.01f)
        assertEquals(607.5f, fitHeight, 0.01f)
        // Unknown size fills the page until the first unit says more.
        assertEquals(1080f to 2400f, cameraFitSize(1080f, 2400f, 0, 0))
        // 4:3 video in a 16:9 thumbnail: scale height past the view.
        val (scaleX, scaleY) = cameraCropScales(640, 360, 640, 480)
        assertEquals(1f, scaleX, 0.001f)
        assertEquals(4f / 3f, scaleY, 0.001f)
        assertEquals(1f to 1f, cameraCropScales(640, 360, 0, 0))
    }

    @Test
    fun thumbnailAsksForTheSubStreamAndPageForTheMain() {
        // The PC picks its camera's stream by these ceilings: a
        // thumbnail-sized ask gets the sub-stream, the page the main.
        val thumbnail = cameraVideoOptions(PcCameraVideoQuality.Thumbnail)
        assertEquals(640u, thumbnail.maxWidth)
        assertEquals(360u, thumbnail.maxHeight)
        val page = cameraVideoOptions(PcCameraVideoQuality.Page)
        assertEquals(1920u, page.maxWidth)
        assertEquals(1080u, page.maxHeight)
    }

    @Test
    fun aFailedLiveStartSaysWhyAndAnAcceptedOneStaysConnecting() {
        assertNull(cameraVideoStatus(app.zorya.android.core.Core.PcCameraResult.Ok))
        assertEquals(
            PcCameraVideoStatus.Unsupported,
            cameraVideoStatus(app.zorya.android.core.Core.PcCameraResult.Unsupported),
        )
        assertEquals(
            PcCameraVideoStatus.NoCamera,
            cameraVideoStatus(app.zorya.android.core.Core.PcCameraResult.NoCamera),
        )
        assertEquals(
            PcCameraVideoStatus.Denied,
            cameraVideoStatus(app.zorya.android.core.Core.PcCameraResult.Denied),
        )
        assertEquals(
            PcCameraVideoStatus.Offline,
            cameraVideoStatus(app.zorya.android.core.Core.PcCameraResult.Offline),
        )
        assertEquals(
            PcCameraVideoStatus.Failed,
            cameraVideoStatus(app.zorya.android.core.Core.PcCameraResult.Failed),
        )
    }

    @Test
    fun pinchZoomClampsBetweenOneAndSix() {
        // A huge pinch stops at 6x, a huge pinch-out at exactly 1x,
        // recentered: the fitted picture the pager swipe expects.
        val zoomedIn = cameraZoomTransformed(
            PcCameraZoom(), 0f, 0f, 0f, 0f, zoomChange = 100f,
            contentWidth = 1000f, contentHeight = 500f,
            viewportWidth = 1000f, viewportHeight = 500f,
        )
        assertEquals(6f, zoomedIn.scale, 0.001f)
        assertFalse(PcCameraZoom().isZoomed)
        assertTrue(zoomedIn.isZoomed)
        val zoomedOut = cameraZoomTransformed(
            PcCameraZoom(scale = 3f, offsetX = 200f, offsetY = 100f),
            0f, 0f, 0f, 0f, zoomChange = 0.01f,
            contentWidth = 1000f, contentHeight = 500f,
            viewportWidth = 1000f, viewportHeight = 500f,
        )
        assertEquals(PcCameraZoom(), zoomedOut)
        // A broken factor or scale never poisons the picture.
        assertEquals(
            PcCameraZoom(),
            cameraZoomClamped(PcCameraZoom(scale = Float.NaN), 1000f, 500f, 1000f, 500f),
        )
        val nanStep = cameraZoomTransformed(
            PcCameraZoom(scale = 2f), 0f, 0f, Float.NaN, 0f, zoomChange = Float.NaN,
            contentWidth = 1000f, contentHeight = 500f,
            viewportWidth = 1000f, viewportHeight = 500f,
        )
        assertEquals(2f, nanStep.scale, 0.001f)
        assertEquals(0f, nanStep.offsetX, 0.001f)
    }

    @Test
    fun pinchKeepsThePointUnderTheFingers() {
        // Pinching 2x around a point right of center: that point
        // stays put, so the picture shifts left by the same amount.
        val zoomed = cameraZoomTransformed(
            PcCameraZoom(), centroidX = 250f, centroidY = 0f, 0f, 0f,
            zoomChange = 2f,
            contentWidth = 1000f, contentHeight = 1000f,
            viewportWidth = 1000f, viewportHeight = 1000f,
        )
        assertEquals(2f, zoomed.scale, 0.001f)
        assertEquals(-250f, zoomed.offsetX, 0.001f)
        assertEquals(0f, zoomed.offsetY, 0.001f)
        // The centroid also dragging adds its movement on top.
        val dragged = cameraZoomTransformed(
            PcCameraZoom(), centroidX = 250f, centroidY = 0f, panX = 40f, panY = -30f,
            zoomChange = 2f,
            contentWidth = 1000f, contentHeight = 1000f,
            viewportWidth = 1000f, viewportHeight = 1000f,
        )
        assertEquals(-210f, dragged.offsetX, 0.001f)
        assertEquals(-30f, dragged.offsetY, 0.001f)
    }

    @Test
    fun panClampsAtThePictureEdges() {
        // 2x in a box the picture exactly fills: half the box of
        // travel each way, and no gap ever shows at an edge.
        val panned = cameraZoomTransformed(
            PcCameraZoom(scale = 2f), 0f, 0f, panX = 900f, panY = -900f,
            zoomChange = 1f,
            contentWidth = 1000f, contentHeight = 500f,
            viewportWidth = 1000f, viewportHeight = 500f,
        )
        assertEquals(500f, panned.offsetX, 0.001f)
        assertEquals(-250f, panned.offsetY, 0.001f)
        // A drag at 1x goes nowhere: one finger belongs to the pager
        // swipe or the thumbnail tap until a pinch zooms in.
        val fitted = cameraZoomTransformed(
            PcCameraZoom(), 0f, 0f, panX = 300f, panY = 300f,
            zoomChange = 1f,
            contentWidth = 1000f, contentHeight = 500f,
            viewportWidth = 1000f, viewportHeight = 500f,
        )
        assertEquals(PcCameraZoom(), fitted)
    }

    @Test
    fun letterboxedPicturePansOnlyWhereItOverflows() {
        // The page letterboxes 16:9 in a taller box; at 1.5x the
        // width overflows (pan travel) but the height still fits, so
        // that axis stays centered instead of showing a gap.
        val clamped = cameraZoomClamped(
            PcCameraZoom(scale = 1.5f, offsetX = 900f, offsetY = 900f),
            contentWidth = 1000f, contentHeight = 500f,
            viewportWidth = 1000f, viewportHeight = 1000f,
        )
        assertEquals(250f, clamped.offsetX, 0.001f)
        assertEquals(0f, clamped.offsetY, 0.001f)
        // Unknown sizes (no frame yet) keep the scale, drop the pan.
        val unknown = cameraZoomClamped(
            PcCameraZoom(scale = 3f, offsetX = 100f, offsetY = 100f),
            contentWidth = 0f, contentHeight = 0f,
            viewportWidth = 1000f, viewportHeight = 1000f,
        )
        assertEquals(PcCameraZoom(scale = 3f), unknown)
    }

    @Test
    fun unavailableSourceSaysUnsupportedInsteadOfLoadingForever() {
        var recorded: PcCameraVideoStatus? = null
        val session = UnavailablePcCameraVideoSource.start(
            deviceId = "pc-1",
            quality = PcCameraVideoQuality.Page,
            sink = object : PcCameraVideoSink {
                override fun onAccessUnit(unit: PcCameraAccessUnit) = Unit
                override fun onStatus(status: PcCameraVideoStatus) {
                    recorded = status
                }
            },
        )
        assertEquals(PcCameraVideoStatus.Unsupported, recorded)
        // Stopping is idempotent.
        session.stop()
        session.stop()
    }
}
