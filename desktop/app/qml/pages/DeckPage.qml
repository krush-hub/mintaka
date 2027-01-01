// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick.Dialogs
import app.zorya

// Deck editor: configure pages of one-tap control tiles for paired phones,
// preview live PC states (volume, mic mute, media), and test actions locally.
Item {
    id: page
    property bool active: false
    readonly property bool windowShown: Window.window !== null
        && Window.window.visible
        && Window.window.visibility !== Window.Hidden
        && Window.window.visibility !== Window.Minimized
    readonly property bool liveActive: active && windowShown
    onLiveActiveChanged: DeckController.setPageActive(liveActive)
    Component.onCompleted: {
        if (liveActive) DeckController.setPageActive(true)
        cameraHostText = cameraOptions.host || ""
    }
    Component.onDestruction: DeckController.setPageActive(false)

    visible: active

    readonly property var pagesList: {
        try {
            const parsed = JSON.parse(DeckController.pagesJson)
            return Array.isArray(parsed) && parsed.length > 0 ? parsed : [{ id: "main", name: qsTr("Main"), tiles: [] }]
        } catch (e) {
            return [{ id: "main", name: qsTr("Main"), tiles: [] }]
        }
    }
    // What the phone's panel pages show, chosen here on the PC and sent in
    // deck.layout; the phone only displays it.
    readonly property var panelOptions: {
        try {
            return JSON.parse(DeckController.panelJson)
        } catch (e) {
            return ({})
        }
    }
    // The Mibo camera configured on this PC: host and whether a key is
    // saved. The key itself never comes back to this page, let alone to
    // a phone; the phone only receives the live stream.
    readonly property var cameraOptions: {
        try {
            return JSON.parse(DeckController.cameraJson)
        } catch (e) {
            return ({})
        }
    }
    readonly property bool cameraConfigured: cameraOptions.configured === true
    // Camera features chosen here (alerts, recording, privacy, …), live
    // status, event history and recordings. Every function has its own
    // switch below; all start off.
    readonly property var cameraFeaturesData: {
        try {
            return JSON.parse(DeckController.cameraFeaturesJson)
        } catch (e) {
            return ({})
        }
    }
    readonly property var cameraFeatures: cameraFeaturesData.features || ({})
    readonly property var cameraFeatureStatus: cameraFeaturesData.status || ({})
    readonly property var cameraEvents: cameraFeaturesData.events || []
    readonly property var cameraRecordings: cameraFeaturesData.recordings || []
    readonly property var secondCamera: cameraFeaturesData.second || ({})
    readonly property var cameraFeatureChoices: [
        { key: "motionAlert", label: qsTr("Motion detection alert") },
        { key: "personAlert", label: qsTr("Person detection alert") },
        { key: "zoneAlert", label: qsTr("Watched zone alert") },
        { key: "jumpToCamera", label: qsTr("On motion, Deck jumps straight to the camera") },
        { key: "alertPhoto", label: qsTr("Alert photo in the history") },
        { key: "recordContinuous", label: qsTr("Record continuously on this PC") },
        { key: "recordMotion", label: qsTr("Record when motion is detected") },
        { key: "quickSnapshot", label: qsTr("Quick snapshot button") },
        { key: "timeline", label: qsTr("Recording timeline (DVR)") },
        { key: "listenAudio", label: qsTr("Listen to the camera audio") },
        { key: "talkAudio", label: qsTr("Talk through the camera") },
        { key: "privacyMode", label: qsTr("Privacy mode") },
        { key: "nightVision", label: qsTr("Manual night vision") },
        { key: "history", label: qsTr("Event history") },
        { key: "secondCamera", label: qsTr("Second camera") }
    ]
    function cameraKindLabel(kind) {
        if (kind === "person") return qsTr("Person detected")
        if (kind === "zone") return qsTr("Movement in the watched zone")
        return qsTr("Motion detected")
    }
    property string cameraHostText: ""
    property string cameraStatus: ""
    // Immediate answer to the last camera-function switch flipped:
    // what was turned on/off, so a click is never silent.
    property string cameraFeatureFeedback: ""
    property string cameraPicture: ""
    property bool cameraTesting: false
    readonly property var panelChoices: [
        { key: "panelPage", label: qsTr("Panel page") },
        { key: "processesPage", label: qsTr("Processes page") },
        { key: "buttonsPage", label: qsTr("Button pages") },
        { key: "alwaysFullscreen", label: qsTr("Always full screen on the phone") }
    ]
    // ---- Live phone preview of the panel pages ----
    // The same screen the phone shows, in phone shape (landscape), with
    // this PC's real readings (PcStats, sampled only while this page is
    // up). Cards are switched and reordered on the preview itself; the
    // theme swatches recolor it. Every choice saves here and rides
    // deck.layout to the phone, which only displays it.
    property string previewPage: "panel"
    property var previewNow: new Date()
    readonly property var previewStats: {
        if (PcStats.revision < 0)
            return ({})
        try {
            return JSON.parse(PcStats.snapshotJson)
        } catch (e) {
            return ({})
        }
    }
    readonly property var panelThemes: [
        { name: qsTr("Zorya"), bg: "#050607", card: "#101214", border: "#24ffffff",
          text: "#f2f5f7", muted: "#9aa3ad", accent: "#2fd8c8",
          cpu: "#2fd8c8", gpu: "#7ee787", ram: "#b392f0", ping: "#79b8ff" },
        { name: qsTr("Violet"), bg: "#0b0618", card: "#17102b", border: "#2affffff",
          text: "#f4f0ff", muted: "#a79bc4", accent: "#b392f0",
          cpu: "#b392f0", gpu: "#2fd8c8", ram: "#ff8fab", ping: "#79b8ff" },
        { name: qsTr("Amber"), bg: "#120b04", card: "#211608", border: "#2affffff",
          text: "#fff6e8", muted: "#c4a87e", accent: "#ffb454",
          cpu: "#ffb454", gpu: "#7ee787", ram: "#ff8f6b", ping: "#79b8ff" },
        { name: qsTr("Graphite"), bg: "#0a0a0b", card: "#17181a", border: "#33ffffff",
          text: "#f2f2f2", muted: "#9a9a9a", accent: "#e8e8e8",
          cpu: "#e8e8e8", gpu: "#bdbdbd", ram: "#9a9a9a", ping: "#7a7a7a" }
    ]
    readonly property int previewThemeIndex: {
        const t = panelOptions.theme
        return (typeof t === "number" && t >= 0 && t < panelThemes.length) ? t : 0
    }
    readonly property var previewTheme: panelThemes[previewThemeIndex]
    function previewCard(key) {
        const s = previewStats
        const gpu = s.gpu || null
        const fmtBytes = (n) => {
            if (!n || n <= 0) return "0 MB"
            if (n >= 1073741824) return (n / 1073741824).toFixed(1) + " GB"
            return Math.round(n / 1048576) + " MB"
        }
        if (key === "cpu")
            return { key: key, title: qsTr("CPU"), color: previewTheme.cpu, option: "cpuCard",
                     value: (s.cpuPercent === null || s.cpuPercent === undefined) ? "—" : String(Math.round(s.cpuPercent)),
                     unit: "%",
                     detail: s.cpuName ? s.cpuName
                         : (s.processCount ? qsTr("%1 processes").arg(s.processCount) : "") }
        if (key === "gpu") {
            let value = "—"
            let detail = gpu ? (gpu.name || "") : ""
            if (gpu && gpu.utilPercent !== null && gpu.utilPercent !== undefined) {
                value = String(Math.round(gpu.utilPercent))
            } else if (gpu && gpu.vramTotal > 0 && gpu.vramUsed !== null && gpu.vramUsed !== undefined) {
                value = String(Math.round(gpu.vramUsed * 100 / gpu.vramTotal))
                detail = qsTr("VRAM %1 / %2").arg(fmtBytes(gpu.vramUsed)).arg(fmtBytes(gpu.vramTotal))
                    + (gpu.name ? "\n" + gpu.name : "")
            }
            return { key: key, title: qsTr("GPU"), color: previewTheme.gpu, option: "gpuCard",
                     value: value, unit: "%", detail: detail }
        }
        if (key === "ram")
            return { key: key, title: qsTr("RAM"), color: previewTheme.ram, option: "ramCard",
                     value: s.memTotalBytes > 0 ? String(Math.round(s.memPercent || 0)) : "—",
                     unit: "%",
                     detail: s.memTotalBytes > 0
                         ? fmtBytes(s.memUsedBytes) + " / " + fmtBytes(s.memTotalBytes) : "" }
        // The internet ping this PC measures itself, as the phone shows it.
        return { key: key, title: qsTr("Ping"), color: previewTheme.ping, option: "pingCard",
                 value: (s.pingMs === null || s.pingMs === undefined) ? "—" : String(Math.round(s.pingMs)),
                 unit: "ms",
                 detail: (s.pingAvgMs === null || s.pingAvgMs === undefined) ? ""
                     : qsTr("Average %1 ms · loss %2%").arg(s.pingAvgMs.toFixed(1))
                         .arg(Math.round(s.pingLossPercent || 0)) }
    }
    // ---- Free widget layout of the panel preview ----
    // Every block of the panel is a widget here — clock, now playing,
    // the four load cards and the camera — dragged and resized freely
    // (bottom-right handle). Geometry is permille of the preview
    // stage, saved in deck.layout; the phone obeys the same numbers.
    // Until something is dragged, the arrangement is automatic: the
    // shown widgets share the stage proportionally, so turning the
    // camera or a card on or off reflows everything back to a tidy
    // size by itself. Dragging or resizing makes it manual (toggles
    // then leave the geometry alone); "Restore arrangement" returns
    // to the automatic layout.
    readonly property var previewWidgetDefs: [
        { id: 4, key: "clock", option: "clock", row: 0, weight: 43 },
        { id: 5, key: "media", option: "media", row: 0, weight: 57 },
        { id: 0, key: "cpu", option: "cpuCard", row: 1, weight: 20 },
        { id: 1, key: "gpu", option: "gpuCard", row: 1, weight: 20 },
        { id: 2, key: "ram", option: "ramCard", row: 1, weight: 20 },
        { id: 3, key: "ping", option: "pingCard", row: 1, weight: 20 },
        { id: 6, key: "camera", option: "cameraThumbnail", row: 1, weight: 27 }
    ]
    function previewWidgetShown(widget, overrideKey, overrideValue) {
        if (overrideKey !== undefined && widget.key === overrideKey)
            return overrideValue === true
        return widget.key === "camera"
            ? panelOptions.cameraThumbnail === true
            : panelOptions[widget.option] !== false
    }
    // The automatic arrangement for a shown set: clock/media share
    // the top row, cards/camera the bottom, widths proportional to
    // each widget's weight (the camera wider, so it stays readable).
    // A row with nothing shown gives its height to the other.
    function autoPreviewLayout(overrideKey, overrideValue) {
        const gapX = 15, gapY = 30
        const rows = [[], []]
        for (const def of previewWidgetDefs)
            if (previewWidgetShown(def, overrideKey, overrideValue))
                rows[def.row].push(def)
        const bothRows = rows[0].length > 0 && rows[1].length > 0
        const heights = bothRows ? [520, 450] : [1000, 1000]
        const out = {}
        rows.forEach((row, r) => {
            if (row.length === 0) return
            const totalWeight = row.reduce((sum, d) => sum + d.weight, 0)
            const usable = 1000 - gapX * (row.length - 1)
            let x = 0
            row.forEach((def, i) => {
                const w = i === row.length - 1 ? 1000 - x
                    : Math.round(usable * def.weight / totalWeight)
                out[def.id] = { id: def.id, x: x, y: r === 1 && bothRows ? 550 : 0,
                                width: w, height: heights[r] }
                x += w + gapX
            })
        })
        return out
    }
    readonly property var previewWidgets: {
        const saved = {}
        const raw = panelOptions.panelWidgets
        if (Array.isArray(raw)) {
            for (const w of raw)
                if (w && typeof w.id === "number")
                    saved[w.id] = w
        }
        const auto = autoPreviewLayout()
        return previewWidgetDefs.map(def => {
            const w = saved[def.id] || auto[def.id]
                || { x: 760, y: 550, width: 240, height: 450 }
            return { id: def.id, key: def.key, option: def.option,
                     x: w.x, y: w.y, width: w.width, height: w.height }
        })
    }
    // Automatic while nothing was dragged: no saved layout, or the
    // saved geometry is exactly the automatic one for what is shown.
    readonly property bool previewLayoutAuto: {
        const raw = panelOptions.panelWidgets
        if (!Array.isArray(raw) || raw.length === 0)
            return true
        const auto = autoPreviewLayout()
        for (const w of previewWidgets) {
            if (!previewWidgetShown(w))
                continue
            const a = auto[w.id]
            if (!a || Math.abs(w.x - a.x) > 2 || Math.abs(w.y - a.y) > 2
                    || Math.abs(w.width - a.width) > 2
                    || Math.abs(w.height - a.height) > 2)
                return false
        }
        return true
    }
    function savePreviewLayout(geometryById) {
        const clamp = (v, lo, hi) => Math.max(lo, Math.min(hi, Math.round(v)))
        const list = previewWidgets.map(w => {
            const g = geometryById[w.id] || w
            const width = clamp(g.width, 60, 1000)
            const height = clamp(g.height, 60, 1000)
            return { id: w.id, x: clamp(g.x, 0, 1000 - width),
                     y: clamp(g.y, 0, 1000 - height), width: width, height: height }
        })
        DeckController.setPanelWidgets(JSON.stringify(list))
    }
    function savePreviewWidget(widget, x, y, width, height) {
        const geometry = {}
        geometry[widget.id] = { x: x, y: y, width: width, height: height }
        savePreviewLayout(geometry)
    }
    // Toggling a widget in the automatic layout reflows the rest
    // proportionally; a manual layout is left exactly as arranged.
    function togglePreviewWidget(widget, next) {
        const wasAuto = previewLayoutAuto
        DeckController.setPanelOption(widget.option, next)
        if (wasAuto)
            savePreviewLayout(autoPreviewLayout(widget.key, next))
    }
    function restorePreviewLayout() {
        savePreviewLayout(autoPreviewLayout())
    }
    // Snap a dragged edge (permille) to the stage edges/center and to
    // the other shown widgets' edges/centers within reach; returns
    // the snapped value and the guide line to draw, or -1.
    function snapPreviewEdge(value, size, others, horizontal) {
        const reach = 14
        const mine = [value, value + size / 2, value + size]
        let best = null
        const targets = [0, 500, 1000]
        for (const o of others) {
            const start = horizontal ? o.x : o.y
            const span = horizontal ? o.width : o.height
            targets.push(start, start + span / 2, start + span)
        }
        for (const target of targets)
            for (let i = 0; i < 3; i++) {
                const delta = target - mine[i]
                if (Math.abs(delta) <= reach
                        && (best === null || Math.abs(delta) < Math.abs(best.delta)))
                    best = { delta: delta, guide: target }
            }
        return best
    }
    // Where a dropped widget may stand without covering a shown
    // neighbour: itself when free, else the nearest free grid spot,
    // else null (the drop is refused and it stays where it was).
    function freePreviewSpot(widget, x, y) {
        const overlaps = (ax, ay) => previewWidgets.some(o =>
            o.id !== widget.id && previewWidgetShown(o)
            && ax < o.x + o.width - 10 && ax + widget.width > o.x + 10
            && ay < o.y + o.height - 10 && ay + widget.height > o.y + 10)
        if (!overlaps(x, y))
            return { x: x, y: y }
        let best = null
        for (let gy = 0; gy + widget.height <= 1000; gy += 25)
            for (let gx = 0; gx + widget.width <= 1000; gx += 25) {
                if (overlaps(gx, gy)) continue
                const d = (gx - x) * (gx - x) + (gy - y) * (gy - y)
                if (best === null || d < best.d)
                    best = { x: gx, y: gy, d: d }
            }
        return best
    }
    // Alignment guides while dragging, permille of the stage; -1 hides.
    property real previewGuideX: -1
    property real previewGuideY: -1
    readonly property var previewProcesses: {
        const list = Array.isArray(previewStats.processes) ? previewStats.processes : []
        const byName = ({})
        for (const proc of list) {
            if (!byName[proc.name])
                byName[proc.name] = { name: proc.name, instances: 0, cpu: 0, mem: 0 }
            byName[proc.name].instances += 1
            byName[proc.name].cpu += (proc.cpuPercent || 0)
            byName[proc.name].mem += (proc.memBytes || 0)
        }
        return Object.values(byName).sort((a, b) => b.mem - a.mem).slice(0, 10)
    }
    Timer {
        interval: 1000
        repeat: true
        running: page.liveActive
        triggeredOnStart: true
        onTriggered: {
            page.previewNow = new Date()
            PcStats.refresh()
        }
    }
    property int currentPageIndex: 0
    readonly property var currentPage: pagesList[Math.min(currentPageIndex, Math.max(0, pagesList.length - 1))] || { id: "main", name: qsTr("Main"), tiles: [] }
    readonly property var currentTiles: currentPage.tiles || []
    property int draggedTileIndex: -1
    // Where the dragged tile lands on release. The move happens only then:
    // changing the tiles mid-drag rebuilds the Repeater and ends the drag.
    property int dropTargetIndex: -1

    onPagesListChanged: {
        if (currentPageIndex >= pagesList.length)
            currentPageIndex = Math.max(0, pagesList.length - 1)
    }

    function iconPathFor(name, kind, on) {
        if (kind === "toggle" && name === "toggle")
            return on ? Icons.toggleOn : Icons.toggleOff
        if (kind === "media_play_pause" && DeckController.playing)
            return Icons.pause
        if (kind === "mic_mute" && DeckController.micState === 1)
            return Icons.micOff
        if ((kind === "volume_mute" || kind === "volume_up" || kind === "volume_down") && DeckController.muted)
            return Icons.soundOff
        switch (name) {
        case "play": return Icons.play
        case "pause": return Icons.pause
        case "skip_next":
        case "next": return Icons.skipNext
        case "skip_previous":
        case "prev": return Icons.skipPrevious
        case "volume_up": return Icons.volumeUp
        case "volume_down": return Icons.volumeDown
        case "volume_off":
        case "volume_mute": return Icons.soundOff
        case "mic": return Icons.mic
        case "mic_off": return Icons.micOff
        case "lock": return Icons.lock
        case "desktop": return Icons.desktop
        case "switch_window":
        case "window": return Icons.window
        case "screenshot":
        case "camera": return Icons.camera
        case "shortcut":
        case "keyboard": return Icons.keyboard
        case "globe": return Icons.globe
        case "text": return Icons.text
        case "app": return Icons.apps
        case "terminal": return Icons.terminal
        case "sparkle":
        case "bolt": return Icons.bolt
        case "star": return Icons.star
        case "power": return Icons.power
        case "toggle": return Icons.toggleOff
        case "restart": return Icons.refresh
        case "music": return Icons.music
        case "folder": return Icons.folder
        case "video": return Icons.video
        case "bell": return Icons.bell
        case "zoom_in": return Icons.zoomIn
        case "zoom_out": return Icons.zoomOut
        case "magnifier_off": return Icons.magnifierOff
        default: return Icons.deck
        }
    }

    function isTileHighlighted(kind, on) {
        if (kind === "toggle") return !!on
        if (kind === "media_play_pause") return DeckController.playing
        if (kind === "volume_mute") return DeckController.muted
        if (kind === "mic_mute") return DeckController.micState === 1
        return false
    }

    readonly property var iconChoices: [
        "play", "pause", "skip_next", "skip_previous",
        "volume_up", "volume_down", "volume_off", "mic",
        "mic_off", "lock", "desktop", "switch_window",
        "screenshot", "shortcut", "globe", "text",
        "app", "terminal", "bolt", "star",
        "power", "restart", "toggle",
        "zoom_in", "zoom_out", "magnifier_off"
    ]

    readonly property var actionChoices: [
        { id: "media_play_pause", group: qsTr("Media"), label: qsTr("Play / pause") },
        { id: "media_previous",   group: qsTr("Media"), label: qsTr("Previous track") },
        { id: "media_next",       group: qsTr("Media"), label: qsTr("Next track") },
        { id: "volume_down",      group: qsTr("Audio"), label: qsTr("Volume down") },
        { id: "volume_up",        group: qsTr("Audio"), label: qsTr("Volume up") },
        { id: "volume_mute",      group: qsTr("Audio"), label: qsTr("Mute speaker") },
        { id: "mic_mute",         group: qsTr("Audio"), label: qsTr("Mute microphone") },
        { id: "show_desktop",     group: qsTr("System"), label: Qt.platform.os === "linux" ? qsTr("Show desktop (Super+D)") : qsTr("Show desktop (Win+D)") },
        { id: "switch_window",    group: qsTr("System"), label: qsTr("Switch window (Alt+Tab)") },
        { id: "screenshot",       group: qsTr("System"), label: Qt.platform.os === "linux" ? qsTr("Screenshot") : qsTr("Screenshot (Win+Shift+S)") },
        { id: "lock_pc",          group: qsTr("System"), label: qsTr("Lock PC") },
        // The screen magnifier: not on macOS, which takes no input from the phone yet.
        { id: "zoom_in",          group: qsTr("System"), label: qsTr("Zoom in (magnifier)"), hidden: Qt.platform.os === "osx" },
        { id: "zoom_out",         group: qsTr("System"), label: qsTr("Zoom out (magnifier)"), hidden: Qt.platform.os === "osx" },
        { id: "magnifier_off",    group: qsTr("System"), label: qsTr("Magnifier off"), hidden: Qt.platform.os === "osx" },
        { id: "shortcut",         group: qsTr("Custom"), label: qsTr("Keyboard shortcut") },
        { id: "open_url",         group: qsTr("Custom"), label: qsTr("Open website") },
        { id: "type_text",        group: qsTr("Custom"), label: qsTr("Type text snippet") },
        { id: "launch_app",       group: qsTr("Apps"),   label: Qt.platform.os === "linux" ? qsTr("Launch application (.desktop / binary)") : qsTr("Launch application (.exe / .lnk)") },
        { id: "run_command",      group: qsTr("Apps"),   label: qsTr("Run shell command") },
        { id: "macro",            group: qsTr("Custom"), label: qsTr("Macro (several actions)") },
        { id: "toggle",           group: qsTr("Custom"), label: qsTr("On / off (two actions in turn)") },
        // Not on macOS yet: the Mac app doesn't restart or shut down the Mac.
        { id: "restart_pc",       group: qsTr("Power"),  label: qsTr("Restart PC"), hidden: Qt.platform.os === "osx" },
        { id: "shut_down_pc",     group: qsTr("Power"),  label: qsTr("Shut down PC"), hidden: Qt.platform.os === "osx" }
    ]
    // What a macro step can be: the plain actions (#490).
    readonly property var stepChoices: actionChoices.filter(c => c.id !== "macro" && c.id !== "toggle" && c.id !== "restart_pc" && c.id !== "shut_down_pc")
    function choiceLabel(kind) {
        const c = actionChoices.find(x => x.id === kind)
        return c ? c.label : kind
    }

    function openAddTile() {
        editorSheet.tileId = ""
        editorSheet.actionKind = "shortcut"
        editorSheet.tileLabel = DeckController.defaultLabelFor("shortcut")
        editorSheet.labelCustomized = false
        editorSheet.tileIcon = DeckController.defaultIconFor("shortcut")
        editorSheet.tileColor = DeckController.defaultColorFor("shortcut")
        editorSheet.paramValue = "c"
        editorSheet.modCtrl = true
        editorSheet.modAlt = false
        editorSheet.modShift = false
        editorSheet.modWin = false
        editorSheet.macroSteps = []
        editorSheet.tileImage = ""
        editorSheet.tileImageUrl = ""
        editorSheet.choosingImage = false
        editorSheet.errorText = ""
        editorSheet.open()
    }

    function openEditTile(tile) {
        editorSheet.tileId = tile.id
        editorSheet.actionKind = tile.kind
        editorSheet.tileLabel = tile.label
        editorSheet.labelCustomized = true
        editorSheet.tileIcon = tile.icon
        editorSheet.tileColor = tile.color
        editorSheet.paramValue = tile.param || ""
        editorSheet.modCtrl = !!tile.ctrl
        editorSheet.modAlt = !!tile.alt
        editorSheet.modShift = !!tile.shift
        editorSheet.modWin = !!tile.win
        let steps = []
        if (tile.kind === "macro" || tile.kind === "toggle") {
            try { steps = JSON.parse(tile.param || "[]") } catch (e) { steps = [] }
        }
        editorSheet.macroSteps = steps
        editorSheet.tileImage = tile.image || ""
        editorSheet.tileImageUrl = tile.imageUrl || ""
        editorSheet.choosingImage = false
        editorSheet.errorText = ""
        editorSheet.open()
    }

    // A picture for the tile instead of its icon (#490).
    FileDialog {
        id: imagePicker
        title: qsTr("Choose a picture")
        nameFilters: [qsTr("Pictures (*.png *.jpg *.jpeg *.bmp *.gif *.webp)")]
        onAccepted: {
            editorSheet.errorText = ""
            editorSheet.choosingImage = true
            DeckController.chooseImage(selectedFile.toString())
        }
    }

    Connections {
        target: DeckController
        function onCameraTested(ok, message, picture) {
            page.cameraTesting = false
            page.cameraStatus = message
            page.cameraPicture = ok ? picture : ""
        }
        function onCameraSnapshotDone(ok, url, error) {
            page.cameraStatus = ok ? qsTr("Photo saved on this PC.") : error
            if (ok && url.length > 0)
                page.cameraPicture = url
        }
        function onImageChosen(id, url, error) {
            if (!editorSheet.choosingImage)
                return
            editorSheet.choosingImage = false
            if (error.length > 0) {
                editorSheet.errorText = error
            } else {
                editorSheet.tileImage = id
                editorSheet.tileImageUrl = url
            }
        }
    }

    FileDialog {
        id: appFilePicker
        title: qsTr("Choose an application or shortcut")
        nameFilters: Qt.platform.os === "linux"
            ? [qsTr("Applications and launchers (*.desktop *.AppImage *)"), qsTr("All files (*)")]
            : [qsTr("Applications and shortcuts (*.exe *.lnk)")]
        onAccepted: {
            const localPath = DeckController.urlToLocalPath(selectedFile.toString())
            if (localPath.length > 0) {
                editorSheet.paramValue = localPath
                if (!editorSheet.labelCustomized || editorSheet.tileLabel.length === 0 || editorSheet.tileLabel === qsTr("Launch app")) {
                    const parts = localPath.split(/[\\/]/)
                    const file = parts[parts.length - 1] || ""
                    const stem = file.replace(/\.(exe|lnk|desktop|appimage)$/i, "")
                    if (stem.length > 0)
                        editorSheet.tileLabel = stem
                }
            }
        }
    }

    // Home's security camera tile, with no camera configured yet, asks
    // for this page's Camera section by name (deck:camera): scroll to it.
    Connections {
        target: AppController
        function scrollToCamera() {
            Qt.callLater(() => {
                const target = mainCol.y + cameraCard.y - Theme.contentPadding
                deckFlick.contentY = Math.max(0, Math.min(target,
                    deckFlick.contentHeight - deckFlick.height))
            })
        }
        function onHighlightTargetChanged() {
            if (AppController.highlightTarget === "deck:camera")
                scrollToCamera()
        }
        // First visit: the ask was already standing when this page built.
        Component.onCompleted: {
            if (AppController.highlightTarget === "deck:camera")
                scrollToCamera()
        }
    }

    ScrollRail { flick: deckFlick }
    Flickable {
        id: deckFlick
        anchors.fill: parent
        contentHeight: mainCol.height + Theme.contentPadding * 2
        boundsBehavior: Flickable.StopAtBounds
        clip: true

        Column {
            id: mainCol
            width: Math.min(960, parent.width - Theme.contentPadding * 2)
            x: Math.max(Theme.contentPadding, (parent.width - width) / 2)
            y: Theme.contentPadding
            spacing: Theme.gutter

            // ---- Header & Live PC Status ----
            Card {
                width: parent.width
                Column {
                    width: parent.width
                    spacing: 14

                    Row {
                        width: parent.width
                        spacing: 12
                        Column {
                            width: parent.width - headerActions.width - 12
                            spacing: 4
                            Txt { text: qsTr("Control Deck"); role: "title" }
                            Txt {
                                width: parent.width
                                wrapMode: Text.WordWrap
                                role: "bodySmall"
                                muted: true
                                text: qsTr("Drag to reorder · click to edit.")
                            }
                        }
                        Row {
                            id: headerActions
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 8
                            Button {
                                variant: "outline"
                                size: "sm"
                                iconPath: Icons.refresh
                                text: qsTr("Reset defaults")
                                onClicked: resetConfirmSheet.open()
                            }
                            Button {
                                variant: "fill"
                                size: "sm"
                                iconPath: Icons.plus
                                text: qsTr("Add tile")
                                onClicked: page.openAddTile()
                            }
                        }
                    }

                    Divider { width: parent.width }

                    // Live status summary showing what phones see right now
                    Flow {
                        width: parent.width
                        spacing: 16

                        Row {
                            spacing: 6
                            Icon {
                                anchors.verticalCenter: parent.verticalCenter
                                size: 18
                                name: DeckController.muted ? Icons.soundOff : Icons.speaker
                                color: Theme.surfaceContentVariant
                            }
                            Txt {
                                anchors.verticalCenter: parent.verticalCenter
                                role: "bodySmall"
                                muted: true
                                text: DeckController.muted
                                    ? qsTr("Speaker muted (%1%)").arg(DeckController.volume)
                                    : qsTr("Speaker %1%").arg(DeckController.volume)
                            }
                        }
                        Row {
                            spacing: 6
                            Icon {
                                anchors.verticalCenter: parent.verticalCenter
                                size: 18
                                name: DeckController.micState === 1 ? Icons.micOff : Icons.mic
                                color: Theme.surfaceContentVariant
                            }
                            Txt {
                                anchors.verticalCenter: parent.verticalCenter
                                role: "bodySmall"
                                muted: true
                                text: DeckController.micState === 1 ? qsTr("Mic muted")
                                    : DeckController.micState === 0 ? qsTr("Mic live")
                                    : qsTr("No mic")
                            }
                        }
                        Row {
                            spacing: 6
                            Icon {
                                anchors.verticalCenter: parent.verticalCenter
                                size: 18
                                name: DeckController.playing ? Icons.play : Icons.pause
                                filled: true
                                color: Theme.surfaceContentVariant
                            }
                            Txt {
                                anchors.verticalCenter: parent.verticalCenter
                                role: "bodySmall"
                                muted: true
                                text: DeckController.playing ? qsTr("Media playing") : qsTr("Media paused")
                            }
                        }
                    }
                }
            }

            // ---- Panel on the phone: chosen here, shown there ----
            Card {
                width: parent.width
                Column {
                    width: parent.width
                    spacing: 6
                    Txt { text: qsTr("Panel on the phone"); role: "headline" }
                    Txt {
                        width: parent.width
                        wrapMode: Text.WordWrap
                        role: "bodySmall"
                        muted: true
                        text: qsTr("What the Deck shows on the phone. Every choice is made here; the phone only displays it.")
                    }
                    // Page + theme pickers over the preview.
                    Row {
                        width: parent.width
                        spacing: 8
                        Chip {
                            interactive: true
                            selected: page.previewPage === "panel"
                            text: qsTr("Panel")
                            onClicked: page.previewPage = "panel"
                        }
                        Chip {
                            interactive: true
                            selected: page.previewPage === "processes"
                            text: qsTr("Processes")
                            onClicked: page.previewPage = "processes"
                        }
                        Item { width: 16; height: 1 }
                        Repeater {
                            model: page.panelThemes
                            delegate: Row {
                                required property var modelData
                                required property int index
                                spacing: 6
                                Rectangle {
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: 22; height: 22; radius: 11
                                    color: modelData.bg
                                    border.width: page.previewThemeIndex === index ? 2 : 1
                                    border.color: page.previewThemeIndex === index
                                        ? modelData.accent : Theme.outlineVariant
                                    Rectangle {
                                        anchors.centerIn: parent
                                        width: 10; height: 10; radius: 5
                                        color: modelData.accent
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: DeckController.setPanelTheme(index)
                                    }
                                }
                                Txt {
                                    anchors.verticalCenter: parent.verticalCenter
                                    role: "bodySmall"
                                    muted: page.previewThemeIndex !== index
                                    text: modelData.name
                                }
                            }
                        }
                    }
                    Row {
                        width: parent.width
                        spacing: 10
                        Txt {
                            width: parent.width - restoreLayoutBtn.width - 10
                            anchors.verticalCenter: parent.verticalCenter
                            wrapMode: Text.WordWrap
                            role: "bodySmall"
                            muted: true
                            text: page.previewLayoutAuto
                                ? qsTr("Live preview, as on the phone. Blocks arrange themselves; drag any block to move it, pull its bottom-right corner to resize it, and use its switch to show or hide it.")
                                : qsTr("Live preview, as on the phone, in your arrangement. Drag any block to move it, pull its bottom-right corner to resize it, and use its switch to show or hide it.")
                        }
                        Button {
                            id: restoreLayoutBtn
                            anchors.verticalCenter: parent.verticalCenter
                            variant: "outline"
                            size: "sm"
                            iconPath: Icons.refresh
                            text: qsTr("Restore arrangement")
                            enabled: !page.previewLayoutAuto
                            onClicked: page.restorePreviewLayout()
                        }
                    }
                    // The phone, landscape: what the Deck shows there.
                    Rectangle {
                        id: phonePreview
                        width: parent.width
                        height: Math.round(width * 0.46)
                        radius: 28
                        color: page.previewTheme.bg
                        border.width: 2
                        border.color: Theme.outlineVariant
                        clip: true

                        Item {
                            id: previewStage
                            anchors.fill: parent
                            anchors.margins: 18
                            anchors.bottomMargin: 34
                            visible: page.previewPage === "panel"

                            // Alignment guides while a block is dragged.
                            Rectangle {
                                visible: page.previewGuideX >= 0
                                x: previewStage.width * page.previewGuideX / 1000
                                width: 1; height: previewStage.height
                                color: page.previewTheme.accent
                                opacity: 0.8
                                z: 20
                            }
                            Rectangle {
                                visible: page.previewGuideY >= 0
                                y: previewStage.height * page.previewGuideY / 1000
                                width: previewStage.width; height: 1
                                color: page.previewTheme.accent
                                opacity: 0.8
                                z: 20
                            }

                            Repeater {
                                model: page.previewWidgets
                                delegate: Rectangle {
                                    id: widgetBox
                                    required property var modelData
                                    readonly property bool shown: page.previewWidgetShown(modelData)
                                    readonly property var card: (modelData.id >= 0 && modelData.id <= 3)
                                        ? page.previewCard(modelData.key) : null
                                    // Draft geometry while dragging/resizing;
                                    // saved (permille) only on release, so
                                    // the Repeater never rebuilds mid-drag.
                                    property real draftX: 0
                                    property real draftY: 0
                                    property real draftW: 0
                                    property real draftH: 0
                                    property bool editing: false
                                    x: previewStage.width * modelData.x / 1000 + draftX
                                    y: previewStage.height * modelData.y / 1000 + draftY
                                    width: Math.max(48, previewStage.width * modelData.width / 1000 + draftW)
                                    height: Math.max(40, previewStage.height * modelData.height / 1000 + draftH)
                                    radius: 16
                                    color: modelData.key === "camera" ? "#0a0f10" : page.previewTheme.card
                                    border.width: editing ? 2 : 1
                                    border.color: editing ? page.previewTheme.accent : page.previewTheme.border
                                    opacity: shown ? 1 : 0.45
                                    z: editing ? 10 : (shown ? 2 : 1)
                                    clip: true

                                    MouseArea {
                                        anchors.fill: parent
                                        acceptedButtons: Qt.LeftButton
                                        cursorShape: widgetBox.editing ? Qt.ClosedHandCursor : Qt.OpenHandCursor
                                        // Global coordinates: measuring from
                                        // the moving box itself fed the
                                        // drag back into itself and the
                                        // block oscillated under the pointer.
                                        property point pressGlobal: Qt.point(0, 0)
                                        property bool dragging: false
                                        onPressed: (mouse) => {
                                            pressGlobal = mapToGlobal(mouse.x, mouse.y)
                                            dragging = false
                                        }
                                        onPositionChanged: (mouse) => {
                                            if (!pressed) return
                                            const here = mapToGlobal(mouse.x, mouse.y)
                                            let dx = here.x - pressGlobal.x
                                            let dy = here.y - pressGlobal.y
                                            if (!dragging && dx * dx + dy * dy > 16) {
                                                dragging = true
                                                widgetBox.editing = true
                                            }
                                            if (!dragging) return
                                            const m = widgetBox.modelData
                                            const others = page.previewWidgets.filter(o =>
                                                o.id !== m.id && page.previewWidgetShown(o))
                                            let nx = m.x + dx * 1000 / previewStage.width
                                            let ny = m.y + dy * 1000 / previewStage.height
                                            const snapX = page.snapPreviewEdge(nx, m.width, others, true)
                                            const snapY = page.snapPreviewEdge(ny, m.height, others, false)
                                            if (snapX) nx += snapX.delta
                                            if (snapY) ny += snapY.delta
                                            page.previewGuideX = snapX ? snapX.guide : -1
                                            page.previewGuideY = snapY ? snapY.guide : -1
                                            nx = Math.max(0, Math.min(1000 - m.width, nx))
                                            ny = Math.max(0, Math.min(1000 - m.height, ny))
                                            widgetBox.draftX = (nx - m.x) * previewStage.width / 1000
                                            widgetBox.draftY = (ny - m.y) * previewStage.height / 1000
                                        }
                                        onReleased: {
                                            const wasDragging = dragging
                                            const m = widgetBox.modelData
                                            const nx = m.x + widgetBox.draftX * 1000 / previewStage.width
                                            const ny = m.y + widgetBox.draftY * 1000 / previewStage.height
                                            dragging = false
                                            widgetBox.editing = false
                                            widgetBox.draftX = 0
                                            widgetBox.draftY = 0
                                            page.previewGuideX = -1
                                            page.previewGuideY = -1
                                            if (wasDragging) {
                                                const spot = page.freePreviewSpot(m, nx, ny)
                                                if (spot)
                                                    page.savePreviewWidget(m, spot.x, spot.y,
                                                        m.width, m.height)
                                            }
                                        }
                                        onCanceled: {
                                            dragging = false
                                            widgetBox.editing = false
                                            widgetBox.draftX = 0
                                            widgetBox.draftY = 0
                                            page.previewGuideX = -1
                                            page.previewGuideY = -1
                                        }
                                    }

                                    Column {
                                        anchors.fill: parent
                                        anchors.margins: 12
                                        spacing: 2
                                        Row {
                                            width: parent.width
                                            spacing: 6
                                            Txt {
                                                width: parent.width - widgetTools.width - 6
                                                role: "label"
                                                elide: Text.ElideRight
                                                color: widgetBox.card ? widgetBox.card.color
                                                    : page.previewTheme.accent
                                                text: widgetBox.modelData.key === "clock" ? AppController.deviceName.toUpperCase()
                                                    : widgetBox.modelData.key === "media" ? qsTr("NOW PLAYING")
                                                    : widgetBox.modelData.key === "camera" ? qsTr("Camera")
                                                    : widgetBox.card.title
                                            }
                                            Row {
                                                id: widgetTools
                                                spacing: 6
                                                Txt {
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    role: "bodySmall"
                                                    color: page.previewTheme.muted
                                                    text: "⠿"
                                                }
                                                Toggle {
                                                    compact: true
                                                    label: widgetBox.modelData.key
                                                    checked: widgetBox.shown
                                                    onToggled: (next) => page.togglePreviewWidget(widgetBox.modelData, next)
                                                }
                                            }
                                        }
                                        // Clock
                                        Txt {
                                            visible: widgetBox.modelData.key === "clock"
                                            role: "displayLarge"
                                            size: Math.max(28, Math.min(56, widgetBox.height * 0.42, widgetBox.width * 0.20))
                                            color: page.previewTheme.text
                                            text: Qt.formatTime(page.previewNow, "HH:mm")
                                        }
                                        Txt {
                                            visible: widgetBox.modelData.key === "clock"
                                            width: parent.width
                                            role: "body"
                                            elide: Text.ElideRight
                                            color: page.previewTheme.text
                                            text: Qt.formatDate(page.previewNow, "dddd, d 'de' MMMM")
                                        }
                                        // Now playing
                                        Txt {
                                            visible: widgetBox.modelData.key === "media"
                                            width: parent.width
                                            role: "headline"
                                            elide: Text.ElideRight
                                            color: page.previewTheme.text
                                            text: DeckController.playing ? qsTr("Playing on this PC") : qsTr("Paused")
                                        }
                                        Row {
                                            visible: widgetBox.modelData.key === "media"
                                            spacing: 10
                                            Icon {
                                                anchors.verticalCenter: parent.verticalCenter
                                                size: 22
                                                name: DeckController.playing ? Icons.pause : Icons.play
                                                filled: true
                                                color: page.previewTheme.text
                                            }
                                            Rectangle {
                                                anchors.verticalCenter: parent.verticalCenter
                                                width: Math.max(40, widgetBox.width - 130); height: 6; radius: 3
                                                color: page.previewTheme.muted
                                                opacity: 0.35
                                                Rectangle {
                                                    width: parent.width * Math.max(0, Math.min(100, DeckController.volume)) / 100
                                                    height: parent.height; radius: 3
                                                    color: page.previewTheme.text
                                                    opacity: 1
                                                }
                                            }
                                            Txt {
                                                anchors.verticalCenter: parent.verticalCenter
                                                role: "bodySmall"
                                                color: page.previewTheme.muted
                                                text: DeckController.muted ? qsTr("Muted") : DeckController.volume + "%"
                                            }
                                        }
                                        // Load cards
                                        Row {
                                            visible: widgetBox.card !== null
                                            spacing: 3
                                            Txt {
                                                role: "headline"
                                                size: Math.max(20, Math.min(28, widgetBox.height * 0.30))
                                                color: page.previewTheme.text
                                                text: widgetBox.card ? widgetBox.card.value : ""
                                            }
                                            Txt {
                                                anchors.bottom: parent.bottom
                                                role: "bodySmall"
                                                color: page.previewTheme.muted
                                                text: widgetBox.card ? widgetBox.card.unit : ""
                                            }
                                        }
                                        Txt {
                                            visible: widgetBox.card !== null
                                            width: parent.width
                                            role: "bodySmall"
                                            size: 11
                                            color: page.previewTheme.muted
                                            wrapMode: Text.WordWrap
                                            maximumLineCount: 2
                                            elide: Text.ElideRight
                                            text: widgetBox.card ? widgetBox.card.detail : ""
                                        }
                                        // Camera: placeholder with the same
                                        // status dot the phone shows.
                                        Row {
                                            visible: widgetBox.modelData.key === "camera"
                                            spacing: 8
                                            Rectangle {
                                                anchors.verticalCenter: parent.verticalCenter
                                                width: 10; height: 10; radius: 5
                                                color: page.cameraConfigured ? "#3fb950" : "#f85149"
                                            }
                                            Icon {
                                                anchors.verticalCenter: parent.verticalCenter
                                                size: 40
                                                name: Icons.camera
                                                color: page.previewTheme.muted
                                            }
                                        }
                                        Txt {
                                            visible: widgetBox.modelData.key === "camera"
                                            width: parent.width
                                            role: "bodySmall"
                                            wrapMode: Text.WordWrap
                                            maximumLineCount: 2
                                            elide: Text.ElideRight
                                            color: page.previewTheme.muted
                                            text: page.cameraConfigured
                                                ? qsTr("Live on the panel. Drag or resize me.")
                                                : qsTr("Set up the camera below to show it here.")
                                        }
                                    }

                                    // Resize handle, bottom-right corner.
                                    Rectangle {
                                        anchors.right: parent.right
                                        anchors.bottom: parent.bottom
                                        width: 34; height: 34
                                        radius: 10
                                        color: widgetBox.editing ? page.previewTheme.accent
                                            : Qt.rgba(0, 0, 0, 0.25)
                                        Txt {
                                            anchors.centerIn: parent
                                            role: "body"
                                            color: widgetBox.editing ? "#06231f"
                                                : page.previewTheme.muted
                                            text: "◢"
                                        }
                                        MouseArea {
                                            anchors.fill: parent
                                            acceptedButtons: Qt.LeftButton
                                            cursorShape: Qt.SizeFDiagCursor
                                            property point pressGlobal: Qt.point(0, 0)
                                            property bool resizing: false
                                            onPressed: (mouse) => {
                                                pressGlobal = mapToGlobal(mouse.x, mouse.y)
                                                resizing = false
                                            }
                                            onPositionChanged: (mouse) => {
                                                if (!pressed) return
                                                const here = mapToGlobal(mouse.x, mouse.y)
                                                const dw = here.x - pressGlobal.x
                                                const dh = here.y - pressGlobal.y
                                                if (!resizing && dw * dw + dh * dh > 9) {
                                                    resizing = true
                                                    widgetBox.editing = true
                                                }
                                                if (!resizing) return
                                                const m = widgetBox.modelData
                                                // Wide useful range: from a
                                                // small chip to the whole
                                                // stage, snapped to the
                                                // neighbours' edges.
                                                let nw = m.width + dw * 1000 / previewStage.width
                                                let nh = m.height + dh * 1000 / previewStage.height
                                                const others = page.previewWidgets.filter(o =>
                                                    o.id !== m.id && page.previewWidgetShown(o))
                                                const snapX = page.snapPreviewEdge(m.x, nw, others, true)
                                                const snapY = page.snapPreviewEdge(m.y, nh, others, false)
                                                if (snapX) nw += snapX.delta
                                                if (snapY) nh += snapY.delta
                                                page.previewGuideX = snapX ? snapX.guide : -1
                                                page.previewGuideY = snapY ? snapY.guide : -1
                                                nw = Math.max(60, Math.min(1000 - m.x, nw))
                                                nh = Math.max(60, Math.min(1000 - m.y, nh))
                                                widgetBox.draftW = (nw - m.width) * previewStage.width / 1000
                                                widgetBox.draftH = (nh - m.height) * previewStage.height / 1000
                                            }
                                            onReleased: {
                                                const wasResizing = resizing
                                                const m = widgetBox.modelData
                                                const nw = m.width + widgetBox.draftW * 1000 / previewStage.width
                                                const nh = m.height + widgetBox.draftH * 1000 / previewStage.height
                                                resizing = false
                                                widgetBox.editing = false
                                                widgetBox.draftW = 0
                                                widgetBox.draftH = 0
                                                page.previewGuideX = -1
                                                page.previewGuideY = -1
                                                if (wasResizing)
                                                    page.savePreviewWidget(m, m.x, m.y, nw, nh)
                                            }
                                            onCanceled: {
                                                resizing = false
                                                widgetBox.editing = false
                                                widgetBox.draftW = 0
                                                widgetBox.draftH = 0
                                                page.previewGuideX = -1
                                                page.previewGuideY = -1
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        Column {
                            anchors.fill: parent
                            anchors.margins: 18
                            spacing: 8
                            visible: page.previewPage === "processes"
                            Row {
                                width: parent.width
                                spacing: 12
                                Txt {
                                    role: "label"
                                    color: page.previewTheme.accent
                                    text: qsTr("PROCESSES")
                                }
                                Txt {
                                    role: "bodySmall"
                                    color: page.previewTheme.muted
                                    text: page.previewStats.processCount
                                        ? qsTr("CPU %1% · %2 processes")
                                            .arg(page.previewStats.cpuPercent === null || page.previewStats.cpuPercent === undefined
                                                ? "—" : Math.round(page.previewStats.cpuPercent))
                                            .arg(page.previewStats.processCount)
                                        : qsTr("Reading this PC…")
                                }
                            }
                            Grid {
                                width: parent.width
                                columns: 2
                                spacing: 8
                                Repeater {
                                    model: page.previewProcesses
                                    delegate: Rectangle {
                                        required property var modelData
                                        width: (parent.width - 8) / 2
                                        height: 44
                                        radius: 12
                                        color: page.previewTheme.card
                                        Column {
                                            anchors.fill: parent
                                            anchors.margins: 10
                                            spacing: 2
                                            Row {
                                                width: parent.width
                                                Txt {
                                                    width: parent.width - procMem.width - 8
                                                    role: "bodySmall"
                                                    weight: Font.DemiBold
                                                    elide: Text.ElideRight
                                                    color: page.previewTheme.text
                                                    text: modelData.name
                                                        + (modelData.instances > 1 ? " +" + (modelData.instances - 1) : "")
                                                }
                                                Txt {
                                                    id: procMem
                                                    role: "bodySmall"
                                                    color: page.previewTheme.muted
                                                    text: modelData.mem >= 1073741824
                                                        ? (modelData.mem / 1073741824).toFixed(1) + " GB"
                                                        : Math.round(modelData.mem / 1048576) + " MB"
                                                }
                                            }
                                            Rectangle {
                                                width: parent.width; height: 3; radius: 2
                                                color: page.previewTheme.muted
                                                opacity: 0.25
                                                Rectangle {
                                                    width: parent.width * Math.min(1, (modelData.cpu || 0) / 100)
                                                    height: parent.height; radius: 2
                                                    color: page.previewTheme.accent
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Repeater {
                        model: page.panelChoices
                        delegate: Row {
                            required property var modelData
                            width: parent.width
                            height: 40
                            Txt {
                                anchors.verticalCenter: parent.verticalCenter
                                width: parent.width - panelToggle.width - 12
                                role: "body"
                                text: modelData.label
                            }
                            Toggle {
                                id: panelToggle
                                anchors.verticalCenter: parent.verticalCenter
                                label: modelData.label
                                checked: page.panelOptions[modelData.key] !== false
                                onToggled: (next) => DeckController.setPanelOption(modelData.key, next)
                            }
                        }
                    }
                }
            }

            // ---- Camera: configured here, live on the phone ----
            Card {
                id: cameraCard
                width: parent.width
                Column {
                    width: parent.width
                    spacing: 6
                    Txt { text: qsTr("Camera"); role: "headline" }
                    Txt {
                        width: parent.width
                        wrapMode: Text.WordWrap
                        role: "bodySmall"
                        muted: true
                        text: qsTr("An Intelbras Mibo camera on this PC's network. The phone watches it live through this PC; the camera's address and access key stay on this PC.")
                    }
                    Row {
                        width: parent.width
                        spacing: 12
                        Column {
                            width: (parent.width - 12) / 2
                            spacing: 4
                            Txt { text: qsTr("Camera IP address"); role: "label"; muted: true }
                            Rectangle {
                                width: parent.width
                                height: 36
                                radius: Theme.radiusSm
                                color: Theme.surfaceContainerHigh
                                border.width: cameraHostField.activeFocus ? 2 : 1
                                border.color: cameraHostField.activeFocus ? Theme.primary : Theme.outlineVariant
                                TextInput {
                                    id: cameraHostField
                                    anchors.fill: parent
                                    anchors.leftMargin: 12
                                    anchors.rightMargin: 12
                                    verticalAlignment: TextInput.AlignVCenter
                                    clip: true
                                    color: Theme.surfaceContent
                                    selectionColor: Theme.primaryContainer
                                    selectedTextColor: Theme.primaryContainerContent
                                    font.family: Theme.fontMono
                                    font.pixelSize: Theme.textPx(13)
                                    renderType: Theme.textRenderType
                                    text: page.cameraHostText
                                    onTextEdited: page.cameraHostText = text
                                    Accessible.name: qsTr("Camera IP address")
                                }
                                Txt {
                                    anchors.left: parent.left
                                    anchors.leftMargin: 12
                                    anchors.verticalCenter: parent.verticalCenter
                                    visible: Theme.hintShown(cameraHostField)
                                    role: "bodySmall"
                                    muted: true
                                    text: "192.168.1.10"
                                }
                            }
                        }
                        Column {
                            width: (parent.width - 12) / 2
                            spacing: 4
                            Txt { text: qsTr("Access key"); role: "label"; muted: true }
                            Rectangle {
                                width: parent.width
                                height: 36
                                radius: Theme.radiusSm
                                color: Theme.surfaceContainerHigh
                                border.width: cameraKeyField.activeFocus ? 2 : 1
                                border.color: cameraKeyField.activeFocus ? Theme.primary : Theme.outlineVariant
                                TextInput {
                                    id: cameraKeyField
                                    anchors.fill: parent
                                    anchors.leftMargin: 12
                                    anchors.rightMargin: 12
                                    verticalAlignment: TextInput.AlignVCenter
                                    clip: true
                                    color: Theme.surfaceContent
                                    selectionColor: Theme.primaryContainer
                                    selectedTextColor: Theme.primaryContainerContent
                                    font.family: Theme.fontMono
                                    font.pixelSize: Theme.textPx(13)
                                    renderType: Theme.textRenderType
                                    echoMode: TextInput.Password
                                    Accessible.name: qsTr("Access key")
                                }
                                Txt {
                                    anchors.left: parent.left
                                    anchors.leftMargin: 12
                                    anchors.verticalCenter: parent.verticalCenter
                                    visible: Theme.hintShown(cameraKeyField)
                                    role: "bodySmall"
                                    muted: true
                                    text: page.cameraOptions.hasKey === true
                                        ? qsTr("Saved — type to replace it")
                                        : qsTr("The key from the Mibo app")
                                }
                            }
                        }
                    }
                    Row {
                        spacing: 8
                        Button {
                            variant: "fill"
                            size: "sm"
                            text: qsTr("Save camera")
                            onClicked: {
                                const error = DeckController.saveCamera(cameraHostField.text, cameraKeyField.text)
                                if (error.length > 0) {
                                    page.cameraStatus = error
                                } else {
                                    cameraKeyField.text = ""
                                    page.cameraStatus = qsTr("Camera saved on this PC.")
                                }
                            }
                        }
                        Button {
                            variant: "tonal"
                            size: "sm"
                            enabled: page.cameraConfigured
                            busy: page.cameraTesting
                            text: qsTr("Test camera")
                            onClicked: {
                                page.cameraTesting = true
                                page.cameraStatus = qsTr("Testing the camera…")
                                DeckController.testCamera()
                            }
                        }
                        Button {
                            variant: "text"
                            size: "sm"
                            visible: page.cameraConfigured
                            text: qsTr("Remove camera")
                            onClicked: {
                                DeckController.clearCamera()
                                page.cameraHostText = ""
                                cameraKeyField.text = ""
                                page.cameraPicture = ""
                                page.cameraStatus = qsTr("Camera removed.")
                            }
                        }
                    }
                    Txt {
                        width: parent.width
                        wrapMode: Text.WordWrap
                        role: "bodySmall"
                        muted: true
                        visible: page.cameraStatus.length > 0
                        text: page.cameraStatus
                    }
                    Rectangle {
                        width: Math.min(parent.width, 480)
                        height: Math.round(width * 9 / 16)
                        radius: Theme.radiusSm
                        color: Theme.surfaceContainerHigh
                        clip: true
                        visible: page.cameraPicture.length > 0
                        Image {
                            anchors.fill: parent
                            source: page.cameraPicture
                            fillMode: Image.PreserveAspectCrop
                            asynchronous: true
                            cache: false
                        }
                    }
                    Row {
                        width: parent.width
                        height: 40
                        opacity: page.cameraConfigured ? 1 : 0.45
                        Txt {
                            anchors.verticalCenter: parent.verticalCenter
                            width: parent.width - cameraPageToggle.width - 12
                            role: "body"
                            text: qsTr("Camera page on the phone")
                        }
                        Toggle {
                            id: cameraPageToggle
                            anchors.verticalCenter: parent.verticalCenter
                            label: qsTr("Camera page on the phone")
                            checked: page.panelOptions.cameraPage === true
                            onToggled: (next) => DeckController.setPanelOption("cameraPage", next)
                        }
                    }
                    Row {
                        width: parent.width
                        height: 40
                        opacity: page.cameraConfigured ? 1 : 0.45
                        Txt {
                            anchors.verticalCenter: parent.verticalCenter
                            width: parent.width - cameraThumbnailToggle.width - 12
                            role: "body"
                            text: qsTr("Camera thumbnail on the panel")
                        }
                        Toggle {
                            id: cameraThumbnailToggle
                            anchors.verticalCenter: parent.verticalCenter
                            label: qsTr("Camera thumbnail on the panel")
                            checked: page.panelOptions.cameraThumbnail === true
                            onToggled: (next) => DeckController.setPanelOption("cameraThumbnail", next)
                        }
                    }
                    // ---- Every camera function, each with its own switch ----
                    Txt { text: qsTr("Camera functions"); role: "title" }
                    Txt {
                        width: parent.width
                        wrapMode: Text.WordWrap
                        role: "bodySmall"
                        muted: true
                        text: qsTr("Each function turns on and off here. Alerts and recording start off; nothing records or alerts until you turn it on.")
                    }
                    Txt {
                        width: parent.width
                        wrapMode: Text.WordWrap
                        role: "body"
                        color: Theme.error
                        visible: !page.cameraConfigured
                        text: (page.cameraOptions.host || "").length > 0
                            ? qsTr("The camera address is saved but its access key could not be read. Type the key above and save again — switches below save your choices meanwhile.")
                            : qsTr("No camera saved yet: enter its IP address and access key above and save. Switches below save your choices meanwhile.")
                    }
                    Txt {
                        width: parent.width
                        wrapMode: Text.WordWrap
                        role: "body"
                        visible: page.cameraFeatureFeedback.length > 0
                        text: page.cameraFeatureFeedback
                    }
                    Repeater {
                        model: page.cameraFeatureChoices
                        delegate: Row {
                            required property var modelData
                            width: parent.width
                            height: 40
                            Txt {
                                anchors.verticalCenter: parent.verticalCenter
                                width: parent.width - featureToggle.width - 12
                                role: "body"
                                text: modelData.label
                            }
                            Toggle {
                                id: featureToggle
                                anchors.verticalCenter: parent.verticalCenter
                                label: modelData.label
                                // Always clickable: the choice is saved
                                // even before the camera is set up, and
                                // takes effect once it is. Gating these
                                // on `cameraConfigured` made every switch
                                // silently dead when that read false.
                                checked: page.cameraFeatures[modelData.key] === true
                                onToggled: (next) => {
                                    DeckController.setCameraFeature(modelData.key, next)
                                    page.cameraFeatureFeedback = next
                                        ? qsTr("%1: on").arg(modelData.label)
                                        : qsTr("%1: off").arg(modelData.label)
                                }
                            }
                        }
                    }
                    Txt {
                        width: parent.width
                        wrapMode: Text.WordWrap
                        role: "body"
                        color: Theme.error
                        visible: (page.cameraFeatureStatus.error || "").length > 0
                        text: page.cameraFeatureStatus.error || ""
                    }
                    Txt {
                        width: parent.width
                        wrapMode: Text.WordWrap
                        role: "bodySmall"
                        muted: true
                        visible: page.cameraFeatures.personAlert === true
                            && page.cameraFeatureStatus.personSupported === false
                        text: qsTr("This camera did not confirm person detection; motion alerts still work.")
                    }
                    Txt {
                        width: parent.width
                        wrapMode: Text.WordWrap
                        role: "bodySmall"
                        muted: true
                        visible: page.cameraFeatures.zoneAlert === true
                            && page.cameraFeatureStatus.zoneSupported === false
                        text: qsTr("No watched-zone rule was found on this camera yet; create the zone in the Mibo app and this switch will use it.")
                    }
                    // Watched zone rectangle, in percent of the picture.
                    Column {
                        width: parent.width
                        spacing: 6
                        visible: page.cameraFeatures.zoneAlert === true
                        Txt { text: qsTr("Watched zone (percent of the picture: left, top, width, height)"); role: "label"; muted: true }
                        Row {
                            spacing: 8
                            Repeater {
                                model: ["zoneX", "zoneY", "zoneW", "zoneH"]
                                delegate: Rectangle {
                                    required property var modelData
                                    width: 72
                                    height: 36
                                    radius: Theme.radiusSm
                                    color: Theme.surfaceContainerHigh
                                    border.width: 1
                                    border.color: Theme.outlineVariant
                                    TextInput {
                                        id: zoneField
                                        anchors.fill: parent
                                        anchors.leftMargin: 10
                                        verticalAlignment: TextInput.AlignVCenter
                                        clip: true
                                        color: Theme.surfaceContent
                                        font.family: Theme.fontMono
                                        font.pixelSize: Theme.textPx(13)
                                        text: Math.round((page.cameraFeatures[modelData] || 0) / 10)
                                        Accessible.name: modelData
                                    }
                                }
                            }
                            Button {
                                variant: "tonal"
                                size: "sm"
                                text: qsTr("Apply zone")
                                onClicked: {
                                    const fields = parent.children
                                    const pct = (i) => Math.max(0, Math.min(100, parseInt(fields[i].children[0].text) || 0)) * 10
                                    DeckController.setCameraZone(pct(0), pct(1), pct(2), pct(3))
                                }
                            }
                        }
                    }
                    // Recording retention.
                    Row {
                        width: parent.width
                        spacing: 8
                        visible: page.cameraFeatures.recordContinuous === true
                            || page.cameraFeatures.recordMotion === true
                            || page.cameraFeatures.history === true
                        Txt {
                            anchors.verticalCenter: parent.verticalCenter
                            role: "body"
                            text: qsTr("Keep recordings and history for")
                        }
                        Repeater {
                            model: [1, 3, 7, 14, 30]
                            delegate: Chip {
                                required property var modelData
                                interactive: true
                                selected: page.cameraFeatures.retentionDays === modelData
                                text: qsTr("%1 days").arg(modelData)
                                onClicked: DeckController.setCameraRetentionDays(modelData)
                            }
                        }
                    }
                    // Manual night vision mode.
                    Row {
                        width: parent.width
                        spacing: 8
                        visible: page.cameraFeatures.nightVision === true
                        Txt {
                            anchors.verticalCenter: parent.verticalCenter
                            role: "body"
                            text: qsTr("Night vision")
                        }
                        Repeater {
                            model: [
                                { key: "auto", label: qsTr("Automatic") },
                                { key: "color", label: qsTr("Always color") },
                                { key: "blackwhite", label: qsTr("Always infrared") }
                            ]
                            delegate: Chip {
                                required property var modelData
                                interactive: true
                                selected: (page.cameraFeatures.nightMode || "auto") === modelData.key
                                text: modelData.label
                                onClicked: DeckController.setCameraNightMode(modelData.key)
                            }
                        }
                    }
                    // Privacy schedule (optional hours).
                    Row {
                        width: parent.width
                        spacing: 8
                        visible: page.cameraFeatures.privacyMode === true
                        Txt {
                            anchors.verticalCenter: parent.verticalCenter
                            role: "body"
                            text: qsTr("Privacy every day from hour")
                        }
                        Repeater {
                            model: ["privacyStartHour", "privacyEndHour"]
                            delegate: Rectangle {
                                required property var modelData
                                width: 56
                                height: 36
                                radius: Theme.radiusSm
                                color: Theme.surfaceContainerHigh
                                border.width: 1
                                border.color: Theme.outlineVariant
                                TextInput {
                                    anchors.fill: parent
                                    anchors.leftMargin: 10
                                    verticalAlignment: TextInput.AlignVCenter
                                    clip: true
                                    color: Theme.surfaceContent
                                    font.family: Theme.fontMono
                                    font.pixelSize: Theme.textPx(13)
                                    text: page.cameraFeatures[modelData] === undefined
                                        || page.cameraFeatures[modelData] === null
                                        ? "" : page.cameraFeatures[modelData]
                                    Accessible.name: modelData
                                }
                            }
                        }
                        Button {
                            variant: "tonal"
                            size: "sm"
                            text: qsTr("Apply hours")
                            onClicked: {
                                const fields = parent.children
                                const hour = (i) => {
                                    const v = parseInt(fields[i].children[0].text)
                                    return isNaN(v) ? -1 : v
                                }
                                DeckController.setCameraPrivacyHours(hour(1), hour(2))
                            }
                        }
                    }
                    // Quick actions: snapshot, talk (press and hold).
                    Row {
                        spacing: 8
                        Button {
                            variant: "tonal"
                            size: "sm"
                            visible: page.cameraFeatures.quickSnapshot === true
                            text: qsTr("Take photo now")
                            onClicked: DeckController.cameraSnapshot()
                        }
                        Button {
                            variant: "tonal"
                            size: "sm"
                            visible: page.cameraFeatures.talkAudio === true
                            text: page.cameraFeatureStatus.talkActive === true
                                ? qsTr("Talking… release to stop") : qsTr("Hold to talk")
                            onPressed: DeckController.setCameraTalk(true)
                            onReleased: DeckController.setCameraTalk(false)
                            onCanceled: DeckController.setCameraTalk(false)
                        }
                    }
                    // Second camera.
                    Column {
                        width: parent.width
                        spacing: 6
                        visible: page.cameraFeatures.secondCamera === true
                        Txt { text: qsTr("Second camera"); role: "label"; muted: true }
                        Row {
                            width: parent.width
                            spacing: 12
                            Rectangle {
                                width: (parent.width - 12) / 2
                                height: 36
                                radius: Theme.radiusSm
                                color: Theme.surfaceContainerHigh
                                border.width: 1
                                border.color: Theme.outlineVariant
                                TextInput {
                                    id: secondHostField
                                    anchors.fill: parent
                                    anchors.leftMargin: 12
                                    verticalAlignment: TextInput.AlignVCenter
                                    clip: true
                                    color: Theme.surfaceContent
                                    font.family: Theme.fontMono
                                    font.pixelSize: Theme.textPx(13)
                                    text: page.secondCamera.host || ""
                                    Accessible.name: qsTr("Second camera IP address")
                                }
                            }
                            Rectangle {
                                width: (parent.width - 12) / 2
                                height: 36
                                radius: Theme.radiusSm
                                color: Theme.surfaceContainerHigh
                                border.width: 1
                                border.color: Theme.outlineVariant
                                TextInput {
                                    id: secondKeyField
                                    anchors.fill: parent
                                    anchors.leftMargin: 12
                                    verticalAlignment: TextInput.AlignVCenter
                                    clip: true
                                    color: Theme.surfaceContent
                                    font.family: Theme.fontMono
                                    font.pixelSize: Theme.textPx(13)
                                    echoMode: TextInput.Password
                                    Accessible.name: qsTr("Second camera access key")
                                }
                            }
                        }
                        Row {
                            spacing: 8
                            Button {
                                variant: "fill"
                                size: "sm"
                                text: qsTr("Save second camera")
                                onClicked: {
                                    const error = DeckController.saveSecondCamera(secondHostField.text, secondKeyField.text)
                                    page.cameraStatus = error.length > 0 ? error : qsTr("Second camera saved on this PC.")
                                    if (error.length === 0)
                                        secondKeyField.text = ""
                                }
                            }
                            Button {
                                variant: "text"
                                size: "sm"
                                visible: page.secondCamera.configured === true
                                text: qsTr("Remove second camera")
                                onClicked: DeckController.clearSecondCamera()
                            }
                            Chip {
                                interactive: true
                                selected: (page.cameraFeatures.activeCamera || 1) === 1
                                text: qsTr("Watch camera 1")
                                onClicked: DeckController.setActiveCamera(1)
                            }
                            Chip {
                                interactive: true
                                enabled: page.secondCamera.configured === true
                                selected: page.cameraFeatures.activeCamera === 2
                                text: qsTr("Watch camera 2")
                                onClicked: DeckController.setActiveCamera(2)
                            }
                        }
                    }
                    // Event history with alert photos.
                    Column {
                        width: parent.width
                        spacing: 6
                        visible: page.cameraFeatures.history === true && page.cameraEvents.length > 0
                        Txt { text: qsTr("Event history"); role: "label"; muted: true }
                        Repeater {
                            model: page.cameraEvents
                            delegate: Row {
                                required property var modelData
                                width: parent.width
                                spacing: 10
                                Image {
                                    width: 96
                                    height: 54
                                    visible: (modelData.photoUrl || "").length > 0
                                    source: modelData.photoUrl || ""
                                    fillMode: Image.PreserveAspectCrop
                                    asynchronous: true
                                }
                                Txt {
                                    anchors.verticalCenter: parent.verticalCenter
                                    role: "body"
                                    text: "%1 — %2".arg(page.cameraKindLabel(modelData.kind))
                                        .arg(new Date(modelData.atMs).toLocaleString())
                                }
                            }
                        }
                    }
                    // Recording timeline (DVR): newest first, click to open.
                    Column {
                        width: parent.width
                        spacing: 6
                        visible: page.cameraFeatures.timeline === true && page.cameraRecordings.length > 0
                        Txt { text: qsTr("Recording timeline"); role: "label"; muted: true }
                        Repeater {
                            model: page.cameraRecordings
                            delegate: Row {
                                required property var modelData
                                width: parent.width
                                spacing: 10
                                Txt {
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: parent.width - openRecording.width - 10
                                    role: "body"
                                    text: "%1 — %2 (%3 MB)".arg(new Date(modelData.startMs).toLocaleString())
                                        .arg(modelData.kind || "")
                                        .arg(Math.round((modelData.bytes || 0) / 104857.6) / 10)
                                }
                                Button {
                                    id: openRecording
                                    variant: "tonal"
                                    size: "sm"
                                    text: qsTr("Open")
                                    onClicked: DeckController.openCameraFile(modelData.path || "")
                                }
                            }
                        }
                    }
                }
            }

            // ---- Page Tabs & Page Management ----
            Item {
                width: parent.width
                height: 38

                Row {
                    id: pageTabsRow
                    anchors.left: parent.left
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 8

                    Repeater {
                        model: page.pagesList
                        delegate: Chip {
                            required property var modelData
                            required property int index
                            interactive: true
                            selected: index === page.currentPageIndex
                            text: "%1 (%2)".arg(modelData.name).arg((modelData.tiles || []).length)
                            onClicked: page.currentPageIndex = index
                        }
                    }

                    Button {
                        visible: page.pagesList.length < 8
                        variant: "tonal"
                        size: "sm"
                        iconPath: Icons.plus
                        text: qsTr("New page")
                        onClicked: {
                            pageNameSheet.isNew = true
                            pageNameInput.text = qsTr("Page %1").arg(page.pagesList.length + 1)
                            pageNameSheet.open()
                        }
                    }
                }

                Row {
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 8

                    Button {
                        variant: "text"
                        size: "sm"
                        iconPath: Icons.edit
                        text: qsTr("Rename page")
                        onClicked: {
                            pageNameSheet.isNew = false
                            pageNameInput.text = page.currentPage.name
                            pageNameSheet.open()
                        }
                    }
                    Button {
                        visible: page.pagesList.length > 1
                        variant: "text"
                        size: "sm"
                        iconPath: Icons.trash
                        text: qsTr("Delete page")
                        onClicked: DeckController.removePage(page.currentPage.id)
                    }
                }
            }

            // ---- Tile Grid (Phone Preview & Interactive Editor) ----
            Grid {
                id: tileGrid
                width: parent.width
                columns: width >= 760 ? 4 : 3
                spacing: 12

                readonly property real cellWidth: (width - spacing * (columns - 1)) / columns

                Repeater {
                    model: page.currentTiles
                    delegate: Item {
                        id: tileSlot
                        required property var modelData
                        required property int index

                        width: tileGrid.cellWidth
                        height: 112
                        activeFocusOnTab: true
                        Accessible.role: Accessible.Button
                        Accessible.name: modelData.label
                        Accessible.onPressAction: page.openEditTile(modelData)
                        Keys.onPressed: (event) => {
                            if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter || event.key === Qt.Key_Space) {
                                page.openEditTile(modelData)
                                event.accepted = true
                            }
                        }

                        readonly property bool isBeingDragged: page.draggedTileIndex === index
                        readonly property bool isDropTarget: page.draggedTileIndex >= 0 && page.dropTargetIndex === index
                        readonly property bool highlighted: page.isTileHighlighted(modelData.kind, modelData.on)

                        Rectangle {
                            id: tileCard
                            anchors.fill: parent
                            radius: Theme.radiusMd
                            color: Theme.graphite
                                ? (tileHover.hovered ? Theme.surfaceContainer : "transparent")
                                : (tileHover.hovered ? Theme.surfaceContainerHigh : Theme.tileColor)
                            border.width: isBeingDragged || isDropTarget || Theme.focusVisible(tileSlot) ? 2 : (Theme.graphite ? 1 : 0)
                            border.color: isBeingDragged || isDropTarget || Theme.focusVisible(tileSlot)
                                ? Theme.primary
                                : (tileSlot.highlighted ? Theme.surfaceContent : Theme.outlineVariant)
                            scale: isBeingDragged ? Theme.pressScale : 1.0
                            Behavior on scale { enabled: !Theme.reduceMotion; NumberAnimation { duration: Theme.fadeFast } }
                            Behavior on color { enabled: !Theme.reduceMotion; ColorAnimation { duration: Theme.fadeFast } }

                            // Top row: Icon badge + live status pill + quick test button
                            Item {
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.top: parent.top
                                anchors.margins: 14
                                height: 34

                                DeckBadge {
                                    id: iconBadge
                                    anchors.left: parent.left
                                    width: 34; height: 34
                                    color: tileSlot.highlighted
                                        ? Theme.primaryContainer
                                        : (Theme.graphite ? Theme.surfaceContainerHigh : Theme.secondaryContainer)
                                    imageUrl: tileSlot.modelData.imageUrl || ""
                                    iconPath: page.iconPathFor(tileSlot.modelData.icon, tileSlot.modelData.kind, tileSlot.modelData.on)
                                    iconColor: tileSlot.highlighted
                                        ? Theme.primaryContainerContent
                                        : (Theme.graphite ? Theme.surfaceContent : Theme.secondaryContainerContent)
                                }

                                // Live status pill (e.g. "74%", "Muted", "Playing", "Live")
                                Rectangle {
                                    visible: (tileSlot.modelData.status || "").length > 0
                                    anchors.left: iconBadge.right
                                    anchors.leftMargin: 8
                                    anchors.verticalCenter: parent.verticalCenter
                                    height: 22
                                    width: statusLabel.implicitWidth + 12
                                    radius: 11
                                    color: tileSlot.highlighted ? Theme.primaryContainer : Theme.surfaceContainerHigh
                                    Txt {
                                        id: statusLabel
                                        anchors.centerIn: parent
                                        text: tileSlot.modelData.status || ""
                                        role: "mono"
                                        size: 11
                                        color: tileSlot.highlighted ? Theme.primaryContainerContent : Theme.surfaceContentVariant
                                    }
                                }

                                // Quick "Test" button in top-right corner
                                Rectangle {
                                    id: testBtn
                                    anchors.right: parent.right
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: 28; height: 28
                                    radius: 14
                                    activeFocusOnTab: true
                                    color: testHover.hovered ? Theme.surfaceContainerHighest : "transparent"
                                    border.width: Theme.focusVisible(testBtn) ? 2 : 0
                                    border.color: Theme.primary
                                    opacity: tileHover.hovered || testHover.hovered || testBtn.activeFocus ? 1 : 0.55
                                    Accessible.role: Accessible.Button
                                    Accessible.name: qsTr("Test %1").arg(tileSlot.modelData.label)
                                    Accessible.onPressAction: DeckController.testTile(tileSlot.modelData.id)
                                    Keys.onPressed: (event) => {
                                        if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter || event.key === Qt.Key_Space) {
                                            DeckController.testTile(tileSlot.modelData.id)
                                            event.accepted = true
                                        }
                                    }

                                    Icon {
                                        anchors.centerIn: parent
                                        size: 16
                                        name: Icons.play
                                        filled: true
                                        color: Theme.surfaceContentVariant
                                    }
                                    HoverHandler { id: testHover; cursorShape: Qt.PointingHandCursor }
                                    TapHandler {
                                        onTapped: DeckController.testTile(tileSlot.modelData.id)
                                    }
                                }
                            }

                            // Bottom labels: Tile label + action subtitle
                            Column {
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.bottom: parent.bottom
                                anchors.margins: 14
                                spacing: 2

                                Txt {
                                    width: parent.width
                                    text: tileSlot.modelData.label
                                    role: "body"
                                    weight: Font.DemiBold
                                    elide: Text.ElideRight
                                    color: Theme.surfaceContent
                                }
                                Txt {
                                    visible: (tileSlot.modelData.subtitle || "").length > 0
                                    width: parent.width
                                    text: tileSlot.modelData.subtitle || ""
                                    role: "bodySmall"
                                    size: 11
                                    elide: Text.ElideRight
                                    muted: true
                                }
                            }

                            HoverHandler { id: tileHover; cursorShape: Qt.PointingHandCursor }

                            // Drag-to-reorder and click-to-edit
                            MouseArea {
                                anchors.fill: parent
                                anchors.rightMargin: 36 // Leave top-right test button clickable
                                acceptedButtons: Qt.LeftButton
                                pressAndHoldInterval: 180
                                property point pressPos: Qt.point(0, 0)
                                property bool dragging: false

                                onPressed: (mouse) => {
                                    pressPos = Qt.point(mouse.x, mouse.y)
                                    dragging = false
                                }
                                onPositionChanged: (mouse) => {
                                    if (!pressed) return
                                    const dx = mouse.x - pressPos.x
                                    const dy = mouse.y - pressPos.y
                                    if (!dragging && (dx * dx + dy * dy > 64)) {
                                        dragging = true
                                        page.draggedTileIndex = tileSlot.index
                                    }
                                    if (dragging) {
                                        const inGrid = tileSlot.mapToItem(tileGrid, mouse.x, mouse.y)
                                        const col = Math.floor(inGrid.x / (tileGrid.cellWidth + tileGrid.spacing))
                                        const row = Math.floor(inGrid.y / (tileSlot.height + tileGrid.spacing))
                                        const targetIdx = row * tileGrid.columns + col
                                        const inside = col >= 0 && col < tileGrid.columns && row >= 0
                                            && targetIdx < page.currentTiles.length
                                        page.dropTargetIndex = inside && targetIdx !== tileSlot.index ? targetIdx : -1
                                    }
                                }
                                onReleased: {
                                    const wasDragging = dragging
                                    const from = tileSlot.index
                                    const to = page.dropTargetIndex
                                    const pageId = page.currentPage.id
                                    // Cleared first: moving the tile rebuilds the tiles, and
                                    // this one (and its view of the page) goes with them.
                                    dragging = false
                                    page.draggedTileIndex = -1
                                    page.dropTargetIndex = -1
                                    if (!wasDragging) {
                                        page.openEditTile(tileSlot.modelData)
                                    } else if (to >= 0) {
                                        // Takes the tile out and puts it back in at the target,
                                        // so the tiles in between shift over by one.
                                        DeckController.moveTile(pageId, from, to)
                                    }
                                }
                                onCanceled: {
                                    dragging = false
                                    page.draggedTileIndex = -1
                                    page.dropTargetIndex = -1
                                }
                            }
                        }
                    }
                }

                // Add-tile card at the end of the grid
                Rectangle {
                    visible: page.currentTiles.length < 24
                    width: tileGrid.cellWidth
                    height: 112
                    radius: Theme.radiusMd
                    color: addHover.hovered ? Theme.surfaceContainerHigh : "transparent"
                    border.width: Theme.focusVisible(addTileBtn) ? 2 : 1
                    border.color: Theme.focusVisible(addTileBtn) ? Theme.primary : Theme.outlineVariant
                    id: addTileBtn
                    activeFocusOnTab: true
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Add tile")
                    Accessible.onPressAction: page.openAddTile()
                    Keys.onPressed: (event) => {
                        if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter || event.key === Qt.Key_Space) {
                            page.openAddTile()
                            event.accepted = true
                        }
                    }

                    Column {
                        anchors.centerIn: parent
                        spacing: 6
                        Icon {
                            anchors.horizontalCenter: parent.horizontalCenter
                            size: Theme.iconLg
                            name: Icons.plus
                            color: Theme.surfaceContentVariant
                        }
                        Txt {
                            anchors.horizontalCenter: parent.horizontalCenter
                            text: qsTr("Add tile")
                            role: "bodySmall"
                            muted: true
                        }
                    }
                    HoverHandler { id: addHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: page.openAddTile() }
                }
            }
        }
    }

    // ---- Add / Edit Tile Sheet ----
    Sheet {
        id: editorSheet
        cardWidth: 680

        property string tileId: ""
        property string actionKind: "shortcut"
        property string tileLabel: ""
        property bool labelCustomized: false
        property string tileIcon: "keyboard"
        property string tileColor: "amber"
        property string paramValue: ""
        property bool modCtrl: false
        property bool modAlt: false
        property bool modShift: false
        property bool modWin: false
        property string errorText: ""
        // The ID and file: URL of the tile's picture, shown instead of its
        // icon, or "" (#490); choosingImage while a chosen file is prepared.
        property string tileImage: ""
        property string tileImageUrl: ""
        property bool choosingImage: false
        // A macro's steps while it's edited; saved as JSON in paramValue (#490).
        // An on/off tile's two actions too (#640): always two places, on then
        // off, null until chosen.
        property var macroSteps: []
        readonly property bool isToggle: actionKind === "toggle"
        // The on/off place to fill next, or -1 when both are chosen.
        readonly property int toggleGap: !isToggle ? -1 : (!macroSteps[0] ? 0 : (!macroSteps[1] ? 1 : -1))

        function setSteps(steps) { macroSteps = steps; paramValue = JSON.stringify(steps) }
        function addStep(kind) {
            const step = { kind: kind, param: kind === "shortcut" ? "c" : kind === "open_url" ? "https://" : "",
                           ctrl: kind === "shortcut", alt: false, shift: false, win: false, delay: 0 }
            const steps = macroSteps.slice()
            if (isToggle) {
                while (steps.length < 2) steps.push(null)
                steps[toggleGap] = step
            } else {
                steps.push(step)
            }
            setSteps(steps)
        }
        function changeStep(i, field, value) {
            const steps = macroSteps.slice()
            const s = Object.assign({}, steps[i])
            s[field] = value
            steps[i] = s
            setSteps(steps)
        }
        function moveStep(i, by) {
            const j = i + by
            if (j < 0 || j >= macroSteps.length) return
            const steps = macroSteps.slice()
            const s = steps[i]
            steps[i] = steps[j]
            steps[j] = s
            setSteps(steps)
        }
        function removeStep(i) {
            const steps = macroSteps.slice()
            if (isToggle)
                steps[i] = null
            else
                steps.splice(i, 1)
            setSteps(steps)
        }

        function selectKind(kind) {
            // Another kind of action: the last one's value and keys don't carry over.
            if (kind !== actionKind) {
                paramValue = ""
                macroSteps = []
                modCtrl = false
                modAlt = false
                modShift = false
                modWin = false
            }
            actionKind = kind
            if (!labelCustomized || tileLabel.trim().length === 0) {
                tileLabel = DeckController.defaultLabelFor(kind)
            }
            tileIcon = DeckController.defaultIconFor(kind)
            tileColor = DeckController.defaultColorFor(kind)
            errorText = ""
            if (kind === "shortcut" && paramValue.length === 0) {
                paramValue = "c"
                modCtrl = true
            } else if (kind === "open_url" && paramValue.length === 0) {
                paramValue = "https://"
            }
            if (kind === "macro")
                setSteps(macroSteps)
            else if (kind === "toggle")
                setSteps(macroSteps.length === 2 ? macroSteps : [null, null])
        }

        Column {
            width: parent.width
            spacing: 10

            // Sheet Header + Live Tile Preview
            Row {
                width: parent.width
                spacing: 14

                Column {
                    width: parent.width - previewBox.width - 14
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 4
                    Txt {
                        text: editorSheet.tileId.length === 0 ? qsTr("Add tile") : qsTr("Edit tile")
                        role: "headline"
                    }
                    Txt {
                        width: parent.width
                        wrapMode: Text.WordWrap
                        role: "bodySmall"
                        muted: true
                        text: qsTr("Phones see only each tile's label, icon and picture. Paths and commands stay on this PC.")
                    }
                }

                // Live miniature tile preview
                Rectangle {
                    id: previewBox
                    width: 148; height: 68
                    radius: Theme.radiusMd
                    color: Theme.graphite ? "transparent" : Theme.tileColor
                    border.width: Theme.graphite ? 1 : 0
                    border.color: Theme.outlineVariant

                    DeckBadge {
                        anchors.left: parent.left
                        anchors.leftMargin: 10
                        y: 10
                        width: 24; height: 24
                        color: Theme.graphite ? Theme.surfaceContainerHigh : Theme.secondaryContainer
                        imageUrl: editorSheet.tileImageUrl
                        iconSize: Theme.iconXs
                        iconPath: page.iconPathFor(editorSheet.tileIcon, editorSheet.actionKind)
                        iconColor: Theme.graphite ? Theme.surfaceContent : Theme.secondaryContainerContent
                    }
                    Txt {
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.bottom: parent.bottom
                        anchors.margins: 10
                        text: editorSheet.tileLabel.length > 0 ? editorSheet.tileLabel : DeckController.defaultLabelFor(editorSheet.actionKind)
                        role: "bodySmall"
                        weight: Font.DemiBold
                        elide: Text.ElideRight
                        color: Theme.surfaceContent
                    }
                }
            }

            Divider { width: parent.width }

            // Action Picker
            Column {
                width: parent.width
                spacing: 6
                Txt { text: qsTr("Action"); role: "label"; muted: true }
                Flow {
                    id: actionFlow
                    width: parent.width
                    spacing: 6

                    Repeater {
                        model: page.actionChoices.filter(c => !c.hidden)
                        delegate: Chip {
                            required property var modelData
                            interactive: true
                            selected: editorSheet.actionKind === modelData.id
                            text: modelData.label
                            onClicked: editorSheet.selectKind(modelData.id)
                        }
                    }
                }
            }

            // Parameter inputs for parameterized actions
            Column {
                width: parent.width
                spacing: 6
                visible: editorSheet.actionKind === "shortcut"
                      || editorSheet.actionKind === "open_url"
                      || editorSheet.actionKind === "type_text"
                      || editorSheet.actionKind === "launch_app"
                      || editorSheet.actionKind === "run_command"

                // Modifiers for Shortcut
                Row {
                    visible: editorSheet.actionKind === "shortcut"
                    spacing: 8
                    Chip {
                        interactive: true
                        selected: editorSheet.modCtrl
                        text: qsTr("Ctrl")
                        onClicked: editorSheet.modCtrl = !editorSheet.modCtrl
                    }
                    Chip {
                        interactive: true
                        selected: editorSheet.modAlt
                        text: qsTr("Alt")
                        onClicked: editorSheet.modAlt = !editorSheet.modAlt
                    }
                    Chip {
                        interactive: true
                        selected: editorSheet.modShift
                        text: qsTr("Shift")
                        onClicked: editorSheet.modShift = !editorSheet.modShift
                    }
                    Chip {
                        interactive: true
                        selected: editorSheet.modWin
                        text: Qt.platform.os === "linux" ? qsTr("Super") : qsTr("Win")
                        onClicked: editorSheet.modWin = !editorSheet.modWin
                    }
                }

                Txt {
                    role: "bodySmall"
                    muted: true
                    text: editorSheet.actionKind === "shortcut" ? qsTr("Key (e.g. c, v, z, f5, tab, enter, space, escape, up, down):")
                        : editorSheet.actionKind === "open_url" ? qsTr("Website address (https://…):")
                        : editorSheet.actionKind === "type_text" ? qsTr("Text snippet to type:")
                        : editorSheet.actionKind === "launch_app" ? (Qt.platform.os === "linux" ? qsTr("Application or launcher path (/usr/bin/…, .desktop, or .AppImage):") : qsTr("Application or shortcut path (.exe or .lnk):"))
                        : qsTr("Shell command to run on this PC:")
                }

                Row {
                    width: parent.width
                    spacing: 8

                    Rectangle {
                        width: editorSheet.actionKind === "launch_app" ? parent.width - browseBtn.width - 8 : parent.width
                        height: 36
                        radius: Theme.radiusSm
                        color: Theme.surfaceContainerHigh
                        border.width: paramInput.activeFocus ? 2 : 1
                        border.color: paramInput.activeFocus ? Theme.primary : Theme.outlineVariant

                        TextInput {
                            id: paramInput
                            anchors.fill: parent
                            anchors.leftMargin: 12
                            anchors.rightMargin: 12
                            verticalAlignment: TextInput.AlignVCenter
                            clip: true
                            color: Theme.surfaceContent
                            selectionColor: Theme.primaryContainer
                            selectedTextColor: Theme.primaryContainerContent
                            font.family: editorSheet.actionKind === "run_command" || editorSheet.actionKind === "shortcut"
                                ? Theme.fontMono : Theme.fontUi
                            font.pixelSize: Theme.textPx(13)
                            renderType: Theme.textRenderType
                            text: editorSheet.paramValue
                            onTextEdited: editorSheet.paramValue = text
                            Accessible.name: qsTr("Action parameter")
                        }
                    }

                    Button {
                        id: browseBtn
                        visible: editorSheet.actionKind === "launch_app"
                        variant: "tonal"
                        size: "sm"
                        iconPath: Icons.folder
                        text: qsTr("Browse…")
                        onClicked: appFilePicker.open()
                    }
                }

                Txt {
                    visible: editorSheet.actionKind === "run_command"
                    width: parent.width
                    wrapMode: Text.WordWrap
                    role: "bodySmall"
                    color: Theme.warning
                    text: qsTr("Requires \"Allow running Deck commands\" to be turned on for the phone in Settings → Devices.")
                }
            }

            // A macro's steps (#490): each an action, then a wait before the next.
            // An on/off tile's two actions use the same rows (#640).
            Column {
                width: parent.width
                spacing: 6
                visible: editorSheet.actionKind === "macro" || editorSheet.isToggle

                Txt {
                    width: parent.width
                    wrapMode: Text.WordWrap
                    role: "bodySmall"
                    muted: true
                    text: editorSheet.isToggle
                        ? qsTr("Each press runs one, then the other the next time. The tile on the phone shows whether it's on.")
                        : qsTr("The steps run in order. Up to 16, with up to 10 seconds of waiting after each and 30 in all.")
                }

                Repeater {
                    model: editorSheet.macroSteps
                    delegate: Rectangle {
                        id: stepRow
                        required property var modelData
                        required property int index
                        // An on/off place not chosen yet has no row.
                        readonly property bool chosen: !!modelData
                        readonly property string kind: chosen ? modelData.kind : ""
                        readonly property bool hasParam: kind === "shortcut" || kind === "open_url"
                            || kind === "type_text" || kind === "launch_app" || kind === "run_command"
                        visible: chosen
                        width: parent.width
                        height: chosen ? stepCol.implicitHeight + 16 : 0
                        radius: Theme.radiusSm
                        color: Theme.surfaceContainerHigh

                        Column {
                            id: stepCol
                            anchors.left: parent.left
                            anchors.leftMargin: 10
                            y: 8
                            width: parent.width - 20
                            spacing: 6

                            Row {
                                width: parent.width
                                spacing: 4
                                Txt {
                                    width: parent.width - stepButtons.width - 4
                                    anchors.verticalCenter: parent.verticalCenter
                                    elide: Text.ElideRight
                                    role: "label"
                                    text: !editorSheet.isToggle
                                        ? qsTr("%1. %2").arg(stepRow.index + 1).arg(page.choiceLabel(stepRow.kind))
                                        : stepRow.index === 0
                                            ? qsTr("Turning on: %1").arg(page.choiceLabel(stepRow.kind))
                                            : qsTr("Turning off: %1").arg(page.choiceLabel(stepRow.kind))
                                }
                                Row {
                                    id: stepButtons
                                    spacing: 0
                                    IconButton {
                                        visible: !editorSheet.isToggle
                                        iconPath: Icons.chevronUp
                                        label: qsTr("Move step up")
                                        enabled: stepRow.index > 0
                                        onClicked: editorSheet.moveStep(stepRow.index, -1)
                                    }
                                    IconButton {
                                        visible: !editorSheet.isToggle
                                        iconPath: Icons.chevronDown
                                        label: qsTr("Move step down")
                                        enabled: stepRow.index < editorSheet.macroSteps.length - 1
                                        onClicked: editorSheet.moveStep(stepRow.index, 1)
                                    }
                                    IconButton {
                                        iconPath: Icons.close
                                        label: editorSheet.isToggle ? qsTr("Choose another action") : qsTr("Remove step")
                                        onClicked: editorSheet.removeStep(stepRow.index)
                                    }
                                }
                            }

                            Row {
                                visible: stepRow.kind === "shortcut"
                                spacing: 6
                                Chip {
                                    interactive: true
                                    selected: !!stepRow.modelData.ctrl
                                    text: qsTr("Ctrl")
                                    onClicked: editorSheet.changeStep(stepRow.index, "ctrl", !stepRow.modelData.ctrl)
                                }
                                Chip {
                                    interactive: true
                                    selected: !!stepRow.modelData.alt
                                    text: qsTr("Alt")
                                    onClicked: editorSheet.changeStep(stepRow.index, "alt", !stepRow.modelData.alt)
                                }
                                Chip {
                                    interactive: true
                                    selected: !!stepRow.modelData.shift
                                    text: qsTr("Shift")
                                    onClicked: editorSheet.changeStep(stepRow.index, "shift", !stepRow.modelData.shift)
                                }
                                Chip {
                                    interactive: true
                                    selected: !!stepRow.modelData.win
                                    text: Qt.platform.os === "linux" ? qsTr("Super") : qsTr("Win")
                                    onClicked: editorSheet.changeStep(stepRow.index, "win", !stepRow.modelData.win)
                                }
                            }

                            Row {
                                width: parent.width
                                spacing: 8
                                Rectangle {
                                    visible: stepRow.hasParam
                                    width: parent.width - (waitBox.visible ? waitBox.width + 8 : 0)
                                    height: 32
                                    radius: Theme.radiusSm
                                    color: Theme.surfaceContainer
                                    border.width: stepParam.activeFocus ? 2 : 1
                                    border.color: stepParam.activeFocus ? Theme.primary : Theme.outlineVariant
                                    TextInput {
                                        id: stepParam
                                        anchors.fill: parent
                                        anchors.leftMargin: 10
                                        anchors.rightMargin: 10
                                        verticalAlignment: TextInput.AlignVCenter
                                        clip: true
                                        color: Theme.surfaceContent
                                        selectionColor: Theme.primaryContainer
                                        selectedTextColor: Theme.primaryContainerContent
                                        font.family: stepRow.kind === "run_command" || stepRow.kind === "shortcut"
                                            ? Theme.fontMono : Theme.fontUi
                                        font.pixelSize: Theme.textPx(13)
                                        renderType: Theme.textRenderType
                                        text: stepRow.modelData.param || ""
                                        onEditingFinished: {
                                            if (text !== (stepRow.modelData.param || ""))
                                                editorSheet.changeStep(stepRow.index, "param", text)
                                        }
                                        Accessible.name: qsTr("Step %1 value").arg(stepRow.index + 1)
                                    }
                                }
                                Row {
                                    id: waitBox
                                    spacing: 6
                                    visible: !editorSheet.isToggle && stepRow.index < editorSheet.macroSteps.length - 1
                                    Txt {
                                        anchors.verticalCenter: parent.verticalCenter
                                        role: "bodySmall"
                                        muted: true
                                        text: qsTr("then wait")
                                    }
                                    Rectangle {
                                        width: 56
                                        height: 32
                                        radius: Theme.radiusSm
                                        color: Theme.surfaceContainer
                                        border.width: waitInput.activeFocus ? 2 : 1
                                        border.color: waitInput.activeFocus ? Theme.primary : Theme.outlineVariant
                                        TextInput {
                                            id: waitInput
                                            anchors.fill: parent
                                            anchors.leftMargin: 8
                                            anchors.rightMargin: 8
                                            verticalAlignment: TextInput.AlignVCenter
                                            horizontalAlignment: TextInput.AlignRight
                                            color: Theme.surfaceContent
                                            font.family: Theme.fontUi
                                            font.variableAxes: Theme.fieldAxes
                                            font.pixelSize: Theme.textPx(13)
                                            renderType: Theme.textRenderType
                                            text: ((stepRow.modelData.delay || 0) / 1000).toString()
                                            onEditingFinished: {
                                                const seconds = Number(text.replace(",", "."))
                                                const ms = Math.round(Math.min(10, Math.max(0, isNaN(seconds) ? 0 : seconds)) * 1000)
                                                if (ms !== (stepRow.modelData.delay || 0))
                                                    editorSheet.changeStep(stepRow.index, "delay", ms)
                                                else
                                                    text = (ms / 1000).toString()
                                            }
                                            Accessible.name: qsTr("Seconds to wait after step %1").arg(stepRow.index + 1)
                                        }
                                    }
                                    Txt {
                                        anchors.verticalCenter: parent.verticalCenter
                                        role: "bodySmall"
                                        muted: true
                                        text: qsTr("seconds")
                                    }
                                }
                            }
                        }
                    }
                }

                Txt {
                    visible: editorSheet.isToggle ? editorSheet.toggleGap >= 0 : editorSheet.macroSteps.length < 16
                    text: editorSheet.isToggle
                        ? (editorSheet.toggleGap === 0 ? qsTr("Choose what turning it on does:") : qsTr("Choose what turning it off does:"))
                        : editorSheet.macroSteps.length === 0 ? qsTr("Add a step:") : qsTr("Add another step:")
                    role: "bodySmall"
                    muted: true
                }
                Flow {
                    visible: editorSheet.isToggle ? editorSheet.toggleGap >= 0 : editorSheet.macroSteps.length < 16
                    width: parent.width
                    spacing: 6
                    Repeater {
                        model: page.stepChoices
                        delegate: Chip {
                            required property var modelData
                            interactive: true
                            text: modelData.label
                            onClicked: editorSheet.addStep(modelData.id)
                        }
                    }
                }
                Txt {
                    visible: editorSheet.macroSteps.some(s => s && s.kind === "run_command")
                    width: parent.width
                    wrapMode: Text.WordWrap
                    role: "bodySmall"
                    color: Theme.warning
                    text: qsTr("Requires \"Allow running Deck commands\" to be turned on for the phone in Settings → Devices.")
                }
            }

            Txt {
                visible: editorSheet.actionKind === "restart_pc" || editorSheet.actionKind === "shut_down_pc"
                width: parent.width
                wrapMode: Text.WordWrap
                role: "bodySmall"
                muted: true
                text: qsTr("The phone asks before it does it. Apps with unsaved work can still stop it.")
            }

            // Tile Label Input
            Column {
                width: parent.width
                spacing: 6
                Txt { text: qsTr("Label"); role: "label"; muted: true }
                Rectangle {
                    width: parent.width
                    height: 36
                    radius: Theme.radiusSm
                    color: Theme.surfaceContainerHigh
                    border.width: labelInput.activeFocus ? 2 : 1
                    border.color: labelInput.activeFocus ? Theme.primary : Theme.outlineVariant

                    TextInput {
                        id: labelInput
                        anchors.fill: parent
                        anchors.leftMargin: 12
                        anchors.rightMargin: 12
                        verticalAlignment: TextInput.AlignVCenter
                        clip: true
                        color: Theme.surfaceContent
                        selectionColor: Theme.primaryContainer
                        selectedTextColor: Theme.primaryContainerContent
                        font.family: Theme.fontUi
                        font.variableAxes: Theme.fieldAxes
                        font.pixelSize: Theme.textPx(14)
                        renderType: Theme.textRenderType
                        text: editorSheet.tileLabel
                        onTextEdited: {
                            editorSheet.tileLabel = text
                            editorSheet.labelCustomized = true
                        }
                        Accessible.name: qsTr("Tile label")
                    }
                }
            }

            // Icon Picker
            Column {
                width: parent.width
                spacing: 6
                Txt { text: qsTr("Icon"); role: "label"; muted: true }
                Flow {
                    width: parent.width
                    spacing: 5
                    Repeater {
                        model: page.iconChoices
                        delegate: Rectangle {
                            id: iconCell
                            required property string modelData
                            readonly property bool chosen: editorSheet.tileIcon === modelData
                            width: 27; height: 27
                            radius: Theme.radiusSm
                            activeFocusOnTab: true
                            color: chosen ? Theme.secondaryContainer : Theme.surfaceContainerHigh
                            border.width: chosen || Theme.focusVisible(iconCell) ? 2 : 0
                            border.color: Theme.primary
                            Accessible.role: Accessible.RadioButton
                            Accessible.name: modelData
                            Accessible.checked: chosen
                            Accessible.onPressAction: editorSheet.tileIcon = modelData
                            Keys.onPressed: (event) => {
                                if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter || event.key === Qt.Key_Space) {
                                    editorSheet.tileIcon = modelData
                                    event.accepted = true
                                }
                            }
                            Icon {
                                anchors.centerIn: parent
                                size: 18
                                name: page.iconPathFor(modelData, "")
                                color: chosen ? Theme.secondaryContainerContent : Theme.surfaceContent
                            }
                            HoverHandler { cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: editorSheet.tileIcon = modelData }
                        }
                    }
                }
            }

            // Picture: shown instead of the icon, here and on phones (#490).
            Column {
                width: parent.width
                spacing: 6
                Txt { text: qsTr("Picture"); role: "label"; muted: true }
                Row {
                    spacing: 8
                    Button {
                        variant: "tonal"
                        size: "sm"
                        text: qsTr("Choose…")
                        busy: editorSheet.choosingImage
                        onClicked: imagePicker.open()
                    }
                    Button {
                        visible: editorSheet.tileImage.length > 0 && !editorSheet.choosingImage
                        variant: "text"
                        size: "sm"
                        text: qsTr("Remove")
                        onClicked: {
                            editorSheet.tileImage = ""
                            editorSheet.tileImageUrl = ""
                        }
                    }
                    Txt {
                        anchors.verticalCenter: parent.verticalCenter
                        role: "bodySmall"
                        muted: true
                        text: editorSheet.choosingImage ? qsTr("Getting the picture ready…")
                            : editorSheet.tileImage.length > 0 ? qsTr("Shown instead of the icon, here and on phones.")
                            : qsTr("Optional. Square pictures look best.")
                    }
                }
            }

            Txt {
                visible: editorSheet.errorText.length > 0
                width: parent.width
                wrapMode: Text.WordWrap
                role: "bodySmall"
                color: Theme.error
                text: editorSheet.errorText
            }

            // Sheet Actions
            Item {
                width: parent.width
                height: 38

                Row {
                    anchors.left: parent.left
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 8
                    visible: editorSheet.tileId.length > 0

                    Button {
                        variant: "outline"
                        size: "sm"
                        iconPath: Icons.trash
                        text: qsTr("Delete")
                        onClicked: {
                            DeckController.removeTile(page.currentPage.id, editorSheet.tileId)
                            editorSheet.close()
                        }
                    }
                    Button {
                        // Testing one of these would really restart or shut down this PC.
                        visible: editorSheet.actionKind !== "restart_pc" && editorSheet.actionKind !== "shut_down_pc"
                        variant: "tonal"
                        size: "sm"
                        iconPath: Icons.bolt
                        text: qsTr("Test")
                        onClicked: DeckController.testTile(editorSheet.tileId)
                    }
                }

                Row {
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 8

                    Button {
                        variant: "text"
                        text: qsTr("Cancel")
                        onClicked: editorSheet.close()
                    }
                    Button {
                        variant: "fill"
                        text: qsTr("Save")
                        // Not before a chosen picture is ready.
                        enabled: !editorSheet.choosingImage
                        onClicked: {
                            const err = DeckController.saveTile(
                                page.currentPage.id,
                                editorSheet.tileId,
                                editorSheet.tileLabel,
                                editorSheet.tileIcon,
                                editorSheet.tileColor,
                                editorSheet.actionKind,
                                editorSheet.paramValue,
                                editorSheet.modCtrl,
                                editorSheet.modAlt,
                                editorSheet.modShift,
                                editorSheet.modWin,
                                editorSheet.tileImage
                            )
                            if (err.length > 0) {
                                editorSheet.errorText = err
                            } else {
                                editorSheet.close()
                            }
                        }
                    }
                }
            }
        }
    }

    // ---- Add / Rename Page Sheet ----
    Sheet {
        id: pageNameSheet
        property bool isNew: true
        cardWidth: 380

        function submitPageName() {
            const trimmed = pageNameInput.text.trim()
            if (trimmed.length === 0) return
            if (pageNameSheet.isNew) {
                DeckController.addPage(trimmed)
                page.currentPageIndex = page.pagesList.length - 1
            } else {
                DeckController.renamePage(page.currentPage.id, trimmed)
            }
            pageNameSheet.close()
        }

        Column {
            width: parent.width
            spacing: 14

            Txt {
                text: pageNameSheet.isNew ? qsTr("New page") : qsTr("Rename page")
                role: "headline"
            }

            Rectangle {
                width: parent.width
                height: 38
                radius: Theme.radiusSm
                color: Theme.surfaceContainerHigh
                border.width: pageNameInput.activeFocus ? 2 : 1
                border.color: pageNameInput.activeFocus ? Theme.primary : Theme.outlineVariant

                TextInput {
                    id: pageNameInput
                    anchors.fill: parent
                    anchors.leftMargin: 12
                    anchors.rightMargin: 12
                    verticalAlignment: TextInput.AlignVCenter
                    clip: true
                    color: Theme.surfaceContent
                    selectionColor: Theme.primaryContainer
                    selectedTextColor: Theme.primaryContainerContent
                    font.family: Theme.fontUi
                    font.variableAxes: Theme.fieldAxes
                    font.pixelSize: Theme.textPx(14)
                    renderType: Theme.textRenderType
                    Accessible.name: qsTr("Page name")
                    Keys.onReturnPressed: pageNameSheet.submitPageName()
                    Keys.onEnterPressed: pageNameSheet.submitPageName()
                }
            }

            Row {
                anchors.right: parent.right
                spacing: 8
                Button { variant: "text"; text: qsTr("Cancel"); onClicked: pageNameSheet.close() }
                Button {
                    variant: "fill"
                    text: pageNameSheet.isNew ? qsTr("Create") : qsTr("Save")
                    onClicked: pageNameSheet.submitPageName()
                }
            }
        }
    }

    // ---- Reset Confirmation Sheet ----
    Sheet {
        id: resetConfirmSheet
        cardWidth: 400
        Column {
            width: parent.width
            spacing: 14
            Txt { text: qsTr("Reset Deck to defaults?"); role: "headline" }
            Txt {
                width: parent.width
                wrapMode: Text.WordWrap
                role: "body"
                muted: true
                text: qsTr("This replaces your custom pages and tiles with the default 11-tile Deck.")
            }
            Row {
                anchors.right: parent.right
                spacing: 8
                Button { variant: "text"; text: qsTr("Cancel"); onClicked: resetConfirmSheet.close() }
                Button {
                    variant: "fill"
                    text: qsTr("Reset")
                    onClicked: {
                        DeckController.resetDefault()
                        page.currentPageIndex = 0
                        resetConfirmSheet.close()
                    }
                }
            }
        }
    }

    Rectangle {
        anchors.fill: parent
        anchors.margins: 10
        radius: Theme.radiusLg
        color: "transparent"
        border.width: 2
        border.color: Theme.primary
        visible: opacity > 0
        opacity: AppController.highlightTarget === "deck:main" ? 1.0 : 0.0
        Behavior on opacity { NumberAnimation { duration: Theme.fadeFast } }
    }
}
