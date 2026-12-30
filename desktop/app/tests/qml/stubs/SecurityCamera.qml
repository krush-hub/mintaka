// SPDX-License-Identifier: GPL-3.0-or-later
pragma Singleton
import QtQuick

// Stands in for the Rust SecurityCamera in QML tests: whether a camera
// is configured and where its live window stands. No address, no key —
// the real one never exposes them either.
QtObject {
    property bool configured: true
    property bool windowOpen: true
    property bool live: true
    property string phase: "live"
    // What the window saved last time, as JSON.
    property string place: "{}"
    signal windowRaiseRequested()

    // What the window and the Home tile asked for.
    property int openCalls: 0
    property int closeCalls: 0
    property bool watching: false
    property var lastPlace: null

    function openWindow() {
        openCalls++
        if (!configured)
            return false
        windowOpen = true
        return true
    }
    function closeWindow() {
        closeCalls++
        windowOpen = false
        live = false
        phase = "closed"
    }
    function setWatching(on) { watching = on }
    function windowPlace() { return place }
    function saveWindowPlace(x, y, width, height, onTop) {
        lastPlace = { x: x, y: y, width: width, height: height, onTop: onTop }
    }

    function reset() {
        configured = true
        windowOpen = true
        live = true
        phase = "live"
        place = "{}"
        openCalls = 0
        closeCalls = 0
        watching = false
        lastPlace = null
    }
}
