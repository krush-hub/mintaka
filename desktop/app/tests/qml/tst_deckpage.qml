// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtTest
import app.zorya

// The Deck page builds whole with the stubs, camera section and every
// camera-function switch included. It shipped blank in 0.1.17 because
// hold-to-talk put onPressed/onReleased on a Button that declared
// neither signal, and no test ever built this page.
Item {
    id: root
    width: 1200
    height: 1000

    Component {
        id: pageComponent
        DeckPage {
            width: root.width
            height: root.height
            active: true
        }
    }

    Component {
        id: buttonComponent
        Button {
            text: "Hold"
            width: 160
            height: 40
        }
    }

    TestCase {
        name: "DeckPage"
        when: windowShown

        function init() {
            DeckController.talkCalls = []
            DeckController.featureCalls = []
        }

        function findByText(item, text) {
            if (!item)
                return null
            if (item.text === text)
                return item
            const kids = item.children || []
            for (let i = 0; i < kids.length; i++) {
                const found = findByText(kids[i], text)
                if (found)
                    return found
            }
            return null
        }

        function test_page_loads_with_camera_functions() {
            const page = createTemporaryObject(pageComponent, root)
            verify(page, "DeckPage loads with the stubs")
            verify(findByText(page, "Camera functions"),
                   "camera functions section is on the page")
            verify(findByText(page, "Motion detection alert"),
                   "motion switch is on the page")
            verify(findByText(page, "Hold to talk"),
                   "hold-to-talk button is on the page")
        }

        function test_hold_to_talk_press_and_release() {
            const page = createTemporaryObject(pageComponent, root)
            verify(page, "DeckPage loads with the stubs")
            const talk = findByText(page, "Hold to talk")
            verify(talk, "hold-to-talk button is on the page")
            // The button sits far down the page's scroll; emit the
            // signals the mouse would (the standalone Button test
            // below covers mouse -> signal).
            talk.pressed()
            compare(DeckController.talkCalls.length, 1)
            compare(DeckController.talkCalls[0], true)
            talk.released()
            compare(DeckController.talkCalls.length, 2)
            compare(DeckController.talkCalls[1], false)
        }

        function test_button_press_release_signals() {
            const button = createTemporaryObject(buttonComponent, root)
            verify(button, "Button loads")
            const pressed = createTemporaryObject(signalSpyComponent, root,
                                                  { target: button, signalName: "pressed" })
            const released = createTemporaryObject(signalSpyComponent, root,
                                                   { target: button, signalName: "released" })
            mousePress(button)
            compare(pressed.count, 1)
            compare(released.count, 0)
            mouseRelease(button)
            compare(released.count, 1)
        }
    }

    Component {
        id: signalSpyComponent
        SignalSpy {}
    }
}
