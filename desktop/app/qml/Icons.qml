// SPDX-License-Identifier: GPL-3.0-or-later
// Generated from docs/design/icons.json by `cargo xtask icons`. Do not edit.
pragma Singleton
import QtQuick

// The app's icons. Glyphs are Material Symbols Rounded code points, each a
// one-character string, for Icon's `name`; the marks are filled outlines on
// a 24×24 grid for PathIcon.
QtObject {
    // The bundled icon font (assets/icons), renamed so an installed copy of
    // Material Symbols can't stand in for it.
    readonly property string fontFamily: "Material Symbols Rounded NL"
    // Glyphs that point one way: Icon flips them in right-to-left layouts.
    readonly property var mirrored: ({ "\ue0b2": true, "\ue0b4": true, "\ue0b5": true, "\ue14a": true, "\ue15a": true, "\ue163": true, "\ue166": true, "\ue241": true, "\ue5cb": true, "\ue5cc": true, "\ue89e": true })
    // The stroke drawings the glyphs had before Material Symbols, SVG paths on
    // a 24×24 grid (round caps and joins), by glyph: Icon draws these instead.
    // Glyphs added since have none and are drawn as glyphs.
    readonly property var strokes: ({
        "\ue02b": "M12 19v3M15 9.34V5a3 3 0 0 0-5.68-1.33M16.95 16.95A7 7 0 0 1 5 12v-2M18.89 13.23A7 7 0 0 0 19 12v-2M2 2l20 20M9 9v3a3 3 0 0 0 5.12 2.12", // micOff
        "\ue034": "M6 4h3a1 1 0 0 1 1 1v14a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1zM15 4h3a1 1 0 0 1 1 1v14a1 1 0 0 1-1 1h-3a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1z", // pause
        "\ue037": "M6 5a2 2 0 0 1 3.01-1.73l11 6.99a2 2 0 0 1 0 3.48l-11 7A2 2 0 0 1 6 19z", // play
        "\ue044": "M6.03 4.29A2 2 0 0 0 3 6v12a2 2 0 0 0 3.03 1.72l10-6a2 2 0 0 0 0-3.44zM20 5v14", // skipNext
        "\ue045": "M17.97 4.29A2 2 0 0 1 21 6v12a2 2 0 0 1-3.03 1.72l-10-6a2 2 0 0 1 0-3.44zM4 5v14", // skipPrevious
        "\ue047": "M7.5 6h9A1.5 1.5 0 0 1 18 7.5v9a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 6 16.5v-9A1.5 1.5 0 0 1 7.5 6z", // stopSquare
        "\ue04b": "M4 6h10a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2zM16 10.5l5.25-3.06a.5.5 0 0 1 .75.43v8.26a.5.5 0 0 1-.75.43L16 13.5", // video
        "\ue04d": "M11 4.7a.7.7 0 0 0-1.2-.5L6.4 7.6A1.4 1.4 0 0 1 5.4 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.4a1.4 1.4 0 0 1 1 .4l3.4 3.4a.7.7 0 0 0 1.2-.5zM16 9a5 5 0 0 1 0 6", // volumeDown
        "\ue04f": "M11 4.7a.7.7 0 0 0-1.2-.5L6.4 7.6A1.4 1.4 0 0 1 5.4 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.4a1.4 1.4 0 0 1 1 .4l3.4 3.4a.7.7 0 0 0 1.2-.5zM16.5 9.5l5 5M21.5 9.5l-5 5", // soundOff
        "\ue050": "M11 4.7a.7.7 0 0 0-1.2-.5L6.4 7.6A1.4 1.4 0 0 1 5.4 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.4a1.4 1.4 0 0 1 1 .4l3.4 3.4a.7.7 0 0 0 1.2-.5zM16 9a5 5 0 0 1 0 6M19.36 18.36a9 9 0 0 0 0-12.72", // speaker, volumeUp
        "\ue056": "M21 12a9 9 0 1 1-9-9 9.75 9.75 0 0 1 6.74 2.74L21 8M21 3v5h-5", // forward10
        "\ue059": "M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8M3 3v5h5", // rewind10
        "\ue061": "M12 6a6 6 0 1 0 0 12 6 6 0 0 0 0-12z", // record
        "\ue069": "M4 4h16a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM2 8h20M6 4v4M10 4v4", // window
        "\ue0b2": "M7 17L17 7M9 7h8v8", // callOutgoing
        "\ue0b4": "M3 8l6 6 5-5 7 7M3 14V8h6", // callMissed
        "\ue0b5": "M17 7L7 17M7 9v8h8", // callIncoming
        "\ue0bc": "M5.2 4.5a.8.8 0 1 0 1.6 0 .8.8 0 1 0-1.6 0M11.2 4.5a.8.8 0 1 0 1.6 0 .8.8 0 1 0-1.6 0M17.2 4.5a.8.8 0 1 0 1.6 0 .8.8 0 1 0-1.6 0M5.2 10a.8.8 0 1 0 1.6 0 .8.8 0 1 0-1.6 0M11.2 10a.8.8 0 1 0 1.6 0 .8.8 0 1 0-1.6 0M17.2 10a.8.8 0 1 0 1.6 0 .8.8 0 1 0-1.6 0M5.2 15.5a.8.8 0 1 0 1.6 0 .8.8 0 1 0-1.6 0M11.2 15.5a.8.8 0 1 0 1.6 0 .8.8 0 1 0-1.6 0M17.2 15.5a.8.8 0 1 0 1.6 0 .8.8 0 1 0-1.6 0M11.2 20.5a.8.8 0 1 0 1.6 0 .8.8 0 1 0-1.6 0", // dialpad
        "\ue0c9": "M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2zM8 8.5h8M8 12.5h5", // messages
        "\ue145": "M12 5v14M5 12h14", // plus
        "\ue14a": "M10 5a2 2 0 0 0-1.34.52l-6.33 5.74a1 1 0 0 0 0 1.48l6.33 5.74A2 2 0 0 0 10 19h10a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2zM12 9l6 6M18 9l-6 6", // backspace
        "\ue14d": "M10 8h10a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H10a2 2 0 0 1-2-2V10a2 2 0 0 1 2-2zM4 16a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2", // copy
        "\ue14f": "M9 2h6a1 1 0 0 1 1 1v2a1 1 0 0 1-1 1H9a1 1 0 0 1-1-1V3a1 1 0 0 1 1-1zM16 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2", // clipboard
        "\ue159": "M4 4h16a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM22 6l-10 7L2 6", // mail
        "\ue163": "M14.54 21.69a.5.5 0 0 0 .94-.02l6.5-19a.5.5 0 0 0-.64-.64l-19 6.5a.5.5 0 0 0-.02.94l7.93 3.18a2 2 0 0 1 1.11 1.11zM21.85 2.15L10.91 13.09", // send
        "\ue16f": "M18.84 12.25l1.72-1.71a5 5 0 0 0-7.07-7.07l-1.72 1.71M5.17 11.75l-1.71 1.71a5 5 0 0 0 7.07 7.07l1.71-1.71M8 2v3M2 8h3M16 19v3M19 16h3", // unlink
        "\ue1a5": "M4 6h12a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2zM21.5 10v4", // battery
        "\ue1a7": "M7 7l10 10-5 5V2l5 5L7 17", // bluetooth
        "\ue1e0": "M10 3v4M14 3v4M7 7h10v5a2 2 0 0 1-2 2H9a2 2 0 0 1-2-2zM12 14v7", // usb
        "\ue201": "M7.5 2h9A2.5 2.5 0 0 1 19 4.5V13M19 17v2.5a2.5 2.5 0 0 1-2.5 2.5h-9A2.5 2.5 0 0 1 5 19.5V5M10 18.5h4M2 2l20 20", // screenOff
        "\ue202": "M4.5 19v-2M9.5 19v-6M14.5 19v-10M19.5 19V5", // signal
        "\ue226": "M16 6l-8.41 8.59a2 2 0 0 0 2.83 2.83l8.41-8.59a4 4 0 1 0-5.66-5.66l-8.38 8.55a6 6 0 1 0 8.49 8.49l8.38-8.55", // attach
        "\ue241": "M9 6h11M9 12h11M9 18h11M4.5 6h.01M4.5 12h.01M4.5 18h.01", // listBullets
        "\ue262": "M4 7V4h16v3M12 4v16M9 20h6", // text
        "\ue2c7": "M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2z", // folder
        "\ue30c": "M4 3h16a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2zM8 21h8M12 17v4", // desktop
        "\ue312": "M4 5h16a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2zM6 9.5h1.5M10 9.5h1.5M14 9.5h1.5M17.5 9.5H19M7 14h10", // keyboard
        "\ue31d": "M12 2a3 3 0 0 1 3 3v7a3 3 0 0 1-6 0V5a3 3 0 0 1 3-3zM19 10v2a7 7 0 0 1-14 0v-2M12 19v3", // mic
        "\ue321": "M6 5h12a2 2 0 0 1 2 2v8.5a2 2 0 0 0 .21.9l1.07 2.15a1 1 0 0 1-.9 1.45H3.62a1 1 0 0 1-.9-1.45L3.79 16.4A2 2 0 0 0 4 15.5V7a2 2 0 0 1 2-2zM3.95 16h16.1", // laptop
        "\ue3a5": "M8 3h11a2 2 0 0 1 2 2v11a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2zM4 7v11a3 3 0 0 0 3 3h11", // glass
        "\ue3ab": "M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41", // brightness
        "\ue3f4": "M4 5a2 2 0 0 1 2-2h12a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2zM8.5 10a1.5 1.5 0 1 0 0-3 1.5 1.5 0 0 0 0 3zM4 17l4.5-4.5a1.5 1.5 0 0 1 2.12 0L14 16l2.5-2.5a1.5 1.5 0 0 1 2.12 0L20 15", // photo
        "\ue405": "M9 18V5l12-2v13M9 18a3 3 0 1 1-6 0 3 3 0 0 1 6 0zM21 16a3 3 0 1 1-6 0 3 3 0 0 1 6 0z", // music
        "\ue40a": "M12 22a1 1 0 0 1 0-20 10 9 0 0 1 10 9 5 5 0 0 1-5 5h-2.25a1.75 1.75 0 0 0-1.4 2.8l.3.4a1.75 1.75 0 0 1-1.4 2.8zM13 6.5a.6.6 0 1 0 1.2 0 .6.6 0 1 0-1.2 0M17 10.5a.6.6 0 1 0 1.2 0 .6.6 0 1 0-1.2 0M6 12.5a.6.6 0 1 0 1.2 0 .6.6 0 1 0-1.2 0M8 7.5a.6.6 0 1 0 1.2 0 .6.6 0 1 0-1.2 0", // palette
        "\ue412": "M14 4a2 2 0 0 1 1.76 1.05l.49.9A2 2 0 0 0 18 7h2a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V9a2 2 0 0 1 2-2h2a2 2 0 0 0 1.76-1.05l.49-.9A2 2 0 0 1 10 4zM12 10a3 3 0 1 0 0 6 3 3 0 0 0 0-6z", // camera
        "\ue51c": "M20.99 12.49a9 9 0 1 1-9.47-9.47c.4-.02.62.46.4.8a6 6 0 0 0 8.27 8.27c.34-.22.82 0 .8.4z", // moon
        "\ue5c3": "M4.5 3h4A1.5 1.5 0 0 1 10 4.5v4A1.5 1.5 0 0 1 8.5 10h-4A1.5 1.5 0 0 1 3 8.5v-4A1.5 1.5 0 0 1 4.5 3zM15.5 3h4A1.5 1.5 0 0 1 21 4.5v4a1.5 1.5 0 0 1-1.5 1.5h-4A1.5 1.5 0 0 1 14 8.5v-4A1.5 1.5 0 0 1 15.5 3zM4.5 14h4a1.5 1.5 0 0 1 1.5 1.5v4A1.5 1.5 0 0 1 8.5 21h-4A1.5 1.5 0 0 1 3 19.5v-4A1.5 1.5 0 0 1 4.5 14zM15.5 14h4a1.5 1.5 0 0 1 1.5 1.5v4a1.5 1.5 0 0 1-1.5 1.5h-4a1.5 1.5 0 0 1-1.5-1.5v-4a1.5 1.5 0 0 1 1.5-1.5z", // apps
        "\ue5cb": "M15 18l-6-6 6-6", // back
        "\ue5cc": "M9 18l6-6-6-6", // chevronRight
        "\ue5cd": "M18 6L6 18M6 6l12 12", // close
        "\ue5ce": "M18 15l-6-6-6 6", // chevronUp
        "\ue5cf": "M6 9l6 6 6-6", // chevronDown
        "\ue5d3": "M5 12a1 1 0 1 0 2 0 1 1 0 1 0-2 0M11 12a1 1 0 1 0 2 0 1 1 0 1 0-2 0M17 12a1 1 0 1 0 2 0 1 1 0 1 0-2 0", // more
        "\ue5d5": "M3 12a9 9 0 0 1 15-6.7L21 8M21 3v5h-5M21 12a9 9 0 0 1-15 6.7L3 16M3 21v-5h5", // refresh
        "\ue63e": "M2 8.82a15 15 0 0 1 20 0M5 12.86a10 10 0 0 1 14 0M8.5 16.43a5 5 0 0 1 7 0M11.5 19.8a.5.5 0 1 0 1 0 .5.5 0 1 0-1 0", // wifi
        "\ue65f": "M4 14a1 1 0 0 1-.78-1.63l9.9-10.2a.5.5 0 0 1 .86.46l-1.92 6.02A1 1 0 0 0 13 10h7a1 1 0 0 1 .78 1.63l-9.9 10.2a.5.5 0 0 1-.86-.46l1.92-6.02A1 1 0 0 0 11 14z", // sparkle
        "\ue668": "M20 6L9 17l-5-5", // check
        "\ue798": "M12 3a5.5 5.5 0 1 0 0 11 5.5 5.5 0 0 0 0-11zM8.5 9a5.5 5.5 0 1 0 0 11 5.5 5.5 0 0 0 0-11zM15.5 9a5.5 5.5 0 1 0 0 11 5.5 5.5 0 0 0 0-11z", // colorDrop
        "\ue7ba": "M7.5 2h9A2.5 2.5 0 0 1 19 4.5v15a2.5 2.5 0 0 1-2.5 2.5h-9A2.5 2.5 0 0 1 5 19.5v-15A2.5 2.5 0 0 1 7.5 2zM10 18.5h4", // phone
        "\ue7f5": "M10.27 21a2 2 0 0 0 3.46 0M3.26 15.33A1 1 0 0 0 4 17h16a1 1 0 0 0 .74-1.67C19.41 13.96 18 12.5 18 8A6 6 0 0 0 6 8c0 4.5-1.41 5.96-2.74 7.33z", // bell
        "\ue7f7": "M10.27 21a2 2 0 0 0 3.46 0M3.26 15.33A1 1 0 0 0 4 17h16a1 1 0 0 0 .74-1.67C19.41 13.96 18 12.5 18 8A6 6 0 0 0 6 8c0 4.5-1.41 5.96-2.74 7.33zM4 2C2.8 3.7 2 5.7 2 8M20 2c1.2 1.7 2 3.7 2 6", // ring
        "\ue80d": "M18 8a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM6 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM18 22a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM8.59 13.51l6.83 3.98M15.41 6.51l-6.82 3.98", // share
        "\ue85d": "M9 2h6a1 1 0 0 1 1 1v2a1 1 0 0 1-1 1H9a1 1 0 0 1-1-1V3a1 1 0 0 1 1-1zM16 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2M8.5 11h7M8.5 14.5h7M8.5 18h4.5", // clipboardList
        "\ue86f": "M16 18l6-6-6-6M8 6l-6 6 6 6", // code
        "\ue871": "M5 3h4a2 2 0 0 1 2 2v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2zM15 3h4a2 2 0 0 1 2 2v2a2 2 0 0 1-2 2h-4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2zM15 11h4a2 2 0 0 1 2 2v6a2 2 0 0 1-2 2h-4a2 2 0 0 1-2-2v-6a2 2 0 0 1 2-2zM5 15h4a2 2 0 0 1 2 2v2a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-2a2 2 0 0 1 2-2z", // deck
        "\ue873": "M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7zM14 2v4a2 2 0 0 0 2 2h4", // file
        "\ue87a": "M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20zM16.24 7.76l-2.12 6.36-6.36 2.12 2.12-6.36 6.36-2.12z", // compass
        "\ue87e": "M19 14c1.49-1.46 3-3.21 3-5.5A5.5 5.5 0 0 0 16.5 3c-1.76 0-3 .5-4.5 2-1.5-1.5-2.74-2-4.5-2A5.5 5.5 0 0 0 2 8.5c0 2.3 1.5 4.05 3 5.5l7 7z", // heart
        "\ue88e": "M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20zM12 16v-4M11.6 8a.4.4 0 1 0 .8 0 .4.4 0 1 0-.8 0", // info
        "\ue899": "M5 11h14a2 2 0 0 1 2 2v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-7a2 2 0 0 1 2-2zM7 11V7a5 5 0 0 1 10 0v4M12 15.5v2", // lock
        "\ue89e": "M15 3h6v6M10 14L21 3M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6", // openExternal
        "\ue8b3": "M4 12a8 8 0 1 0 8-8 8.7 8.7 0 0 0-6 2.4L4 8.5M4 4v4.5h4.5M12 7.5v4.5l3.2 1.8", // history
        "\ue8b8": "M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6zM9.67 4.14a2.34 2.34 0 0 1 4.66 0 2.34 2.34 0 0 0 3.32 1.91 2.34 2.34 0 0 1 2.33 4.03 2.34 2.34 0 0 0 0 3.84 2.34 2.34 0 0 1-2.33 4.03 2.34 2.34 0 0 0-3.32 1.91 2.34 2.34 0 0 1-4.66 0 2.34 2.34 0 0 0-3.32-1.91 2.34 2.34 0 0 1-2.33-4.03 2.34 2.34 0 0 0 0-3.84 2.34 2.34 0 0 1 2.33-4.03 2.34 2.34 0 0 0 3.32-1.91z", // settings
        "\ue8f5": "M10.73 5.08a10.74 10.74 0 0 1 11.2 6.57 1 1 0 0 1 0 .7 10.75 10.75 0 0 1-1.44 2.49M14.08 14.16a3 3 0 0 1-4.24-4.24M17.48 17.5a10.75 10.75 0 0 1-15.42-5.15 1 1 0 0 1 0-.7 10.75 10.75 0 0 1 4.45-5.14M2 2l20 20", // eyeOff
        "\ue92e": "M3 6h18M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2M10 11v6M14 11v6", // trash
        "\ue945": "M8 5a1 1 0 1 0 2 0 1 1 0 1 0-2 0M8 12a1 1 0 1 0 2 0 1 1 0 1 0-2 0M8 19a1 1 0 1 0 2 0 1 1 0 1 0-2 0M14 5a1 1 0 1 0 2 0 1 1 0 1 0-2 0M14 12a1 1 0 1 0 2 0 1 1 0 1 0-2 0M14 19a1 1 0 1 0 2 0 1 1 0 1 0-2 0", // grip
        "\ue997": "M12 3a5.5 5.5 0 1 0 0 11 5.5 5.5 0 0 0 0-11zM8.5 9a5.5 5.5 0 1 0 0 11 5.5 5.5 0 0 0 0-11zM15.5 9a5.5 5.5 0 1 0 0 11 5.5 5.5 0 0 0 0-11z", // colorSwatch
        "\ue9b2": "M3 10a2 2 0 0 1 .71-1.53l7-6a2 2 0 0 1 2.58 0l7 6A2 2 0 0 1 21 10v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2zM9 21v-6a2 2 0 0 1 2-2h2a2 2 0 0 1 2 2v6", // home
        "\ue9de": "M9 11l3 3L22 4M21 12v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11", // checkSquare
        "\ue9e0": "M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10zM9 12l2 2 4-4", // shield
        "\ue9f5": "M7 7h10a5 5 0 0 1 0 10H7A5 5 0 0 1 7 7zM10 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0z", // toggleOff
        "\ue9f6": "M7 7h10a5 5 0 0 1 0 10H7A5 5 0 0 1 7 7zM20 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0z", // toggleOn
        "\uea07": "M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20zM2 12h20M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20", // globe
        "\uea0b": "M4 14a1 1 0 0 1-.78-1.63l9.9-10.2a.5.5 0 0 1 .86.46l-1.92 6.02A1 1 0 0 0 13 10h7a1 1 0 0 1 .78 1.63l-9.9 10.2a.5.5 0 0 1-.86-.46l1.92-6.02A1 1 0 0 0 11 14z", // bolt
        "\uea19": "M4 19.5A2.5 2.5 0 0 1 6.5 17H20M4 19.5A2.5 2.5 0 0 0 6.5 22H20V2H6.5A2.5 2.5 0 0 0 4 4.5v15zM8 7h8M8 11h6", // book
        "\ueb8e": "M4 17l6-6-6-6M12 19h8", // terminal
        "\uef49": "M3 10.2v3.6a1.2 1.2 0 0 0 1.2 1.2H7l8.6 4.6a.6.6 0 0 0 .9-.5V4.9a.6.6 0 0 0-.9-.5L7 9H4.2A1.2 1.2 0 0 0 3 10.2zM7 15l1.6 4.6M20 9.5a3.5 3.5 0 0 1 0 5", // megaphone, whatsNew
        "\uef6b": "M4 3h3a1 1 0 0 1 1 1v3a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1zM17 3h3a1 1 0 0 1 1 1v3a1 1 0 0 1-1 1h-3a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1zM4 16h3a1 1 0 0 1 1 1v3a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1v-3a1 1 0 0 1 1-1zM16 16h4v4h-4zM12 4v4M4 12h4M12 12h4M12 16v4M20 12h-1", // qr
        "\uef7a": "M11 3a8 8 0 1 0 0 16 8 8 0 0 0 0-16zM21 21l-4.34-4.34", // search
        "\uefef": "M10 2v2M14 2v2M6 2v2M16 8a1 1 0 0 1 1 1v8a4 4 0 0 1-4 4H7a4 4 0 0 1-4-4V9a1 1 0 0 1 1-1h14a4 4 0 1 1 0 8h-1", // coffee
        "\uf00b": "M17 2a1 1 0 0 1 1 1v4a3 3 0 0 1-.6 1.8l-.6.8A4 4 0 0 0 16 12v8a2 2 0 0 1-2 2h-4a2 2 0 0 1-2-2v-8a4 4 0 0 0-.8-2.4l-.6-.8A3 3 0 0 1 6 7V3a1 1 0 0 1 1-1zM6 6h12M12 13v1", // flashlight
        "\uf083": "M21.73 18l-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3zM12 9v4M11.6 17a.4.4 0 1 0 .8 0 .4.4 0 1 0-.8 0", // warning
        "\uf090": "M12 15V3M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4M7 10l5 5 5-5", // download
        "\uf097": "M21.17 6.81a1 1 0 0 0-3.98-3.98L3.84 16.17a2 2 0 0 0-.5.83l-1.32 4.35a.5.5 0 0 0 .62.62l4.35-1.32a2 2 0 0 0 .83-.5zM15 5l4 4", // edit
        "\uf09a": "M11.53 2.3a.53.53 0 0 1 .95 0l2.31 4.68a2.12 2.12 0 0 0 1.6 1.16l5.16.75a.53.53 0 0 1 .3.9l-3.74 3.64a2.12 2.12 0 0 0-.61 1.88l.88 5.14a.53.53 0 0 1-.77.56l-4.62-2.43a2.12 2.12 0 0 0-1.97 0l-4.62 2.43a.53.53 0 0 1-.77-.56l.88-5.14a2.12 2.12 0 0 0-.61-1.88L2.16 9.8a.53.53 0 0 1 .3-.9l5.16-.76a2.12 2.12 0 0 0 1.6-1.16z", // star
        "\uf0bc": "M10.68 13.31a16 16 0 0 0 3.41 2.6l1.27-1.27a2 2 0 0 1 2.11-.45 12.84 12.84 0 0 0 2.81.7 2 2 0 0 1 1.72 2v3a2 2 0 0 1-2.18 2 19.79 19.79 0 0 1-8.63-3.07 19.42 19.42 0 0 1-3.33-2.67m-2.67-3.34a19.79 19.79 0 0 1-3.07-8.63A2 2 0 0 1 4.11 2h3a2 2 0 0 1 2 1.72 12.84 12.84 0 0 0 .7 2.81 2 2 0 0 1-.45 2.11L8.09 9.91M22 2L2 22", // callEnd
        "\uf0d3": "M12 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2", // person
        "\uf0d4": "M13.83 16.57a1 1 0 0 0 1.21-.3l.36-.47A2 2 0 0 1 17 15h3a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2A18 18 0 0 1 2 4a2 2 0 0 1 2-2h3a2 2 0 0 1 2 2v3a2 2 0 0 1-.8 1.6l-.47.35a1 1 0 0 0-.29 1.23 14 14 0 0 0 6.39 6.39z", // call
        "\uf10d": "M12 17v5M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z", // pin
        "\uf1ce": "M15 3h6v6M9 21H3v-6M21 3l-7 7M3 21l7-7", // resize
        "\uf1db": "M20 10c0 4.99-5.54 10.19-7.4 11.8a1 1 0 0 1-1.2 0C9.54 20.19 4 14.99 4 10a8 8 0 0 1 16 0M12 7a3 3 0 1 0 0 6 3 3 0 0 0 0-6z", // location
        "\uf206": "M4 8V6a2 2 0 0 1 2-2h2M16 4h2a2 2 0 0 1 2 2v2M20 16v2a2 2 0 0 1-2 2h-2M8 20H6a2 2 0 0 1-2-2v-2M7 8h10v8H7zM9.5 11h5M9.5 13.5h3.5", // scan
        "\uf2d5": "M8 3h7a2 2 0 0 1 2 2v6M16 21H9a2 2 0 0 1-2-2v-6M3 8l4-4 4 4M7 4v6a2 2 0 0 0 2 2M21 16l-4 4-4-4M17 20v-6a2 2 0 0 0-2-2", // rotate
        "\uf2df": "M12 17H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h13a2 2 0 0 1 2 2v2M6 21h6M9 17v4M16.5 9h3.5a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-3.5a2 2 0 0 1-2-2v-8a2 2 0 0 1 2-2zM17.5 18h1.5", // mirror
        "\uf500": "M12 3L2 8l10 5 10-5-10-5zM2 13l10 5 10-5M2 18l10 5 10-5", // shelf
        "\uf64d": "M15 3h6v6M10 14L21 3M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6", // popOut
        "\uf732": "M4 4h16a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM9 7.5h6", // island
        "\uf8c7": "M12 2v10M18.4 6.6a9 9 0 1 1-12.77.04", // power
    })

    readonly property string apps: "\ue5c3" // apps
    readonly property string archive: "\ue149" // archive
    readonly property string arrowDown: "\ue5db" // arrow_downward
    readonly property string arrowUp: "\ue5d8" // arrow_upward
    readonly property string attach: "\ue226" // attach_file
    readonly property string back: "\ue5cb" // chevron_left
    readonly property string backspace: "\ue14a" // backspace
    readonly property string battery: "\ue1a5" // battery_full
    readonly property string bell: "\ue7f5" // notifications
    readonly property string bluetooth: "\ue1a7" // bluetooth
    readonly property string bolt: "\uea0b" // bolt
    readonly property string book: "\uea19" // menu_book
    readonly property string brightness: "\ue3ab" // brightness_6
    readonly property string call: "\uf0d4" // call
    readonly property string callEnd: "\uf0bc" // call_end
    readonly property string callIncoming: "\ue0b5" // call_received
    readonly property string callMissed: "\ue0b4" // call_missed
    readonly property string callOutgoing: "\ue0b2" // call_made
    readonly property string camera: "\ue412" // photo_camera
    readonly property string check: "\ue668" // check
    readonly property string checkSquare: "\ue9de" // check_box
    readonly property string chevronDown: "\ue5cf" // expand_more
    readonly property string chevronRight: "\ue5cc" // chevron_right
    readonly property string chevronUp: "\ue5ce" // expand_less
    readonly property string clipboard: "\ue14f" // content_paste
    readonly property string clipboardList: "\ue85d" // assignment
    readonly property string close: "\ue5cd" // close
    readonly property string code: "\ue86f" // code
    readonly property string coffee: "\uefef" // coffee
    readonly property string colorDrop: "\ue798" // water_drop
    readonly property string colorSwatch: "\ue997" // colors
    readonly property string columns: "\uf847" // view_column_2
    readonly property string compass: "\ue87a" // explore
    readonly property string copy: "\ue14d" // content_copy
    readonly property string deck: "\ue871" // dashboard
    readonly property string desktop: "\ue30c" // desktop_windows
    readonly property string dialpad: "\ue0bc" // dialpad
    readonly property string download: "\uf090" // download
    readonly property string edit: "\uf097" // edit
    readonly property string eyeOff: "\ue8f5" // visibility_off
    readonly property string file: "\ue873" // description
    readonly property string flashlight: "\uf00b" // flashlight_on
    readonly property string folder: "\ue2c7" // folder
    readonly property string forward10: "\ue056" // forward_10
    readonly property string gamepad: "\uea28" // sports_esports
    readonly property string glass: "\ue3a5" // blur_on
    readonly property string globe: "\uea07" // language
    readonly property string grip: "\ue945" // drag_indicator
    readonly property string heart: "\ue87e" // favorite
    readonly property string history: "\ue8b3" // history
    readonly property string home: "\ue9b2" // home
    readonly property string info: "\ue88e" // info
    readonly property string island: "\uf732" // top_panel_open
    readonly property string keyboard: "\ue312" // keyboard
    readonly property string laptop: "\ue321" // laptop_windows
    readonly property string listBullets: "\ue241" // format_list_bulleted
    readonly property string location: "\uf1db" // location_on
    readonly property string lock: "\ue899" // lock
    readonly property string magnifierOff: "\uea76" // search_off
    readonly property string mail: "\ue159" // mail
    readonly property string megaphone: "\uef49" // campaign
    readonly property string messages: "\ue0c9" // chat
    readonly property string mic: "\ue31d" // mic
    readonly property string micOff: "\ue02b" // mic_off
    readonly property string minimize: "\ue931" // minimize
    readonly property string mirror: "\uf2df" // mobile_screen_share
    readonly property string moon: "\ue51c" // dark_mode
    readonly property string more: "\ue5d3" // more_horiz
    readonly property string music: "\ue405" // music_note
    readonly property string openExternal: "\ue89e" // open_in_new
    readonly property string palette: "\ue40a" // palette
    readonly property string pause: "\ue034" // pause
    readonly property string person: "\uf0d3" // person
    readonly property string phone: "\ue7ba" // smartphone
    readonly property string photo: "\ue3f4" // image
    readonly property string pin: "\uf10d" // push_pin
    readonly property string play: "\ue037" // play_arrow
    readonly property string plus: "\ue145" // add
    readonly property string popOut: "\uf64d" // pip
    readonly property string power: "\uf8c7" // power_settings_new
    readonly property string qr: "\uef6b" // qr_code
    readonly property string record: "\ue061" // fiber_manual_record
    readonly property string redo: "\ue15a" // redo
    readonly property string refresh: "\ue5d5" // refresh
    readonly property string resize: "\uf1ce" // open_in_full
    readonly property string rewind10: "\ue059" // replay_10
    readonly property string ring: "\ue7f7" // notifications_active
    readonly property string rotate: "\uf2d5" // screen_rotation
    readonly property string scan: "\uf206" // qr_code_scanner
    readonly property string screenOff: "\ue201" // mobile_off
    readonly property string search: "\uef7a" // search
    readonly property string send: "\ue163" // send
    readonly property string settings: "\ue8b8" // settings
    readonly property string share: "\ue80d" // share
    readonly property string shelf: "\uf500" // stacks
    readonly property string shield: "\ue9e0" // shield
    readonly property string signal: "\ue202" // signal_cellular_alt
    readonly property string skipNext: "\ue044" // skip_next
    readonly property string skipPrevious: "\ue045" // skip_previous
    readonly property string soundOff: "\ue04f" // volume_off
    readonly property string sparkle: "\ue65f" // auto_awesome
    readonly property string speaker: "\ue050" // volume_up
    readonly property string star: "\uf09a" // star
    readonly property string stopSquare: "\ue047" // stop
    readonly property string switchCamera: "\uefeb" // cameraswitch
    readonly property string terminal: "\ueb8e" // terminal
    readonly property string text: "\ue262" // text_fields
    readonly property string toggleOff: "\ue9f5" // toggle_off
    readonly property string toggleOn: "\ue9f6" // toggle_on
    readonly property string trash: "\ue92e" // delete
    readonly property string turnRight: "\ueaab" // rotate_90_degrees_cw
    readonly property string unarchive: "\ue169" // unarchive
    readonly property string undo: "\ue166" // undo
    readonly property string unlink: "\ue16f" // link_off
    readonly property string usb: "\ue1e0" // usb
    readonly property string video: "\ue04b" // videocam
    readonly property string volumeDown: "\ue04d" // volume_down
    readonly property string volumeUp: "\ue050" // volume_up
    readonly property string warning: "\uf083" // warning
    readonly property string whatsNew: "\uef49" // campaign
    readonly property string wide: "\uf730" // width
    readonly property string wifi: "\ue63e" // wifi
    readonly property string window: "\ue069" // web_asset
    readonly property string zoomIn: "\ue8ff" // zoom_in
    readonly property string zoomOut: "\ue900" // zoom_out

    // The Zorya mark in one colour (desktop/app/src/mark.rs). PathIcon
    // draws `markLarge` from 32 device pixels up: a gap sets the drop apart
    // from the loops where there are enough pixels for it.
    readonly property string mark: "M19.93 11.86L19.9 11.86L19.81 11.87L19.66 11.89L19.45 11.92L19.19 11.98L18.88 12.07L18.53 12.18L18.13 12.33L17.71 12.52L17.26 12.75L16.79 13.01L16.32 13.32L15.84 13.65L15.36 14.03L14.89 14.43L14.44 14.86L14.01 15.31L13.6 15.78L13.23 16.26L12.89 16.74L12.59 17.22L12.32 17.69L12.1 18.13L11.91 18.56L11.76 18.95L11.64 19.3L11.56 19.61L11.5 19.87L11.46 20.08L11.44 20.23L11.43 20.32L11.43 20.35L11.43 20.32L11.43 20.23L11.41 20.08L11.37 19.87L11.31 19.61L11.23 19.3L11.11 18.95L10.96 18.56L10.77 18.13L10.54 17.69L10.28 17.22L9.98 16.74L9.64 16.26L9.26 15.78L8.86 15.31L8.43 14.86L7.98 14.43L7.51 14.03L7.03 13.65L6.55 13.32L6.07 13.01L5.61 12.75L5.16 12.52L4.73 12.33L4.34 12.18L3.99 12.07L3.68 11.98L3.42 11.92L3.21 11.89L3.06 11.87L2.97 11.86L2.94 11.86L2.97 11.86L3.06 11.85L3.21 11.83L3.42 11.8L3.68 11.74L3.99 11.65L4.34 11.53L4.73 11.38L5.16 11.19L5.61 10.97L6.07 10.7L6.55 10.4L7.03 10.06L7.51 9.69L7.98 9.29L8.43 8.85L8.86 8.4L9.26 7.93L9.64 7.46L9.98 6.97L10.28 6.5L10.54 6.03L10.77 5.58L10.96 5.16L11.11 4.77L11.23 4.41L11.31 4.1L11.37 3.84L11.41 3.64L11.43 3.48L11.43 3.39L11.43 3.36L11.43 3.39L11.44 3.48L11.46 3.64L11.5 3.84L11.56 4.1L11.64 4.41L11.76 4.77L11.91 5.16L12.1 5.58L12.32 6.03L12.59 6.5L12.89 6.97L13.23 7.46L13.6 7.93L14.01 8.4L14.44 8.85L14.89 9.29L15.36 9.69L15.84 10.06L16.32 10.4L16.79 10.7L17.26 10.97L17.71 11.19L18.13 11.38L18.53 11.53L18.88 11.65L19.19 11.74L19.45 11.8L19.66 11.83L19.81 11.85L19.9 11.86ZM21.35 6.76L21.34 6.76L21.31 6.76L21.26 6.77L21.2 6.78L21.12 6.8L21.03 6.82L20.92 6.86L20.81 6.9L20.68 6.96L20.55 7.03L20.41 7.11L20.26 7.2L20.12 7.3L19.97 7.41L19.83 7.53L19.7 7.66L19.57 7.8L19.45 7.94L19.34 8.08L19.23 8.23L19.14 8.37L19.06 8.51L19 8.64L18.94 8.77L18.89 8.89L18.86 8.99L18.83 9.09L18.82 9.17L18.8 9.23L18.8 9.27L18.8 9.3L18.8 9.31L18.8 9.3L18.79 9.27L18.79 9.23L18.78 9.17L18.76 9.09L18.73 8.99L18.7 8.89L18.65 8.77L18.6 8.64L18.53 8.51L18.45 8.37L18.36 8.23L18.26 8.08L18.15 7.94L18.02 7.8L17.9 7.66L17.76 7.53L17.62 7.41L17.48 7.3L17.33 7.2L17.19 7.11L17.05 7.03L16.91 6.96L16.79 6.9L16.67 6.86L16.56 6.82L16.47 6.8L16.39 6.78L16.33 6.77L16.28 6.76L16.26 6.76L16.25 6.76L16.26 6.76L16.28 6.76L16.33 6.75L16.39 6.74L16.47 6.72L16.56 6.7L16.67 6.66L16.79 6.62L16.91 6.56L17.05 6.49L17.19 6.41L17.33 6.32L17.48 6.22L17.62 6.11L17.76 5.99L17.9 5.86L18.02 5.72L18.15 5.58L18.26 5.44L18.36 5.3L18.45 5.15L18.53 5.01L18.6 4.88L18.65 4.75L18.7 4.63L18.73 4.53L18.76 4.43L18.78 4.36L18.79 4.29L18.79 4.25L18.8 4.22L18.8 4.21L18.8 4.22L18.8 4.25L18.8 4.29L18.82 4.36L18.83 4.43L18.86 4.53L18.89 4.63L18.94 4.75L19 4.88L19.06 5.01L19.14 5.15L19.23 5.3L19.34 5.44L19.45 5.58L19.57 5.72L19.7 5.86L19.83 5.99L19.97 6.11L20.12 6.22L20.26 6.32L20.41 6.41L20.55 6.49L20.68 6.56L20.81 6.62L20.92 6.66L21.03 6.7L21.12 6.72L21.2 6.74L21.26 6.75L21.31 6.76L21.34 6.76ZM6.62 18.66L6.61 18.66L6.59 18.66L6.56 18.66L6.51 18.67L6.45 18.68L6.37 18.7L6.29 18.73L6.2 18.77L6.1 18.81L6 18.86L5.89 18.92L5.78 19L5.66 19.07L5.55 19.16L5.44 19.26L5.34 19.36L5.24 19.46L5.14 19.57L5.06 19.68L4.98 19.79L4.91 19.91L4.84 20.02L4.79 20.12L4.75 20.22L4.71 20.31L4.69 20.39L4.67 20.46L4.65 20.53L4.64 20.57L4.64 20.61L4.64 20.63L4.64 20.64L4.64 20.63L4.63 20.61L4.63 20.57L4.62 20.53L4.61 20.46L4.59 20.39L4.56 20.31L4.53 20.22L4.48 20.12L4.43 20.02L4.37 19.91L4.3 19.79L4.22 19.68L4.13 19.57L4.04 19.46L3.94 19.36L3.83 19.26L3.72 19.16L3.61 19.07L3.5 19L3.39 18.92L3.28 18.86L3.17 18.81L3.07 18.77L2.98 18.73L2.9 18.7L2.83 18.68L2.77 18.67L2.72 18.66L2.68 18.66L2.66 18.66L2.65 18.66L2.66 18.65L2.68 18.65L2.72 18.65L2.77 18.64L2.83 18.63L2.9 18.61L2.98 18.58L3.07 18.54L3.17 18.5L3.28 18.45L3.39 18.39L3.5 18.32L3.61 18.24L3.72 18.15L3.83 18.05L3.94 17.95L4.04 17.85L4.13 17.74L4.22 17.63L4.3 17.52L4.37 17.4L4.43 17.3L4.48 17.19L4.53 17.09L4.56 17L4.59 16.92L4.61 16.85L4.62 16.78L4.63 16.74L4.63 16.7L4.64 16.68L4.64 16.67L4.64 16.68L4.64 16.7L4.64 16.74L4.65 16.78L4.67 16.85L4.69 16.92L4.71 17L4.75 17.09L4.79 17.19L4.84 17.3L4.91 17.4L4.98 17.52L5.06 17.63L5.14 17.74L5.24 17.85L5.34 17.95L5.44 18.05L5.55 18.15L5.66 18.24L5.78 18.32L5.89 18.39L6 18.45L6.1 18.5L6.2 18.54L6.29 18.58L6.37 18.61L6.45 18.63L6.51 18.64L6.56 18.65L6.59 18.65L6.61 18.65Z"
    readonly property string markLarge: "M19.93 11.86L19.9 11.86L19.81 11.87L19.66 11.89L19.45 11.92L19.19 11.98L18.88 12.07L18.53 12.18L18.13 12.33L17.71 12.52L17.26 12.75L16.79 13.01L16.32 13.32L15.84 13.65L15.36 14.03L14.89 14.43L14.44 14.86L14.01 15.31L13.6 15.78L13.23 16.26L12.89 16.74L12.59 17.22L12.32 17.69L12.1 18.13L11.91 18.56L11.76 18.95L11.64 19.3L11.56 19.61L11.5 19.87L11.46 20.08L11.44 20.23L11.43 20.32L11.43 20.35L11.43 20.32L11.43 20.23L11.41 20.08L11.37 19.87L11.31 19.61L11.23 19.3L11.11 18.95L10.96 18.56L10.77 18.13L10.54 17.69L10.28 17.22L9.98 16.74L9.64 16.26L9.26 15.78L8.86 15.31L8.43 14.86L7.98 14.43L7.51 14.03L7.03 13.65L6.55 13.32L6.07 13.01L5.61 12.75L5.16 12.52L4.73 12.33L4.34 12.18L3.99 12.07L3.68 11.98L3.42 11.92L3.21 11.89L3.06 11.87L2.97 11.86L2.94 11.86L2.97 11.86L3.06 11.85L3.21 11.83L3.42 11.8L3.68 11.74L3.99 11.65L4.34 11.53L4.73 11.38L5.16 11.19L5.61 10.97L6.07 10.7L6.55 10.4L7.03 10.06L7.51 9.69L7.98 9.29L8.43 8.85L8.86 8.4L9.26 7.93L9.64 7.46L9.98 6.97L10.28 6.5L10.54 6.03L10.77 5.58L10.96 5.16L11.11 4.77L11.23 4.41L11.31 4.1L11.37 3.84L11.41 3.64L11.43 3.48L11.43 3.39L11.43 3.36L11.43 3.39L11.44 3.48L11.46 3.64L11.5 3.84L11.56 4.1L11.64 4.41L11.76 4.77L11.91 5.16L12.1 5.58L12.32 6.03L12.59 6.5L12.89 6.97L13.23 7.46L13.6 7.93L14.01 8.4L14.44 8.85L14.89 9.29L15.36 9.69L15.84 10.06L16.32 10.4L16.79 10.7L17.26 10.97L17.71 11.19L18.13 11.38L18.53 11.53L18.88 11.65L19.19 11.74L19.45 11.8L19.66 11.83L19.81 11.85L19.9 11.86ZM21.35 6.76L21.34 6.76L21.31 6.76L21.26 6.77L21.2 6.78L21.12 6.8L21.03 6.82L20.92 6.86L20.81 6.9L20.68 6.96L20.55 7.03L20.41 7.11L20.26 7.2L20.12 7.3L19.97 7.41L19.83 7.53L19.7 7.66L19.57 7.8L19.45 7.94L19.34 8.08L19.23 8.23L19.14 8.37L19.06 8.51L19 8.64L18.94 8.77L18.89 8.89L18.86 8.99L18.83 9.09L18.82 9.17L18.8 9.23L18.8 9.27L18.8 9.3L18.8 9.31L18.8 9.3L18.79 9.27L18.79 9.23L18.78 9.17L18.76 9.09L18.73 8.99L18.7 8.89L18.65 8.77L18.6 8.64L18.53 8.51L18.45 8.37L18.36 8.23L18.26 8.08L18.15 7.94L18.02 7.8L17.9 7.66L17.76 7.53L17.62 7.41L17.48 7.3L17.33 7.2L17.19 7.11L17.05 7.03L16.91 6.96L16.79 6.9L16.67 6.86L16.56 6.82L16.47 6.8L16.39 6.78L16.33 6.77L16.28 6.76L16.26 6.76L16.25 6.76L16.26 6.76L16.28 6.76L16.33 6.75L16.39 6.74L16.47 6.72L16.56 6.7L16.67 6.66L16.79 6.62L16.91 6.56L17.05 6.49L17.19 6.41L17.33 6.32L17.48 6.22L17.62 6.11L17.76 5.99L17.9 5.86L18.02 5.72L18.15 5.58L18.26 5.44L18.36 5.3L18.45 5.15L18.53 5.01L18.6 4.88L18.65 4.75L18.7 4.63L18.73 4.53L18.76 4.43L18.78 4.36L18.79 4.29L18.79 4.25L18.8 4.22L18.8 4.21L18.8 4.22L18.8 4.25L18.8 4.29L18.82 4.36L18.83 4.43L18.86 4.53L18.89 4.63L18.94 4.75L19 4.88L19.06 5.01L19.14 5.15L19.23 5.3L19.34 5.44L19.45 5.58L19.57 5.72L19.7 5.86L19.83 5.99L19.97 6.11L20.12 6.22L20.26 6.32L20.41 6.41L20.55 6.49L20.68 6.56L20.81 6.62L20.92 6.66L21.03 6.7L21.12 6.72L21.2 6.74L21.26 6.75L21.31 6.76L21.34 6.76ZM6.62 18.66L6.61 18.66L6.59 18.66L6.56 18.66L6.51 18.67L6.45 18.68L6.37 18.7L6.29 18.73L6.2 18.77L6.1 18.81L6 18.86L5.89 18.92L5.78 19L5.66 19.07L5.55 19.16L5.44 19.26L5.34 19.36L5.24 19.46L5.14 19.57L5.06 19.68L4.98 19.79L4.91 19.91L4.84 20.02L4.79 20.12L4.75 20.22L4.71 20.31L4.69 20.39L4.67 20.46L4.65 20.53L4.64 20.57L4.64 20.61L4.64 20.63L4.64 20.64L4.64 20.63L4.63 20.61L4.63 20.57L4.62 20.53L4.61 20.46L4.59 20.39L4.56 20.31L4.53 20.22L4.48 20.12L4.43 20.02L4.37 19.91L4.3 19.79L4.22 19.68L4.13 19.57L4.04 19.46L3.94 19.36L3.83 19.26L3.72 19.16L3.61 19.07L3.5 19L3.39 18.92L3.28 18.86L3.17 18.81L3.07 18.77L2.98 18.73L2.9 18.7L2.83 18.68L2.77 18.67L2.72 18.66L2.68 18.66L2.66 18.66L2.65 18.66L2.66 18.65L2.68 18.65L2.72 18.65L2.77 18.64L2.83 18.63L2.9 18.61L2.98 18.58L3.07 18.54L3.17 18.5L3.28 18.45L3.39 18.39L3.5 18.32L3.61 18.24L3.72 18.15L3.83 18.05L3.94 17.95L4.04 17.85L4.13 17.74L4.22 17.63L4.3 17.52L4.37 17.4L4.43 17.3L4.48 17.19L4.53 17.09L4.56 17L4.59 16.92L4.61 16.85L4.62 16.78L4.63 16.74L4.63 16.7L4.64 16.68L4.64 16.67L4.64 16.68L4.64 16.7L4.64 16.74L4.65 16.78L4.67 16.85L4.69 16.92L4.71 17L4.75 17.09L4.79 17.19L4.84 17.3L4.91 17.4L4.98 17.52L5.06 17.63L5.14 17.74L5.24 17.85L5.34 17.95L5.44 18.05L5.55 18.15L5.66 18.24L5.78 18.32L5.89 18.39L6 18.45L6.1 18.5L6.2 18.54L6.29 18.58L6.37 18.61L6.45 18.63L6.51 18.64L6.56 18.65L6.59 18.65L6.61 18.65Z"
}
