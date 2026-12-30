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
import androidx.compose.foundation.layout.width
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
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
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
 * cropping or stretching, with the camera's name over it and the
 * status line only while there is something to say.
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
        // Which camera this is, over the picture's corner.
        Row(
            modifier = Modifier
                .align(Alignment.TopStart)
                .padding(14.dp)
                .clip(RoundedCornerShape(999.dp))
                .background(Color.Black.copy(alpha = 0.55f))
                .padding(horizontal = 10.dp, vertical = 5.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(
                Modifier
                    .size(8.dp)
                    .clip(CircleShape)
                    .background(if (live) theme.accent else theme.muted),
            )
            Spacer(Modifier.width(7.dp))
            Text(
                stringResource(R.string.deck_camera_page),
                color = Color.White,
                fontSize = 12.sp,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
            )
            Spacer(Modifier.width(6.dp))
            Text(
                device.name.uppercase(LocalConfiguration.current.locales[0]),
                color = Color.White.copy(alpha = 0.75f),
                fontSize = 12.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            if (live) {
                Spacer(Modifier.width(6.dp))
                Text(
                    stringResource(R.string.deck_camera_live),
                    color = Color.White.copy(alpha = 0.75f),
                    fontSize = 12.sp,
                    maxLines = 1,
                )
            }
        }
        // A picture on screen with a failed stream behind it keeps the
        // last frame and says why it stopped moving.
        if (state.hasFrame && state.status != PcCameraVideoStatus.Live) {
            Text(
                cameraStatusText(device, state.status),
                color = Color.White,
                fontSize = 12.sp,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .padding(14.dp)
                    .clip(RoundedCornerShape(999.dp))
                    .background(Color.Black.copy(alpha = 0.55f))
                    .padding(horizontal = 10.dp, vertical = 5.dp),
            )
        }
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
) {
    val openLabel = stringResource(R.string.deck_camera_open)
    Box(
        modifier = Modifier
            .then(
                if (landscape) {
                    Modifier.height(104.dp).aspectRatio(16f / 9f)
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
        Row(
            modifier = Modifier
                .align(Alignment.BottomStart)
                .padding(8.dp)
                .clip(RoundedCornerShape(999.dp))
                .background(Color.Black.copy(alpha = 0.55f))
                .padding(horizontal = 8.dp, vertical = 3.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(
                painter = painterResource(NectarIcons.Videocam),
                contentDescription = null,
                tint = Color.White,
                modifier = Modifier.size(14.dp),
            )
            Spacer(Modifier.width(5.dp))
            Text(
                stringResource(R.string.deck_camera_page),
                color = Color.White,
                fontSize = 11.sp,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
            )
            if (device.online && state.hasFrame &&
                state.status == PcCameraVideoStatus.Live
            ) {
                Spacer(Modifier.width(5.dp))
                Text(
                    stringResource(R.string.deck_camera_live),
                    color = Color.White.copy(alpha = 0.75f),
                    fontSize = 11.sp,
                    maxLines = 1,
                )
            }
        }
    }
}
