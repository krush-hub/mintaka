// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick.Dialogs
import QtQuick.Shapes
import app.nectarlink

// The installer's and the uninstaller's window (src/setup.rs). One window,
// three moments: welcome, working, done. Always in the Mintaka identity —
// deep navy with an indigo/violet touch and a teal glow, like the logo —
// whatever the system's light or dark mode.
NativeWindow {
    id: window
    // Right-to-left languages (Arabic) mirror the whole window.
    LayoutMirroring.enabled: Qt.application.layoutDirection === Qt.RightToLeft
    LayoutMirroring.childrenInherit: true

    readonly property bool dark: true
    readonly property bool removing: Setup.mode === "remove"
    readonly property bool windowShown: window.visible
        && window.visibility !== Window.Hidden
        && window.visibility !== Window.Minimized
    readonly property bool animate: !Setup.reduceMotion
    readonly property string phase: Setup.phase

    readonly property color bg: "#060B1E"
    readonly property color ink: "#F2F7FF"
    readonly property color muted: "#A9B8D8"
    // Never "on<Name>" for a color here (onAccent, onBrand): QML reads it
    // as the signal handler for the sibling property <Name>, and assigning
    // a color to it stops this window from loading at all.
    readonly property color brand: "#2FD8C8"
    readonly property color brandInk: "#04211D"
    readonly property color track: Qt.rgba(1, 1, 1, 0.10)
    readonly property color danger: "#F0A39C"
    readonly property color panel: "#0D1738"

    // Not Theme's: Theme reads the app's settings and data, which setup and
    // the uninstaller (which deletes them) must leave alone.
    readonly property string captionIconFont: Qt.fontFamilies().indexOf("Segoe Fluent Icons") >= 0
        ? "Segoe Fluent Icons" : "Segoe MDL2 Assets"

    readonly property string action: removing ? "remove"
        : Setup.kind === "update" ? "update"
        : Setup.kind === "reinstall" ? "reinstall"
        : "install"

    width: 600
    height: 480
    minimumWidth: width
    maximumWidth: width
    minimumHeight: height
    maximumHeight: height
    visible: true
    title: removing ? qsTr("Uninstall Mintaka") : qsTr("Mintaka Setup")
    color: bg
    backdrop: false
    darkFrame: dark
    captionHeight: 48

    // Closing is ignored while setup works; otherwise it ends the program.
    onCloseRequested: {
        if (window.phase === "working")
            return
        Setup.finish()
        Qt.quit()
    }

    FolderDialog {
        id: dirPicker
        title: qsTr("Install Mintaka in")
        onAccepted: Setup.chooseDir(selectedFolder.toString())
    }

    function primary() {
        if (window.phase === "welcome" || window.phase === "failed")
            Setup.start()
        else if (window.phase === "done") {
            if (!window.removing)
                Setup.openApp()
            window.close()
        }
    }

    Item {
        anchors.fill: parent
        focus: true
        Keys.onEscapePressed: {
            if (disclosure.open)
                disclosure.open = false
            else if (window.phase !== "working")
                window.close()
        }
        Keys.onReturnPressed: if (!disclosure.open && window.phase !== "working") window.primary()
        Keys.onEnterPressed: if (!disclosure.open && window.phase !== "working") window.primary()

        // The Mintaka backdrop: deep navy into indigo/violet, a teal glow
        // behind the emblem and a violet one in the far corner, a few
        // stars. Plain static gradients, painted once — no blur, no motion.
        Rectangle {
            anchors.fill: parent
            gradient: Gradient {
                GradientStop { position: 0.0; color: "#0D1738" }
                GradientStop { position: 0.55; color: "#060B1E" }
                GradientStop { position: 1.0; color: "#1D1145" }
            }
        }
        Shape {
            id: glow
            anchors.fill: parent
            opacity: window.removing ? 0.55 : 1
            ShapePath {
                strokeWidth: 0
                strokeColor: "transparent"
                fillGradient: RadialGradient {
                    centerX: glow.width / 2
                    centerY: 112
                    centerRadius: glow.width * 0.62
                    focalX: centerX
                    focalY: centerY
                    GradientStop { position: 0.0; color: Qt.rgba(0.18, 0.85, 0.78, 0.30) }
                    GradientStop { position: 0.45; color: Qt.rgba(0.05, 0.55, 0.70, 0.13) }
                    GradientStop { position: 1.0; color: "transparent" }
                }
                PathRectangle { x: 0; y: 0; width: glow.width; height: glow.height }
            }
            ShapePath {
                strokeWidth: 0
                strokeColor: "transparent"
                fillGradient: RadialGradient {
                    centerX: glow.width * 0.98
                    centerY: glow.height * 1.05
                    centerRadius: glow.width * 0.58
                    focalX: centerX
                    focalY: centerY
                    GradientStop { position: 0.0; color: Qt.rgba(0.30, 0.18, 0.85, 0.32) }
                    GradientStop { position: 0.55; color: Qt.rgba(0.16, 0.12, 0.55, 0.12) }
                    GradientStop { position: 1.0; color: "transparent" }
                }
                PathRectangle { x: 0; y: 0; width: glow.width; height: glow.height }
            }
        }
        // Companion stars, like the two beside the logo's star.
        Repeater {
            model: [
                { x: 0.14, y: 0.16, r: 2.2, o: 0.55 },
                { x: 0.84, y: 0.12, r: 1.6, o: 0.45 },
                { x: 0.90, y: 0.38, r: 2.0, o: 0.35 },
                { x: 0.08, y: 0.46, r: 1.5, o: 0.40 },
                { x: 0.20, y: 0.78, r: 1.8, o: 0.30 },
                { x: 0.78, y: 0.84, r: 1.5, o: 0.35 },
                { x: 0.64, y: 0.08, r: 1.3, o: 0.40 },
                { x: 0.34, y: 0.90, r: 1.4, o: 0.28 }
            ]
            Rectangle {
                required property var modelData
                x: parent.width * modelData.x
                y: parent.height * modelData.y
                width: modelData.r * 2
                height: width
                radius: width / 2
                color: "#BFF5EE"
                opacity: modelData.o * (window.removing ? 0.6 : 1)
            }
        }

        // There is no title bar, so the window moves from anywhere that
        // isn't a button or a link.
        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.LeftButton
            onPressed: window.startSystemMove()
        }

        // Close, in the corner.
        Item {
            id: closeButton
            anchors.top: parent.top
            anchors.right: parent.right
            width: 46
            height: 34
            visible: window.phase !== "working"
            Component.onCompleted: window.addCaptionHole(closeButton)
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Close")
            Rectangle {
                anchors.fill: parent
                color: "#C42B1C"
                opacity: closeArea.containsMouse ? 1 : 0
            }
            Text {
                anchors.centerIn: parent
                visible: Qt.platform.os === "windows"
                text: "\ue8bb"
                font.family: window.captionIconFont
                font.pixelSize: 10
                color: closeArea.containsMouse ? "#FFFFFF" : window.ink
            }
            Shape {
                anchors.centerIn: parent
                visible: Qt.platform.os !== "windows"
                width: 10
                height: 10
                preferredRendererType: Shape.CurveRenderer
                ShapePath {
                    strokeColor: closeArea.containsMouse ? "#FFFFFF" : window.ink
                    strokeWidth: 1.25
                    fillColor: "transparent"
                    capStyle: ShapePath.RoundCap
                    joinStyle: ShapePath.RoundJoin
                    PathSvg { path: "M 1 1 L 9 9 M 9 1 L 1 9" }
                }
            }
            MouseArea {
                id: closeArea
                anchors.fill: parent
                hoverEnabled: true
                onClicked: window.close()
            }
        }

        // The logo, breathing while busy; dimmed while removing.
        Item {
            id: emblem
            width: 104
            height: 104
            anchors.horizontalCenter: parent.horizontalCenter
            y: 60
            opacity: window.phase === "done" && !window.removing ? 0 : 1
            visible: opacity > 0
            Behavior on opacity { NumberAnimation { duration: 260 } }

            property real breath: 0
            SequentialAnimation on breath {
                running: window.animate && window.windowShown && emblem.visible
                    && window.phase === "working" && !window.removing
                loops: Animation.Infinite
                NumberAnimation { from: 0; to: 1; duration: 1500; easing.type: Easing.InOutSine }
                NumberAnimation { from: 1; to: 0; duration: 1500; easing.type: Easing.InOutSine }
            }

            Image {
                anchors.centerIn: parent
                width: 96
                height: 96
                opacity: window.removing ? 0.55 : 1
                source: Setup.iconUrl
                sourceSize: Qt.size(192, 192)
                smooth: true
                mipmap: true
                scale: 1 + emblem.breath * 0.04
                Accessible.role: Accessible.Graphic
                Accessible.name: qsTr("Mintaka")
            }
        }

        // ---- Welcome, working and failed ----
        Column {
            id: main
            anchors.horizontalCenter: parent.horizontalCenter
            y: 190
            width: 440
            spacing: 0
            visible: window.phase !== "done"

            Text {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                font.family: "Figtree"
                font.pixelSize: 28
                font.weight: Font.DemiBold
                color: window.ink
                text: window.phase === "failed"
                    ? (window.removing ? qsTr("Couldn't uninstall Mintaka") : qsTr("Setup couldn't finish"))
                    : window.phase === "working"
                    ? (window.action === "remove" ? qsTr("Uninstalling Mintaka")
                       : window.action === "update" ? qsTr("Updating Mintaka")
                       : qsTr("Installing Mintaka"))
                    : window.removing ? qsTr("Uninstall Mintaka?")
                    : "Mintaka"
            }
            Item { width: 1; height: 10 }
            Text {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
                lineHeight: 1.25
                font.family: "Figtree"
                font.pixelSize: 15
                color: window.phase === "failed" ? window.danger : window.muted
                text: window.phase === "failed" ? Setup.message
                    : window.phase === "working" ? Setup.step
                    : window.removing
                    ? qsTr("Sorry to see you go. This uninstalls Mintaka and deletes its settings and pairings on this PC. Files you received stay in %1.").arg(Setup.receivedFolder)
                    : Setup.kind === "update"
                    ? qsTr("Update from %1 to %2. Your settings and pairings stay as they are.").arg(Setup.installedVersion).arg(Setup.version)
                    : Setup.kind === "reinstall"
                    ? qsTr("Version %1 is already installed. Install it again to repair it.").arg(Setup.version)
                    : Setup.kind === "older"
                    ? qsTr("This PC has a newer version (%1). Installing %2 replaces it.").arg(Setup.installedVersion).arg(Setup.version)
                    : qsTr("Your Android phone and your PC, working as one.")
            }

            // Progress.
            Item { width: 1; height: window.phase === "working" ? 26 : 0 }
            Rectangle {
                visible: window.phase === "working"
                anchors.horizontalCenter: parent.horizontalCenter
                width: 300
                height: 6
                radius: 3
                color: window.track
                Rectangle {
                    width: parent.width * Setup.progress
                    height: parent.height
                    radius: parent.radius
                    color: window.removing ? window.muted : window.brand
                    Behavior on width { NumberAnimation { duration: 700; easing.type: Easing.OutCubic } }
                }
                Accessible.role: Accessible.ProgressBar
                Accessible.name: Setup.step
            }

            // Why it went back to the start (permission declined).
            Item { width: 1; height: window.phase === "welcome" && Setup.message.length > 0 ? 14 : 0 }
            Text {
                visible: window.phase === "welcome" && Setup.message.length > 0
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
                font.family: "Figtree"
                font.pixelSize: 13
                color: window.danger
                text: Setup.message
            }

            Item { width: 1; height: window.phase === "working" ? 0 : 30 }
            Row {
                visible: window.phase !== "working"
                anchors.horizontalCenter: parent.horizontalCenter
                spacing: 12
                SetupButton {
                    text: window.phase === "failed" ? qsTr("Try again")
                        : window.action === "remove" ? qsTr("Uninstall")
                        : window.action === "update" ? qsTr("Update")
                        : window.action === "reinstall" ? qsTr("Reinstall")
                        : qsTr("Install")
                    fill: window.removing ? window.ink : window.brand
                    ink: window.removing ? window.bg : window.brandInk
                    focusColor: window.brand
                    onClicked: window.primary()
                }
                SetupButton {
                    visible: window.removing || window.phase === "failed"
                    filled: false
                    text: window.removing && window.phase !== "failed" ? qsTr("Keep Mintaka") : qsTr("Close")
                    ink: window.ink
                    focusColor: window.brand
                    onClicked: window.close()
                }
            }

            // Whether setup adds a desktop shortcut (Windows; #102).
            Item { width: 1; height: shortcutChoice.visible ? 18 : 0 }
            Item {
                id: shortcutChoice
                visible: !window.removing && window.phase !== "working" && Qt.platform.os === "windows"
                anchors.horizontalCenter: parent.horizontalCenter
                width: shortcutRow.implicitWidth
                height: visible ? 24 : 0
                activeFocusOnTab: visible
                Accessible.role: Accessible.CheckBox
                Accessible.name: shortcutLabel.text
                Accessible.checkable: true
                Accessible.checked: Setup.desktopShortcut
                Accessible.onToggleAction: Setup.desktopShortcut = !Setup.desktopShortcut
                Accessible.onPressAction: Setup.desktopShortcut = !Setup.desktopShortcut
                Keys.onSpacePressed: Setup.desktopShortcut = !Setup.desktopShortcut

                Row {
                    id: shortcutRow
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 10
                    Rectangle {
                        width: 18
                        height: 18
                        radius: 5
                        anchors.verticalCenter: parent.verticalCenter
                        color: Setup.desktopShortcut ? window.brand : "transparent"
                        border.width: Setup.desktopShortcut ? 0 : 1.5
                        border.color: window.muted
                        Shape {
                            anchors.centerIn: parent
                            width: 10
                            height: 8
                            visible: Setup.desktopShortcut
                            preferredRendererType: Shape.CurveRenderer
                            ShapePath {
                                strokeColor: window.brandInk
                                strokeWidth: 2
                                fillColor: "transparent"
                                capStyle: ShapePath.RoundCap
                                joinStyle: ShapePath.RoundJoin
                                PathSvg { path: "M 1 4 L 4 7 L 9 1" }
                            }
                        }
                    }
                    Text {
                        id: shortcutLabel
                        anchors.verticalCenter: parent.verticalCenter
                        font.family: "Figtree"
                        font.pixelSize: 13
                        color: window.ink
                        text: qsTr("Add a desktop shortcut")
                    }
                }
                Rectangle {
                    anchors.fill: parent
                    anchors.margins: -5
                    radius: 8
                    color: "transparent"
                    border.width: 2
                    border.color: window.brand
                    visible: shortcutChoice.activeFocus
                }
                MouseArea {
                    anchors.fill: parent
                    anchors.margins: -6
                    cursorShape: Qt.PointingHandCursor
                    onClicked: Setup.desktopShortcut = !Setup.desktopShortcut
                }
            }

            // Where it goes (Windows; #102). A first install can pick another folder.
            Item { width: 1; height: placeRow.visible ? 12 : 0 }
            Row {
                id: placeRow
                visible: window.phase === "welcome" && !window.removing && Setup.installDir.length > 0
                anchors.horizontalCenter: parent.horizontalCenter
                spacing: 8
                Text {
                    width: Math.min(implicitWidth, main.width - (changeDir.visible ? changeDir.implicitWidth + 8 : 0))
                    elide: Text.ElideMiddle
                    font.family: "Figtree"
                    font.pixelSize: 13
                    color: window.muted
                    text: qsTr("Installs in %1").arg(Setup.installDir)
                }
                Text {
                    id: changeDir
                    visible: Setup.canChooseDir
                    font.family: "Figtree"
                    font.pixelSize: 13
                    font.underline: changeArea.containsMouse || activeFocus
                    color: window.brand
                    text: qsTr("Change")
                    activeFocusOnTab: visible
                    Accessible.role: Accessible.Link
                    Accessible.name: qsTr("Change the install folder")
                    Accessible.onPressAction: dirPicker.open()
                    Keys.onSpacePressed: dirPicker.open()
                    Keys.onReturnPressed: dirPicker.open()
                    MouseArea {
                        id: changeArea
                        anchors.fill: parent
                        anchors.margins: -6
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: dirPicker.open()
                    }
                }
            }
            Text {
                visible: placeRow.visible && Setup.dirNote.length > 0
                width: parent.width
                topPadding: 4
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
                font.family: "Figtree"
                font.pixelSize: 12
                color: Setup.dirRefused ? window.danger : window.muted
                text: Setup.dirNote
            }

            Item { width: 1; height: shortcutChoice.visible ? 14 : 18 }
            Text {
                id: details
                visible: window.phase === "welcome" && !window.removing
                anchors.horizontalCenter: parent.horizontalCenter
                font.family: "Figtree"
                font.pixelSize: 13
                font.underline: detailsArea.containsMouse
                color: window.muted
                text: qsTr("What this installs")
                Accessible.role: Accessible.Link
                Accessible.name: text
                Accessible.onPressAction: disclosure.open = true
                MouseArea {
                    id: detailsArea
                    anchors.fill: parent
                    anchors.margins: -6
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: disclosure.open = true
                }
            }
        }

        // ---- Done ----
        Column {
            id: done
            anchors.horizontalCenter: parent.horizontalCenter
            y: window.removing ? 190 : 56
            width: 440
            spacing: 0
            visible: window.phase === "done"
            opacity: visible ? 1 : 0
            Behavior on opacity { NumberAnimation { duration: 320 } }

            Text {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                font.family: "Figtree"
                font.pixelSize: 28
                font.weight: Font.DemiBold
                color: window.ink
                text: window.removing ? qsTr("Mintaka is uninstalled") : qsTr("Mintaka is ready")
            }
            Item { width: 1; height: 8 }
            Text {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
                lineHeight: 1.25
                font.family: "Figtree"
                font.pixelSize: 15
                color: window.muted
                text: window.removing
                    ? qsTr("Your received files are still in %1. Thanks for giving it a try.").arg(Setup.receivedFolder)
                    : qsTr("Next, get the Android app. Scan this code with your phone's camera to open its download page.")
            }

            Item { width: 1; height: window.removing ? 0 : 20 }
            Rectangle {
                visible: !window.removing
                anchors.horizontalCenter: parent.horizontalCenter
                width: 148
                height: 148
                radius: 18
                color: "#FFFFFF"
                border.width: 0
                Image {
                    anchors.centerIn: parent
                    width: 124
                    height: 124
                    source: Setup.qrUrl
                    sourceSize: Qt.size(248, 248)
                    smooth: false
                    Accessible.role: Accessible.Graphic
                    Accessible.name: qsTr("QR code for the Android app download page")
                }
            }
            Item { width: 1; height: window.removing ? 0 : 12 }
            Text {
                visible: !window.removing
                anchors.horizontalCenter: parent.horizontalCenter
                font.family: "Figtree"
                font.pixelSize: 13
                font.underline: true
                color: window.brand
                text: "github.com/krush-hub/mintaka/releases/latest"
                Accessible.role: Accessible.Link
                Accessible.name: qsTr("Open the Android app download page")
                Accessible.onPressAction: Setup.openAndroidPage()
                MouseArea {
                    anchors.fill: parent
                    anchors.margins: -6
                    cursorShape: Qt.PointingHandCursor
                    onClicked: Setup.openAndroidPage()
                }
            }

            Item { width: 1; height: 26 }
            Row {
                anchors.horizontalCenter: parent.horizontalCenter
                spacing: 12
                SetupButton {
                    text: window.removing ? qsTr("Close") : qsTr("Open Mintaka")
                    fill: window.removing ? window.ink : window.brand
                    ink: window.removing ? window.bg : window.brandInk
                    focusColor: window.brand
                    onClicked: window.primary()
                }
                SetupButton {
                    visible: !window.removing
                    filled: false
                    text: qsTr("Close")
                    ink: window.ink
                    focusColor: window.brand
                    onClicked: window.close()
                }
            }
        }

        // ---- What this installs ----
        Rectangle {
            id: disclosure
            property bool open: false
            anchors.fill: parent
            color: Qt.rgba(window.bg.r, window.bg.g, window.bg.b, 0.72)
            opacity: open ? 1 : 0
            visible: opacity > 0
            Behavior on opacity { NumberAnimation { duration: 200 } }
            MouseArea { anchors.fill: parent; onClicked: disclosure.open = false }

            Rectangle {
                anchors.centerIn: parent
                width: 500
                height: notes.implicitHeight + 64
                radius: 20
                color: window.panel
                border.width: 1
                border.color: Qt.rgba(window.ink.r, window.ink.g, window.ink.b, 0.10)
                MouseArea { anchors.fill: parent }

                Column {
                    id: notes
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.margins: 32
                    spacing: 12
                    Text {
                        font.family: "Figtree"
                        font.pixelSize: 18
                        font.weight: Font.DemiBold
                        color: window.ink
                        text: qsTr("What this installs")
                    }
                    Text {
                        width: parent.width
                        wrapMode: Text.WordWrap
                        lineHeight: 1.3
                        font.family: "Figtree"
                        font.pixelSize: 14
                        color: window.muted
                        textFormat: Text.StyledText
                        text: qsTr("Mintaka goes into Program Files, or the folder you choose, for everyone on this PC. Setup also:")
                            + "<br>&#8226; " + qsTr("allows it through Windows Firewall on private networks, so your phone can connect")
                            + "<br>&#8226; " + qsTr("adds a task that installs updates without an administrator prompt, where only administrators can change the folder")
                            + "<br>&#8226; " + qsTr("adds a Start menu shortcut, and a desktop one if you leave that ticked, and starts it with Windows (turn this off in Settings)")
                            + "<br>&#8226; " + qsTr("adds it to the Windows Share sheet")
                            + "<br><br>" + qsTr("It checks GitHub for updates once a day, which you can turn off in Settings. Otherwise your phone and PC only talk to each other.")
                    }
                    Text {
                        font.family: "Figtree"
                        font.pixelSize: 14
                        font.underline: true
                        color: window.brand
                        text: qsTr("Privacy details")
                        Accessible.role: Accessible.Link
                        Accessible.name: text
                        MouseArea {
                            anchors.fill: parent
                            anchors.margins: -6
                            cursorShape: Qt.PointingHandCursor
                            onClicked: Links.open("privacy")
                        }
                    }
                }
            }
        }
    }
}
