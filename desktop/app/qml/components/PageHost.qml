// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick.Window
import app.nectarlink

// The main window's pages, kept alive while the window is open — up to a
// point, so touring every page doesn't leave them all sitting in memory.
//
// A page is built the first time it's shown and then kept, so going back to
// it is instant and it keeps its scroll and what was typed. Only the current
// page is `active` (pages pause their timers, previews and watchers on it);
// the others are hidden. Switching crossfades the two pages, the new one
// rising a few pixels, and the movement starts on the first frame the new
// page is on screen, so building it never eats the animation. The window is
// destroyed when it closes to the tray, and its pages with it, so the tray's
// memory is unchanged.
//
// Memory (Mintaka): at most `maxKept` pages stay built — the current one,
// the `pinnedKeys` (Home, the page everything returns to) and the most
// recently left ones. A page left behind for `evictDelay` is dropped even
// under the cap, so visiting Settings or Photos once doesn't cost their
// memory for the rest of the session; coming back rebuilds it (a frame's
// wait, like a first visit). A page holding state the user would miss —
// unsent text, a selection — sets `keepAlive` and is never dropped while
// it does. Everything that must survive a drop (pairing, transfers, the
// webcam and speaker streams) lives in the backend, not in a page; a
// page's destruction only runs its own cleanup.
//
// A page that isn't built yet is built one frame after it's asked for: the
// click shows (the rail moves) before the page's work starts, and the old
// page stays on screen until the new one is ready.
Item {
    id: host

    // The page to show, by key.
    property string current: ""
    // False: no pages (the welcome screen), and the ones kept are dropped.
    property bool live: true
    // The page file for a key.
    property var sourceFor: function (key) { return "" }
    // Pages to build in idle time once the window has shown its first page,
    // so their first visit is instant too.
    property var preload: []
    property int preloadDelay: 1500
    // How many built pages may stay (current + pinned + recent). 0: no cap.
    property int maxKept: 3
    // Keys never dropped while the host is live.
    property var pinnedKeys: []
    // A page left behind this long is dropped. 0: keep until the cap bites.
    property int evictDelay: 60000
    property bool reduceMotion: Theme.reduceMotion
    // How far the new page rises as it fades in.
    property real enterShift: 8
    property int enterDuration: 200
    property int exitDuration: 100

    // The current page, once it's built (null before).
    readonly property Item currentItem: _currentItem
    // A page was built (on a visit or a preload); it isn't active yet.
    signal pageLoaded(string key, Item item)

    function itemFor(key) {
        const slot = _slotFor(key)
        return slot && slot.status === Loader.Ready ? slot.item : null
    }
    // Keys of the pages kept, in the order they were first asked for.
    function keptKeys() { return _slots.map(slot => slot.key) }

    property Item _currentItem: null
    property Item _shownSlot: null
    property Item _buildQueued: null
    property var _enterQueued: []
    property var _slots: []
    property bool _preloadDone: false
    readonly property bool _waitingForFrame: _buildQueued !== null || _enterQueued.length > 0
    readonly property bool _windowShown: Window.window !== null && Window.window.visible
        && Window.window.visibility !== Window.Minimized && Window.window.visibility !== Window.Hidden

    onCurrentChanged: _show()
    onLiveChanged: {
        if (live) {
            _show()
        } else {
            _buildQueued = null
            _enterQueued = []
            _preloadDone = false
            preloadTimer.stop()
            evictTimer.stop()
            _shownSlot = null
            _currentItem = null
            const dropped = _slots
            _slots = []
            for (const slot of dropped) {
                slot.leaving = false
                slot.destroy()
            }
        }
    }
    Component.onCompleted: _show()

    function _slotFor(key) {
        for (const slot of _slots) {
            if (slot.key === key)
                return slot
        }
        return null
    }
    function _ensureSlot(key) {
        let slot = _slotFor(key)
        if (!slot) {
            slot = slotComponent.createObject(host, { key: key })
            if (slot)
                _slots = _slots.concat([slot])
        }
        return slot
    }

    function _show() {
        if (!live || current.length === 0)
            return
        const slot = _ensureSlot(current)
        if (!slot || slot === _shownSlot)
            return
        const previous = _shownSlot
        _shownSlot = slot
        slot.lastUsed = Date.now()
        _currentItem = slot.status === Loader.Ready ? slot.item : null
        if (_buildQueued !== null && _buildQueued !== slot)
            _buildQueued = null
        _enterQueued = _enterQueued.filter(s => s !== previous)
        if (previous) {
            // Left just now: its eviction clock starts here, however long
            // it was on screen.
            previous.lastUsed = Date.now()
            previous.hold()
        }
        if (slot.status === Loader.Ready || slot.status === Loader.Error) {
            _transition(previous, slot)
        } else if (slot.status === Loader.Loading) {
            // Being preloaded: it finishes now (no longer asynchronous),
            // and onLoaded starts the transition.
        } else if (previous && previous.status === Loader.Ready && _windowShown) {
            _buildQueued = slot
            frameFallback.restart()
        } else {
            slot.build()
        }
        _enforceCap()
        _scheduleEvict()
    }

    // Called by a slot when its page is built (or failed to build).
    function _slotReady(slot) {
        slot.preloading = false
        if (slot.lastUsed === 0)
            slot.lastUsed = Date.now()
        if (slot.status === Loader.Ready) {
            host.pageLoaded(slot.key, slot.item)
            // The host decides what's seen: the page's own `visible: active`
            // would hide it before it has faded out.
            slot.item.visible = Qt.binding(() => slot.isCurrent || slot.leaving)
            if ("active" in slot.item)
                slot.item.active = Qt.binding(() => slot.isCurrent)
        }
        if (slot === _shownSlot) {
            _currentItem = slot.status === Loader.Ready ? slot.item : null
            _transition(_leavingSlot(), slot)
        }
        // The next preload waits a moment, so preloads never queue up.
        _schedulePreload()
        _enforceCap()
        _scheduleEvict()
    }

    // ---- Dropping pages left behind (memory) ----
    // A slot may go when it isn't shown, isn't mid-fade, isn't pinned, its
    // page doesn't ask to stay (`keepAlive`: unsent text, a selection),
    // and it isn't still building.
    function _droppable(slot) {
        return live && slot !== _shownSlot && !slot.leaving
            && pinnedKeys.indexOf(slot.key) < 0
            && slot.status !== Loader.Loading
            && !(slot.item && slot.item.keepAlive === true)
    }
    function _drop(slot) {
        _slots = _slots.filter(s => s !== slot)
        slot.destroy()
    }
    // Over the cap, the page left longest ago goes first. If everything
    // over the cap is pinned or holding state, the cap just yields.
    function _enforceCap() {
        if (maxKept <= 0)
            return
        while (_slots.length > maxKept) {
            let oldest = null
            for (const slot of _slots) {
                if (_droppable(slot) && (oldest === null || slot.lastUsed < oldest.lastUsed))
                    oldest = slot
            }
            if (oldest === null)
                return
            _drop(oldest)
        }
    }
    function _evictStale() {
        if (!live || evictDelay <= 0)
            return
        const now = Date.now()
        // Copy: _drop rewrites _slots.
        for (const slot of _slots.slice()) {
            if (_droppable(slot) && now - slot.lastUsed >= evictDelay)
                _drop(slot)
        }
        _scheduleEvict()
    }
    // Wake when the next page goes stale; while only keepAlive pages are
    // left behind, look again in a bit in case they let go.
    function _scheduleEvict() {
        evictTimer.stop()
        if (!live || evictDelay <= 0)
            return
        const now = Date.now()
        let wait = -1
        let held = false
        for (const slot of _slots) {
            if (slot === _shownSlot || pinnedKeys.indexOf(slot.key) >= 0)
                continue
            if (_droppable(slot)) {
                const left = evictDelay - (now - slot.lastUsed)
                if (wait < 0 || left < wait)
                    wait = left
            } else {
                held = true
            }
        }
        if (wait >= 0) {
            evictTimer.interval = Math.max(50, wait)
            evictTimer.restart()
        } else if (held) {
            evictTimer.interval = 15000
            evictTimer.restart()
        }
    }
    Timer {
        id: evictTimer
        onTriggered: host._evictStale()
    }

    function _leavingSlot() {
        for (const s of _slots) {
            if (s.leaving && s !== _shownSlot)
                return s
        }
        return null
    }

    function _transition(previous, slot) {
        if (!previous) {
            // The window's first page appears as it is.
            slot.appear()
            return
        }
        slot.prepareEnter(host.reduceMotion ? 0 : host.enterShift)
        _enterQueued = _enterQueued.filter(s => s !== slot).concat([slot])
        frameFallback.restart()
    }

    function _onFrame() {
        if (_buildQueued !== null) {
            const slot = _buildQueued
            _buildQueued = null
            if (slot === _shownSlot)
                slot.build()
            return
        }
        const entering = _enterQueued
        _enterQueued = []
        for (const slot of entering) {
            if (slot !== _shownSlot)
                continue
            for (const s of _slots) {
                if (s !== slot && s.leaving)
                    s.fadeOut()
            }
            slot.enter()
        }
    }

    // The frame the new page is first drawn in: the heavy one.
    Connections {
        target: host.Window.window
        enabled: host._waitingForFrame
        ignoreUnknownSignals: true
        function onFrameSwapped() { Qt.callLater(host._onFrame) }
    }
    // No frame comes while the window is hidden, minimized or covered.
    Timer {
        id: frameFallback
        interval: 100
        onTriggered: {
            if (host._waitingForFrame) {
                host._onFrame()
                if (host._waitingForFrame)
                    restart()
            }
        }
    }

    // ---- Idle preload ----
    function _schedulePreload() {
        if (!_preloadDone && preload.length > 0)
            preloadTimer.restart()
    }
    function _preloadNext() {
        if (!live || !_windowShown || _waitingForFrame) {
            preloadTimer.restart()
            return
        }
        for (const key of preload) {
            const slot = _ensureSlot(key)
            if (slot && slot.status === Loader.Null) {
                slot.preload()
                return
            }
        }
        _preloadDone = true
    }
    Timer {
        id: preloadTimer
        interval: host.preloadDelay
        onTriggered: host._preloadNext()
    }

    Component {
        id: slotComponent
        Loader {
            id: slot
            required property string key
            readonly property bool isCurrent: host.live && host.current === key
            // Still on screen: the page being left, until it has faded out.
            property bool leaving: false
            property bool preloading: false
            property real shift: 0
            // When it was last shown (or left, or built ahead): the
            // eviction clock for pages left behind.
            property double lastUsed: 0

            width: host.width
            height: host.height
            visible: isCurrent || leaving
            z: isCurrent ? 1 : 0
            // A preload builds over several frames; a visit (or a preload
            // the user catches up with) finishes at once.
            asynchronous: !isCurrent
            transform: Translate { y: slot.shift }

            function build() {
                if (status === Loader.Null)
                    setSource(host.sourceFor(key))
            }
            function preload() {
                if (status !== Loader.Null)
                    return
                preloading = true
                // Built inactive, so it starts nothing while out of view.
                setSource(host.sourceFor(key), { active: false })
            }
            function hold() {
                enterAnim.stop()
                if (status === Loader.Ready)
                    leaving = true
            }
            function appear() {
                exitAnim.stop()
                enterAnim.stop()
                leaving = false
                opacity = 1
                shift = 0
            }
            function prepareEnter(fromShift) {
                exitAnim.stop()
                enterAnim.stop()
                // Caught while fading out: it comes back from where it is.
                if (!leaving) {
                    opacity = 0
                    shift = fromShift
                }
                leaving = false
            }
            function enter() { enterAnim.restart() }
            function fadeOut() { exitAnim.restart() }

            onLoaded: host._slotReady(slot)
            onStatusChanged: if (status === Loader.Error) host._slotReady(slot)

            ParallelAnimation {
                id: enterAnim
                NumberAnimation {
                    target: slot
                    property: "opacity"
                    to: 1
                    duration: host.reduceMotion ? Theme.fadeFast : host.enterDuration
                    easing.type: Easing.OutCubic
                }
                NumberAnimation {
                    target: slot
                    property: "shift"
                    to: 0
                    duration: host.reduceMotion ? 0 : host.enterDuration + 40
                    easing.type: Easing.OutCubic
                }
            }
            NumberAnimation {
                id: exitAnim
                target: slot
                property: "opacity"
                to: 0
                duration: host.reduceMotion ? Theme.fadeFast : host.exitDuration
                easing.type: Easing.OutQuad
                onFinished: {
                    slot.leaving = false
                    slot.opacity = 1
                    slot.shift = 0
                    // Settled off screen: it may now be over the cap.
                    host._enforceCap()
                    host._scheduleEvict()
                }
            }
        }
    }
}
