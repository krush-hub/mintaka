// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import app.nectarlink

// A content surface: filled in Bloom, honey-edged in Hive, frosted optical glass in Glass,
// hairline-bordered in Graphite.
Rectangle {
    id: cardRoot
    property int padding: 16
    // Sits straight on another card: no fill, border or glass rim of its own,
    // so it takes that card's surface in every theme (#1172).
    property bool bare: false
    default property alias content: inner.data

    radius: Theme.radiusLg
    color: bare ? "transparent" : Theme.cardColor
    // Glass draws its own lit rim (GlassRim) instead of a flat hairline.
    border.width: !bare && (Theme.mintaka || Theme.graphite || Theme.hive || Theme.fluent || Theme.ambientBlurActive || Theme.amoled) && !Theme.glass ? 1 : 0
    border.color: Theme.cardBorder
    implicitHeight: inner.childrenRect.height + padding * 2
    Behavior on color { ColorAnimation { duration: Theme.fadeNormal } }

    // Mintaka: dark glass sheen, as on the Home cards.
    Rectangle {
        anchors.fill: parent
        radius: cardRoot.radius
        visible: Theme.mintaka && !cardRoot.bare
        gradient: Gradient {
            GradientStop { position: 0.0; color: Qt.rgba(1, 1, 1, 0.055) }
            GradientStop { position: 0.35; color: Qt.rgba(1, 1, 1, 0.012) }
            GradientStop { position: 1.0; color: Qt.rgba(0, 0, 0, 0.10) }
        }
    }

    GlassRim {
        objectName: "cardGlassRim"
        radius: cardRoot.radius
        visible: !cardRoot.bare && Theme.glass && width > 0 && height > 0
    }

    Item {
        id: inner
        z: 1
        anchors.fill: parent
        anchors.margins: parent.padding
    }
}
