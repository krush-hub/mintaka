# Deck service (protocol v0)

> Status: **draft.** Builds on [protocol v0](v0.md); breaking changes are
> allowed until v1. License: CC BY 4.0.

The phone acts as a macro pad for a paired PC, showing pages of large tiles
that trigger PC actions and reflect live PC state (playing/paused media,
speaker volume and mute, microphone mute).

The PC owns the Deck layout and action definitions: the phone receives only
page and tile display metadata (`id`, `label`, `icon`, `color`, `kind`, and
the ID of a tile's picture) and
triggers actions by sending `deck.press { tile }` with the tile ID. The phone
never sends commands, file paths, or URLs.

## 1. Capability and permissions

| ID | Offered by | Meaning |
|---|---|---|
| `deck.actions` | desktop | Shares its Deck layout (`deck.layout`) and live state (`deck.state`) and accepts `deck.press` requests (`input.deck`) |
| `pc.audio` | desktop | Reports active audio output devices in `deck.state` and accepts `pc.audio.set` requests (`media.pc_audio`) |
| `pc.radios` | desktop | Reports its Wi-Fi and Bluetooth in `deck.state` and accepts `pc.radio.set` requests (#636) |
| `pc.stats` | desktop | Answers `pc.stats` with one reading of its load (CPU, memory, network, GPU, busiest processes) for the phone's panel page |
| `pc.camera` | desktop | Answers `pc.camera.frame` with one JPEG still from a camera the PC can see (§2.11). Offered only while a camera source is registered on the PC — a PC with no camera configured never offers it, and removing the camera withdraws it |
| `pc.camera.live` | desktop | Streams that camera live as H.264 when a phone asks with `pc.camera.stream.start` (§2.12). Offered only while a camera is configured on the PC *and* a live source is registered for it — a PC with no camera configured, or stills only, never offers it, and removing the camera withdraws it and ends any stream |
| `deck.show` | phone | Opens its Deck full screen when a paired PC sends `deck.show` (§2.9) |
| `deck.hide` | phone | Closes the Deck it has open for a paired PC when that PC sends `deck.hide` (§2.9) |
| `deck.open_state` | phone | Reports whether its Deck is open, and on which page, with `deck.open_state` (§2.10) |

- **Per-device toggles on the PC:**
  - `remote_input` (**off by default**): required for all `deck.press` requests (and accepted alongside `pc_actions` for `pc.audio.set`). When a paired phone presses a tile or calls `remote.check` while `remote_input` is off, the PC refuses with `DENIED` and emits a one-time consent prompt (`RemoteInputRequested`) for that phone.
  - `commands` (**off by default**): additionally required for tiles whose `kind` is `"run_command"`, or that have `needs_commands`. Even when `remote_input` is on, pressing such a tile while `commands` is off for that phone is refused with `DENIED`.

## 2. Messages

Control messages run on the control stream; low-latency PC speaker audio frames
use QUIC datagrams (`NLPA`) with `audio.pcm` on the control stream as a
fallback for larger frames.

```
t = "deck.layout"   b = DeckLayout                              // PC → phone, no reply
t = "deck.state"    b = DeckState                               // PC → phone, no reply
t = "deck.press"    id = n  b = { tile: text }                  // phone → PC
t = "deck.image"    id = n  b = { id: text }                    // phone → PC, answered with deck.image.data
t = "pc.stats"      id = n  b = {}                              // phone → PC, answered with pc.stats.data
t = "pc.camera.frame" id = n  b = {}                            // phone → PC, answered with pc.camera.frame.data (§2.11)
t = "pc.camera.stream.start"    id = n  b = PcCameraStreamStart    // phone → PC, answered ok, then a pc-camera/video data stream (§2.12)
t = "pc.camera.stream.stop"     id = n? b = {}                     // phone → PC, answered ok when it carries an id (§2.12)
t = "pc.camera.stream.keyframe"        b = {}                     // phone → PC, never answered (§2.12)
t = "deck.show"     id = n  b = {}                              // PC → phone, answered ok (§2.9)
t = "deck.hide"     id = n  b = {}                              // PC → phone, answered ok (§2.9)
t = "pc.audio.set"  id = n  b = { volume?: uint, muted?: bool } // phone → PC
t = "audio.pcm"     b = AudioPcmFrame                           // PC → phone, no reply
t = "ok"            re = n
```

### 2.1 `deck.layout`

Sent by a PC that offers `deck.actions` when a session starts and whenever the
user edits the Deck on the PC.

```
DeckLayout = {
  pages: [DeckPage],        // 1..=8 pages
  panel?: DeckPanelConfig,  // how the panel pages look, chosen on the PC;
                            // left out when default, ignored by older phones
}

DeckPanelConfig = {
  panel_page:        bool,  // the PC panel page (clock, media, load cards)
  processes_page:    bool,  // the busiest-processes page
  buttons_page:      bool,  // the tile pages above
  camera_page?:      bool,  // the optional camera page (§2.11); absent = off
  camera_thumbnail?: bool,  // a small live camera thumbnail on the panel page; absent = off
  camera_thumbnail_x: uint, // thumbnail center, permille of panel inner width (default 885)
  camera_thumbnail_y: uint, // thumbnail center, permille of panel inner height (default 650)
  clock:             bool,  // the big clock on the panel page
  media:             bool,  // what the PC is playing, with its controls
  cpu_card:          bool,
  gpu_card:          bool,
  ram_card:          bool,
  ping_card:         bool,
  always_fullscreen: bool,  // the Deck stays immersive full screen while open
  card_order: [uint; 4],    // load cards in display order: 0 CPU, 1 GPU, 2 RAM, 3 Ping
  theme:      uint,         // panel color theme; 0 is the Zorya palette
  card_columns: uint,       // landscape load cards: 2 = two rows, 0/4 = one row
  panel_widgets?: [PanelWidgetLayout], // free widget layout; absent = built-in arrangement
}

PanelWidgetLayout = {
  id:     uint,  // 0-3 load cards, 4 clock, 5 now playing, 6 camera; future IDs skipped by older phones
  x:      uint,  // top-left and size in permille of the landscape panel stage
  y:      uint,
  width:  uint,  // sanitized to 80..=1000 and clamped inside the stage
  height: uint,
}

DeckPage = {
  id:    text,              // 1..=64 ASCII alphanumeric / '_' / '-' / '.', unique per layout
  name:  text,              // 1..=64 UTF-8 bytes, no control chars
  tiles: [DeckTile],        // 0..=24 tiles
}

DeckTile = {
  id:    text,              // 1..=64 ASCII alphanumeric / '_' / '-' / '.', unique across the layout
  label: text,              // 1..=64 UTF-8 bytes, no control chars
  icon:  text,              // from the fixed icon set (§2.5)
  color: text,              // from the fixed color set (§2.5)
  kind:  text,              // action kind (§2.5); never contains paths, URLs, or commands
  needs_commands: bool?,    // true when pressing it runs a shell command although its kind
                            // isn't "run_command" (a "macro" with a command step); left out when false
  image: text?,             // the ID of the picture shown instead of the icon (§2.7); left out when none
}
```

A phone drops, one by one, tiles whose `kind` it doesn't know, and keeps the
rest of the layout: kinds can be added without breaking older phones. Unknown
fields are ignored.

Every `panel` switch defaults to true, `card_order` to CPU/GPU/RAM/Ping
and `theme` to 0, so a layout from an older PC shows everything, exactly
as before; an older phone ignores `card_order`, `theme`,
`card_columns`, the thumbnail position and `panel_widgets`. A broken
`card_order` (duplicates, unknown IDs) sanitizes back to a permutation,
an unknown `theme` to 0 and a `card_columns` other than 2 or 4 to 0
(the row of four). Every panel block is a widget in `panel_widgets` —
clock, now playing, the four load cards and the camera today, future
blocks under new IDs — dragged and resized freely in the PC preview;
geometry sanitizes inside the stage, duplicates drop, and unknown IDs
survive a round trip so newer phones can place them. Empty means the
built-in responsive arrangement (camera beside the cards, never a row
that squeezes the clock/player). The PC owns every choice — the phone offers no
settings for this screen and only displays what the layout says. Turning all
pages off is sanitized back to showing the panel page, so the phone is
never stranded on an empty Deck.

The camera switches are the exception: `camera_page` and
`camera_thumbnail` default to **false** and are left out of the wire form
while off, so a layout from an older PC has no camera page and a default
layout is what an older phone already reads. The camera page is optional,
never fixed: the PC turns it on only when it has a camera configured (and
offers `pc.camera`, §2.11), and an older phone ignores both fields. The
camera page counts as a page for the never-stranded rule — a Deck showing
only the camera stands — but the thumbnail alone does not, since it lives
on the panel page.

### 2.2 `deck.state`

Sent by a PC that offers `deck.actions` or `pc.audio` when a session starts and
whenever the PC's media playback state, speaker volume/mute, microphone mute
state, or active audio output devices change.

```
DeckState = {
  playing:         bool,                 // PC media is currently playing (`media_play_pause` tiles)
  volume:          uint,                 // PC master speaker volume, 0..=100 (`volume_*` tiles and phone audio slider)
  muted:           bool,                 // PC speaker is muted (`volume_*` tiles and phone audio bar)
  mic_muted?:      bool,                 // default PC microphone is muted (`mic_mute` tiles); omitted when no capture device exists
  output_devices?: [AudioOutputDevice],  // active PC playback endpoints (0..=32)
  toggles_on?:     [text],               // IDs of the "toggle" tiles that are on (0..=192); omitted when none are
  wifi?:           bool,                 // the PC's Wi-Fi is on; omitted when it has none or can't tell
  bluetooth?:      bool,                 // the PC's Bluetooth is on; omitted when it has none or can't tell
  locked?:         bool,                 // the PC's session is locked; omitted when the PC can't tell (#1341)
}

AudioOutputDevice = {
  id:         text,                      // 1..=256 UTF-8 bytes, no control chars
  name:       text,                      // 1..=128 UTF-8 bytes, friendly endpoint name
  is_default: bool,                      // true for the current default multimedia render endpoint
}
```

### 2.3 `deck.press`

Asks the PC to run the action bound to `tile`.

```
DeckPress = {
  tile: text,               // 1..=64 ASCII alphanumeric / '_' / '-' / '.'
}
```

Errors:
- `BAD_MESSAGE` when `tile` is empty, longer than 64 bytes, or contains disallowed characters.
- `UNSUPPORTED` when the PC does not offer `deck.actions`.
- `DENIED` when `remote_input` is off for the phone, or when the tile's `kind` is `"run_command"` or it has `needs_commands`, and `commands` is off for the phone.
- `NOT_FOUND` when no tile with ID `tile` exists in the PC's current Deck layout.
- `INTERNAL` when the platform action fails on the PC.

### 2.4 `pc.audio.set` and `audio.pcm`

Sets the PC's master speaker volume (`0..=100`), mute state, and/or default
audio output, then pushes the updated `deck.state`. Sentinel volume values
`200` (`PHONE_SPEAKER_OFF`) and `201` (`PHONE_SPEAKER_ON`, with `muted`
omitted) stop or start streaming the PC's loopback audio to the phone
("Use phone as speaker").

```
PcAudioSet = {
  volume?: uint,            // 0..=100, or 200 (stop phone speaker) / 201 (start phone speaker)
  muted?:  bool,
  output?: text,            // an `id` from DeckState.output_devices: make it the default output
  keys?:   bool,            // the phone's volume buttons asked for volume or muted (#643)
}

AudioPcmFrame = {
  sample_rate: uint,        // 8000..=96000 Hz
  channels:    uint,        // 1..=2
  pcm:         bytes,       // signed 16-bit little-endian interleaved PCM (<= 64 KiB, multiple of 2 * channels)
}
```

At least one of `volume`, `muted`, or `output` must be present. `output` follows
the `AudioOutputDevice.id` rules (1..=256 UTF-8 bytes, no control characters).
Windows sets it as the default for apps and system sounds (console and
multimedia roles), Linux with `wpctl set-default` or `pactl set-default-sink`.
A PC that doesn't know `output` sees an empty request and answers `BAD_MESSAGE`.

`keys` (left out when false) says the phone's volume buttons asked for the
change, not a slider. A Windows PC then presses its own volume keys
(`VK_VOLUME_UP`, `VK_VOLUME_DOWN`, `VK_VOLUME_MUTE`) toward the asked level,
so Windows shows its volume pop-up, and sets the level directly when Windows
takes no notice of them. Other PCs, and PCs from before it, set the level. It
means nothing with the phone speaker values `200` and `201`.

While phone speaker streaming is active, small PCM frames (`<= 960` bytes) are
sent as QUIC datagrams (`[b"NLPA": 4B][sample_rate: u32 LE][channels: u8][0: u8][pcm]`),
and larger frames fall back to `audio.pcm` on the control stream. The phone
accepts incoming `audio.pcm` and `NLPA` frames only when its `media` toggle is
enabled for the PC.

Errors for `pc.audio.set`:
- `BAD_MESSAGE` when `volume`, `muted`, and `output` are all omitted, `volume` is not in `0..=100 | 200 | 201`, or `output` is invalid.
- `UNSUPPORTED` when the PC does not offer `pc.audio` or `deck.actions`.
- `DENIED` when both `pc_actions` and `remote_input` are off for the phone (for volume/mute), or when `media` is off for `volume = 201`.
- `INTERNAL` when the audio endpoint update fails on the PC.

### 2.5 Action kinds, icons, and colors

- **Action kinds (`kind`):**
  - Media: `"media_play_pause"`, `"media_next"`, `"media_previous"`
  - Volume: `"volume_up"`, `"volume_down"`, `"volume_mute"`
  - Microphone: `"mic_mute"`
  - System & windows: `"lock_pc"`, `"show_desktop"`, `"switch_window"`, `"screenshot"`
  - Screen magnifier ([remote input](remote.md) §3.3): `"zoom_in"`, `"zoom_out"`, `"magnifier_off"`. A PC that can't zoom right now answers the press with an error. A phone that doesn't know these kinds drops the tile.
  - Parameterized on the PC (parameters stay on the PC and are never sent over the wire):
    - `"shortcut"` (custom keyboard shortcut: key + modifiers)
    - `"open_url"` (`http` or `https` URL)
    - `"type_text"` (text snippet typed into the focused field)
    - `"launch_app"` (`.exe` or `.lnk` picked on the PC, launched via `ShellExecuteW` without arguments)
    - `"run_command"` (command written on the PC; requires the per-device `commands` toggle)
    - `"macro"` (1..=16 steps run in order, each one of the kinds above except `"macro"`, with a pause of up to 10 s after it and 30 s in all; the PC answers the press at once and runs the steps after; `needs_commands` when a step runs a command)
    - `"toggle"` (on and off in turn, #640: one action turns it on, another turns it off, each one of the parameterized or plain kinds above except `"macro"`; a press runs the side for the tile's state and, when that ran, turns the tile over. The PC keeps which toggles are on across restarts and reports them in `deck.state` `toggles_on`, so a phone shows the tile lit while it's on; `needs_commands` when a side runs a command. A phone that doesn't know the kind drops the tile.)
  - Power: `"restart_pc"`, `"shut_down_pc"`. A phone asks the user before it sends the press. Neither can be a macro step or a side of a toggle.
- **Icons (`icon`):** `"play"`, `"pause"`, `"skip_next"`, `"skip_previous"`, `"volume_up"`, `"volume_down"`, `"volume_off"`, `"mic"`, `"mic_off"`, `"lock"`, `"desktop"`, `"switch_window"`, `"screenshot"`, `"shortcut"`, `"globe"`, `"text"`, `"app"`, `"terminal"`, `"sparkle"`, `"star"`, `"power"`, `"restart"`, `"bolt"`, `"toggle"`, `"zoom_in"`, `"zoom_out"`, `"magnifier_off"`.
- **Colors (`color`):** `"amber"`, `"coral"`, `"red"`, `"teal"`, `"green"`, `"blue"`, `"violet"`, `"slate"`.

### 2.6 `pc.radio.set`

Sent by a phone to a PC that offers `pc.radios` to turn its Wi-Fi and/or
Bluetooth on or off (#636). Same permission as `pc.audio.set`: `pc_actions`
or `remote_input` on for that phone, else `DENIED`.

```
PcRadioSet = {
  wifi?:      bool,   // at least one of the two
  bluetooth?: bool,
}
```

The PC answers `ok` once the switch is made and sends `deck.state` with the
new values; `INTERNAL` when the system refused (Windows' radio access, or
NetworkManager's or BlueZ's policy on Linux). A phone asks before turning the
PC's Wi-Fi off, since it may be how it reaches that PC.

### 2.7 `deck.image`

A tile can show a picture the user chose on the PC instead of its icon
(#490). The layout names it by ID, and a phone asks for each picture it
doesn't have:

```
DeckImageGet = {
  id: text,                 // 32 lowercase hex digits
}

DeckImage = {               // the answer, t = "deck.image.data"
  id:  text,
  png: bytes,               // a PNG, at most 64 KiB and 256 x 256 pixels
}
```

A picture's ID is the first 16 bytes of the SHA-256 of its PNG, in lowercase
hex, so the same picture keeps its ID and a phone can keep it as long as a
tile names it. A phone checks that the PNG it gets hashes to the ID it asked
for and fits the limits; otherwise the tile keeps its icon. It drops the
pictures the PC's newest layout no longer names.

The PC answers only a phone it sends its layout to: `DENIED` when both
`remote_input` and `pc_actions` are off for it, `NOT_FOUND` for an ID it
doesn't have, `UNSUPPORTED` when it doesn't offer `deck.actions`, and
`BAD_MESSAGE` for an ID that isn't 32 hex digits. A PC that doesn't know
pictures never names one, and a phone that doesn't know them ignores the field
and shows the icon.

### 2.8 `pc.stats`

The Deck's first pages are a PC panel in the PhoneBox look: a clock, what
the PC is playing (the existing media state), and CPU/GPU/RAM/Ping cards,
then the busiest processes. The load numbers come from one reading per
request; nothing is sampled or sent in the background. A phone asks about
once a second only while a panel page is the Deck's current page and the
app is in the foreground.

```
PcStatsGet = {}             // the ask, t = "pc.stats"

PcStats = {                 // the answer, t = "pc.stats.data"
  cpu_percent?: float,      // whole-machine load 0-100; absent on the first reading
  cpu_name?: text,          // CPU model; absent where unreadable or from an older PC
  ping_ms?: float,          // internet ping the PC measured, latest probe, ms
  ping_avg_ms?: float,      // mean of recent successful probes, ms
  ping_loss_percent?: float,// recent probes lost, 0-100
  mem_total: uint,          // bytes
  mem_used: uint,           // bytes
  net_rx_bps?: uint,        // throughput since the previous reading
  net_tx_bps?: uint,
  gpu?: {
    name: text,
    vram_total: uint,       // dedicated video memory, bytes (0 when shared only)
    vram_used?: uint,       // absent when the driver doesn't say
    util_percent?: float,   // absent where measuring it is not cheap; never invented
  },
  process_count: uint,      // every process seen, before trimming
  processes: [              // busiest first, at most 30
    { pid: uint, name: text, cpu_percent?: float, mem_bytes: uint },
  ],
}
```

Percentages the PC could not measure yet (the first reading has no delta)
are absent rather than zero, and the phone shows a dash. The phone folds
same-name processes into one row (`Google Chrome +21`) and sorts by CPU or
memory locally. The Ping card is the provider/internet latency, measured
by the PC itself — a TCP connect to a stable anycast host (1.1.1.1:443,
then 8.8.8.8:53), at most once per 5 s and only while a panel page is
asking, on a side thread so a reading never waits for it; average and
loss cover the last 20 probes. It is never the phone↔PC link round trip:
a PC from before these fields sends no ping and the card reads a dash
until that PC updates. Our own process is named `Zorya` in the list
even though the binary still carries its pre-rename file name.

The PC answers only a phone it sends its layout to: `DENIED` when both
`remote_input` and `pc_actions` are off for it, `UNSUPPORTED` when it
doesn't offer `pc.stats`. An older PC never offers the capability, so a
new phone shows "update the PC" instead of asking; an older phone never
asks and ignores the capability.

### 2.9 `deck.show` and `deck.hide`

A paired PC asks the phone to open its Deck full screen now — the desk-panel
button in the PC app's phone controls — so nobody has to pick the phone up.
The same button toggles: while the phone reports its Deck open (§2.10), the
button is lit and tapping it again asks the phone to close that Deck:

```
DeckShow = {
  page?: text,   // "panel" | "processes" | "buttons" | "camera": land there
}               // the open ask, t = "deck.show"
DeckHide = {}               // the close ask, t = "deck.hide"
```

Only a phone that offers the `deck.show` capability is asked to open; an
older phone never offered it and the PC says its app doesn't support that
yet instead of asking into the void. The phone answers `ok` once it has
taken the ask and brings its Deck forward for that PC. The ask may name a
destination page — a security-camera motion alert asks for `"camera"`, so
the Deck opens on the live picture (with a temporary "motion detected"
banner over it), and an already-open Deck jumps to that page instead of
staying where it was. The page is optional both ways: an older PC sends
no field and the Deck opens where it would have anyway, an older phone
ignores the field and just opens the Deck, and a page outside the four
names sanitizes to no destination. No new capability gates the field: it
rides `deck.show`, and naming a page never fails the ask. Opening a screen is
changing what the phone shows, so the same per-device `toggles` switch that
covers `phone.toggle.set` covers this: off for that PC, the answer is
`DENIED`. Android may still refuse to bring a background app forward on
newer versions; the Deck then opens the next time the app comes to the front.

Closing is its own message and capability, never a flag on `deck.show`: an
older phone that knows `deck.show` but not `deck.hide` must never read a
close ask as "open". Only a phone that offers `deck.hide` is asked to close;
an older phone's Deck stays open until closed on the phone itself, and the
PC button stays lit from its §2.10 report — the PC never flips the button
on the ask, only on the phone's next report. The phone answers `ok` once it
has taken the ask and closes the standalone Deck for that PC (in Desk, it
leaves the Deck page for the clock page); closing then reports
`deck.open_state` closed like any other close. The same `toggles` switch
covers closing, for the same reason it covers opening. A close ask for a
Deck that isn't open is harmless: nothing changes.

### 2.10 `deck.open_state`

The phone tells a paired PC whether its Deck is open for that PC, and on
which page, so the PC can light its Deck button in the phone controls
and mirror the page:

```
DeckOpenState = {
  open: bool,
  page: text,   // "panel" | "processes" | "buttons" | "camera" while open, "" otherwise
}               // t = "deck.open_state", never answered
```

Sent when the Deck opens, closes, changes page, or the app leaves the
foreground (closed). Only a phone that offers the `deck.open_state`
capability sends it; an older phone never does and reads as closed on
the PC, and an older PC ignores the message. A page outside the four
names, or claimed while closed, sanitizes to `""`; an older PC doesn't
know `"camera"` and reads it as unknown, which only affects its Deck
button.

### 2.11 `pc.camera.frame`

A PC can show the phone one still at a time from a camera it can see — a
camera on the PC's own network, configured on the PC. The camera itself,
its address and any credentials for it stay on the PC; only the picture
crosses, and only when the phone asks. There is no stream and no
background polling: a phone asks while its camera page (or the panel
thumbnail, §2.1) is on screen and in the foreground, and stops when it
leaves.

```
PcCameraFrameGet = {}       // the ask, t = "pc.camera.frame"

PcCameraFrame = {           // the answer, t = "pc.camera.frame.data"
  jpeg:         bytes,      // one still, a JPEG (limits below)
  timestamp_ms: uint,       // when the PC fetched it, ms since the Unix epoch
}
```

The capability is the registration: a PC offers `pc.camera` **only while
it has a camera source registered** — a camera configured and ready to
fetch from. Configuring a camera while a phone is connected announces
the capability (`hello.update`); removing it withdraws it the same way.
A PC with no camera configured never offers it, so a new phone shows no
camera page for it instead of asking into the void; an older PC never
offers it either, and an older phone never asks and ignores the
capability. Adding `pc.camera` to an app's capability list without a
registered source announces nothing: the core settles this one from the
source alone.

A frame is at most **512 KiB** (524,288 bytes) and at most **4096 pixels
a side** by its own JPEG header; the PC scales a bigger camera picture
down before sending. Both sides check: the PC drops a frame outside the
limits (or not a JPEG, or cut short, or without a fetch time) instead of
sending it, and the phone drops one that arrives that way. The header is
read, not the pixels; whoever shows the picture still decodes it with
care. `timestamp_ms` is when the PC fetched the still, so the phone can
say how old the picture is rather than presenting a still as a live
feed.

The PC answers only a phone it sends its layout to: `DENIED` when both
`remote_input` and `pc_actions` are off for it, `UNSUPPORTED` when it
has no camera source registered, `BAD_MESSAGE` for a body that isn't the
empty ask, and `INTERNAL` when the camera didn't answer or answered
outside the limits — the capability was offered, so the phone retries
rather than saying "update the PC". Fetching happens on a side thread
with the usual request timeout; a camera source bounds its own wait
well inside that. The ask never goes over Bluetooth: half a megabyte
coming back is not a light message.

A PC that also offers `pc.camera.live` (§2.12) can stream the same
camera to the page and the panel thumbnail; the stills stay as the
fallback for older PCs and whenever the live stream can't run.

### 2.12 `pc.camera.stream.start` / `.stop` / `.keyframe` (live camera)

A PC with a camera configured can stream it live to the phone's camera
page (and its panel thumbnail) instead of answering stills one at a
time. The phone asks only while that surface is on screen and in the
foreground — never in the background — and stops the moment it
leaves. Nothing about the camera itself crosses: its address and any
credentials for it stay on the PC, exactly as with stills.

```
PcCameraStreamStart = {     // the ask, t = "pc.camera.stream.start"
  max_width?:  uint,        // widest picture the phone wants; absent = 1280
  max_height?: uint,        // tallest; absent = 720
  fps?:        uint,        // most frames per second, 1..=60; absent = 30
  bitrate?:    uint,        // most bits per second, 100000..=20000000; absent = 2500000
}

PcCameraStreamStop = {}     // t = "pc.camera.stream.stop"
PcCameraStreamKeyframe = {} // t = "pc.camera.stream.keyframe"
```

Every field of the ask is a ceiling, not a demand, and the ceilings
are how the phone says which surface is asking: a thumbnail-sized ask
(at most 640×360) gets the camera's sub-stream, a bigger ask its main
stream. The picture is the camera's own, never re-encoded, so its
actual size and rate are the camera's and may sit either side of the
ceilings; the stream's config says what is actually sent. An empty
ask takes the defaults. A second `start` from the same phone
replaces its stream (new ceilings, new data stream; the old one ends).

The PC answers `ok`, then opens a data stream to the phone — the
mirror/webcam pattern turned around — with stream header
`svc = "pc-camera"`, `op = "video"`, `v = 1`. The stream carries the
same video packets as mirroring (`u32 length || u8 kind || u64 pts ||
data`, length counting kind, pts and data, all big-endian):

- a **config packet** (`kind = 0`) first, and again whenever the
  format changes, whose data is a CBOR `PcCameraLiveConfig` (below);
- then one packet per **access unit**, Annex B H.264: `kind = 2`
  (keyframe) when it holds an IDR slice with SPS/PPS in band, so a
  decoder can start from any keyframe, and `kind = 1` otherwise. The
  header's `pts` is the access unit's presentation timestamp in
  microseconds on the PC's clock; only differences mean anything. A
  keyframe follows every config packet.

```
PcCameraLiveConfig = {      // a config packet's data, in CBOR
  codec:  text,             // "h264", the only codec in this version
  width:  uint,             // 16..=4096, and width*height <= 3840*2160
  height: uint,
  fps:    uint,             // 1..=60, the rate the PC is sending at most
  sps:    bytes,            // H.264 SPS, one raw NAL unit (no start code), <= 4096 bytes
  pps:    bytes,            // H.264 PPS, the same way
}
```

An access unit is at most **4 MiB**; a bigger one is dropped whole,
never split. The phone checks what arrives the same way it checks a
still: a config that isn't H.264 within the limits, or without a real
SPS (NAL type 7) and PPS (type 8), ends the stream; an access unit
that isn't Annex B, holds no coded slice, or whose keyframe flag
disagrees with its slices (IDR present exactly on keyframes, SPS/PPS
in band on them) is dropped, and the decoder asks for a keyframe when
it notices the gap. When the link falls behind, the PC drops frames
rather than delaying them — the next access unit it sends after a drop
is a keyframe — so the picture stays live instead of drifting behind.

`pc.camera.stream.keyframe` asks for that keyframe directly: the
phone's decoder lost sync (a dropped unit, a decoder reset) and the
next access unit must start fresh. It is never answered, and a PC with
no stream running for that phone ignores it.

`pc.camera.stream.stop` ends the stream: the PC stops feeding it and
closes the data stream, and the phone stops accepting it. Stopping is
always allowed — no stream running, Deck toggles off, it still answers
`ok` — because leaving the page must never fail to stop a camera. The
phone also ends its side when the page leaves the foreground, when the
session drops, and when the PC closes the stream; a stream that
arrives without a preceding `start` from this phone is refused, so the
camera can only ever run for a page that asked. Turning the Deck off
for a phone on the PC (`remote_input` and `pc_actions` both off) ends
its stream too.

The capability is the registration, as with stills: a PC offers
`pc.camera.live` **only while a camera is configured there and a live
source is registered for it**. Configuring one while a phone is
connected announces it (`hello.update`); removing the camera withdraws
it the same way and ends any stream. A PC with no camera configured
never offers it, an older PC never offers it, and an older phone never
asks and ignores it — in every one of those cases the camera page
keeps polling stills (§2.11), which is the whole fallback. A PC may
offer `pc.camera` without `pc.camera.live` (stills only); the live
source is registered alongside the stills source, never instead of it,
because the page and the thumbnail are gated on `pc.camera`.

Errors for `pc.camera.stream.start`:
- `BAD_MESSAGE` for a body that isn't the ask, or ceilings outside the
  ranges above.
- `UNSUPPORTED` when no live source is registered (no camera
  configured, or stills only) — the phone falls back to stills rather
  than retrying — and over Bluetooth, which carries no data streams.
- `DENIED` when both `remote_input` and `pc_actions` are off for the
  phone, the same permission as a still.
- `INTERNAL` when the camera didn't answer: the capability was
  offered, so the phone may retry the stream or fall back to stills.

Start and stop are handled in control-stream order, so a stop sent
after a start always lands after it.
