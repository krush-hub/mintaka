// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtTest
import app.zorya

// The security camera live on this PC, in a window of its own: it takes
// the picture's shape, shows only the green/red dot over the video (no
// text), decodes only while it can show pictures, and comes back where
// it was.
Item {
    id: root
    width: 200
    height: 200

    Component {
        id: windowComponent
        SecurityCameraWindow {}
    }

    TestCase {
        name: "SecurityCameraWindow"
        when: windowShown

        property var win: null

        function find(item, pred) {
            if (!item)
                return null
            if (pred(item))
                return item
            const kids = item.children || []
            for (let i = 0; i < kids.length; ++i) {
                const found = find(kids[i], pred)
                if (found)
                    return found
            }
            return null
        }
        function findAll(item, pred, out) {
            if (!item)
                return out
            if (pred(item))
                out.push(item)
            const kids = item.children || []
            for (let i = 0; i < kids.length; ++i)
                findAll(kids[i], pred, out)
            return out
        }
        function button(w, label) {
            return find(w.contentItem, (i) => i.label === label && i.clicked !== undefined)
        }
        function video(w) {
            return find(w.contentItem, (i) => i.stream === "security-camera")
        }
        function dot(w) {
            return find(w.contentItem, (i) => i.Accessible && i.Accessible.name !== undefined
                                             && (i.Accessible.name === "Live"
                                                 || i.Accessible.name === "Not live"))
        }
        function shapeIs(w, shape) {
            return Math.abs(w.width / w.height / shape - 1) < 0.03
        }

        function init() {
            SecurityCamera.reset()
            win = createTemporaryObject(windowComponent, root)
            verify(win)
            video(win).frameSize = Qt.size(1920, 1080)
            tryVerify(() => win.placed)
            tryVerify(() => shapeIs(win, 16 / 9))
        }

        function test_takes_the_pictures_shape() {
            video(win).frameSize = Qt.size(1280, 720)
            tryVerify(() => shapeIs(win, 16 / 9))
            video(win).frameSize = Qt.size(640, 480)
            tryVerify(() => shapeIs(win, 4 / 3))
        }

        function test_only_the_dot_over_the_video() {
            // No visible text anywhere in the window: the dot says live
            // or not, the controls are icons. (An icon's glyph is a
            // private-use Text, Accessible.ignored — not words.)
            const texts = findAll(win.contentItem,
                                  (i) => i.text !== undefined && i.text.length > 0 && i.visible
                                         && !(i.Accessible && i.Accessible.ignored), [])
            compare(texts.length, 0)
            verify(dot(win))
            compare(dot(win).Accessible.name, "Live")
            SecurityCamera.live = false
            compare(dot(win).Accessible.name, "Not live")
        }

        function test_watches_only_while_shown() {
            tryVerify(() => SecurityCamera.watching)
            win.hide()
            tryVerify(() => !SecurityCamera.watching)
            win.show()
            tryVerify(() => SecurityCamera.watching)
        }

        function test_comes_back_where_it_was() {
            win.x += 40
            win.y += 30
            win.savePlace()
            verify(SecurityCamera.lastPlace)
            compare(SecurityCamera.lastPlace.width, win.width)
            compare(SecurityCamera.lastPlace.height, win.height)
            verify(SecurityCamera.lastPlace.onTop)
        }

        function test_zoom_pan_and_reset() {
            const content = find(win.contentItem, (i) => i.zoom !== undefined
                                                      && i.zoomAt !== undefined)
            verify(content)
            compare(content.zoom, 1)
            content.zoomAt(4, content.width / 2, content.height / 2)
            compare(content.zoom, 4)
            // Panning is clamped to the zoomed picture.
            content.panX = 100000
            content.clampPan()
            verify(content.panX <= content.width * 1.5 + 1)
            content.zoomAt(100, 0, 0)
            compare(content.zoom, 8)
            content.resetZoom()
            compare(content.zoom, 1)
            compare(content.panX, 0)
            compare(content.panY, 0)
        }

        function test_close_stops_the_camera() {
            const close = button(win, "Close and stop the camera")
            verify(close)
            close.clicked()
            compare(SecurityCamera.closeCalls, 1)
        }
    }
}
