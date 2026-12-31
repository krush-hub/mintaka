// SPDX-License-Identifier: GPL-3.0-or-later
package app.zorya.android.ui.deck

import android.app.Activity
import android.content.Context
import android.content.res.Configuration
import android.view.HapticFeedbackConstants
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.Spring
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.spring
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import app.zorya.android.R
import app.zorya.android.core.Core
import app.zorya.android.core.Device
import app.zorya.android.ui.home.PcAudioOutputsDialog
import app.zorya.android.ui.icons.NectarIconSize
import app.zorya.android.ui.icons.NectarIcons
import app.zorya.android.ui.theme.LocalReducedMotion
import app.zorya.core.DeckLayout
import app.zorya.core.DeckPage
import app.zorya.core.DeckState
import app.zorya.core.DeckTile
import kotlin.math.roundToInt
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

@Composable
fun DeckScreen(
    device: Device,
    core: Core,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
    embeddedInDesk: Boolean = false,
    onBusyChange: (Boolean) -> Unit = {},
    onSwipeLockChange: (Boolean) -> Unit = {},
    // The deck.show ask this opening answers, when a PC asked for the
    // Deck on a named page ("camera" for a motion alert). Observable
    // state, not just an initial page: a newer ask while the Deck is
    // already open jumps the pager to its page right away.
    showRequest: Core.DeckShowRequest? = null,
) {
    val view = LocalView.current
    val context = LocalContext.current
    val configuration = LocalConfiguration.current
    val isLandscape = configuration.orientation == Configuration.ORIENTATION_LANDSCAPE
    val scope = rememberCoroutineScope()

    // The Deck is a desk panel: outside Desk it is always full screen, with
    // no header, tabs or exit button drawn over it. Leaving is the system
    // back gesture/button (MainActivity's BackHandler), and the pages are
    // reached by swiping the pager. Embedded in Desk, Desk owns the screen
    // and the Deck keeps its header and tabs.
    // What this PC chose to show, from its Deck page (deck.layout panel):
    // the phone only displays it. No layout yet means everything shown.
    val panelConfig = device.deckLayout?.panel ?: DefaultDeckPanelConfig
    val fullScreen = !embeddedInDesk && panelConfig.alwaysFullscreen
    var access by remember(device.id) { mutableStateOf(Core.RemoteAccess.Allowed) }
    var commandsDenied by remember(device.id) { mutableStateOf(false) }
    fun pressTile(tile: DeckTile) {
        // A macro with a command step is held back by the same switch as a command tile.
        val runsCommands = tile.kind == "run_command" || tile.kind == KIND_MACRO
        scope.launch {
            when (core.deckPress(device.id, tile.id)) {
                Core.DeckPressResult.Ok -> {
                    access = Core.RemoteAccess.Allowed
                    if (runsCommands) commandsDenied = false
                }
                Core.DeckPressResult.Denied -> {
                    val chk = core.remoteCheck(device.id)
                    access = chk
                    if (chk == Core.RemoteAccess.Allowed && runsCommands) {
                        commandsDenied = true
                    }
                }
                Core.DeckPressResult.Offline -> {
                    access = Core.RemoteAccess.Offline
                }
                else -> {}
            }
        }
    }

    var confirmingPower by remember(device.id) { mutableStateOf(false) }
    var audioBarBusy by remember(device.id) { mutableStateOf(false) }
    var draggingVolume by remember(device.id) { mutableStateOf(false) }
    val deckBusy = confirmingPower || audioBarBusy || draggingVolume
    LaunchedEffect(deckBusy) { onBusyChange(deckBusy) }
    LaunchedEffect(deckBusy) { onSwipeLockChange(deckBusy) }
    DisposableEffect(Unit) {
        onDispose {
            onBusyChange(false)
            onSwipeLockChange(false)
        }
    }

    val onTilePress = rememberDeckTilePress(
        device.id,
        device.name,
        canPress = { device.online },
        onPress = ::pressTile,
        onConfirmingChange = { confirmingPower = it },
    )

    // The screen stays on while Deck is in use with its PC there: on a charger, or
    // for a while after each tap. Restore system bars on exit. Both are called
    // every time: a composable skipped by `&&` or `||` shifts the remembered
    // values after it, and one came back as another type (db2955fed729).
    // When embedded inside Desk clock (#1356), DeskScreen owns KeepScreenOn and system bars.
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    if (!embeddedInDesk) {
        val charging = app.zorya.android.ui.rememberCharging()
        val touched = app.zorya.android.ui.rememberTouchedRecently()
        app.zorya.android.ui.KeepScreenOn(device.online && (charging || touched))
        // True immersive: status and navigation bars stay hidden while the
        // Deck is open. A swipe from the edge reveals them transiently and
        // the system hides them again; regaining window focus (a dialog or
        // permission prompt closing) or returning to the foreground hides
        // them again too, so they never settle over the panel.
        // Keyed on fullScreen too: the PC can flip always-full-screen while
        // the Deck is open, and the captured hideBars must follow it.
        DisposableEffect(view, device.id, fullScreen) {
            val window = (context as? Activity)?.window
            val controller = window?.let { WindowCompat.getInsetsController(it, view) }
            val lightStatus = controller?.isAppearanceLightStatusBars
            val lightNavigation = controller?.isAppearanceLightNavigationBars
            fun hideBars() {
                // The PC chose not-always-full-screen: bars stay.
                if (!fullScreen) return
                controller?.systemBarsBehavior =
                    WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
                // The panel is near-black; transient bars get light icons.
                controller?.isAppearanceLightStatusBars = false
                controller?.isAppearanceLightNavigationBars = false
                controller?.hide(WindowInsetsCompat.Type.systemBars())
            }
            hideBars()
            val focusListener = android.view.ViewTreeObserver.OnWindowFocusChangeListener { hasFocus ->
                if (hasFocus) hideBars()
            }
            view.viewTreeObserver.addOnWindowFocusChangeListener(focusListener)
            onDispose {
                view.viewTreeObserver.removeOnWindowFocusChangeListener(focusListener)
                controller?.show(WindowInsetsCompat.Type.systemBars())
                lightStatus?.let { controller.isAppearanceLightStatusBars = it }
                lightNavigation?.let { controller.isAppearanceLightNavigationBars = it }
            }
        }
        LaunchedEffect(view, lifecycle, fullScreen) {
            val window = (context as? Activity)?.window ?: return@LaunchedEffect
            val controller = WindowCompat.getInsetsController(window, view)
            lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
                if (fullScreen) {
                    controller.systemBarsBehavior =
                        WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
                    controller.hide(WindowInsetsCompat.Type.systemBars())
                }
            }
        }
    }

    // Check remote_input access on entry and poll while denied (only while visible)
    // so the banner clears as soon as the user clicks Allow on the PC.
    LaunchedEffect(device.id, device.online, lifecycle) {
        if (!device.online) {
            access = Core.RemoteAccess.Offline
            return@LaunchedEffect
        }
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            access = core.remoteCheck(device.id)
            while (access == Core.RemoteAccess.Denied && device.online) {
                delay(1_500)
                access = core.remoteCheck(device.id)
            }
        }
    }

    val reducedMotion = LocalReducedMotion.current
    val layout = remember(device.deckLayout, context) {
        device.deckLayout?.let { localizedDefaults(it, context) } ?: fallbackDefaultLayout(context)
    }
    val liveState = device.deckState ?: DeckState(
        playing = false,
        volume = 50u,
        muted = false,
        micMuted = false,
        outputDevices = emptyList(),
        togglesOn = emptyList(),
        wifi = null,
        bluetooth = null,
        locked = null,
    )
    // The page a deck.show ask named for this PC, if any. An explicit
    // destination wins over the page-visibility switches for this
    // opening: a motion alert asking for the camera lands on the camera
    // even when its page is normally out of the swipe rotation (the
    // camera page itself still says honestly when no camera answers).
    val requestedPage = showRequest?.takeIf { it.pcId == device.id }?.page
    // Embedded in Desk the tiles always stay: Desk is the clock already.
    val pages = if (panelConfig.buttonsPage || embeddedInDesk || requestedPage == "buttons") {
        layout.pages.ifEmpty { fallbackDefaultLayout(context).pages }
    } else {
        emptyList()
    }
    // The PC panel and its processes lead the pager, before the tile pages
    // the PC configured — each only when the PC left it on. The camera
    // page follows them, only when the PC turned it on and offers the
    // `pc.camera` capability (it does only while a camera is configured
    // there, so a PC without one never grows the page). Desk mode
    // already is a clock, so it keeps tiles only.
    val hasCameraCapability = device.has(PC_CAMERA_CAPABILITY)
    val panelKinds = if (embeddedInDesk) {
        emptyList()
    } else {
        buildList {
            if (panelConfig.panelPage || requestedPage == "panel") add("panel")
            if (panelConfig.processesPage || requestedPage == "processes") add("processes")
            if (cameraPageShown(panelConfig, hasCameraCapability) || requestedPage == "camera") {
                add("camera")
            }
        }
    }
    val panelPages = panelKinds.size
    val pagerState = rememberPagerState(pageCount = { panelPages + pages.size })
    val isFullScreen = fullScreen
    val onPanelPage = pagerState.currentPage < panelPages
    val currentPanelKind = panelKinds.getOrNull(pagerState.currentPage)
    // Load readings are asked for only while the panel or processes page
    // is current — not from the camera page, which asks for frames.
    val panelState = rememberPcPanelState(
        core,
        device,
        active = currentPanelKind == "panel" || currentPanelKind == "processes",
    )
    // The camera stream's status and size, shared by the panel
    // thumbnail and the camera page, and the one live source both
    // surfaces stream through.
    val cameraState = remember(device.id) { PcCameraState() }
    val cameraVideoSource = remember(core) { CorePcCameraVideoSource(core) }
    val cameraPageIndex = panelKinds.indexOf("camera")
    val onOpenCamera: () -> Unit = {
        if (cameraPageIndex >= 0) {
            scope.launch {
                if (reducedMotion) {
                    pagerState.scrollToPage(cameraPageIndex)
                } else {
                    pagerState.animateScrollToPage(cameraPageIndex)
                }
            }
        }
    }
    // A deck.show ask naming a page: jump the pager there as soon as the
    // ask lands, even when the Deck is already open on another page (a
    // motion alert arriving while the panel shows). Each ask is taken
    // once, by its seq; if its page isn't in the pager yet (the layout
    // or the camera capability still arriving), the ask waits for it
    // instead of being dropped. A camera ask also raises the temporary
    // motion banner over the live picture — the picture is the camera
    // page's own stream/snapshot, nothing is invented for the alert.
    var handledShowSeq by remember(device.id) { mutableStateOf<Long?>(null) }
    var motionBannerSeq by remember(device.id) { mutableStateOf<Long?>(null) }
    LaunchedEffect(showRequest, panelKinds, pages.size) {
        val request = showRequest ?: return@LaunchedEffect
        if (request.pcId != device.id || request.seq == handledShowSeq) return@LaunchedEffect
        val index = deckShowPageIndex(request.page, panelKinds, pages.size)
        if (index == null) {
            // No destination (or an unknown one) is taken as-is; a named
            // page missing from the pager stays pending for it to appear.
            if (request.page !in DECK_SHOW_PAGES) handledShowSeq = request.seq
            return@LaunchedEffect
        }
        handledShowSeq = request.seq
        if (request.page == "camera") motionBannerSeq = request.seq
        if (pagerState.currentPage != index) {
            if (reducedMotion) {
                pagerState.scrollToPage(index)
            } else {
                pagerState.animateScrollToPage(index)
            }
        }
    }
    LaunchedEffect(motionBannerSeq) {
        val seq = motionBannerSeq ?: return@LaunchedEffect
        delay(MOTION_BANNER_MS)
        if (motionBannerSeq == seq) motionBannerSeq = null
    }

    // Tell the PC the Deck is open here, and on which page, so its Deck
    // circle in the phone controls stays lit while this screen is up
    // (deck.open_state). Closing, leaving the foreground or disconnecting
    // reports closed; an older PC simply never lights up.
    val openPage = when {
        pagerState.currentPage < panelPages -> panelKinds[pagerState.currentPage]
        else -> "buttons"
    }
    val currentOpenPage = rememberUpdatedState(openPage)
    LaunchedEffect(device.id, device.online, openPage) {
        if (device.online) core.reportDeckOpen(device.id, true, openPage)
    }
    DisposableEffect(device.id, lifecycle) {
        val observer = androidx.lifecycle.LifecycleEventObserver { _, event ->
            when (event) {
                Lifecycle.Event.ON_START ->
                    core.reportDeckOpen(device.id, true, currentOpenPage.value)
                Lifecycle.Event.ON_STOP ->
                    core.reportDeckOpen(device.id, false, "")
                else -> {}
            }
        }
        lifecycle.addObserver(observer)
        onDispose {
            lifecycle.removeObserver(observer)
            core.reportDeckOpen(device.id, false, "")
        }
    }

    Column(
        modifier = modifier
            .fillMaxSize()
            .then(if (isFullScreen) Modifier.background(Color.Black) else Modifier)
            .padding(
                horizontal = if (isFullScreen) 0.dp else 16.dp,
                vertical = if (isFullScreen) 0.dp else if (isLandscape) 8.dp else 12.dp,
            ),
        verticalArrangement = Arrangement.spacedBy(if (isFullScreen) 0.dp else if (isLandscape) 8.dp else 12.dp),
    ) {
        // Header row, embedded in Desk only: full screen draws no chrome
        // over the panel (no back arrow, no PC name, no exit button).
        if (!isFullScreen) Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IconButton(onClick = onBack) {
                Icon(
                    painter = painterResource(NectarIcons.Back),
                    contentDescription = stringResource(R.string.action_back),
                )
            }
            Spacer(Modifier.width(4.dp))
            Column(modifier = Modifier.weight(1f)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(
                        device.name,
                        style = if (isLandscape) MaterialTheme.typography.titleMedium else MaterialTheme.typography.titleLarge,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Spacer(Modifier.width(8.dp))
                    Surface(
                        shape = CircleShape,
                        color = if (device.online) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.outline,
                        modifier = Modifier.size(8.dp),
                    ) {}
                }
                if (!isFullScreen && !isLandscape) {
                    Text(
                        stringResource(R.string.deck_hint, device.name),
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
        }

        // Compact PC audio header bar (volume, mute, and active output device).
        // The panel pages carry their own volume and status line.
        if (!isFullScreen && device.online && !onPanelPage) {
            DeckAudioHeaderBar(
                pcName = device.name,
                liveState = liveState,
                onSetPcAudio = { vol, muted -> core.setPcAudio(device.id, vol, muted) },
                onPickOutput = { output -> core.setPcAudioOutput(device.id, output) },
                onSetRadio = { wifi, bluetooth -> core.setPcRadio(device.id, wifi, bluetooth) },
                onDialogOpenChange = { audioBarBusy = it },
                onDraggingVolumeChange = { draggingVolume = it },
            )
        }

        // Status / permission banners (the panel pages say it in their footnote)
        if (onPanelPage) {
            // Nothing: PcPanelPage/PcProcessesPage carry the status.
        } else if (!device.online) {
            DeckBanner(
                title = stringResource(R.string.remote_offline_text, device.name),
                text = null,
                modifier = if (isFullScreen) Modifier.padding(16.dp) else Modifier,
            )
        } else if (access == Core.RemoteAccess.Denied) {
            DeckBanner(
                title = stringResource(R.string.remote_denied_title, device.name),
                text = stringResource(R.string.remote_denied_text, device.name),
                modifier = if (isFullScreen) Modifier.padding(16.dp) else Modifier,
            )
        } else if (commandsDenied) {
            DeckBanner(
                title = stringResource(R.string.deck_commands_denied_title, device.name),
                text = stringResource(R.string.deck_commands_denied_text, device.name),
                onDismiss = { commandsDenied = false },
                modifier = if (isFullScreen) Modifier.padding(16.dp) else Modifier,
            )
        }

        // Page tabs, embedded in Desk only: full screen pages by swiping.
        if (!isFullScreen && panelPages + pages.size > 1) {
            val tabNames = buildList {
                panelKinds.forEach { kind ->
                    add(
                        stringResource(
                            when (kind) {
                                "panel" -> R.string.deck_panel_page
                                "camera" -> R.string.deck_camera_page
                                else -> R.string.deck_processes_page
                            },
                        ),
                    )
                }
                pages.forEach { add(it.name) }
            }
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                tabNames.forEachIndexed { index, name ->
                    FilterChip(
                        selected = pagerState.currentPage == index,
                        onClick = {
                            scope.launch {
                                if (reducedMotion) {
                                    pagerState.scrollToPage(index)
                                } else {
                                    pagerState.animateScrollToPage(index)
                                }
                            }
                        },
                        label = {
                            Text(
                                name,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        },
                    )
                }
            }
        }

        Box(
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f),
        ) {
            // Swipable pages: PC panel, its processes, its camera, then tiles
            HorizontalPager(
                state = pagerState,
                modifier = Modifier.fillMaxSize(),
            ) { pageIndex ->
                if (pageIndex < panelPages) {
                    when (panelKinds[pageIndex]) {
                        "panel" -> PcPanelPage(
                            device = device,
                            core = core,
                            liveState = liveState,
                            panel = panelState,
                            active = pagerState.currentPage == pageIndex,
                            landscape = isLandscape,
                            config = panelConfig,
                            cameraState = cameraState,
                            cameraVideoSource = cameraVideoSource,
                            onOpenCamera = onOpenCamera,
                        )
                        "camera" -> PcCameraPage(
                            device = device,
                            state = cameraState,
                            active = pagerState.currentPage == pageIndex,
                            config = panelConfig,
                            videoSource = cameraVideoSource,
                        )
                        else -> PcProcessesPage(
                            device = device,
                            panel = panelState,
                            landscape = isLandscape,
                            config = panelConfig,
                        )
                    }
                    return@HorizontalPager
                }
                val page = pages.getOrNull(pageIndex - panelPages) ?: pages.first()
                if (page.tiles.isEmpty()) {
                    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                        Text(
                            stringResource(R.string.deck_empty_page, device.name),
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialResource.onSurfaceVariant(),
                            textAlign = TextAlign.Center,
                            modifier = Modifier.padding(24.dp),
                        )
                    }
                } else {
                    val largeFont = LocalConfiguration.current.fontScale >= 1.2f
                    val columns = when {
                        isLandscape -> if (largeFont) 3 else 4
                        largeFont -> 2
                        else -> 3
                    }
                    LazyVerticalGrid(
                        columns = GridCells.Fixed(columns),
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(horizontal = if (isFullScreen) 16.dp else 0.dp, vertical = if (isFullScreen) 16.dp else 4.dp),
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        items(page.tiles, key = { it.id }) { tile ->
                            DeckTileButton(
                                tile = tile,
                                picture = rememberDeckPicture(core, device.id, tile.image, device.deckLayout),
                                liveState = liveState,
                                compact = isLandscape,
                                enabled = device.online,
                                onPress = { onTilePress(tile) },
                            )
                        }
                    }
                }
            }
            // A motion alert's banner, over the camera page's own live
            // picture for a few seconds; it never covers the status dot
            // and leaves on its own.
            AnimatedVisibility(
                visible = motionBannerSeq != null && currentPanelKind == "camera",
                enter = fadeIn(),
                exit = fadeOut(),
                modifier = Modifier
                    .align(Alignment.TopCenter)
                    .padding(top = 16.dp),
            ) {
                Surface(
                    shape = MaterialTheme.shapes.large,
                    color = MaterialTheme.colorScheme.errorContainer,
                    contentColor = MaterialTheme.colorScheme.onErrorContainer,
                ) {
                    Text(
                        stringResource(R.string.deck_camera_motion_detected),
                        style = MaterialTheme.typography.titleSmall,
                        fontWeight = FontWeight.SemiBold,
                        modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp),
                    )
                }
            }
        }
    }
}

/** The pages a `deck.show` ask may name as its destination. */
internal val DECK_SHOW_PAGES = setOf("panel", "processes", "buttons", "camera")

/** How long a motion alert's banner stays over the camera picture. */
private const val MOTION_BANNER_MS = 8_000L

/**
 * Where a `deck.show` destination sits in the pager: panel kinds lead,
 * then the tile pages ("buttons" is the first of them). Null when the
 * ask names no destination, an unknown one, or a page the pager
 * doesn't currently hold.
 */
internal fun deckShowPageIndex(page: String, panelKinds: List<String>, tilePageCount: Int): Int? =
    when (page) {
        "panel", "processes", "camera" -> panelKinds.indexOf(page).takeIf { it >= 0 }
        "buttons" -> panelKinds.size.takeIf { tilePageCount > 0 }
        else -> null
    }

private const val KIND_RESTART = "restart_pc"
private const val KIND_SHUT_DOWN = "shut_down_pc"
private const val KIND_MACRO = "macro"

/** A Deck button asks first for restart and shut down, wherever the tile is shown. */
@Composable
internal fun rememberDeckTilePress(
    pcId: String,
    pcName: String,
    session: Any? = null,
    canPress: (DeckTile) -> Boolean,
    // Before `onPress`, so a trailing lambda at a call site stays `onPress`.
    onConfirmingChange: (Boolean) -> Unit = {},
    onPress: (DeckTile) -> Unit,
): (DeckTile) -> Unit {
    val view = LocalView.current
    var confirming by remember(pcId, session) { mutableStateOf<DeckTile?>(null) }
    LaunchedEffect(confirming != null) { onConfirmingChange(confirming != null) }
    DisposableEffect(Unit) { onDispose { onConfirmingChange(false) } }
    confirming?.let { tile ->
        val restart = tile.kind == KIND_RESTART
        val available = canPress(tile)
        LaunchedEffect(available) {
            if (!available) confirming = null
        }
        AlertDialog(
            onDismissRequest = { confirming = null },
            title = {
                Text(stringResource(
                    if (restart) R.string.deck_confirm_restart_title else R.string.deck_confirm_shut_down_title,
                    pcName,
                ))
            },
            text = { Text(stringResource(R.string.deck_confirm_power_text)) },
            confirmButton = {
                TextButton(enabled = available, onClick = {
                    confirming = null
                    if (canPress(tile)) onPress(tile)
                }) {
                    Text(stringResource(if (restart) R.string.deck_confirm_restart else R.string.deck_confirm_shut_down))
                }
            },
            dismissButton = {
                TextButton(onClick = { confirming = null }) { Text(stringResource(android.R.string.cancel)) }
            },
        )
    }

    return { tile ->
        if (canPress(tile)) {
            view.performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP)
            if (tile.kind == KIND_RESTART || tile.kind == KIND_SHUT_DOWN) {
                confirming = tile
            } else {
                onPress(tile)
            }
        }
    }
}

/** The shade at the bottom of a tile's picture, under its label. */
private val PICTURE_SHADE = Color.Black.copy(alpha = 0.7f)

private object MaterialResource {
    @Composable
    fun onSurfaceVariant(): Color = MaterialTheme.colorScheme.onSurfaceVariant
}

@Composable
private fun DeckAudioHeaderBar(
    pcName: String,
    liveState: DeckState,
    onSetPcAudio: (volume: Int?, muted: Boolean?) -> Unit,
    onPickOutput: (String) -> Unit,
    onSetRadio: (wifi: Boolean?, bluetooth: Boolean?) -> Unit,
    onDialogOpenChange: (Boolean) -> Unit = {},
    onDraggingVolumeChange: (Boolean) -> Unit = {},
) {
    var draggingVolume by remember { mutableStateOf<Float?>(null) }
    var lastSentVolume by remember { mutableStateOf(liveState.volume.toInt()) }
    if (draggingVolume == null) {
        lastSentVolume = liveState.volume.toInt()
    }
    var showOutputs by remember { mutableStateOf(false) }
    var radioDialogOpen by remember { mutableStateOf(false) }
    LaunchedEffect(draggingVolume != null) { onDraggingVolumeChange(draggingVolume != null) }
    LaunchedEffect(showOutputs || radioDialogOpen) { onDialogOpenChange(showOutputs || radioDialogOpen) }
    DisposableEffect(Unit) {
        onDispose {
            onDraggingVolumeChange(false)
            onDialogOpenChange(false)
        }
    }
    val shownVolume = draggingVolume?.roundToInt() ?: liveState.volume.toInt()
    val defaultOutput = liveState.outputDevices.firstOrNull { it.isDefault } ?: liveState.outputDevices.firstOrNull()
    val volumeLabel = stringResource(R.string.pc_audio_volume)

    Surface(
        shape = MaterialTheme.shapes.large,
        color = MaterialTheme.colorScheme.surfaceContainer,
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(
            modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 6.dp),
            verticalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                FilledTonalButton(
                    onClick = { onSetPcAudio(null, !liveState.muted) },
                    contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp),
                ) {
                    Text(
                        stringResource(if (liveState.muted) R.string.pc_audio_unmute else R.string.pc_audio_mute),
                        style = MaterialTheme.typography.labelMedium,
                        maxLines = 1,
                    )
                }
                Slider(
                    value = (draggingVolume ?: liveState.volume.toFloat()).coerceIn(0f, 100f),
                    onValueChange = { v ->
                        draggingVolume = v
                        val rounded = v.roundToInt()
                        if (rounded != lastSentVolume) {
                            lastSentVolume = rounded
                            onSetPcAudio(rounded, null)
                        }
                    },
                    onValueChangeFinished = { draggingVolume = null },
                    valueRange = 0f..100f,
                    modifier = Modifier
                        .weight(1f)
                        .semantics { contentDescription = volumeLabel },
                )
                Text(
                    text = if (liveState.muted) {
                        stringResource(R.string.pc_audio_muted)
                    } else {
                        stringResource(R.string.deck_volume_percent, shownVolume)
                    },
                    style = MaterialTheme.typography.labelMedium,
                )
            }
            if (defaultOutput != null) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable(role = Role.Button) { showOutputs = true }
                        .padding(horizontal = 4.dp, vertical = 2.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(
                        text = stringResource(R.string.pc_audio_output, defaultOutput.name),
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f),
                    )
                    if (liveState.outputDevices.size > 1) {
                        Spacer(Modifier.width(8.dp))
                        Text(
                            text = "${liveState.outputDevices.size}",
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.primary,
                        )
                    }
                }
            }
            // The PC's Wi-Fi and Bluetooth (#636).
            app.zorya.android.ui.home.PcRadioSwitches(
                pcName = pcName,
                state = liveState,
                onSet = onSetRadio,
                modifier = Modifier.padding(horizontal = 4.dp),
                onDialogOpenChange = { radioDialogOpen = it },
            )
        }
    }

    if (showOutputs && liveState.outputDevices.isNotEmpty()) {
        PcAudioOutputsDialog(
            pcName = pcName,
            devices = liveState.outputDevices.filterNot { it.id == "zorya:phone_speaker" },
            onPick = { output ->
                onPickOutput(output)
                showOutputs = false
            },
            onDismiss = { showOutputs = false },
        )
    }
}

@Composable
private fun DeckBanner(
    title: String,
    text: String?,
    onDismiss: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
) {
    Surface(
        modifier = modifier,
        shape = MaterialTheme.shapes.large,
        color = MaterialTheme.colorScheme.secondaryContainer,
        contentColor = MaterialTheme.colorScheme.onSecondaryContainer,
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(title, style = MaterialTheme.typography.titleSmall)
                if (text != null) {
                    Spacer(Modifier.height(2.dp))
                    Text(text, style = MaterialTheme.typography.bodySmall)
                }
            }
            if (onDismiss != null) {
                val dismissLabel = stringResource(R.string.action_dismiss)
                IconButton(onClick = onDismiss) {
                    Icon(
                        painter = painterResource(NectarIcons.Close),
                        contentDescription = dismissLabel,
                        modifier = Modifier.size(NectarIconSize.Md),
                    )
                }
            }
        }
    }
}

private data class TilePalette(
    val bg: Color,
    val border: Color,
    val accent: Color,
    val fg: Color,
    val iconWell: Color,
)

@Composable
private fun tilePalette(highlighted: Boolean): TilePalette {
    val scheme = MaterialTheme.colorScheme
    return if (highlighted) {
        TilePalette(
            bg = scheme.primaryContainer,
            border = scheme.primary,
            accent = scheme.primary,
            fg = scheme.onPrimaryContainer,
            iconWell = scheme.surfaceContainerHigh,
        )
    } else {
        TilePalette(
            bg = scheme.surfaceContainerHigh,
            border = scheme.outlineVariant,
            accent = scheme.primary,
            fg = scheme.onSurface,
            iconWell = scheme.secondaryContainer,
        )
    }
}

@Composable
internal fun liveBadgeText(tile: DeckTile, state: DeckState): String? = when (tile.kind) {
    // On and off in turn (#640).
    "toggle" -> stringResource(if (tile.id in state.togglesOn) R.string.deck_on else R.string.deck_off)
    "media_play_pause" -> stringResource(if (state.playing) R.string.deck_playing else R.string.deck_paused)
    "volume_mute" ->
        if (state.muted) stringResource(R.string.deck_muted)
        else if (state.volume > 0u) stringResource(R.string.deck_volume_percent, state.volume.toInt())
        else null
    "mic_mute" -> when (state.micMuted) {
        true -> stringResource(R.string.deck_muted)
        false -> stringResource(R.string.deck_live)
        null -> null
    }
    else -> null
}

internal fun isLiveHighlighted(tile: DeckTile, state: DeckState): Boolean = when (tile.kind) {
    "toggle" -> tile.id in state.togglesOn
    "media_play_pause" -> state.playing
    "volume_mute" -> state.muted
    "mic_mute" -> state.micMuted == true
    else -> false
}

private fun effectiveIcon(tile: DeckTile, state: DeckState): String = when {
    tile.kind == "media_play_pause" && state.playing -> "pause"
    tile.kind == "mic_mute" && state.micMuted == true -> "mic_off"
    tile.kind == "volume_mute" && state.muted -> "volume_off"
    tile.kind == "toggle" && tile.icon == "toggle" && tile.id in state.togglesOn -> "toggle_on"
    else -> tile.icon
}

internal fun deckTileIcon(tile: DeckTile, state: DeckState? = null): Int =
    NectarIcons.forDeckIcon(
        name = if (state == null) tile.icon else effectiveIcon(tile, state),
        highlighted = state != null && isLiveHighlighted(tile, state),
    )

/**
 * The picture `image` of a tile on PC `deviceId`'s Deck (#490), or null while
 * the phone doesn't have it or it doesn't decode. Looked for again on each
 * new `layout`, since the core sends the layout again once it has fetched one.
 */
@Composable
private fun rememberDeckPicture(core: Core, deviceId: String, image: String?, layout: DeckLayout?): ImageBitmap? {
    val picture by produceState(image?.let { deckPictures.cached(it) }, deviceId, image, layout) {
        if (image == null) {
            value = null
            return@produceState
        }
        val cached = deckPictures.cached(image)
        value = cached ?: withContext(Dispatchers.IO) {
            deckPictures.load(image) { core.deckImage(deviceId, image) }
        }
    }
    return picture
}

@Composable
private fun DeckTileButton(
    tile: DeckTile,
    picture: ImageBitmap?,
    liveState: DeckState,
    compact: Boolean,
    enabled: Boolean,
    onPress: () -> Unit,
) {
    val reducedMotion = LocalReducedMotion.current
    val badge = liveBadgeText(tile, liveState)
    val highlighted = isLiveHighlighted(tile, liveState)
    val palette = tilePalette(highlighted)
    val currentOnPress by rememberUpdatedState(onPress)

    var pressed by remember { mutableStateOf(false) }
    val scale by animateFloatAsState(
        targetValue = if (pressed && !reducedMotion) 0.96f else 1f,
        animationSpec = if (reducedMotion) snap() else spring(stiffness = Spring.StiffnessHigh),
        label = "tileScale",
    )

    val a11yDescription = if (badge != null) {
        stringResource(R.string.deck_tile_with_badge, tile.label, badge)
    } else {
        tile.label
    }
    val fontScale = LocalConfiguration.current.fontScale.coerceIn(1f, 1.35f)
    val tileHeight = ((if (compact) 98 else 118) * fontScale).dp

    Surface(
        shape = MaterialTheme.shapes.large,
        color = palette.bg.copy(alpha = if (enabled) 1f else 0.55f),
        contentColor = palette.fg,
        border = BorderStroke(
            width = if (highlighted) 2.dp else 1.dp,
            color = if (highlighted) palette.accent else palette.border,
        ),
        modifier = Modifier
            .fillMaxWidth()
            .height(tileHeight)
            .graphicsLayer {
                scaleX = scale
                scaleY = scale
            }
            .semantics(mergeDescendants = true) {
                role = Role.Button
                contentDescription = a11yDescription
                if (enabled) {
                    onClick(label = a11yDescription) {
                        currentOnPress()
                        true
                    }
                }
            }
            .pointerInput(enabled, tile.id) {
                if (!enabled) return@pointerInput
                detectTapGestures(
                    onPress = {
                        pressed = true
                        try {
                            if (tryAwaitRelease()) {
                                currentOnPress()
                            }
                        } finally {
                            pressed = false
                        }
                    },
                )
            },
    ) {
        // The tile's picture fills it, under a shade that keeps the label
        // readable; the Surface clips it to the tile's rounded shape.
        if (picture != null) {
            Image(
                bitmap = picture,
                contentDescription = null,
                contentScale = ContentScale.Crop,
                alpha = if (enabled) 1f else 0.55f,
                modifier = Modifier.fillMaxSize(),
            )
            Box(
                Modifier
                    .fillMaxSize()
                    .background(Brush.verticalGradient(0.4f to Color.Transparent, 1f to PICTURE_SHADE)),
            )
        }
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(horizontal = 11.dp, vertical = 10.dp),
            verticalArrangement = Arrangement.SpaceBetween,
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = if (picture != null) Arrangement.End else Arrangement.SpaceBetween,
                verticalAlignment = Alignment.Top,
            ) {
                if (picture == null) {
                    Box(
                        modifier = Modifier
                            .size(if (compact) 34.dp else 36.dp)
                            .background(palette.iconWell, MaterialTheme.shapes.medium),
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            painter = painterResource(deckTileIcon(tile, liveState)),
                            contentDescription = null,
                            tint = palette.fg,
                            modifier = Modifier.size(if (compact) NectarIconSize.Sm else NectarIconSize.Md),
                        )
                    }
                }

                if (badge != null) {
                    Spacer(Modifier.width(6.dp))
                    Surface(
                        shape = CircleShape,
                        color = if (highlighted) palette.accent else palette.iconWell,
                        contentColor = if (highlighted) MaterialTheme.colorScheme.onPrimary else palette.fg,
                    ) {
                        Text(
                            text = badge,
                            style = MaterialTheme.typography.labelSmall,
                            fontWeight = FontWeight.SemiBold,
                            maxLines = 1,
                            softWrap = false,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.padding(horizontal = 6.dp, vertical = 2.dp),
                        )
                    }
                }
            }

            Text(
                text = tile.label,
                style = if (compact) MaterialTheme.typography.labelLarge else MaterialTheme.typography.titleSmall,
                fontWeight = FontWeight.SemiBold,
                color = if (picture != null) Color.White else palette.fg,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

private fun fallbackDefaultLayout(context: Context): DeckLayout = DeckLayout(
    panel = DefaultDeckPanelConfig,
    pages = listOf(
        DeckPage(
            id = "main",
            name = context.getString(R.string.deck_default_page_main),
            tiles = listOf(
                DeckTile("play_pause", context.getString(R.string.deck_default_play_pause), "play", "amber", "media_play_pause", image = null),
                DeckTile("prev_track", context.getString(R.string.deck_default_previous), "skip_previous", "slate", "media_previous", image = null),
                DeckTile("next_track", context.getString(R.string.deck_default_next), "skip_next", "slate", "media_next", image = null),
                DeckTile("vol_down", context.getString(R.string.deck_default_volume_down), "volume_down", "teal", "volume_down", image = null),
                DeckTile("vol_up", context.getString(R.string.deck_default_volume_up), "volume_up", "teal", "volume_up", image = null),
                DeckTile("vol_mute", context.getString(R.string.deck_default_volume_mute), "volume_off", "teal", "volume_mute", image = null),
                DeckTile("mic_mute", context.getString(R.string.deck_default_mic_mute), "mic", "coral", "mic_mute", image = null),
                DeckTile("show_desktop", context.getString(R.string.deck_default_show_desktop), "desktop", "blue", "show_desktop", image = null),
                DeckTile("switch_window", context.getString(R.string.deck_default_switch_window), "switch_window", "blue", "switch_window", image = null),
                DeckTile("screenshot", context.getString(R.string.deck_default_screenshot), "screenshot", "violet", "screenshot", image = null),
                DeckTile("lock_pc", context.getString(R.string.deck_default_lock_pc), "lock", "red", "lock_pc", image = null),
            ),
        ),
    ),
)

/**
 * The string for a label the PC's default Deck uses, or null for one the user
 * chose. The PC sends these in English, whatever language this phone is in.
 */
internal fun defaultDeckLabel(label: String): Int? = when (label) {
    "Play / pause" -> R.string.deck_default_play_pause
    "Previous" -> R.string.deck_default_previous
    "Next" -> R.string.deck_default_next
    "Volume down" -> R.string.deck_default_volume_down
    "Volume up" -> R.string.deck_default_volume_up
    "Mute audio" -> R.string.deck_default_volume_mute
    "Mic mute" -> R.string.deck_default_mic_mute
    "Show desktop" -> R.string.deck_default_show_desktop
    "Switch window" -> R.string.deck_default_switch_window
    "Screenshot" -> R.string.deck_default_screenshot
    "Lock PC" -> R.string.deck_default_lock_pc
    "Restart" -> R.string.deck_default_restart
    "Shut down" -> R.string.deck_default_shut_down
    "Macro" -> R.string.deck_default_macro
    "Zoom in" -> R.string.remote_zoom_in
    "Zoom out" -> R.string.remote_zoom_out
    "Magnifier off" -> R.string.remote_magnifier_off
    else -> null
}

@Composable
internal fun deckTileLabel(tile: DeckTile): String =
    defaultDeckLabel(tile.label)?.let { stringResource(it) } ?: tile.label

private fun localizedDefaults(layout: DeckLayout, context: android.content.Context) = layout.copy(
    pages = layout.pages.map { page ->
        page.copy(
            name = if (page.id == "main" && page.name == "Main") {
                context.getString(R.string.deck_default_page_main)
            } else {
                page.name
            },
            tiles = page.tiles.map { tile ->
                defaultDeckLabel(tile.label)?.let { tile.copy(label = context.getString(it)) } ?: tile
            },
        )
    },
)
