// SPDX-License-Identifier: GPL-3.0-or-later
package app.zorya.android.ui.deck

import android.graphics.BitmapFactory
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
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
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalConfiguration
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
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import app.zorya.android.R
import app.zorya.android.core.Core
import app.zorya.android.core.Device
import app.zorya.android.ui.icons.NectarIcons
import app.zorya.core.DeckPanelConfig
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext

/**
 * The Deck's camera page and its optional panel thumbnail
 * (`docs/protocol/deck.md` §2.11): one JPEG still at a time from a camera
 * the PC can see, asked for only while the page or the thumbnail is the
 * Deck's current page and the app is in the foreground. Nothing is
 * fetched, sampled or streamed otherwise.
 *
 * Both are opt-in twice over, chosen on the PC: the page exists only
 * when `panel.cameraPage` is on and the PC offers the `pc.camera`
 * capability (it only does while a camera is configured there), and the
 * thumbnail only when `panel.cameraThumbnail` is also on. Both switches
 * default to off.
 */

/** The capability a PC offers only while it has a camera configured. */
internal const val PC_CAMERA_CAPABILITY = "pc.camera"

/** Delay between frame asks on the full camera page: about 2 fps. */
internal const val CAMERA_PAGE_INTERVAL_MS = 500L

/** Delay between frame asks for the panel thumbnail: about 0.5 fps. */
internal const val CAMERA_THUMBNAIL_INTERVAL_MS = 2_000L

/** The longest side a page frame is decoded at; the PC scales bigger down. */
internal const val CAMERA_PAGE_MAX_SIDE = 1600

/** The longest side a thumbnail frame is decoded at. */
internal const val CAMERA_THUMBNAIL_MAX_SIDE = 640

/** Most bytes in one frame JPEG (`deck::MAX_PC_CAMERA_FRAME_BYTES`). */
internal const val CAMERA_FRAME_MAX_BYTES = 512 * 1024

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

/** A frame worth decoding: present, and inside the protocol's size cap. */
internal fun cameraFrameAcceptable(sizeBytes: Int): Boolean =
    sizeBytes in 1..CAMERA_FRAME_MAX_BYTES

/**
 * How long to wait before asking for the next frame. A PC that answered
 * is asked again at the page's own pace; one that cannot answer (no
 * camera, no access, an older build) is retried slowly, so configuring
 * the camera or flipping its switch on the PC brings the page to life
 * without leaving it.
 */
internal fun cameraPollDelayMs(result: Core.PcCameraResult?, intervalMs: Long): Long =
    when (result) {
        Core.PcCameraResult.Ok -> intervalMs
        Core.PcCameraResult.Unsupported,
        Core.PcCameraResult.Denied,
        Core.PcCameraResult.NoCamera,
        -> 5_000L
        else -> 2_000L
    }

/** What the camera page or thumbnail says while it has no frame to show. */
internal enum class PcCameraPlaceholder { Loading, NoCamera, Denied, Offline, Error }

/** The placeholder for a frame ask that has not produced a picture. */
internal fun cameraPlaceholder(
    result: Core.PcCameraResult?,
    online: Boolean,
): PcCameraPlaceholder = when {
    !online || result == Core.PcCameraResult.Offline -> PcCameraPlaceholder.Offline
    result == null -> PcCameraPlaceholder.Loading
    result == Core.PcCameraResult.Unsupported ||
        result == Core.PcCameraResult.NoCamera -> PcCameraPlaceholder.NoCamera
    result == Core.PcCameraResult.Denied -> PcCameraPlaceholder.Denied
    else -> PcCameraPlaceholder.Error
}

/**
 * The last frame this PC sent and how the last ask went. Held by the
 * Deck screen and shared by the thumbnail and the page, so tapping the
 * thumbnail opens the page on the frame already on screen instead of
 * starting from a spinner.
 */
internal class PcCameraState {
    var bitmap by mutableStateOf<ImageBitmap?>(null)
    var result by mutableStateOf<Core.PcCameraResult?>(null)

    /** When the PC fetched [bitmap], epoch milliseconds; 0 when unknown. */
    var frameAtMs by mutableStateOf(0L)
}

/**
 * How old the frame on screen is, in whole seconds, or null when there
 * is nothing honest to say: no timestamp, or the two clocks disagree by
 * more than an hour and the age would be fiction.
 */
internal fun cameraFrameAgeSeconds(frameAtMs: Long, nowMs: Long): Long? {
    if (frameAtMs <= 0L) return null
    val ageSeconds = (nowMs - frameAtMs) / 1_000
    return if (ageSeconds in 0..3_600) ageSeconds else null
}

/**
 * Asks for frames while [active] (the page or thumbnail is the Deck's
 * current page) and the app is in the foreground, at most one ask every
 * [intervalMs] plus however long the PC takes to answer. A failed ask
 * keeps the last good frame on screen; the status line says what
 * happened instead of the picture vanishing.
 */
@Composable
internal fun PcCameraPolling(
    core: Core,
    device: Device,
    state: PcCameraState,
    active: Boolean,
    intervalMs: Long,
    maxSide: Int,
) {
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(device.id, device.online, active, intervalMs, maxSide, lifecycle) {
        if (!active || !device.online) return@LaunchedEffect
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            while (true) {
                val (result, frame) = core.pcCameraFrame(device.id)
                state.result = result
                if (result == Core.PcCameraResult.Ok && frame != null) {
                    val decoded = if (cameraFrameAcceptable(frame.jpeg.size)) {
                        decodeCameraFrame(frame.jpeg, maxSide)
                    } else {
                        null
                    }
                    if (decoded != null) {
                        state.bitmap = decoded
                        state.frameAtMs = frame.timestampMs.toLong()
                    } else {
                        // Bytes that are not a picture are an error, never
                        // a blank frame replacing the last good one.
                        state.result = Core.PcCameraResult.Failed
                    }
                }
                delay(cameraPollDelayMs(state.result, intervalMs))
            }
        }
    }
}

/** Decodes one frame JPEG at most [maxSide] on its longest side, off the main thread. */
private suspend fun decodeCameraFrame(jpeg: ByteArray, maxSide: Int): ImageBitmap? =
    withContext(Dispatchers.Default) {
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(jpeg, 0, jpeg.size, bounds)
        val sample = deckPictureSampleSize(bounds.outWidth, bounds.outHeight, maxSide)
        if (sample == 0) {
            null
        } else {
            val options = BitmapFactory.Options().apply { inSampleSize = sample }
            BitmapFactory.decodeByteArray(jpeg, 0, jpeg.size, options)?.asImageBitmap()
        }
    }

/** The line under (or instead of) the frame: loading, no camera, denied, error. */
@Composable
private fun cameraStatusText(device: Device, result: Core.PcCameraResult?): String =
    when (cameraPlaceholder(result, device.online)) {
        PcCameraPlaceholder.Loading -> stringResource(R.string.deck_camera_loading)
        PcCameraPlaceholder.NoCamera -> stringResource(R.string.deck_camera_none, device.name)
        PcCameraPlaceholder.Denied -> stringResource(R.string.deck_camera_denied, device.name)
        PcCameraPlaceholder.Offline -> stringResource(R.string.remote_offline_text, device.name)
        PcCameraPlaceholder.Error -> stringResource(R.string.deck_camera_error)
    }

/**
 * The camera page: the frame full screen, fitted without cropping or
 * stretching, with the camera's name over it and the status line only
 * while there is something to say.
 */
@Composable
internal fun PcCameraPage(
    device: Device,
    core: Core,
    state: PcCameraState,
    active: Boolean,
    config: DeckPanelConfig = DefaultDeckPanelConfig,
) {
    PcCameraPolling(
        core = core,
        device = device,
        state = state,
        active = active,
        intervalMs = CAMERA_PAGE_INTERVAL_MS,
        maxSide = CAMERA_PAGE_MAX_SIDE,
    )
    val theme = panelTheme(config.theme)
    val bitmap = state.bitmap
    val now = rememberNow(active)
    // A still is not a live feed: when the picture is seconds old, the
    // header says so instead of pretending otherwise.
    val ageSeconds = cameraFrameAgeSeconds(state.frameAtMs, now)?.takeIf { it >= 2 }
    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(Color.Black),
    ) {
        if (bitmap != null) {
            Image(
                bitmap = bitmap,
                contentDescription = stringResource(R.string.deck_camera_page),
                contentScale = ContentScale.Fit,
                modifier = Modifier.fillMaxSize(),
            )
        } else {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(24.dp),
                verticalArrangement = Arrangement.Center,
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                if (cameraPlaceholder(state.result, device.online) == PcCameraPlaceholder.Loading) {
                    CircularProgressIndicator(color = theme.accent)
                    Spacer(Modifier.height(16.dp))
                } else {
                    Icon(
                        painter = painterResource(NectarIcons.Videocam),
                        contentDescription = null,
                        tint = theme.muted,
                        modifier = Modifier.size(44.dp),
                    )
                    Spacer(Modifier.height(12.dp))
                }
                Text(
                    cameraStatusText(device, state.result),
                    color = theme.text,
                    fontSize = 15.sp,
                    textAlign = TextAlign.Center,
                )
            }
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
                    .background(if (device.online && bitmap != null) theme.accent else theme.muted),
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
            if (bitmap != null && ageSeconds != null) {
                Spacer(Modifier.width(6.dp))
                Text(
                    stringResource(R.string.deck_camera_age, ageSeconds.toInt()),
                    color = Color.White.copy(alpha = 0.75f),
                    fontSize = 12.sp,
                    maxLines = 1,
                )
            }
        }
        // A frame on screen with a failed ask behind it keeps the picture
        // and says why it stopped moving.
        if (bitmap != null && state.result != null && state.result != Core.PcCameraResult.Ok) {
            Text(
                cameraStatusText(device, state.result),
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
 * The optional camera still on the panel page. Tapping it opens the
 * camera page; it polls slowly (about 0.5 fps) and only while the panel
 * page itself is current.
 */
@Composable
internal fun PcCameraThumbnail(
    device: Device,
    core: Core,
    state: PcCameraState,
    active: Boolean,
    landscape: Boolean,
    theme: PanelTheme,
    onOpen: () -> Unit,
) {
    PcCameraPolling(
        core = core,
        device = device,
        state = state,
        active = active,
        intervalMs = CAMERA_THUMBNAIL_INTERVAL_MS,
        maxSide = CAMERA_THUMBNAIL_MAX_SIDE,
    )
    val bitmap = state.bitmap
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
        if (bitmap != null) {
            Image(
                bitmap = bitmap,
                contentDescription = null,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize(),
            )
        } else {
            Column(
                modifier = Modifier.padding(horizontal = 16.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                if (cameraPlaceholder(state.result, device.online) == PcCameraPlaceholder.Loading) {
                    CircularProgressIndicator(color = theme.accent, modifier = Modifier.size(22.dp))
                } else {
                    Icon(
                        painter = painterResource(NectarIcons.Videocam),
                        contentDescription = null,
                        tint = theme.muted,
                        modifier = Modifier.size(28.dp),
                    )
                }
                Text(
                    cameraStatusText(device, state.result),
                    color = theme.muted,
                    fontSize = 12.sp,
                    textAlign = TextAlign.Center,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
            }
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
        }
    }
}
