// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick.Window
import app.nectarlink

// A sheet or file dialog built the first time it's used rather than with its
// page: most visits to Settings open none of its sheets. It's kept once
// built. open() builds and opens it; load() builds it and returns it, to
// set it up first or call its own functions.
Loader {
    // What to build: one Sheet, FolderDialog or FileDialog, declared inside.
    default property Component part
    // A Sheet fills its page; a file dialog doesn't need to, and must not
    // when it sits inside a Column (anchors there break the Column).
    property bool fill: true

    anchors.fill: fill ? parent : null
    // A dialog's Loader takes no room in its Column until it's used, when
    // it moves to the window so the dialog has a visible parent.
    visible: fill
    z: 100
    active: false
    sourceComponent: part

    function load() {
        if (!fill) {
            if (Window.window)
                parent = Window.window.contentItem
            visible = true
        }
        active = true
        return item
    }
    function open() {
        load().open()
    }
}
