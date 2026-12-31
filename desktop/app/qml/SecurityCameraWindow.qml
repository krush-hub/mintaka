// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick.Window
import app.zorya

// The security camera live on this PC, in a window of its own like the
// phone camera window: frameless, it moves, resizes with the picture's
// shape and stays on top on request. Over the picture there is only the
// small dot — green while pictures are showing, red while they aren't
// (connecting, reconnecting, or the stream ended) — and, while the
// pointer is over it, the window controls as icons. No text over the
// video. Closing it stops the stream.
Window {
    id: win
    // Right-to-left languages (Arabic) mirror the whole window.
    LayoutMirroring.enabled: Qt.application.layoutDirection === Qt.RightToLeft
    LayoutMirroring.childrenInherit: true

    readonly property bool live: SecurityCamera.live
    property bool onTop: true
    readonly property bool minimized: visibility === Window.Minimized
    // Pictures are only decoded while the window can show them.
    readonly property bool watching: visible && !minimized && visibility !== Window.Hidden

    // The picture's shape (width over height), 16:9 until the first one.
    readonly property real shape: {
        const f = video.frameSize
        if (f.width <= 0 || f.height <= 0)
            return 16 / 9
        return f.width / f.height
    }

    title: qsTr("Security camera · Zorya")
    color: "black"
    flags: Qt.Window | Qt.FramelessWindowHint | (onTop ? Qt.WindowStaysOnTopHint : 0)
    minimumWidth: 180
    minimumHeight: 180
    width: 640
    height: 360

    // Placed from what was saved, or at the bottom right of the screen.
    property bool placed: false
    // A size being set here, not by the user.
    property bool adjusting: false
    property real lastWidth: 0
    property real lastHeight: 0

    readonly property real screenWidth: Screen.width > 0 ? Screen.width : 1920
    readonly property real screenHeight: Screen.height > 0 ? Screen.height : 1080

    WindowPlacement {
        id: placement
    }

    function placeOnScreen(px, py, w, h) {
        const spot = placement.spot(px, py, w, h, Qt.application.screens, Screen)
        x = spot.x
        y = spot.y
    }

    function setSize(w, h) {
        adjusting = true
        width = Math.max(minimumWidth, Math.round(w))
        height = Math.max(minimumHeight, Math.round(h))
        adjusting = false
        lastWidth = width
        lastHeight = height
    }

    // The window takes the picture's shape, keeping its long side and its
    // middle, within the screen: after the first picture, or the camera
    // changing which stream it sends.
    function fitShape() {
        if (!placed || visibility !== Window.Windowed || video.sizing)
            return
        if (Math.abs(width / height / shape - 1) < 0.02)
            return
        const longSide = Math.max(width, height)
        let w = shape >= 1 ? longSide : longSide * shape
        let h = shape >= 1 ? longSide / shape : longSide
        const scale = Math.min(1, screenWidth * 0.9 / w, screenHeight * 0.9 / h)
        w *= scale
        h *= scale
        const middleX = x + width / 2
        const middleY = y + height / 2
        setSize(w, h)
        placeOnScreen(Math.round(middleX - width / 2), Math.round(middleY - height / 2), width, height)
        savePlace()
    }
    onShapeChanged: fitShape()

    // A moment after a resize the picture's shape is put back: the side
    // moved less follows the one moved more. On Windows the edges already
    // keep the shape while they're dragged (VideoView.keepShape); this
    // catches snapping and the other systems.
    function followShape() {
        if (visibility !== Window.Windowed || video.sizing)
            return
        if (Math.abs(width / height / shape - 1) >= 0.02) {
            const byWidth = Math.abs(width - lastWidth) / Math.max(1, lastWidth)
                          >= Math.abs(height - lastHeight) / Math.max(1, lastHeight)
            if (byWidth)
                setSize(width, width / shape)
            else
                setSize(height * shape, height)
        } else {
            lastWidth = width
            lastHeight = height
        }
        savePlace()
    }
    Timer {
        id: shapeTimer
        interval: 250
        onTriggered: win.followShape()
    }
    Timer {
        id: moveTimer
        interval: 400
        onTriggered: win.savePlace()
    }
    Connections {
        target: video
        function onSizingChanged() {
            if (!video.sizing && win.placed)
                shapeTimer.restart()
        }
    }
    onWidthChanged: if (placed && !adjusting) shapeTimer.restart()
    onHeightChanged: if (placed && !adjusting) shapeTimer.restart()
    onXChanged: if (placed) moveTimer.restart()
    onYChanged: if (placed) moveTimer.restart()
    onOnTopChanged: savePlace()

    function savePlace() {
        if (!placed || visibility !== Window.Windowed)
            return
        SecurityCamera.saveWindowPlace(x, y, width, height, onTop)
    }

    // Brought back when it's asked for again while it's open.
    function bringToFront() {
        if (minimized)
            showNormal()
        raise()
        requestActivate()
    }

    // Edges and corners resize the window. Where the system can't take
    // over (macOS), the drag is followed here, keeping the shape.
    function resizeFrom(edges, start, dx, dy) {
        let w = start.width
        let h = start.height
        if (edges & Qt.LeftEdge)
            w = start.width - dx
        else if (edges & Qt.RightEdge)
            w = start.width + dx
        if (edges & Qt.TopEdge)
            h = start.height - dy
        else if (edges & Qt.BottomEdge)
            h = start.height + dy
        if (edges & (Qt.LeftEdge | Qt.RightEdge))
            h = w / shape
        else
            w = h * shape
        setSize(w, h)
        x = edges & Qt.LeftEdge ? start.x + start.width - width : start.x
        y = edges & Qt.TopEdge ? start.y + start.height - height : start.y
    }

    onWatchingChanged: SecurityCamera.setWatching(watching)

    Component.onCompleted: {
        let saved = {}
        try {
            saved = JSON.parse(SecurityCamera.windowPlace())
        } catch (e) {}
        onTop = saved.onTop !== false
        if ((saved.width || 0) > 0 && (saved.height || 0) > 0) {
            setSize(saved.width, saved.height)
            placeOnScreen(saved.x || 0, saved.y || 0, width, height)
        } else {
            const w = Math.min(640, screenWidth * 0.45)
            setSize(shape >= 1 ? w : w * shape, shape >= 1 ? w / shape : w)
            placeOnScreen(Screen.virtualX + screenWidth - width - 32,
                          Screen.virtualY + screenHeight - height - 96, width, height)
        }
        // Shown once it has its place, so it doesn't jump there.
        visible = true
        SecurityCamera.setWatching(watching)
        Qt.callLater(() => {
            win.placed = true
            win.fitShape()
        })
    }
    Component.onDestruction: SecurityCamera.setWatching(false)

    onClosing: {
        savePlace()
        SecurityCamera.closeWindow()
    }

    Shortcut {
        sequences: [StandardKey.Close]
        onActivated: win.close()
    }

    Item {
        id: content
        anchors.fill: parent

        HoverHandler {
            id: windowHover
        }

        // Zoom into the live picture: wheel or pinch zooms around the
        // pointer, dragging pans while zoomed, double click resets.
        // At 1x dragging moves the window, as before.
        property real zoom: 1
        property real panX: 0
        property real panY: 0
        function clampPan() {
            const mx = Math.max(0, (content.width * zoom - content.width) / 2)
            const my = Math.max(0, (content.height * zoom - content.height) / 2)
            panX = Math.max(-mx, Math.min(mx, panX))
            panY = Math.max(-my, Math.min(my, panY))
        }
        function zoomAt(next, x, y) {
            const z = Math.max(1, Math.min(8, next))
            const cx = content.width / 2
            const cy = content.height / 2
            panX = x - cx - (x - cx - panX) * (z / zoom)
            panY = y - cy - (y - cy - panY) * (z / zoom)
            zoom = z
            if (zoom <= 1) { panX = 0; panY = 0 } else clampPan()
        }
        function resetZoom() { zoom = 1; panX = 0; panY = 0 }
        onWidthChanged: clampPan()
        onHeightChanged: clampPan()

        Item {
            anchors.fill: parent
            clip: true
            VideoView {
                id: video
                anchors.fill: parent
                stream: "security-camera"
                keepShape: true
                transform: [
                    Scale {
                        origin.x: video.width / 2
                        origin.y: video.height / 2
                        xScale: content.zoom
                        yScale: content.zoom
                    },
                    Translate { x: content.panX; y: content.panY }
                ]
            }
        }

        WheelHandler {
            target: null
            acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
            onWheel: (event) => {
                const steps = event.angleDelta.y / 120
                if (steps !== 0)
                    content.zoomAt(content.zoom * Math.pow(1.25, steps), event.x, event.y)
            }
        }
        PinchHandler {
            target: null
            property real startZoom: 1
            onActiveChanged: if (active) startZoom = content.zoom
            onScaleChanged: content.zoomAt(startZoom * scale,
                centroid.position.x, centroid.position.y)
        }
        TapHandler {
            onDoubleTapped: (eventPoint) => content.zoom > 1
                ? content.resetZoom()
                : content.zoomAt(2.5, eventPoint.position.x, eventPoint.position.y)
        }

        // Dragging pans a zoomed picture; at 1x it moves the window.
        // Where the system can't take over, the point that was pressed
        // stays under the pointer.
        DragHandler {
            target: null
            property bool manual: false
            property point lastScene: Qt.point(0, 0)
            property real fromPanX: 0
            property real fromPanY: 0
            onActiveChanged: {
                if (active) {
                    lastScene = centroid.scenePosition
                    fromPanX = content.panX
                    fromPanY = content.panY
                    manual = content.zoom <= 1 && !win.startSystemMove()
                } else {
                    manual = false
                }
            }
            onCentroidChanged: {
                if (!active)
                    return
                if (content.zoom > 1) {
                    content.panX = fromPanX
                        + centroid.scenePosition.x - centroid.scenePressPosition.x
                    content.panY = fromPanY
                        + centroid.scenePosition.y - centroid.scenePressPosition.y
                    content.clampPan()
                } else if (manual) {
                    win.x += centroid.scenePosition.x - lastScene.x
                    win.y += centroid.scenePosition.y - lastScene.y
                    lastScene = centroid.scenePosition
                }
            }
        }

        // The dot: green while live, red while not. Nothing else is
        // written over the picture.
        Rectangle {
            id: liveDot
            anchors.left: parent.left
            anchors.leftMargin: 10
            y: 10
            width: 10
            height: 10
            radius: 5
            color: win.live ? "#2ecc71" : "#e5484d"
            border.width: 1
            border.color: Qt.rgba(0, 0, 0, 0.45)
            Accessible.role: Accessible.Indicator
            Accessible.name: win.live ? qsTr("Live") : qsTr("Not live")
        }

        // Shown for a moment when the window opens, then while the
        // pointer is over it: icons only, no text over the video.
        Timer {
            id: wakeTimer
            interval: 2500
            running: true
        }
        readonly property bool controlsShown: windowHover.hovered || wakeTimer.running
            || pinBtn.activeFocus || minimizeBtn.activeFocus || closeBtn.activeFocus

        Rectangle {
            id: toolbar
            anchors.right: parent.right
            anchors.rightMargin: Math.min(10, parent.width - width - 2)
            y: 10
            width: buttons.implicitWidth + 8
            height: buttons.implicitHeight + 6
            radius: 20
            color: Qt.rgba(0, 0, 0, 0.68)
            opacity: content.controlsShown ? 1 : 0
            visible: opacity > 0
            Behavior on opacity { enabled: !Theme.reduceMotion; NumberAnimation { duration: Theme.fadeFast } }

            Row {
                id: buttons
                anchors.centerIn: parent

                IconButton {
                    id: pinBtn
                    iconPath: Icons.pin
                    iconColor: win.onTop ? Theme.primary : "white"
                    label: win.onTop ? qsTr("Don't keep on top") : qsTr("Keep on top")
                    onClicked: win.onTop = !win.onTop
                }
                IconButton {
                    id: minimizeBtn
                    // A borderless window can't be minimized on macOS.
                    visible: Qt.platform.os !== "osx"
                    iconPath: Icons.minimize
                    iconColor: "white"
                    label: qsTr("Minimize")
                    onClicked: win.showMinimized()
                }
                IconButton {
                    id: closeBtn
                    iconPath: Icons.close
                    iconColor: "white"
                    label: qsTr("Close and stop the camera")
                    onClicked: win.close()
                }
            }
        }
    }

    // Edges and corners to resize by, over everything else.
    component Edge: MouseArea {
        required property int edges
        property point pressedAt
        property rect start
        property bool manual: false
        hoverEnabled: true
        cursorShape: (edges === (Qt.LeftEdge | Qt.TopEdge) || edges === (Qt.RightEdge | Qt.BottomEdge))
            ? Qt.SizeFDiagCursor
            : (edges === (Qt.RightEdge | Qt.TopEdge) || edges === (Qt.LeftEdge | Qt.BottomEdge))
            ? Qt.SizeBDiagCursor
            : (edges & (Qt.LeftEdge | Qt.RightEdge)) ? Qt.SizeHorCursor : Qt.SizeVerCursor
        onPressed: (mouse) => {
            manual = !win.startSystemResize(edges)
            if (manual) {
                pressedAt = mapToGlobal(mouse.x, mouse.y)
                start = Qt.rect(win.x, win.y, win.width, win.height)
            }
        }
        onPositionChanged: (mouse) => {
            if (!manual || !pressed)
                return
            const at = mapToGlobal(mouse.x, mouse.y)
            win.resizeFrom(edges, start, at.x - pressedAt.x, at.y - pressedAt.y)
        }
        onReleased: {
            if (manual)
                win.savePlace()
            manual = false
        }
        onCanceled: manual = false
    }
    readonly property int grip: 6
    Edge { edges: Qt.LeftEdge; x: 0; y: win.grip; width: win.grip; height: parent.height - 2 * win.grip }
    Edge { edges: Qt.RightEdge; x: parent.width - win.grip; y: win.grip; width: win.grip; height: parent.height - 2 * win.grip }
    Edge { edges: Qt.TopEdge; x: win.grip; y: 0; width: parent.width - 2 * win.grip; height: win.grip }
    Edge { edges: Qt.BottomEdge; x: 0; y: parent.height - win.grip; width: parent.width - 2 * win.grip; height: win.grip }
    Edge { edges: Qt.LeftEdge | Qt.TopEdge; x: 0; y: 0; width: 2 * win.grip; height: 2 * win.grip }
    Edge { edges: Qt.RightEdge | Qt.TopEdge; x: parent.width - 2 * win.grip; y: 0; width: 2 * win.grip; height: 2 * win.grip }
    Edge { edges: Qt.LeftEdge | Qt.BottomEdge; x: 0; y: parent.height - 2 * win.grip; width: 2 * win.grip; height: 2 * win.grip }
    Edge { edges: Qt.RightEdge | Qt.BottomEdge; x: parent.width - 2 * win.grip; y: parent.height - 2 * win.grip; width: 2 * win.grip; height: 2 * win.grip }
}
