// SPDX-License-Identifier: GPL-3.0-or-later
pragma Singleton
import QtQuick

// Stands in for the Rust PcStats in QML tests: no readings yet.
QtObject {
    property int revision: 0
    property string snapshotJson: "{}"
    function refresh() {}
}
