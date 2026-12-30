// SPDX-License-Identifier: GPL-3.0-or-later
package app.zorya.android.ui.deck

import android.graphics.Bitmap
import android.os.SystemClock
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.sp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.repeatOnLifecycle
import app.zorya.android.R
import app.zorya.android.core.Core
import app.zorya.android.core.Device
import app.zorya.android.ui.icons.NectarIcons
import app.zorya.core.DeckPanelConfig
import app.zorya.core.DeckState
import app.zorya.core.MediaAction
import app.zorya.core.PcProcessLoad
import app.zorya.core.PanelWidgetLayout
import app.zorya.core.PcStats
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import kotlin.math.roundToInt
import kotlinx.coroutines.delay

/**
 * The PC panel pages of the Deck, in the PhoneBox look Rodrigo uses on his
 * desk phone: near-black ground, a big clock, what the PC is playing, and
 * CPU/GPU/RAM/Ping cards; then the busiest processes. The accent is the
 * Zorya teal where PhoneBox uses its own colors.
 *
 * Data is real or absent, never invented: load comes from `pc.stats`
 * (asked about once a second only while a panel page is the current Deck
 * page), media from the PC media state the phone already receives, and
 * ping is the internet latency the PC measures itself (in `pc.stats`),
 * not the phone↔PC link round trip. Weather has no source in the app
 * yet, so its slot renders only when a [PanelWeather] is handed in.
 */

// Zorya teal, and the soft per-card title colors of the prints.
private val PanelBg = Color(0xFF050607)
private val PanelCard = Color(0xFF101214)
private val PanelBorder = Color.White.copy(alpha = 0.09f)
private val PanelText = Color(0xFFF2F5F7)
private val PanelMuted = Color(0xFF9AA3AD)
private val ZoryaTeal = Color(0xFF2FD8C8)
private val GpuGreen = Color(0xFF7EE787)
private val RamViolet = Color(0xFFB392F0)
private val PingBlue = Color(0xFF79B8FF)
private val OnlineGreen = Color(0xFF3FB950)

/** One panel color theme, picked on the PC (`DeckPanelConfig.theme`). */
internal data class PanelTheme(
    val bg: Color,
    val card: Color,
    val border: Color,
    val text: Color,
    val muted: Color,
    val accent: Color,
    val cpu: Color,
    val gpu: Color,
    val ram: Color,
    val ping: Color,
)

/** Theme 0 is the Zorya palette (teal on near-black); the rest are
 * the alternatives the PC's Deck page offers. Unknown reads as theme 0. */
internal fun panelTheme(theme: UByte): PanelTheme = when (theme.toInt()) {
    1 -> PanelTheme(
        bg = Color(0xFF0B0618), card = Color(0xFF17102B),
        border = Color.White.copy(alpha = 0.10f), text = Color(0xFFF4F0FF),
        muted = Color(0xFFA79BC4), accent = Color(0xFFB392F0),
        cpu = Color(0xFFB392F0), gpu = Color(0xFF2FD8C8),
        ram = Color(0xFFFF8FAB), ping = Color(0xFF79B8FF),
    )
    2 -> PanelTheme(
        bg = Color(0xFF120B04), card = Color(0xFF211608),
        border = Color.White.copy(alpha = 0.10f), text = Color(0xFFFFF6E8),
        muted = Color(0xFFC4A87E), accent = Color(0xFFFFB454),
        cpu = Color(0xFFFFB454), gpu = Color(0xFF7EE787),
        ram = Color(0xFFFF8F6B), ping = Color(0xFF79B8FF),
    )
    3 -> PanelTheme(
        bg = Color(0xFF0A0A0B), card = Color(0xFF17181A),
        border = Color.White.copy(alpha = 0.12f), text = Color(0xFFF2F2F2),
        muted = Color(0xFF9A9A9A), accent = Color(0xFFE8E8E8),
        cpu = Color(0xFFE8E8E8), gpu = Color(0xFFBDBDBD),
        ram = Color(0xFF9A9A9A), ping = Color(0xFF7A7A7A),
    )
    else -> PanelTheme(
        bg = PanelBg, card = PanelCard, border = PanelBorder,
        text = PanelText, muted = PanelMuted, accent = ZoryaTeal,
        cpu = ZoryaTeal, gpu = GpuGreen, ram = RamViolet, ping = PingBlue,
    )
}

/** Weather for the panel's clock block, once the app has a source for it. */
data class PanelWeather(
    val temperatureC: Int,
    val condition: String,
    val place: String,
    val detail: String,
)

/** What the panel pages show, refreshed only while one of them is current. */
internal class PcPanelState {
    var stats by mutableStateOf<PcStats?>(null)
    var result by mutableStateOf<Core.PcStatsResult?>(null)
}

/**
 * Polls `pc.stats` about once a second while [active] (a panel page is the
 * Deck's current page) and the app is in the foreground. Unsupported or
 * denied PCs are retried slowly, so updating the PC or flipping its Deck
 * switch brings the panel to life without leaving the page.
 */
@Composable
internal fun rememberPcPanelState(core: Core, device: Device, active: Boolean): PcPanelState {
    val state = remember(device.id) { PcPanelState() }
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(device.id, device.online, active, lifecycle) {
        if (!active || !device.online) return@LaunchedEffect
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            while (true) {
                val (result, stats) = core.pcStats(device.id)
                state.result = result
                if (stats != null) {
                    state.stats = stats
                }
                delay(
                    when (result) {
                        Core.PcStatsResult.Ok -> 1_000
                        Core.PcStatsResult.Unsupported, Core.PcStatsResult.Denied -> 5_000
                        else -> 2_000
                    },
                )
            }
        }
    }
    return state
}

/** A one-second clock tick while [active], for the panel's big clock. */
@Composable
internal fun rememberNow(active: Boolean): Long {
    var now by remember { mutableLongStateOf(System.currentTimeMillis()) }
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(active, lifecycle) {
        if (!active) return@LaunchedEffect
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            while (true) {
                now = System.currentTimeMillis()
                delay(1_000 - (now % 1_000))
            }
        }
    }
    return now
}

/**
 * Everything shown: what a PC that sends no panel choices means. The
 * camera page and thumbnail are the exception, off here as on the wire:
 * they exist only when the PC turned them on and offers `pc.camera`.
 */
internal val DefaultDeckPanelConfig = DeckPanelConfig(
    panelPage = true,
    processesPage = true,
    buttonsPage = true,
    cameraPage = false,
    cameraThumbnail = false,
    cameraThumbnailX = 885u.toUShort(),
    cameraThumbnailY = 650u.toUShort(),
    clock = true,
    media = true,
    cpuCard = true,
    gpuCard = true,
    ramCard = true,
    pingCard = true,
    alwaysFullscreen = true,
    cardOrder = byteArrayOf(0, 1, 2, 3),
    theme = 0u,
    cardColumns = 0u,
    panelWidgets = emptyList(),
)

/** Panel widget IDs (`DeckPanelConfig.panelWidgets`); cards reuse 0-3. */
internal const val WIDGET_CLOCK = 4
internal const val WIDGET_MEDIA = 5
internal const val WIDGET_CAMERA = 6

private fun widget(id: Int, x: Int, y: Int, width: Int, height: Int) = PanelWidgetLayout(
    id = id.toUByte(),
    x = x.toUShort(),
    y = y.toUShort(),
    width = width.toUShort(),
    height = height.toUShort(),
)

/**
 * The built-in landscape arrangement, in permille of the panel stage:
 * clock and now playing on top, load cards below, and the camera
 * beside the cards when it is on (cards narrow to make room, so
 * nothing is squeezed vertically and the date/player never clip).
 * The PC preview starts from this and saves a free layout once
 * anything is dragged or resized.
 */
internal fun defaultPanelWidgets(cameraShown: Boolean): List<PanelWidgetLayout> {
    val cards = if (cameraShown) {
        listOf(0, 190, 380, 570).mapIndexed { id, x -> widget(id, x, 550, 175, 450) }
    } else {
        listOf(0, 255, 510, 765).mapIndexed { id, x -> widget(id, x, 550, 235, 450) }
    }
    return listOf(
        widget(WIDGET_CLOCK, 0, 0, 430, 520),
        widget(WIDGET_MEDIA, 455, 0, 545, 520),
    ) + cards + widget(WIDGET_CAMERA, 760, 550, 240, 450)
}

/** Saved free layout over the defaults, so a partial or future layout
 * still places every widget this build knows. */
internal fun mergedPanelWidgets(
    config: DeckPanelConfig,
    cameraShown: Boolean,
): List<PanelWidgetLayout> {
    val saved = config.panelWidgets.associateBy { it.id.toInt() }
    return defaultPanelWidgets(cameraShown).map { saved[it.id.toInt()] ?: it }
}

/** Pixel rect for a widget inside a stage, clamped inside it. */
internal fun panelWidgetRect(
    stageWidth: Float,
    stageHeight: Float,
    widget: PanelWidgetLayout,
): FloatArray {
    val width = (stageWidth * widget.width.toInt().coerceIn(80, 1000) / 1000f)
        .coerceAtMost(stageWidth)
    val height = (stageHeight * widget.height.toInt().coerceIn(80, 1000) / 1000f)
        .coerceAtMost(stageHeight)
    val x = (stageWidth * widget.x.toInt().coerceIn(0, 1000) / 1000f)
        .coerceIn(0f, maxOf(0f, stageWidth - width))
    val y = (stageHeight * widget.y.toInt().coerceIn(0, 1000) / 1000f)
        .coerceIn(0f, maxOf(0f, stageHeight - height))
    return floatArrayOf(x, y, width, height)
}

@Composable
internal fun PcPanelPage(
    device: Device,
    core: Core,
    liveState: DeckState,
    panel: PcPanelState,
    active: Boolean,
    landscape: Boolean,
    weather: PanelWeather? = null,
    // What this PC chose to show here, in its Deck page (deck.layout).
    config: DeckPanelConfig = DefaultDeckPanelConfig,
    // The shared camera stream state, for the optional thumbnail; tapping it
    // opens the camera page. Null (no camera page in the pager) hides it.
    cameraState: PcCameraState? = null,
    // Where the thumbnail's live video comes from; the Deck screen
    // passes the core-backed source it shares with the camera page.
    cameraVideoSource: PcCameraVideoSource = UnavailablePcCameraVideoSource,
    onOpenCamera: () -> Unit = {},
) {
    val now = rememberNow(active)
    val theme = panelTheme(config.theme)
    val showThumbnail = cameraState != null &&
        cameraThumbnailShown(config, device.has(PC_CAMERA_CAPABILITY))
    BoxWithConstraints(
        modifier = Modifier
            .fillMaxSize()
            .clip(RoundedCornerShape(20.dp))
            .background(theme.bg)
            .padding(horizontal = 18.dp, vertical = if (landscape) 10.dp else 14.dp),
    ) {
        // The thumbnail is an overlay at the center the PC preview
        // dragged it to, never another row in the column: as a row it
        // stole its whole height from the clock/media row and cut the
        // date and the player controls (Rodrigo's 30/12 photo). The
        // cards and footnote reserve its width on the right instead,
        // so its default place beside the cards overlaps nothing and
        // the clock/player row keeps the height it has without it.
        val thumbnailHeight = minOf(maxWidth * 0.22f * 9f / 16f, maxHeight * 0.30f)
        val thumbnailWidth = thumbnailHeight * 16f / 9f
        val cardColumns = if (config.cardColumns.toInt() == 2) 2 else 4
        Column(
            modifier = Modifier.fillMaxSize(),
            verticalArrangement = Arrangement.spacedBy(if (landscape) 8.dp else 12.dp),
        ) {
            if (landscape && config.panelWidgets.isNotEmpty()) {
                // Free layout dragged/resized in the PC preview: every
                // widget at its normalized place, content sized to its
                // box so nothing clips.
                BoxWithConstraints(Modifier.fillMaxWidth().weight(1f)) {
                    val cards = panelStatCards(panel, config, theme)
                    val shown = mapOf(
                        WIDGET_CLOCK to config.clock,
                        WIDGET_MEDIA to config.media,
                        0 to config.cpuCard,
                        1 to config.gpuCard,
                        2 to config.ramCard,
                        3 to config.pingCard,
                        WIDGET_CAMERA to showThumbnail,
                    )
                    for (placed in mergedPanelWidgets(config, showThumbnail)) {
                        val id = placed.id.toInt()
                        if (shown[id] != true) continue
                        val rect = panelWidgetRect(maxWidth.value, maxHeight.value, placed)
                        val box = Modifier
                            .align(Alignment.TopStart)
                            .offset { IntOffset(rect[0].dp.roundToPx(), rect[1].dp.roundToPx()) }
                            .width(rect[2].dp)
                            .height(rect[3].dp)
                        when (id) {
                            WIDGET_CLOCK -> ClockBlock(device, now, weather, theme, box, freeform = true)
                            WIDGET_MEDIA -> MediaBlock(device, core, liveState, now, theme, box)
                            WIDGET_CAMERA -> PcCameraThumbnail(
                                device = device,
                                state = requireNotNull(cameraState),
                                active = active,
                                landscape = true,
                                theme = theme,
                                onOpen = onOpenCamera,
                                videoSource = cameraVideoSource,
                                modifier = box,
                            )
                            in 0..3 -> StatCard(cards[id], theme, box, compact = rect[3] < 110f)
                        }
                    }
                }
            } else if (landscape) {
                Row(
                    modifier = Modifier.fillMaxWidth().weight(1f).clipToBounds(),
                    horizontalArrangement = Arrangement.spacedBy(24.dp),
                ) {
                    if (config.clock) {
                        ClockBlock(
                            device, now, weather, theme, Modifier.weight(1f),
                            compact = showThumbnail && cardColumns == 2,
                        )
                    }
                    if (config.media) MediaBlock(device, core, liveState, now, theme, Modifier.weight(1.15f))
                }
                Box(
                    Modifier
                        .fillMaxWidth()
                        .padding(end = if (showThumbnail) thumbnailWidth + 12.dp else 0.dp),
                ) {
                    StatCards(
                        panel,
                        columns = cardColumns,
                        config = config,
                        compact = showThumbnail && cardColumns == 2,
                    )
                }
            } else {
                Column(
                    modifier = Modifier.fillMaxWidth().weight(1f).verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(16.dp),
                ) {
                    if (config.clock) ClockBlock(device, now, weather, theme, Modifier.fillMaxWidth())
                    if (config.media) MediaBlock(device, core, liveState, now, theme, Modifier.fillMaxWidth())
                    StatCards(panel, columns = 2, config = config)
                    if (showThumbnail) {
                        PcCameraThumbnail(
                            device = device,
                            state = requireNotNull(cameraState),
                            active = active,
                            landscape = false,
                            theme = theme,
                            onOpen = onOpenCamera,
                            videoSource = cameraVideoSource,
                        )
                    }
                }
            }
            Box(
                Modifier
                    .fillMaxWidth()
                    .padding(end = if (landscape && showThumbnail && config.panelWidgets.isEmpty()) thumbnailWidth + 12.dp else 0.dp),
            ) {
                PanelFootnote(device, panel, theme)
            }
        }
        if (landscape && showThumbnail && config.panelWidgets.isEmpty()) {
            val (offsetX, offsetY) = cameraThumbnailOffset(
                panelWidth = maxWidth.value,
                panelHeight = maxHeight.value,
                thumbnailWidth = thumbnailWidth.value,
                thumbnailHeight = thumbnailHeight.value,
                centerXPermille = config.cameraThumbnailX.toInt(),
                centerYPermille = config.cameraThumbnailY.toInt(),
            )
            PcCameraThumbnail(
                device = device,
                state = requireNotNull(cameraState),
                active = active,
                landscape = true,
                theme = theme,
                onOpen = onOpenCamera,
                videoSource = cameraVideoSource,
                modifier = Modifier
                    .align(Alignment.TopStart)
                    .offset { IntOffset(offsetX.dp.roundToPx(), offsetY.dp.roundToPx()) }
                    .width(thumbnailWidth)
                    .height(thumbnailHeight),
            )
        }
    }
}
@Composable
private fun ClockBlock(device: Device, now: Long, weather: PanelWeather?, theme: PanelTheme, modifier: Modifier, compact: Boolean = false, freeform: Boolean = false) {
    val locale = LocalConfiguration.current.locales[0]
    val time = remember(now / 1_000) { SimpleDateFormat("HH:mm", locale).format(Date(now)) }
    val seconds = remember(now / 1_000) { SimpleDateFormat("ss", locale).format(Date(now)) }
    val date = remember(now / 60_000) {
        val pattern = if (locale.language == "pt") "EEEE, d 'de' MMMM" else "EEEE, MMMM d"
        SimpleDateFormat(pattern, locale).format(Date(now))
            .replaceFirstChar { it.lowercase(locale) }
    }
    BoxWithConstraints(modifier = modifier.clipToBounds()) {
    val timeSize = when {
        freeform -> minOf(76f, maxHeight.value * 0.42f, maxWidth.value * 0.20f).coerceAtLeast(28f)
        compact -> 58f
        else -> 76f
    }
    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Box(
                Modifier.size(8.dp).clip(CircleShape)
                    .background(if (device.online) OnlineGreen else theme.muted),
            )
            Spacer(Modifier.width(7.dp))
            Text(
                device.name.uppercase(locale),
                color = theme.muted,
                fontSize = 12.sp,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        Row(verticalAlignment = Alignment.Top) {
            Text(
                time,
                color = theme.text,
                fontSize = timeSize.sp,
                fontWeight = FontWeight.Light,
                lineHeight = (timeSize * 1.05f).sp,
            )
            Spacer(Modifier.width(6.dp))
            Text(
                seconds,
                color = theme.muted,
                fontSize = 20.sp,
                modifier = Modifier.padding(top = 12.dp),
            )
        }
        Text(date, color = theme.text, fontSize = 16.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
        if (weather != null) {
            Spacer(Modifier.height(6.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("${weather.temperatureC}°", color = theme.text, fontSize = 24.sp)
                Spacer(Modifier.width(10.dp))
                Column {
                    Text(
                        "${weather.condition} · ${weather.place}",
                        color = theme.text,
                        fontSize = 13.sp,
                        maxLines = 1,
                    )
                    Text(weather.detail, color = theme.muted, fontSize = 11.sp, maxLines = 1)
                }
            }
        }
    }
    }
}

@Composable
private fun MediaBlock(
    device: Device,
    core: Core,
    liveState: DeckState,
    now: Long,
    theme: PanelTheme,
    modifier: Modifier,
) {
    val players by core.pcMedia.all.collectAsStateWithLifecycle()
    val entry = players.firstOrNull { it.pc == device.id && it.player.playing }
        ?: players.firstOrNull { it.pc == device.id }
    // Sized by the space it actually gets: in landscape the block shares
    // the height with the stat cards, and at full size its controls used
    // to spill over them (Rodrigo's 29/12 photo). Compact in a short
    // landscape row; full size in portrait's scrolling column. Clipped to
    // its bounds either way, so it can never draw over the cards.
    BoxWithConstraints(modifier = modifier.clipToBounds()) {
    val compact = maxHeight != Dp.Infinity && maxHeight < 230.dp
    // Two card rows plus the thumbnail leave a shorter row still; the
    // player shrinks once more instead of clipping its controls.
    val tight = maxHeight != Dp.Infinity && maxHeight < 170.dp
    val stackVolume = maxHeight == Dp.Infinity && maxWidth < 360.dp
    val hideVolume = maxHeight != Dp.Infinity && maxWidth < 320.dp
    Column(
        modifier = if (maxHeight == Dp.Infinity) Modifier.fillMaxWidth() else Modifier.fillMaxSize(),
        verticalArrangement = Arrangement.spacedBy(if (tight) 2.dp else if (compact) 4.dp else 8.dp),
    ) {
        if (entry == null) {
            Box(Modifier.fillMaxWidth().weight(1f), contentAlignment = Alignment.CenterStart) {
                Text(
                    stringResource(R.string.deck_panel_no_media),
                    color = theme.muted,
                    fontSize = 15.sp,
                )
            }
        } else {
            val player = entry.player
            Row(horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                Artwork(entry.artwork, theme, Modifier.size(if (tight) 48.dp else if (compact) 62.dp else 84.dp))
                Column(
                    modifier = Modifier.weight(1f),
                    verticalArrangement = Arrangement.spacedBy(2.dp),
                ) {
                    Text(
                        player.app.uppercase(LocalConfiguration.current.locales[0]),
                        color = theme.accent,
                        fontSize = 11.sp,
                        fontWeight = FontWeight.Bold,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        player.title?.takeIf { it.isNotBlank() } ?: player.app,
                        color = theme.text,
                        fontSize = if (compact) 15.sp else 17.sp,
                        fontWeight = FontWeight.Bold,
                        lineHeight = if (compact) 18.sp else 20.sp,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                    player.artist?.takeIf { it.isNotBlank() }?.let { artist ->
                        Text(
                            artist,
                            color = theme.muted,
                            fontSize = 13.sp,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
            }
            val durationMs = player.duration?.toLong() ?: 0L
            val positionMs = mediaPositionMs(
                position = player.position?.toLong(),
                atElapsedMs = entry.atElapsedMs,
                playing = player.playing,
                durationMs = durationMs,
            )
            var scrubbing by remember(player.id) { mutableStateOf<Float?>(null) }
            if (durationMs > 0) {
                Slider(
                    value = scrubbing ?: positionMs.toFloat(),
                    onValueChange = { scrubbing = it },
                    onValueChangeFinished = {
                        scrubbing?.let { core.pcMedia.seek(device.id, player.id, it.toLong()) }
                        scrubbing = null
                    },
                    valueRange = 0f..durationMs.toFloat(),
                    colors = SliderDefaults.colors(
                        thumbColor = theme.text,
                        activeTrackColor = theme.text,
                        inactiveTrackColor = theme.muted.copy(alpha = 0.35f),
                    ),
                    modifier = Modifier.fillMaxWidth().height(if (tight) 16.dp else if (compact) 20.dp else 24.dp),
                )
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(formatDuration(positionMs), color = theme.muted, fontSize = 11.sp)
                    Text(formatDuration(durationMs), color = theme.muted, fontSize = 11.sp)
                }
            }
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                IconButton(
                    onClick = { core.pcMedia.command(device.id, player.id, MediaAction.PREVIOUS) },
                    modifier = Modifier.size(if (tight) 36.dp else if (compact) 40.dp else 48.dp),
                ) {
                    Icon(
                        painter = painterResource(NectarIcons.SkipPrevious),
                        contentDescription = stringResource(R.string.deck_default_previous),
                        tint = theme.text,
                    )
                }
                Box(
                    modifier = Modifier
                        .size(if (tight) 40.dp else if (compact) 46.dp else 54.dp)
                        .clip(CircleShape)
                        .background(theme.text)
                        .clickable {
                            core.pcMedia.command(
                                device.id,
                                player.id,
                                if (player.playing) MediaAction.PAUSE else MediaAction.PLAY,
                            )
                        },
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        painter = painterResource(
                            if (player.playing) NectarIcons.Pause else NectarIcons.Play,
                        ),
                        contentDescription = stringResource(R.string.deck_default_play_pause),
                        tint = theme.bg,
                        modifier = Modifier.size(if (compact) 24.dp else 28.dp),
                    )
                }
                IconButton(
                    onClick = { core.pcMedia.command(device.id, player.id, MediaAction.NEXT) },
                    modifier = Modifier.size(if (tight) 36.dp else if (compact) 40.dp else 48.dp),
                ) {
                    Icon(
                        painter = painterResource(NectarIcons.SkipNext),
                        contentDescription = stringResource(R.string.deck_default_next),
                        tint = theme.text,
                    )
                }
                if (!stackVolume && !hideVolume) {
                    VolumeControl(core, device.id, liveState, theme, Modifier.weight(1f))
                }
            }
            if (stackVolume) {
                VolumeControl(core, device.id, liveState, theme, Modifier.fillMaxWidth())
            }
        }
    }
    }
}

@Composable
private fun Artwork(bitmap: Bitmap?, theme: PanelTheme, modifier: Modifier) {
    Box(
        modifier = modifier
            .clip(RoundedCornerShape(10.dp))
            .background(theme.card)
            .border(1.dp, theme.border, RoundedCornerShape(10.dp)),
        contentAlignment = Alignment.Center,
    ) {
        if (bitmap != null) {
            Image(
                bitmap = bitmap.asImageBitmap(),
                contentDescription = null,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize(),
            )
        } else {
            Icon(
                painter = painterResource(NectarIcons.Play),
                contentDescription = null,
                tint = theme.muted,
                modifier = Modifier.size(30.dp),
            )
        }
    }
}

@Composable
private fun VolumeControl(core: Core, pcId: String, liveState: DeckState, theme: PanelTheme, modifier: Modifier) {
    var dragging by remember(pcId) { mutableStateOf<Float?>(null) }
    Row(modifier = modifier, verticalAlignment = Alignment.CenterVertically) {
        Slider(
            value = dragging ?: liveState.volume.toFloat(),
            onValueChange = { value ->
                dragging = value
                core.setPcAudio(pcId, volume = value.roundToInt(), muted = null)
            },
            onValueChangeFinished = { dragging = null },
            valueRange = 0f..100f,
            colors = SliderDefaults.colors(
                thumbColor = theme.text,
                activeTrackColor = theme.text,
                inactiveTrackColor = theme.muted.copy(alpha = 0.35f),
            ),
            modifier = Modifier.weight(1f).height(24.dp),
        )
        Spacer(Modifier.width(6.dp))
        Text(
            "${(dragging ?: liveState.volume.toFloat()).roundToInt()}",
            color = theme.muted,
            fontSize = 12.sp,
        )
    }
}

/** The four load cards' data, by card ID, for rows and free widgets. */
@Composable
private fun panelStatCards(
    panel: PcPanelState,
    config: DeckPanelConfig,
    theme: PanelTheme,
): List<StatCardData> {
    val stats = panel.stats
    val gpu = stats?.gpu
    // Captured locally: vramUsed is a mutable property, so the compiler
    // cannot smart-cast it after a null check on gpu.vramUsed itself.
    val gpuVramUsed = gpu?.vramUsed
    val gpuVramPercent = gpu?.let { g ->
        val used = g.vramUsed
        if (used != null && g.vramTotal > 0u) {
            (used.toDouble() * 100.0 / g.vramTotal.toDouble()).toFloat()
        } else {
            null
        }
    }
    return listOf(
        StatCardData(
            title = stringResource(R.string.deck_panel_cpu),
            titleColor = theme.cpu,
            value = stats?.cpuPercent?.let { "${it.roundToInt()}" } ?: "—",
            unit = "%",
            // Process count, then the CPU model like the GPU card names
            // its card; an older PC sends no model and the line is absent.
            detail = stats?.let {
                val count = stringResource(
                    R.string.deck_panel_processes_count,
                    it.processCount.toInt(),
                )
                val model = it.cpuName
                if (model.isNullOrEmpty()) count else count + "\n" + model
            } ?: "",
        ),
        StatCardData(
            title = stringResource(R.string.deck_panel_gpu),
            titleColor = theme.gpu,
            // Utilization when the PC can measure it; VRAM share until then,
            // with the detail line saying which one the big number is.
            value = (gpu?.utilPercent ?: gpuVramPercent)?.let { "${it.roundToInt()}" } ?: "—",
            unit = "%",
            detail = when {
                gpu == null -> ""
                gpu.utilPercent != null -> gpu.name
                gpuVramUsed != null && gpu.vramTotal > 0u -> stringResource(
                    R.string.deck_panel_vram,
                    formatBytes(gpuVramUsed.toLong()),
                    formatBytes(gpu.vramTotal.toLong()),
                ) + "\n" + gpu.name
                else -> gpu.name
            },
        ),
        StatCardData(
            title = stringResource(R.string.deck_panel_ram),
            titleColor = theme.ram,
            value = stats?.takeIf { it.memTotal > 0u }?.let {
                "${(it.memUsed.toDouble() * 100.0 / it.memTotal.toDouble()).roundToInt()}"
            } ?: "—",
            unit = "%",
            detail = stats?.takeIf { it.memTotal > 0u }?.let {
                "${formatBytes(it.memUsed.toLong())} / ${formatBytes(it.memTotal.toLong())}"
            } ?: "",
        ),
        StatCardData(
            title = stringResource(R.string.deck_panel_ping),
            titleColor = theme.ping,
            // The internet ping the PC measures itself, never the
            // phone↔PC link round trip. An older PC sends none of it and
            // the card reads "—" until that PC updates, rather than
            // dressing the link's 3 ms up as the provider's ping.
            value = stats?.pingMs?.let { "${it.roundToInt()}" } ?: "—",
            unit = "ms",
            detail = stats?.pingAvgMs?.let { avg ->
                stringResource(
                    R.string.deck_panel_ping_detail,
                    String.format(LocalConfiguration.current.locales[0], "%.1f", avg),
                    (stats.pingLossPercent ?: 0f).roundToInt(),
                )
            } ?: "",
        ),
    )
}

@Composable
private fun StatCards(
    panel: PcPanelState,
    columns: Int = 4,
    config: DeckPanelConfig = DefaultDeckPanelConfig,
    theme: PanelTheme = panelTheme(config.theme),
    compact: Boolean = false,
) {
    val allCards = panelStatCards(panel, config, theme)
    // Only the cards this PC chose, in the order it chose them
    // (cardOrder names card IDs; a broken order falls back to CPU first).
    val shown = listOf(config.cpuCard, config.gpuCard, config.ramCard, config.pingCard)
    val order = (config.cardOrder.map { it.toInt() }.filter { it in 0..3 }.distinct() +
        listOf(0, 1, 2, 3)).distinct()
    val cards = order.filter { shown[it] }.map { allCards[it] }
    if (cards.isEmpty()) return
    if (columns == 4) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            cards.forEach { card -> StatCard(card, theme, Modifier.weight(1f), compact) }
        }
    } else {
        Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
            cards.chunked(2).forEach { row ->
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    row.forEach { card -> StatCard(card, theme, Modifier.weight(1f), compact) }
                }
            }
        }
    }
}

private data class StatCardData(
    val title: String,
    val titleColor: Color,
    val value: String,
    val unit: String,
    val detail: String,
)

@Composable
private fun StatCard(card: StatCardData, theme: PanelTheme, modifier: Modifier, compact: Boolean = false) {
    Column(
        modifier = modifier
            .clip(RoundedCornerShape(16.dp))
            .background(theme.card)
            .border(1.dp, theme.border, RoundedCornerShape(16.dp))
            .padding(horizontal = 14.dp, vertical = if (compact) 6.dp else 10.dp),
        verticalArrangement = Arrangement.spacedBy(1.dp),
    ) {
        Text(
            card.title,
            color = card.titleColor,
            fontSize = 11.sp,
            fontWeight = FontWeight.Bold,
        )
        Row(verticalAlignment = Alignment.Bottom) {
            Text(
                card.value,
                color = theme.text,
                fontSize = if (compact) 23.sp else 28.sp,
                fontWeight = FontWeight.SemiBold,
                lineHeight = if (compact) 25.sp else 30.sp,
            )
            Spacer(Modifier.width(3.dp))
            Text(
                card.unit,
                color = theme.muted,
                fontSize = 12.sp,
                modifier = Modifier.padding(bottom = 4.dp),
            )
        }
        // Reserved two lines even while empty, so the cards keep their
        // height when the first reading lands instead of jumping.
        Text(
            card.detail,
            color = theme.muted,
            fontSize = 11.sp,
            lineHeight = 13.sp,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.heightIn(min = if (compact) 20.dp else 26.dp),
        )
    }
}

@Composable
private fun PanelFootnote(device: Device, panel: PcPanelState, theme: PanelTheme) {
    val stats = panel.stats
    // Captured locally: mutable properties cannot be smart-cast after a
    // null check on stats.netRxBps / stats.netTxBps themselves.
    val netRxBps = stats?.netRxBps
    val netTxBps = stats?.netTxBps
    val text = when {
        !device.online -> stringResource(R.string.remote_offline_text, device.name)
        panel.result == Core.PcStatsResult.Unsupported ->
            stringResource(R.string.deck_panel_unsupported, device.name)
        panel.result == Core.PcStatsResult.Denied ->
            stringResource(R.string.deck_panel_denied, device.name)
        stats == null -> stringResource(R.string.deck_panel_waiting)
        netRxBps != null && netTxBps != null -> stringResource(
            R.string.deck_panel_network,
            formatRate(netRxBps.toLong()),
            formatRate(netTxBps.toLong()),
        )
        else -> ""
    }
    // Always one line high, empty or not: the layout must not shift when
    // the capability arrives and the footnote changes under the cards.
    Box(Modifier.fillMaxWidth().heightIn(min = 15.dp)) {
        if (text.isNotEmpty()) {
            Text(text, color = theme.muted, fontSize = 11.sp, maxLines = 1)
        }
    }
}

/** One process name with its instances folded together, as the print shows. */
internal data class ProcessGroup(
    val name: String,
    val instances: Int,
    val cpuPercent: Float?,
    val memBytes: Long,
)

/** Folds same-name processes into one row (`Google Chrome +21`). */
internal fun groupProcesses(processes: List<PcProcessLoad>): List<ProcessGroup> =
    processes
        .groupBy { it.name }
        .map { (name, group) ->
            ProcessGroup(
                name = name,
                instances = group.size,
                cpuPercent = group.mapNotNull { it.cpuPercent }
                    .takeIf { it.isNotEmpty() }?.sum(),
                memBytes = group.sumOf { it.memBytes.toLong() },
            )
        }

@Composable
internal fun PcProcessesPage(
    device: Device,
    panel: PcPanelState,
    landscape: Boolean,
    config: DeckPanelConfig = DefaultDeckPanelConfig,
) {
    val theme = panelTheme(config.theme)
    var byRam by remember(device.id) { mutableStateOf(false) }
    val stats = panel.stats
    val groups = remember(stats, byRam) {
        val grouped = groupProcesses(stats?.processes ?: emptyList())
        if (byRam) {
            grouped.sortedByDescending { it.memBytes }
        } else {
            grouped.sortedWith(
                compareByDescending<ProcessGroup> { it.cpuPercent ?: -1f }
                    .thenByDescending { it.memBytes },
            )
        }
    }
    val maxCpu = groups.maxOfOrNull { it.cpuPercent ?: 0f }?.takeIf { it > 0f } ?: 1f
    val maxMem = groups.maxOfOrNull { it.memBytes }?.takeIf { it > 0 } ?: 1L
    Column(
        modifier = Modifier
            .fillMaxSize()
            .clip(RoundedCornerShape(20.dp))
            .background(theme.bg)
            .padding(horizontal = 18.dp, vertical = if (landscape) 10.dp else 14.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text(
                stringResource(R.string.deck_processes_header),
                color = theme.accent,
                fontSize = 13.sp,
                fontWeight = FontWeight.Bold,
            )
            Text(
                stats?.let {
                    stringResource(
                        R.string.deck_processes_summary,
                        it.cpuPercent?.let { cpu -> "${cpu.roundToInt()}%" } ?: "—",
                        it.processCount.toInt(),
                    )
                } ?: stringResource(R.string.deck_panel_waiting),
                color = theme.muted,
                fontSize = 12.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            SortToggle(byRam, theme) { byRam = it }
        }
        if (groups.isEmpty()) {
            Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                PanelFootnote(device, panel, theme)
            }
        } else if (landscape) {
            LazyVerticalGrid(
                columns = GridCells.Fixed(2),
                modifier = Modifier.fillMaxSize(),
                horizontalArrangement = Arrangement.spacedBy(18.dp),
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                items(groups, key = { it.name }) { group ->
                    ProcessRow(group, byRam, maxCpu, maxMem, theme)
                }
            }
        } else {
            LazyColumn(
                modifier = Modifier.fillMaxSize(),
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                items(groups.size, key = { groups[it].name }) { index ->
                    ProcessRow(groups[index], byRam, maxCpu, maxMem, theme)
                }
            }
        }
    }
}

@Composable
private fun SortToggle(byRam: Boolean, theme: PanelTheme, onChange: (Boolean) -> Unit) {
    Row(
        modifier = Modifier
            .clip(RoundedCornerShape(10.dp))
            .background(theme.card)
            .border(1.dp, theme.border, RoundedCornerShape(10.dp))
            .padding(3.dp),
    ) {
        listOf(false to R.string.deck_processes_cpu, true to R.string.deck_processes_ram)
            .forEach { (ram, label) ->
                val selected = byRam == ram
                Text(
                    stringResource(label),
                    color = if (selected) theme.bg else theme.muted,
                    fontSize = 12.sp,
                    fontWeight = FontWeight.SemiBold,
                    modifier = Modifier
                        .clip(RoundedCornerShape(7.dp))
                        .background(if (selected) theme.accent else Color.Transparent)
                        .clickable { onChange(ram) }
                        .padding(horizontal = 12.dp, vertical = 4.dp),
                )
            }
    }
}

@Composable
private fun ProcessRow(group: ProcessGroup, byRam: Boolean, maxCpu: Float, maxMem: Long, theme: PanelTheme) {
    val fraction = if (byRam) {
        (group.memBytes.toFloat() / maxMem.toFloat()).coerceIn(0f, 1f)
    } else {
        ((group.cpuPercent ?: 0f) / maxCpu).coerceIn(0f, 1f)
    }
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
            .background(theme.card.copy(alpha = 0.55f))
            .padding(horizontal = 10.dp, vertical = 7.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        ProcessIcon(group.name)
        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    group.name,
                    color = theme.text,
                    fontSize = 13.sp,
                    fontWeight = FontWeight.SemiBold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f, fill = false),
                )
                if (group.instances > 1) {
                    Spacer(Modifier.width(5.dp))
                    Text(
                        "+${group.instances - 1}",
                        color = theme.muted,
                        fontSize = 11.sp,
                        maxLines = 1,
                    )
                }
            }
            LinearProgressIndicator(
                progress = { fraction },
                color = theme.accent,
                trackColor = theme.muted.copy(alpha = 0.18f),
                modifier = Modifier.fillMaxWidth().height(3.dp).clip(RoundedCornerShape(2.dp)),
            )
        }
        Column(horizontalAlignment = Alignment.End) {
            Text(
                group.cpuPercent?.let {
                    String.format(LocalConfiguration.current.locales[0], "%.1f%%", it)
                } ?: "—",
                color = theme.text,
                fontSize = 13.sp,
                fontWeight = FontWeight.SemiBold,
            )
            Text(formatBytes(group.memBytes), color = theme.muted, fontSize = 11.sp)
        }
    }
}

/**
 * A process's mark until the collector can send real icons: its first
 * letter on a color picked from its name, stable between readings.
 */
@Composable
private fun ProcessIcon(name: String) {
    val palette = listOf(
        Color(0xFF2FD8C8), Color(0xFF79B8FF), Color(0xFFB392F0),
        Color(0xFF7EE787), Color(0xFFF2CC60), Color(0xFFFF9E8A),
    )
    val color = palette[(name.hashCode().mod(palette.size))]
    Box(
        modifier = Modifier
            .size(34.dp)
            .clip(RoundedCornerShape(9.dp))
            .background(color.copy(alpha = 0.18f))
            .border(1.dp, color.copy(alpha = 0.45f), RoundedCornerShape(9.dp)),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            name.firstOrNull()?.uppercase() ?: "?",
            color = color,
            fontSize = 15.sp,
            fontWeight = FontWeight.Bold,
        )
    }
}

/** Where a PC player is now, from where it was when the state was sent. */
internal fun mediaPositionMs(
    position: Long?,
    atElapsedMs: Long,
    playing: Boolean,
    durationMs: Long,
    nowElapsedMs: Long = SystemClock.elapsedRealtime(),
): Long {
    val base = position ?: return 0L
    val moved = if (playing) base + (nowElapsedMs - atElapsedMs).coerceAtLeast(0) else base
    return if (durationMs > 0) moved.coerceIn(0, durationMs) else moved.coerceAtLeast(0)
}

/** `28:50`, or `1:02:03` past the hour. */
internal fun formatDuration(ms: Long): String {
    val totalSeconds = (ms / 1_000).coerceAtLeast(0)
    val hours = totalSeconds / 3_600
    val minutes = (totalSeconds % 3_600) / 60
    val seconds = totalSeconds % 60
    return if (hours > 0) {
        String.format(Locale.US, "%d:%02d:%02d", hours, minutes, seconds)
    } else {
        String.format(Locale.US, "%d:%02d", minutes, seconds)
    }
}

/** `339 MB`, `9.2 GB` — one decimal only where it says something. */
internal fun formatBytes(bytes: Long): String {
    val gb = bytes / 1_073_741_824.0
    if (gb >= 1.0) return String.format(Locale.getDefault(), "%.1f GB", gb)
    val mb = bytes / 1_048_576.0
    if (mb >= 1.0) return "${mb.roundToInt()} MB"
    return "${(bytes / 1_024.0).roundToInt()} KB"
}

/** Network throughput: `1.5 MB/s`, `240 KB/s`. */
internal fun formatRate(bytesPerSecond: Long): String = "${formatBytes(bytesPerSecond)}/s"
