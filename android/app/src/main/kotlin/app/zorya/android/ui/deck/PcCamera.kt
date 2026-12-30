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
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.zorya.android.R
import app.zorya.android.core.Device
import app.zorya.android.ui.icons.NectarIcons
import app.zorya.core.DeckPanelConfig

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
 * cropping or stretching. One small status dot in the corner is the
 * only thing over the picture: green live, red disconnected.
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
    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(Color.Black),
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
                    ),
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
 * the PC turned it on). Tapping it opens the camera page; it streams
 * only while the panel page itself is current.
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
            .semantics { contentDescription = openLabel }
            .clickable(role = Role.Button, onClickLabel = openLabel) { onOpen() },
        contentAlignment = Alignment.Center,
    ) {
        PcCameraVideoSurface(
            device = device,
            state = state,
            active = active,
            quality = PcCameraVideoQuality.Thumbnail,
            source = videoSource,
            crop = true,
            modifier = Modifier.fillMaxSize(),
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
