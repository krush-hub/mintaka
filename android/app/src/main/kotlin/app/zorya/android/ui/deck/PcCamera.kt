// SPDX-License-Identifier: GPL-3.0-or-later
package app.zorya.android.ui.deck

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.changedToUp
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.zorya.android.R
import app.zorya.android.core.Device
import app.zorya.android.ui.icons.NectarIcons
import app.zorya.core.DeckPanelConfig
import kotlin.math.hypot

/**
 * The Deck's camera page and its optional panel thumbnail: live H.264
 * video from a camera the PC can see (see [PcCameraVideoSource]),
 * streamed and hardware-decoded only while the page or the thumbnail
 * is the Deck's current page and the app is in the foreground.
 * Nothing is streamed, decoded or sampled otherwise.
 *
 * Both are opt-in twice over, chosen on the PC: the page exists only
 * when `panel.cameraPage` is on and the PC offers the `pc.camera`
 * capability (it only does while a camera is configured there), and
 * the thumbnail only when `panel.cameraThumbnail` is also on. Both
 * switches default to off, so the thumbnail never appears unasked.
 */

/** The capability a PC offers only while it has a camera configured. */
internal const val PC_CAMERA_CAPABILITY = "pc.camera"

/** Whether the camera page stands in the Deck pager for this PC. */
internal fun cameraPageShown(config: DeckPanelConfig, hasCapability: Boolean): Boolean =
    config.cameraPage && hasCapability

/**
 * Whether the panel carries the camera thumbnail. It also needs the
 * camera page: tapping the thumbnail opens that page, so a thumbnail
 * with nowhere to go is not shown.
 */
internal fun cameraThumbnailShown(config: DeckPanelConfig, hasCapability: Boolean): Boolean =
    config.cameraThumbnail && cameraPageShown(config, hasCapability)

/** Green only for a rendered live frame; every other state is red. */
internal fun cameraLiveIndicatorOn(
    online: Boolean,
    hasFrame: Boolean,
    status: PcCameraVideoStatus,
): Boolean = online && hasFrame && status == PcCameraVideoStatus.Live

/**
 * Top-left offset for a thumbnail whose center is stored in permille
 * of the panel's inner size, clamped so the whole thumbnail stays on
 * the panel wherever the PC preview dragged it.
 */
internal fun cameraThumbnailOffset(
    panelWidth: Float,
    panelHeight: Float,
    thumbnailWidth: Float,
    thumbnailHeight: Float,
    centerXPermille: Int,
    centerYPermille: Int,
): Pair<Float, Float> {
    val centerX = panelWidth * centerXPermille.coerceIn(0, 1000) / 1000f
    val centerY = panelHeight * centerYPermille.coerceIn(0, 1000) / 1000f
    return (centerX - thumbnailWidth / 2f).coerceIn(0f, maxOf(0f, panelWidth - thumbnailWidth)) to
        (centerY - thumbnailHeight / 2f).coerceIn(0f, maxOf(0f, panelHeight - thumbnailHeight))
}

/** Pinch zoom limits for the live video, page and thumbnail alike. */
internal const val CAMERA_ZOOM_MIN = 1f
internal const val CAMERA_ZOOM_MAX = 6f

/**
 * How far the live video is zoomed and panned. The offsets are the
 * translation applied after scaling about the content's center, so a
 * content point `q` (relative to the viewport center) lands at
 * `scale * q + offset` on screen. The default is the fitted picture.
 */
internal data class PcCameraZoom(
    val scale: Float = CAMERA_ZOOM_MIN,
    val offsetX: Float = 0f,
    val offsetY: Float = 0f,
) {
    val isZoomed: Boolean get() = scale > CAMERA_ZOOM_MIN
}

/**
 * [zoom] brought inside its limits for a [contentWidth] x
 * [contentHeight] picture shown in a [viewportWidth] x
 * [viewportHeight] box: the scale clamps to 1x-6x, and the pan
 * clamps so the scaled picture never leaves a gap at an edge it
 * could cover (an axis the scaled picture still fits inside stays
 * centered). At 1x the offsets are always zero: the fitted picture.
 */
internal fun cameraZoomClamped(
    zoom: PcCameraZoom,
    contentWidth: Float,
    contentHeight: Float,
    viewportWidth: Float,
    viewportHeight: Float,
): PcCameraZoom {
    val scale = if (zoom.scale.isFinite()) {
        zoom.scale.coerceIn(CAMERA_ZOOM_MIN, CAMERA_ZOOM_MAX)
    } else {
        CAMERA_ZOOM_MIN
    }
    if (scale <= CAMERA_ZOOM_MIN || contentWidth <= 0f || contentHeight <= 0f ||
        viewportWidth <= 0f || viewportHeight <= 0f
    ) {
        return PcCameraZoom(scale)
    }
    val maxOffsetX = maxOf(0f, (contentWidth * scale - viewportWidth) / 2f)
    val maxOffsetY = maxOf(0f, (contentHeight * scale - viewportHeight) / 2f)
    return PcCameraZoom(
        scale = scale,
        offsetX = if (zoom.offsetX.isFinite()) {
            zoom.offsetX.coerceIn(-maxOffsetX, maxOffsetX)
        } else {
            0f
        },
        offsetY = if (zoom.offsetY.isFinite()) {
            zoom.offsetY.coerceIn(-maxOffsetY, maxOffsetY)
        } else {
            0f
        },
    )
}

/**
 * One pinch/pan step from [current]: the scale multiplies by
 * [zoomChange] (1 for a plain drag) and the content point under the
 * fingers' centroid stays under it as it moves by ([panX], [panY]).
 * [centroidX]/[centroidY] are relative to the viewport center.
 * Pinching back to 1x recenters exactly.
 */
internal fun cameraZoomTransformed(
    current: PcCameraZoom,
    centroidX: Float,
    centroidY: Float,
    panX: Float,
    panY: Float,
    zoomChange: Float,
    contentWidth: Float,
    contentHeight: Float,
    viewportWidth: Float,
    viewportHeight: Float,
): PcCameraZoom {
    val base = cameraZoomClamped(
        current, contentWidth, contentHeight, viewportWidth, viewportHeight,
    )
    val factor = if (zoomChange.isFinite() && zoomChange > 0f) zoomChange else 1f
    val scale = (base.scale * factor).coerceIn(CAMERA_ZOOM_MIN, CAMERA_ZOOM_MAX)
    if (scale <= CAMERA_ZOOM_MIN) return PcCameraZoom()
    val safePanX = if (panX.isFinite()) panX else 0f
    val safePanY = if (panY.isFinite()) panY else 0f
    val safeCentroidX = if (centroidX.isFinite()) centroidX else 0f
    val safeCentroidY = if (centroidY.isFinite()) centroidY else 0f
    // The content point under the centroid, before this step.
    val pointX = (safeCentroidX - base.offsetX) / base.scale
    val pointY = (safeCentroidY - base.offsetY) / base.scale
    return cameraZoomClamped(
        PcCameraZoom(
            scale = scale,
            offsetX = safeCentroidX + safePanX - scale * pointX,
            offsetY = safeCentroidY + safePanY - scale * pointY,
        ),
        contentWidth, contentHeight, viewportWidth, viewportHeight,
    )
}

/** A double tap this quick, while zoomed, resets to the fitted picture. */
private const val CAMERA_DOUBLE_TAP_MS = 350L
private const val CAMERA_TAP_MAX_MS = 300L

/**
 * Pinch to zoom the live video (1x-6x), drag to pan while zoomed,
 * double tap while zoomed to reset. Only a pinch, or a finger on an
 * already zoomed picture, is consumed: at 1x a single finger is left
 * untouched, so the Deck pager still swipes and a tap on the
 * thumbnail still opens the camera page without waiting out a
 * double-tap window. A gesture that engaged stays consumed until
 * every finger lifts, even if it pinches back to 1x, so its release
 * never lands as a tap or a page swipe. [content] is the fitted
 * picture size (the page) or the box itself (the thumbnail, whose
 * video crop-fills it); [viewport] is the box the picture shows in.
 */
private fun Modifier.pcCameraZoom(
    zoom: MutableState<PcCameraZoom>,
    viewport: State<IntSize>,
    content: State<IntSize>,
    key: Any,
): Modifier = pointerInput(key) {
    awaitPointerEventScope {
        var engaged = false
        var maxPointers = 0
        var previousPressed = 0
        var lastCentroid: Offset? = null
        var lastSpan = 0f
        var downTime = 0L
        var downPosition = Offset.Zero
        var lastTapTime = 0L
        var lastTapPosition: Offset? = null

        fun apply(centroid: Offset, pan: Offset, zoomChange: Float) {
            val box = viewport.value
            val picture = content.value
            zoom.value = cameraZoomTransformed(
                current = zoom.value,
                centroidX = centroid.x - box.width / 2f,
                centroidY = centroid.y - box.height / 2f,
                panX = pan.x,
                panY = pan.y,
                zoomChange = zoomChange,
                contentWidth = picture.width.toFloat(),
                contentHeight = picture.height.toFloat(),
                viewportWidth = box.width.toFloat(),
                viewportHeight = box.height.toFloat(),
            )
        }

        while (true) {
            // Initial pass: an engaged gesture is consumed before the
            // pager or the thumbnail's click can act on it in Main.
            val event = awaitPointerEvent(PointerEventPass.Initial)
            val pressed = event.changes.filter { it.pressed }
            // Up or canceled: there is no public changedToUpOrCanceled.
            val released = event.changes.filter { it.previousPressed && !it.pressed }
            if (pressed.isNotEmpty() && maxPointers == 0) {
                downTime = pressed.first().uptimeMillis
                downPosition = pressed.first().position
            }
            maxPointers = maxOf(maxPointers, pressed.size)
            // A finger landing or lifting re-anchors instead of
            // transforming, so the picture never jumps on the change.
            val fingerCountChanged = pressed.size != previousPressed
            when {
                pressed.size >= 2 -> {
                    engaged = true
                    val centroid = Offset(
                        pressed.sumOf { it.position.x.toDouble() }.toFloat() / pressed.size,
                        pressed.sumOf { it.position.y.toDouble() }.toFloat() / pressed.size,
                    )
                    val span = pressed.map {
                        hypot(it.position.x - centroid.x, it.position.y - centroid.y)
                    }.average().toFloat()
                    val previousCentroid = lastCentroid
                    if (!fingerCountChanged && previousCentroid != null && lastSpan > 0f) {
                        apply(centroid, centroid - previousCentroid, span / lastSpan)
                    }
                    lastCentroid = centroid
                    lastSpan = span
                    event.changes.forEach { it.consume() }
                }
                pressed.size == 1 && (engaged || zoom.value.isZoomed) -> {
                    engaged = true
                    val change = pressed.single()
                    val pan = change.position - change.previousPosition
                    if (!fingerCountChanged && pan != Offset.Zero) {
                        apply(change.position, pan, zoomChange = 1f)
                    }
                    lastCentroid = change.position
                    lastSpan = 0f
                    event.changes.forEach { it.consume() }
                }
                pressed.size == 1 -> {
                    // Fitted picture, one finger: the pager's swipe or
                    // the thumbnail's tap, not ours to consume.
                    lastCentroid = pressed.single().position
                    lastSpan = 0f
                }
            }
            if (pressed.isEmpty() && released.isNotEmpty()) {
                // Read the up before consuming it: changedToUp() is
                // false for a consumed change, and an engaged (zoomed)
                // tap is exactly the one the double-tap reset needs.
                val up = released.firstOrNull { it.changedToUp() }
                if (engaged) event.changes.forEach { it.consume() }
                val wasTap = up != null && maxPointers == 1 &&
                    up.uptimeMillis - downTime <= CAMERA_TAP_MAX_MS &&
                    (up.position - downPosition).getDistance() <= viewConfiguration.touchSlop
                if (wasTap && zoom.value.isZoomed) {
                    val lastTap = lastTapPosition
                    if (lastTap != null &&
                        up.uptimeMillis - lastTapTime <= CAMERA_DOUBLE_TAP_MS &&
                        (up.position - lastTap).getDistance() <= viewConfiguration.touchSlop * 2f
                    ) {
                        zoom.value = PcCameraZoom()
                        lastTapPosition = null
                    } else {
                        lastTapTime = up.uptimeMillis
                        lastTapPosition = up.position
                    }
                }
                engaged = false
                maxPointers = 0
                lastCentroid = null
                lastSpan = 0f
            }
            previousPressed = pressed.size
        }
    }
}

/** The whole status over live video: one small dot, no text. */
@Composable
private fun PcCameraStatusDot(live: Boolean, modifier: Modifier = Modifier) {
    val label = stringResource(
        if (live) R.string.deck_camera_live else R.string.deck_camera_error,
    )
    Box(
        modifier = modifier
            .padding(8.dp)
            .size(10.dp)
            .clip(CircleShape)
            .background(if (live) Color(0xFF3FB950) else Color(0xFFF85149))
            .border(1.dp, Color.Black.copy(alpha = 0.45f), CircleShape)
            .semantics { contentDescription = label },
    )
}

/** What the camera page or thumbnail says while it has no picture to show. */
internal enum class PcCameraPlaceholder {
    Connecting,
    NoCamera,
    Unsupported,
    Denied,
    Offline,
    Error,
}

/** The placeholder for a session that has not produced a picture. */
internal fun cameraPlaceholder(
    status: PcCameraVideoStatus,
    online: Boolean,
): PcCameraPlaceholder = when {
    !online || status == PcCameraVideoStatus.Offline -> PcCameraPlaceholder.Offline
    status == PcCameraVideoStatus.Connecting ||
        status == PcCameraVideoStatus.Live -> PcCameraPlaceholder.Connecting
    status == PcCameraVideoStatus.NoCamera -> PcCameraPlaceholder.NoCamera
    status == PcCameraVideoStatus.Unsupported -> PcCameraPlaceholder.Unsupported
    status == PcCameraVideoStatus.Denied -> PcCameraPlaceholder.Denied
    else -> PcCameraPlaceholder.Error
}

/**
 * Where the camera stream stands, held by the Deck screen and shared
 * by the thumbnail and the page: tapping the thumbnail opens the page
 * knowing the video's size and last status, even though the stream
 * itself restarts on the page's own surface.
 */
internal class PcCameraState {
    var status by mutableStateOf(PcCameraVideoStatus.Connecting)

    /** A frame has actually been rendered on the current surface. */
    var hasFrame by mutableStateOf(false)

    /** Coded video size; 0 until the first access unit or format. */
    var width by mutableIntStateOf(0)
    var height by mutableIntStateOf(0)
}

/** The line under (or instead of) the video: connecting, no camera, denied… */
@Composable
private fun cameraStatusText(device: Device, status: PcCameraVideoStatus): String =
    when (cameraPlaceholder(status, device.online)) {
        PcCameraPlaceholder.Connecting -> stringResource(R.string.deck_camera_connecting)
        PcCameraPlaceholder.NoCamera -> stringResource(R.string.deck_camera_none, device.name)
        PcCameraPlaceholder.Unsupported ->
            stringResource(R.string.deck_camera_unsupported, device.name)
        PcCameraPlaceholder.Denied -> stringResource(R.string.deck_camera_denied, device.name)
        PcCameraPlaceholder.Offline -> stringResource(R.string.remote_offline_text, device.name)
        PcCameraPlaceholder.Error -> stringResource(R.string.deck_camera_error)
    }

/** Spinner while connecting, camera icon otherwise, over the status line. */
@Composable
private fun PcCameraPlaceholderContent(
    device: Device,
    state: PcCameraState,
    theme: PanelTheme,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier.padding(horizontal = 16.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        if (cameraPlaceholder(state.status, device.online) == PcCameraPlaceholder.Connecting) {
            CircularProgressIndicator(color = theme.accent, modifier = Modifier.size(28.dp))
        } else {
            Icon(
                painter = painterResource(NectarIcons.Videocam),
                contentDescription = null,
                tint = theme.muted,
                modifier = Modifier.size(36.dp),
            )
        }
        Spacer(Modifier.height(10.dp))
        Text(
            cameraStatusText(device, state.status),
            color = theme.text,
            fontSize = 14.sp,
            textAlign = TextAlign.Center,
            maxLines = 3,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/**
 * The camera page: the live video full screen, fitted without
 * cropping or stretching. Pinch zooms it (1x-6x), a drag pans while
 * zoomed and a double tap resets; at 1x one finger still swipes the
 * Deck pager. One small status dot in the corner is the only thing
 * over the picture: green live, red disconnected.
 */
@Composable
internal fun PcCameraPage(
    device: Device,
    state: PcCameraState,
    active: Boolean,
    config: DeckPanelConfig = DefaultDeckPanelConfig,
    videoSource: PcCameraVideoSource = UnavailablePcCameraVideoSource,
) {
    val theme = panelTheme(config.theme)
    val live = device.online && state.hasFrame &&
        state.status == PcCameraVideoStatus.Live
    val zoom = remember(device.id) { mutableStateOf(PcCameraZoom()) }
    val viewportSize = remember { mutableStateOf(IntSize.Zero) }
    val pictureSize = remember { mutableStateOf(IntSize.Zero) }
    val shownZoom = cameraZoomClamped(
        zoom.value,
        pictureSize.value.width.toFloat(),
        pictureSize.value.height.toFloat(),
        viewportSize.value.width.toFloat(),
        viewportSize.value.height.toFloat(),
    )
    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(Color.Black)
            .clipToBounds()
            .onSizeChanged { viewportSize.value = it }
            .pcCameraZoom(zoom, viewportSize, pictureSize, device.id),
    ) {
        // The surface is always composed so the session can start the
        // moment the page becomes current; it streams only while
        // active (see PcCameraVideoSurface).
        BoxWithConstraints(Modifier.fillMaxSize()) {
            val density = LocalDensity.current
            val (fittedWidth, fittedHeight) = with(density) {
                cameraFitSize(
                    maxWidth.toPx(),
                    maxHeight.toPx(),
                    state.width,
                    state.height,
                )
            }
            PcCameraVideoSurface(
                device = device,
                state = state,
                active = active,
                quality = PcCameraVideoQuality.Page,
                source = videoSource,
                crop = false,
                modifier = Modifier
                    .align(Alignment.Center)
                    .size(
                        width = with(density) { fittedWidth.toDp() },
                        height = with(density) { fittedHeight.toDp() },
                    )
                    .onSizeChanged { pictureSize.value = it }
                    .graphicsLayer {
                        scaleX = shownZoom.scale
                        scaleY = shownZoom.scale
                        translationX = shownZoom.offsetX
                        translationY = shownZoom.offsetY
                    },
            )
        }
        if (!state.hasFrame) {
            PcCameraPlaceholderContent(
                device = device,
                state = state,
                theme = theme,
                modifier = Modifier
                    .fillMaxSize()
                    .padding(24.dp),
            )
        }
        PcCameraStatusDot(live, Modifier.align(Alignment.TopEnd))
    }
}

/**
 * The optional live camera thumbnail on the panel page (off unless
 * the PC turned it on). Tapping it opens the camera page; pinch
 * zooms it in place (1x-6x), a drag pans while zoomed and a double
 * tap resets, and only a tap at 1x opens the page. It streams only
 * while the panel page itself is current.
 */
@Composable
internal fun PcCameraThumbnail(
    device: Device,
    state: PcCameraState,
    active: Boolean,
    landscape: Boolean,
    theme: PanelTheme,
    onOpen: () -> Unit,
    videoSource: PcCameraVideoSource = UnavailablePcCameraVideoSource,
    modifier: Modifier = Modifier,
) {
    val openLabel = stringResource(R.string.deck_camera_open)
    val zoom = remember(device.id) { mutableStateOf(PcCameraZoom()) }
    val boxSize = remember { mutableStateOf(IntSize.Zero) }
    // The video crop-fills the box, so picture and viewport are one.
    val shownZoom = cameraZoomClamped(
        zoom.value,
        boxSize.value.width.toFloat(),
        boxSize.value.height.toFloat(),
        boxSize.value.width.toFloat(),
        boxSize.value.height.toFloat(),
    )
    Box(
        modifier = modifier
            .then(
                if (landscape) {
                    // The caller sizes it (free widget or reserved
                    // slot); the video crop-fills whatever box it gets.
                    Modifier
                } else {
                    Modifier.fillMaxWidth().aspectRatio(16f / 9f)
                },
            )
            .clip(RoundedCornerShape(16.dp))
            .background(theme.card)
            .border(1.dp, theme.border, RoundedCornerShape(16.dp))
            .onSizeChanged { boxSize.value = it }
            .pcCameraZoom(zoom, boxSize, boxSize, device.id)
            .semantics { contentDescription = openLabel }
            .clickable(role = Role.Button, onClickLabel = openLabel) {
                // A tap opens the page only at 1x; while zoomed the
                // finger pans, and a double tap resets instead.
                if (!zoom.value.isZoomed) onOpen()
            },
        contentAlignment = Alignment.Center,
    ) {
        PcCameraVideoSurface(
            device = device,
            state = state,
            active = active,
            quality = PcCameraVideoQuality.Thumbnail,
            source = videoSource,
            crop = true,
            modifier = Modifier
                .fillMaxSize()
                .graphicsLayer {
                    scaleX = shownZoom.scale
                    scaleY = shownZoom.scale
                    translationX = shownZoom.offsetX
                    translationY = shownZoom.offsetY
                },
        )
        if (!state.hasFrame) {
            PcCameraPlaceholderContent(
                device = device,
                state = state,
                theme = theme,
                modifier = Modifier.fillMaxSize(),
            )
        }
        PcCameraStatusDot(
            cameraLiveIndicatorOn(device.online, state.hasFrame, state.status),
            Modifier.align(Alignment.TopEnd),
        )
    }
}
