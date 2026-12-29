// SPDX-License-Identifier: GPL-3.0-or-later
package app.nectarlink.android.ui.deck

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
import androidx.compose.runtime.mutableIntStateOf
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
import androidx.compose.ui.unit.sp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.repeatOnLifecycle
import app.nectarlink.android.R
import app.nectarlink.android.core.Core
import app.nectarlink.android.core.Device
import app.nectarlink.android.ui.icons.NectarIcons
import app.nectarlink.core.DeckPanelConfig
import app.nectarlink.core.DeckState
import app.nectarlink.core.Link
import app.nectarlink.core.MediaAction
import app.nectarlink.core.PcProcessLoad
import app.nectarlink.core.PcStats
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import kotlin.math.roundToInt
import kotlinx.coroutines.delay

/**
 * The PC panel pages of the Deck, in the PhoneBox look Rodrigo uses on his
 * desk phone: near-black ground, a big clock, what the PC is playing, and
 * CPU/GPU/RAM/Ping cards; then the busiest processes. The accent is the
 * Mintaka logo teal where PhoneBox uses its own colors.
 *
 * Data is real or absent, never invented: load comes from `pc.stats`
 * (asked about once a second only while a panel page is the current Deck
 * page), media from the PC media state the phone already receives, ping
 * from the link's measured round trip. Weather has no source in the app
 * yet, so its slot renders only when a [PanelWeather] is handed in.
 */

// Mintaka logo teal, and the soft per-card title colors of the prints.
private val PanelBg = Color(0xFF050607)
private val PanelCard = Color(0xFF101214)
private val PanelBorder = Color.White.copy(alpha = 0.09f)
private val PanelText = Color(0xFFF2F5F7)
private val PanelMuted = Color(0xFF9AA3AD)
private val MintakaTeal = Color(0xFF2FD8C8)
private val GpuGreen = Color(0xFF7EE787)
private val RamViolet = Color(0xFFB392F0)
private val PingBlue = Color(0xFF79B8FF)
private val OnlineGreen = Color(0xFF3FB950)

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
    /** Round-trip average in ms over the readings taken on this page. */
    var pingAvgMs by mutableStateOf<Float?>(null)
    /** Share of readings that never came back, 0–100. */
    var pingLossPercent by mutableIntStateOf(0)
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
            var sent = 0
            var lost = 0
            var rttSum = 0f
            var rttCount = 0
            while (true) {
                val (result, stats) = core.pcStats(device.id)
                state.result = result
                sent++
                if (stats != null) {
                    state.stats = stats
                    (device.link as? Link.Online)?.rttMs?.toInt()?.takeIf { it >= 1 }?.let { rtt ->
                        rttSum += rtt
                        rttCount++
                        state.pingAvgMs = rttSum / rttCount
                    }
                } else if (result == Core.PcStatsResult.Failed || result == Core.PcStatsResult.Offline) {
                    lost++
                }
                state.pingLossPercent = if (sent > 0) lost * 100 / sent else 0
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
private fun rememberNow(active: Boolean): Long {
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

/** Everything shown: what a PC that sends no panel choices means. */
internal val DefaultDeckPanelConfig = DeckPanelConfig(
    panelPage = true,
    processesPage = true,
    buttonsPage = true,
    clock = true,
    media = true,
    cpuCard = true,
    gpuCard = true,
    ramCard = true,
    pingCard = true,
    alwaysFullscreen = true,
)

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
) {
    val now = rememberNow(active)
    Column(
        modifier = Modifier
            .fillMaxSize()
            .clip(RoundedCornerShape(20.dp))
            .background(PanelBg)
            .padding(horizontal = 18.dp, vertical = if (landscape) 10.dp else 14.dp),
        verticalArrangement = Arrangement.spacedBy(if (landscape) 8.dp else 12.dp),
    ) {
        if (landscape) {
            Row(
                modifier = Modifier.fillMaxWidth().weight(1f).clipToBounds(),
                horizontalArrangement = Arrangement.spacedBy(24.dp),
            ) {
                if (config.clock) ClockBlock(device, now, weather, Modifier.weight(1f))
                if (config.media) MediaBlock(device, core, liveState, now, Modifier.weight(1.15f))
            }
            StatCards(device, panel, config = config)
        } else {
            Column(
                modifier = Modifier.fillMaxWidth().weight(1f).verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                if (config.clock) ClockBlock(device, now, weather, Modifier.fillMaxWidth())
                if (config.media) MediaBlock(device, core, liveState, now, Modifier.fillMaxWidth())
                StatCards(device, panel, columns = 2, config = config)
            }
        }
        PanelFootnote(device, panel)
    }
}

@Composable
private fun ClockBlock(device: Device, now: Long, weather: PanelWeather?, modifier: Modifier) {
    val locale = LocalConfiguration.current.locales[0]
    val time = remember(now / 1_000) { SimpleDateFormat("HH:mm", locale).format(Date(now)) }
    val seconds = remember(now / 1_000) { SimpleDateFormat("ss", locale).format(Date(now)) }
    val date = remember(now / 60_000) {
        val pattern = if (locale.language == "pt") "EEEE, d 'de' MMMM" else "EEEE, MMMM d"
        SimpleDateFormat(pattern, locale).format(Date(now))
            .replaceFirstChar { it.lowercase(locale) }
    }
    Column(modifier = modifier, verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Box(
                Modifier.size(8.dp).clip(CircleShape)
                    .background(if (device.online) OnlineGreen else PanelMuted),
            )
            Spacer(Modifier.width(7.dp))
            Text(
                device.name.uppercase(locale),
                color = PanelMuted,
                fontSize = 12.sp,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        Row(verticalAlignment = Alignment.Top) {
            Text(
                time,
                color = PanelText,
                fontSize = 76.sp,
                fontWeight = FontWeight.Light,
                lineHeight = 80.sp,
            )
            Spacer(Modifier.width(6.dp))
            Text(
                seconds,
                color = PanelMuted,
                fontSize = 20.sp,
                modifier = Modifier.padding(top = 12.dp),
            )
        }
        Text(date, color = PanelText, fontSize = 16.sp, maxLines = 1)
        if (weather != null) {
            Spacer(Modifier.height(6.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("${weather.temperatureC}°", color = PanelText, fontSize = 24.sp)
                Spacer(Modifier.width(10.dp))
                Column {
                    Text(
                        "${weather.condition} · ${weather.place}",
                        color = PanelText,
                        fontSize = 13.sp,
                        maxLines = 1,
                    )
                    Text(weather.detail, color = PanelMuted, fontSize = 11.sp, maxLines = 1)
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
    val stackVolume = maxHeight == Dp.Infinity && maxWidth < 360.dp
    Column(
        modifier = if (maxHeight == Dp.Infinity) Modifier.fillMaxWidth() else Modifier.fillMaxSize(),
        verticalArrangement = Arrangement.spacedBy(if (compact) 4.dp else 8.dp),
    ) {
        if (entry == null) {
            Box(Modifier.fillMaxWidth().weight(1f), contentAlignment = Alignment.CenterStart) {
                Text(
                    stringResource(R.string.deck_panel_no_media),
                    color = PanelMuted,
                    fontSize = 15.sp,
                )
            }
        } else {
            val player = entry.player
            Row(horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                Artwork(entry.artwork, Modifier.size(if (compact) 62.dp else 84.dp))
                Column(
                    modifier = Modifier.weight(1f),
                    verticalArrangement = Arrangement.spacedBy(2.dp),
                ) {
                    Text(
                        player.app.uppercase(LocalConfiguration.current.locales[0]),
                        color = MintakaTeal,
                        fontSize = 11.sp,
                        fontWeight = FontWeight.Bold,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        player.title?.takeIf { it.isNotBlank() } ?: player.app,
                        color = PanelText,
                        fontSize = if (compact) 15.sp else 17.sp,
                        fontWeight = FontWeight.Bold,
                        lineHeight = if (compact) 18.sp else 20.sp,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                    player.artist?.takeIf { it.isNotBlank() }?.let { artist ->
                        Text(
                            artist,
                            color = PanelMuted,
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
                        thumbColor = PanelText,
                        activeTrackColor = PanelText,
                        inactiveTrackColor = PanelMuted.copy(alpha = 0.35f),
                    ),
                    modifier = Modifier.fillMaxWidth().height(if (compact) 20.dp else 24.dp),
                )
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(formatDuration(positionMs), color = PanelMuted, fontSize = 11.sp)
                    Text(formatDuration(durationMs), color = PanelMuted, fontSize = 11.sp)
                }
            }
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                IconButton(
                    onClick = { core.pcMedia.command(device.id, player.id, MediaAction.PREVIOUS) },
                    modifier = Modifier.size(if (compact) 40.dp else 48.dp),
                ) {
                    Icon(
                        painter = painterResource(NectarIcons.SkipPrevious),
                        contentDescription = stringResource(R.string.deck_default_previous),
                        tint = PanelText,
                    )
                }
                Box(
                    modifier = Modifier
                        .size(if (compact) 46.dp else 54.dp)
                        .clip(CircleShape)
                        .background(PanelText)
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
                        tint = PanelBg,
                        modifier = Modifier.size(if (compact) 24.dp else 28.dp),
                    )
                }
                IconButton(
                    onClick = { core.pcMedia.command(device.id, player.id, MediaAction.NEXT) },
                    modifier = Modifier.size(if (compact) 40.dp else 48.dp),
                ) {
                    Icon(
                        painter = painterResource(NectarIcons.SkipNext),
                        contentDescription = stringResource(R.string.deck_default_next),
                        tint = PanelText,
                    )
                }
                if (!stackVolume) {
                    VolumeControl(core, device.id, liveState, Modifier.weight(1f))
                }
            }
            if (stackVolume) {
                VolumeControl(core, device.id, liveState, Modifier.fillMaxWidth())
            }
        }
    }
    }
}

@Composable
private fun Artwork(bitmap: Bitmap?, modifier: Modifier) {
    Box(
        modifier = modifier
            .clip(RoundedCornerShape(10.dp))
            .background(PanelCard)
            .border(1.dp, PanelBorder, RoundedCornerShape(10.dp)),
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
                tint = PanelMuted,
                modifier = Modifier.size(30.dp),
            )
        }
    }
}

@Composable
private fun VolumeControl(core: Core, pcId: String, liveState: DeckState, modifier: Modifier) {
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
                thumbColor = PanelText,
                activeTrackColor = PanelText,
                inactiveTrackColor = PanelMuted.copy(alpha = 0.35f),
            ),
            modifier = Modifier.weight(1f).height(24.dp),
        )
        Spacer(Modifier.width(6.dp))
        Text(
            "${(dragging ?: liveState.volume.toFloat()).roundToInt()}",
            color = PanelMuted,
            fontSize = 12.sp,
        )
    }
}

@Composable
private fun StatCards(
    device: Device,
    panel: PcPanelState,
    columns: Int = 4,
    config: DeckPanelConfig = DefaultDeckPanelConfig,
) {
    val stats = panel.stats
    val rttMs = (device.link as? Link.Online)?.rttMs?.toInt()?.takeIf { it >= 1 }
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
    val allCards = listOf(
        StatCardData(
            title = stringResource(R.string.deck_panel_cpu),
            titleColor = MintakaTeal,
            value = stats?.cpuPercent?.let { "${it.roundToInt()}" } ?: "—",
            unit = "%",
            detail = stats?.let {
                stringResource(R.string.deck_panel_processes_count, it.processCount.toInt())
            } ?: "",
        ),
        StatCardData(
            title = stringResource(R.string.deck_panel_gpu),
            titleColor = GpuGreen,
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
            titleColor = RamViolet,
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
            titleColor = PingBlue,
            value = rttMs?.toString() ?: "—",
            unit = "ms",
            detail = panel.pingAvgMs?.let { avg ->
                stringResource(
                    R.string.deck_panel_ping_detail,
                    String.format(LocalConfiguration.current.locales[0], "%.1f", avg),
                    panel.pingLossPercent,
                )
            } ?: "",
        ),
    )
    // Only the cards this PC chose, in the same order.
    val shown = listOf(config.cpuCard, config.gpuCard, config.ramCard, config.pingCard)
    val cards = allCards.filterIndexed { index, _ -> shown[index] }
    if (cards.isEmpty()) return
    if (columns == 4) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            cards.forEach { card -> StatCard(card, Modifier.weight(1f)) }
        }
    } else {
        Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
            cards.chunked(2).forEach { row ->
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    row.forEach { card -> StatCard(card, Modifier.weight(1f)) }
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
private fun StatCard(card: StatCardData, modifier: Modifier) {
    Column(
        modifier = modifier
            .clip(RoundedCornerShape(16.dp))
            .background(PanelCard)
            .border(1.dp, PanelBorder, RoundedCornerShape(16.dp))
            .padding(horizontal = 14.dp, vertical = 10.dp),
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
                color = PanelText,
                fontSize = 28.sp,
                fontWeight = FontWeight.SemiBold,
                lineHeight = 30.sp,
            )
            Spacer(Modifier.width(3.dp))
            Text(
                card.unit,
                color = PanelMuted,
                fontSize = 12.sp,
                modifier = Modifier.padding(bottom = 4.dp),
            )
        }
        // Reserved two lines even while empty, so the cards keep their
        // height when the first reading lands instead of jumping.
        Text(
            card.detail,
            color = PanelMuted,
            fontSize = 11.sp,
            lineHeight = 13.sp,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.heightIn(min = 26.dp),
        )
    }
}

@Composable
private fun PanelFootnote(device: Device, panel: PcPanelState) {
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
            Text(text, color = PanelMuted, fontSize = 11.sp, maxLines = 1)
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
) {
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
            .background(PanelBg)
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
                color = MintakaTeal,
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
                color = PanelMuted,
                fontSize = 12.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            SortToggle(byRam = byRam, onChange = { byRam = it })
        }
        if (groups.isEmpty()) {
            Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                PanelFootnote(device, panel)
            }
        } else if (landscape) {
            LazyVerticalGrid(
                columns = GridCells.Fixed(2),
                modifier = Modifier.fillMaxSize(),
                horizontalArrangement = Arrangement.spacedBy(18.dp),
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                items(groups, key = { it.name }) { group ->
                    ProcessRow(group, byRam, maxCpu, maxMem)
                }
            }
        } else {
            LazyColumn(
                modifier = Modifier.fillMaxSize(),
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                items(groups.size, key = { groups[it].name }) { index ->
                    ProcessRow(groups[index], byRam, maxCpu, maxMem)
                }
            }
        }
    }
}

@Composable
private fun SortToggle(byRam: Boolean, onChange: (Boolean) -> Unit) {
    Row(
        modifier = Modifier
            .clip(RoundedCornerShape(10.dp))
            .background(PanelCard)
            .border(1.dp, PanelBorder, RoundedCornerShape(10.dp))
            .padding(3.dp),
    ) {
        listOf(false to R.string.deck_processes_cpu, true to R.string.deck_processes_ram)
            .forEach { (ram, label) ->
                val selected = byRam == ram
                Text(
                    stringResource(label),
                    color = if (selected) PanelBg else PanelMuted,
                    fontSize = 12.sp,
                    fontWeight = FontWeight.SemiBold,
                    modifier = Modifier
                        .clip(RoundedCornerShape(7.dp))
                        .background(if (selected) MintakaTeal else Color.Transparent)
                        .clickable { onChange(ram) }
                        .padding(horizontal = 12.dp, vertical = 4.dp),
                )
            }
    }
}

@Composable
private fun ProcessRow(group: ProcessGroup, byRam: Boolean, maxCpu: Float, maxMem: Long) {
    val fraction = if (byRam) {
        (group.memBytes.toFloat() / maxMem.toFloat()).coerceIn(0f, 1f)
    } else {
        ((group.cpuPercent ?: 0f) / maxCpu).coerceIn(0f, 1f)
    }
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
            .background(PanelCard.copy(alpha = 0.55f))
            .padding(horizontal = 10.dp, vertical = 7.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        ProcessIcon(group.name)
        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    group.name,
                    color = PanelText,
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
                        color = PanelMuted,
                        fontSize = 11.sp,
                        maxLines = 1,
                    )
                }
            }
            LinearProgressIndicator(
                progress = { fraction },
                color = MintakaTeal,
                trackColor = PanelMuted.copy(alpha = 0.18f),
                modifier = Modifier.fillMaxWidth().height(3.dp).clip(RoundedCornerShape(2.dp)),
            )
        }
        Column(horizontalAlignment = Alignment.End) {
            Text(
                group.cpuPercent?.let {
                    String.format(LocalConfiguration.current.locales[0], "%.1f%%", it)
                } ?: "—",
                color = PanelText,
                fontSize = 13.sp,
                fontWeight = FontWeight.SemiBold,
            )
            Text(formatBytes(group.memBytes), color = PanelMuted, fontSize = 11.sp)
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
