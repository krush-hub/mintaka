// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import app.nectarlink

// Now playing on Home: the player `media` picks, with its controls, or a calm
// "Nothing playing" while nothing plays. It sits inside the phone card, or is
// a card of its own while the phone card is Small (#476). Both places share
// one NowPlayingSelection, so they and the tray flyout show the same player.
// In both places it paints no surface of its own, so it blends straight into
// the card it sits on (#1172).
Column {
    id: panel
    required property NowPlayingSelection media
    property int phoneVolume: 65
    property bool expanded: Preferences.mediaLayout === "full"
    property int listMaxRows: 4
    // Off where it doesn't show, so only one place makes the players.
    property bool active: true
    // The Now playing card of its own, not a panel inside the phone card.
    property bool ownCard: false
    readonly property bool nothingPlays: media.activeMediaRow < 0
    spacing: 8

    // Only the active source's player is built; the other rows are just
    // this Loader, so a second player (phone and PC, or several on the PC)
    // doesn't sit in memory hidden. Switching source rebuilds it.
    Repeater {
        model: panel.active ? MediaList : 0
        delegate: Loader {
            id: playerSlot
            required property int index
            required property string deviceId
            required property string playerId
            required property string app
            required property string title
            required property string artist
            required property bool playing
            required property real duration
            required property real position
            required property real positionAt
            required property string art
            required property bool canPlay
            required property bool canPause
            required property bool canNext
            required property bool canPrevious
            required property bool canSeek
            readonly property bool isActiveRow: MediaList.revision >= 0
                                               && index === panel.media.activeMediaRow
            active: isActiveRow
            visible: isActiveRow
            width: isActiveRow ? panel.width : 0
            sourceComponent: playerComponent
            Component {
                id: playerComponent
                NowPlaying {
                    width: playerSlot.width
                    deviceId: playerSlot.deviceId
                    playerId: playerSlot.playerId
                    app: playerSlot.app
                    title: playerSlot.title
                    artist: playerSlot.artist
                    playing: playerSlot.playing
                    duration: playerSlot.duration
                    position: playerSlot.position
                    positionAt: playerSlot.positionAt
                    art: playerSlot.art
                    canPlay: playerSlot.canPlay
                    canPause: playerSlot.canPause
                    canNext: playerSlot.canNext
                    canPrevious: playerSlot.canPrevious
                    canSeek: playerSlot.canSeek
                    embeddedInHero: false
                    bare: true
                    expanded: panel.expanded
                    listMaxRows: panel.listMaxRows
                    hasMultipleSources: panel.media.hasBothMedia
                    phoneVolume: panel.phoneVolume
                    onSourceSelected: (src) => panel.media.preferredMediaSource = src
                    pcPlayers: panel.media.pcPlayers
                    onPlayerSelected: (id) => panel.media.pickedLocalPlayer = id
                    allPlayers: panel.media.allPlayers
                    onListPlayerPicked: (device, id) => panel.media.pick(device, id)
                    onPlayerMoved: (id, to) => panel.media.moveLocalPlayer(id, to)
                }
            }
        }
    }

    // Standby when neither the phone nor this PC plays anything, matching the
    // card it sits on (#1172).
    Rectangle {
        objectName: "playerIdle"
        width: parent.width
        height: Theme.mintaka ? idleMintakaCol.implicitHeight : idleMediaCol.implicitHeight
        visible: panel.nothingPlays
        radius: Theme.radiusLg
        color: "transparent"
        border.width: 0

        Column {
            id: idleMediaCol
            x: 0
            y: 0
            width: parent.width
            spacing: 8
            visible: !Theme.mintaka

            Row {
                width: parent.width
                spacing: 10
                Rectangle {
                    width: 40; height: 40
                    radius: Theme.radiusMd
                    color: Theme.secondaryContainer
                    anchors.verticalCenter: parent.verticalCenter
                    Icon {
                        anchors.centerIn: parent
                        size: 20
                        name: Icons.music
                        color: Theme.secondaryContainerContent
                    }
                }
                Column {
                    width: parent.width - 50
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 1
                    // Home's words, so the translations it has carry over.
                    Txt {
                        width: parent.width
                        role: "title"
                        size: 13
                        text: qsTranslate("HomePage", "Media player")
                        elide: Text.ElideRight
                    }
                    Txt {
                        width: parent.width
                        role: "caption"
                        muted: true
                        text: qsTranslate("HomePage", "Nothing playing")
                        elide: Text.ElideRight
                    }
                }
            }
        }

        // Mintaka: even idle, the player holds its place in the top row
        // like the reference — source line, artwork placeholder, title,
        // transport and progress, all honestly at rest (nothing invented:
        // no track, no times, controls disabled).
        Column {
            id: idleMintakaCol
            x: 0
            y: 0
            width: parent.width
            spacing: 14
            visible: Theme.mintaka

            Row {
                width: parent.width
                spacing: 8
                Rectangle {
                    width: 22; height: 22
                    radius: 11
                    color: Qt.rgba(Theme.primary.r, Theme.primary.g, Theme.primary.b, 0.16)
                    anchors.verticalCenter: parent.verticalCenter
                    Icon {
                        anchors.centerIn: parent
                        size: 13
                        name: Icons.music
                        color: Theme.primary
                    }
                }
                Txt {
                    anchors.verticalCenter: parent.verticalCenter
                    role: "title"
                    size: 14
                    text: qsTranslate("HomePage", "Media player")
                    elide: Text.ElideRight
                }
            }

            Row {
                width: parent.width
                spacing: 16
                Rectangle {
                    width: 72; height: 72
                    radius: Theme.radiusMd
                    color: Qt.rgba(1, 1, 1, 0.045)
                    border.width: 1
                    border.color: Qt.rgba(1, 1, 1, 0.08)
                    anchors.verticalCenter: parent.verticalCenter
                    Icon {
                        anchors.centerIn: parent
                        size: 30
                        name: Icons.music
                        color: Theme.surfaceContentVariant
                        opacity: 0.65
                    }
                }
                Column {
                    width: parent.width - 88 - idleTransport.width
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 3
                    Txt {
                        width: parent.width
                        role: "title"
                        size: 16
                        text: qsTranslate("HomePage", "Nothing playing")
                        elide: Text.ElideRight
                    }
                }
                Row {
                    id: idleTransport
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 14
                    opacity: 0.38
                    Icon {
                        anchors.verticalCenter: parent.verticalCenter
                        size: 22
                        name: Icons.skipPrevious
                        color: Theme.surfaceContent
                    }
                    Rectangle {
                        width: 46; height: 46
                        radius: 23
                        color: Qt.rgba(1, 1, 1, 0.10)
                        anchors.verticalCenter: parent.verticalCenter
                        Icon {
                            anchors.centerIn: parent
                            size: 20
                            name: Icons.play
                            color: Theme.surfaceContent
                        }
                    }
                    Icon {
                        anchors.verticalCenter: parent.verticalCenter
                        size: 22
                        name: Icons.skipNext
                        color: Theme.surfaceContent
                    }
                }
            }

            Rectangle {
                width: parent.width
                height: 4
                radius: 2
                color: Qt.rgba(1, 1, 1, 0.10)
            }
        }
    }
}
