// SPDX-License-Identifier: GPL-3.0-or-later
pragma Singleton
import QtQuick

// Stands in for the Rust DeckController in QML tests: this PC's volume,
// the Deck pages/panel choices, and a configured security camera with
// its feature switches, so the Deck page builds whole in tests.
QtObject {
    property int volume: 50
    property bool muted: false
    property int micState: 0
    property bool playing: false
    property string pagesJson: JSON.stringify([
        { id: "main", name: "Main", tiles: [] }
    ])
    property string panelJson: "{}"
    property string cameraJson: JSON.stringify({
        configured: true, host: "192.0.2.1"
    })
    property string cameraFeaturesJson: JSON.stringify({
        features: { talkAudio: true, quickSnapshot: true },
        status: {},
        events: [],
        recordings: [],
        second: {}
    })

    // What the page asked for, for tests to read back.
    property var talkCalls: []
    property var featureCalls: []

    signal cameraTested(bool ok, string message, string picture)
    signal cameraSnapshotDone(bool ok, string url, string error)
    signal imageChosen(string id, string url, string error)

    function setPageActive(active) {}
    function addPage(name) {}
    function removePage(id) {}
    function renamePage(id, name) {}
    function moveTile(pageId, from, to) {}
    function removeTile(pageId, tileId) {}
    function saveTile(pageId, tileId, label, icon, color, kind, param,
                      ctrl, alt, shift, win, image) { return "" }
    function resetDefault(pageId) {}
    function testTile(tileId) {}
    function defaultLabelFor(kind) { return "Tile" }
    function defaultIconFor(kind) { return "bolt" }
    function defaultColorFor(kind) { return "#2fd8c8" }
    function urlToLocalPath(url) { return "" }
    function chooseImage(url) {}
    function setPanelOption(key, on) {}
    function setPanelTheme(theme) {}
    function setPanelWidgets(json) {}
    function saveCamera(host, key) { return "" }
    function clearCamera() {}
    function testCamera() {}
    function setCameraFeature(key, on) {
        featureCalls.push(key + ":" + on)
        // Like the real bridge: the saved choice comes back in
        // cameraFeaturesJson, confirming the switch.
        const data = JSON.parse(cameraFeaturesJson)
        data.features[key] = on
        cameraFeaturesJson = JSON.stringify(data)
    }
    function setCameraRetentionDays(days) {}
    function setCameraZone(x, y, width, height) {}
    function setCameraNightMode(mode) {}
    function setCameraPrivacyHours(start, end) {}
    function saveSecondCamera(host, key) { return "" }
    function clearSecondCamera() {}
    function setActiveCamera(which) {}
    function cameraSnapshot() {}
    function setCameraTalk(on) { talkCalls.push(on) }
    function setCameraListen(on) {}
    function openCameraFile(url) {}
}
