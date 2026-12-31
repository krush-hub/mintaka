// SPDX-License-Identifier: GPL-3.0-or-later
//! The security camera configured for the Deck, watched live on this PC:
//! the Home tile opens a window of its own (like the phone camera window)
//! showing the camera's main RTSP stream, decoded here.
//!
//! The pull is [`crate::pc_camera::rtsp`]'s, the same one the phone's live
//! page uses, so the access key stays on this PC exactly as it does there:
//! it is read from the Deck configuration in Rust, used only as the RTSP
//! Digest answer to the camera, and never reaches QML, a log line or a URL
//! anyone can see. Nothing is re-encoded: the camera's H.264 access units
//! go to the platform decoder the mirror and webcam already use
//! (`platform::h264`, Media Foundation on Windows) and its pictures to the
//! window's `VideoView` as BGRX. That makes the limits the RTSP client's:
//! H.264 only (an H.265 main stream ends the pull and the window's dot
//! stays red) and no audio (the audio track is never set up).
//!
//! The camera is contacted only while the window is open. Transient drops
//! reconnect inside the RTSP client; a fatal end (a refused key, a
//! non-H.264 stream, no decoder on this PC) leaves the window open with
//! its red dot, and opening it again from Home retries. Changing or
//! removing the camera in Deck > Camera restarts or closes the window, so
//! it never keeps showing a camera that is no longer the configured one.
//! The phone's Deck surfaces (camera page/thumbnail toggles) don't gate
//! this window: it is this PC watching its own camera.

use std::{
    ops::ControlFlow,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    time::{Duration, Instant},
};

use crate::{
    bridge::native::ffi,
    camera_window::Place,
    core_host, deck,
    pc_camera::{
        CameraConfig,
        rtsp::{self, AccessUnit, StreamFormat, StreamHandle, StreamKind, StreamState},
    },
    platform::h264::{Decoder, to_bgrx},
    state::Changes,
};

/// Stream key used by `VideoView` in `SecurityCameraWindow.qml`.
pub const STREAM: &str = "security-camera";

/// Access units queued for the decoder before the sink starts dropping
/// them (and waits for the next keyframe): about three seconds of a
/// 30 fps camera, so a decoder that falls behind sheds load instead of
/// growing a queue of stale pictures.
const MAX_QUEUED: usize = 90;
/// While catching up, a picture is still shown at least this often, so
/// the window never looks frozen on an old frame (the mirror's rule).
const SHOW_AT_LEAST_EVERY: Duration = Duration::from_millis(250);

/// Where the window stands, as QML reads it. `Live` means pictures are
/// being shown; everything else is the red dot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Closed,
    Connecting,
    Live,
    Ended,
}

impl Phase {
    pub fn as_str(self) -> &'static str {
        match self {
            Phase::Closed => "closed",
            Phase::Connecting => "connecting",
            Phase::Live => "live",
            Phase::Ended => "ended",
        }
    }
}

/// One thing for the decoder thread, tagged with the pull it belongs to
/// so a restarted stream never decodes the old camera's leftovers.
enum Item {
    Format {
        generation: u64,
        width: u32,
        height: u32,
    },
    Unit {
        generation: u64,
        keyframe: bool,
        annex_b: Vec<u8>,
    },
    /// The pull reconnected or ended: flush and wait for a keyframe.
    Reset {
        generation: u64,
    },
}

struct Viewer {
    phase: Phase,
    /// The running pull; dropping it stops the camera session.
    handle: Option<StreamHandle>,
    /// The configuration the running pull was started with, to notice a
    /// Deck edit under it. In memory only, like the Deck's own copy.
    config: Option<CameraConfig>,
    /// Bumped on every start/stop; stale sink callbacks check it.
    generation: u64,
    /// Loaded on first use.
    place: Option<Place>,
}

static VIEWER: Mutex<Viewer> =
    Mutex::new(Viewer { phase: Phase::Closed, handle: None, config: None, generation: 0, place: None });
/// Pictures are only decoded while the window can show them (not
/// minimized); the RTSP session itself stays up, units are dropped
/// before the decoder and the chain resumes at the next keyframe.
static WATCHING: AtomicBool = AtomicBool::new(true);
static GENERATION: AtomicU64 = AtomicU64::new(0);

fn with<T>(f: impl FnOnce(&mut Viewer) -> T) -> T {
    f(&mut VIEWER.lock().unwrap_or_else(|e| e.into_inner()))
}

fn changed() {
    core_host::host().hub.changed(Changes::SECURITY_CAMERA);
}

fn set_phase(generation: u64, phase: Phase) {
    let notify = with(|v| {
        if v.generation != generation || v.phase == phase {
            return false;
        }
        v.phase = phase;
        true
    });
    if notify {
        changed();
    }
}

pub fn phase() -> Phase {
    with(|v| v.phase)
}

pub fn is_open() -> bool {
    phase() != Phase::Closed
}

/// Whether a camera is configured on this PC (Deck > Camera). The key
/// itself is never part of the answer.
pub fn is_configured() -> bool {
    deck::active_camera_config().is_configured()
}

/// Opens the window and starts the pull. `false` when no camera is
/// configured — the caller sends the user to Deck > Camera instead.
/// Already open, this only says so (the bridge raises the window),
/// unless the pull ended for good, which opening again retries.
pub fn open() -> bool {
    let config = deck::active_camera_config();
    if !config.is_configured() {
        return false;
    }
    let restart = with(|v| v.phase == Phase::Ended || v.config.as_ref() != Some(&config));
    if is_open() && !restart {
        return true;
    }
    start(config);
    true
}

/// Closes the window and stops the pull.
pub fn close() {
    let handle = with(|v| {
        v.phase = Phase::Closed;
        v.config = None;
        v.generation += 1;
        GENERATION.store(v.generation, Ordering::SeqCst);
        v.handle.take()
    });
    drop(handle);
    ffi::video_clear(STREAM);
    changed();
}

/// The Deck configuration changed (saved, removed, or edited on disk):
/// an open window follows it instead of showing the old camera.
pub fn config_changed() {
    if !is_open() {
        return;
    }
    let config = deck::active_camera_config();
    if !config.is_configured() {
        close();
    } else if with(|v| v.config.as_ref() != Some(&config)) {
        start(config);
    }
}

/// Whether the window can show pictures right now (visible, not
/// minimized). See [`WATCHING`].
pub fn set_watching(on: bool) {
    WATCHING.store(on, Ordering::SeqCst);
}

fn start(config: CameraConfig) {
    let (items, receiver) = channel::<Item>();
    let waiting = Arc::new(AtomicUsize::new(0));
    let generation = with(|v| {
        v.phase = Phase::Connecting;
        v.config = Some(config.clone());
        v.generation += 1;
        GENERATION.store(v.generation, Ordering::SeqCst);
        // The old pull ends here; its sink callbacks are stale by
        // generation from now on.
        drop(v.handle.take());
        v.generation
    });
    ffi::video_clear(STREAM);
    changed();

    // The decoder lives on its own thread, as the mirror's and webcam's
    // do; it ends when the sink (its only sender) is dropped with the
    // pull, or when its generation is superseded.
    let decode_waiting = waiting.clone();
    let spawned = std::thread::Builder::new()
        .name("security-camera-decode".into())
        .spawn(move || decode(generation, &receiver, &decode_waiting));
    if let Err(error) = spawned {
        tracing::warn!(%error, "couldn't start the security camera decoder");
        set_phase(generation, Phase::Ended);
        return;
    }
    let sink = Sink { generation, items, waiting, have_format: false, dropping: false };
    match rtsp::start(&config, StreamKind::Page, sink) {
        Ok(handle) => {
            // Closed or restarted while the pull was starting: the
            // handle isn't kept, and dropping it stops the session.
            let mut handle = Some(handle);
            with(|v| {
                if v.generation == generation && v.phase != Phase::Closed {
                    v.handle = handle.take();
                }
            });
            drop(handle);
        }
        Err(error) => {
            // Configuration failures only (the camera itself reports
            // through the sink); the error names no key.
            tracing::warn!(%error, "the security camera stream didn't start");
            set_phase(generation, Phase::Ended);
        }
    }
}

/// The RTSP sink: access units to the decoder queue, state to the phase.
/// Called on the RTSP thread, so it only queues and returns.
struct Sink {
    generation: u64,
    items: Sender<Item>,
    waiting: Arc<AtomicUsize>,
    have_format: bool,
    /// Dropping units until the next keyframe (queue full, or the
    /// window minimized): the decoder's chain has a hole either way.
    dropping: bool,
}

impl Sink {
    fn current(&self) -> bool {
        GENERATION.load(Ordering::SeqCst) == self.generation
    }

    fn send(&self, item: Item) -> ControlFlow<()> {
        if self.items.send(item).is_err() {
            // The decoder thread is gone (no decoder on this PC): end
            // the pull instead of streaming into the void.
            return ControlFlow::Break(());
        }
        ControlFlow::Continue(())
    }
}

impl rtsp::AccessUnitSink for Sink {
    fn on_access_unit(&mut self, unit: AccessUnit) -> ControlFlow<()> {
        if !self.current() {
            return ControlFlow::Break(());
        }
        if !self.have_format {
            return ControlFlow::Continue(());
        }
        if !WATCHING.load(Ordering::SeqCst) || self.waiting.load(Ordering::Acquire) >= MAX_QUEUED {
            self.dropping = true;
        }
        if self.dropping && !unit.keyframe {
            return ControlFlow::Continue(());
        }
        self.dropping = false;
        self.waiting.fetch_add(1, Ordering::AcqRel);
        let flow = self.send(Item::Unit {
            generation: self.generation,
            keyframe: unit.keyframe,
            annex_b: unit.annex_b,
        });
        if flow.is_break() {
            self.waiting.fetch_sub(1, Ordering::AcqRel);
        }
        flow
    }

    fn on_format(&mut self, format: &StreamFormat) {
        if !self.current() {
            return;
        }
        self.have_format = true;
        self.dropping = true;
        let _ = self.send(Item::Format {
            generation: self.generation,
            width: format.width,
            height: format.height,
        });
    }

    fn on_state(&mut self, state: &StreamState) {
        if !self.current() {
            return;
        }
        match state {
            StreamState::Connecting | StreamState::Reconnecting { .. } => {
                self.have_format = false;
                self.dropping = true;
                let _ = self.send(Item::Reset { generation: self.generation });
                set_phase(self.generation, Phase::Connecting);
            }
            StreamState::Playing => {}
            StreamState::Ended { error } => {
                if let Some(error) = error {
                    // Fatal (a refused key, a non-H.264 stream): the
                    // window stays open, red dot, until reopened. The
                    // error names the codec/status, never the key.
                    tracing::warn!(%error, "the security camera stream ended");
                    set_phase(self.generation, Phase::Ended);
                }
            }
        }
    }
}

/// Whether a picture should be converted and shown, given how many
/// units still queue behind it and when one last showed (the mirror's
/// rule: decode every contiguous unit, convert only the newest).
fn should_show(queued: usize, since_shown: Duration) -> bool {
    queued == 0 || since_shown >= SHOW_AT_LEAST_EVERY
}

fn decode(generation: u64, items: &Receiver<Item>, waiting: &AtomicUsize) {
    let mut decoder = match Decoder::new_gpu("h264") {
        Ok(decoder) => decoder,
        Err(error) => {
            tracing::error!(%error, "no H.264 decoder for the security camera");
            set_phase(generation, Phase::Ended);
            return;
        }
    };
    tracing::info!(gpu = decoder.gpu_known(), "security camera decoder ready");
    let mut size = (0u32, 0u32);
    let mut need_keyframe = true;
    let mut last_shown = Instant::now();
    while let Ok(item) = items.recv() {
        if GENERATION.load(Ordering::SeqCst) != generation {
            return;
        }
        match item {
            Item::Format { generation: item_generation, width, height } => {
                if item_generation != generation {
                    continue;
                }
                if size != (0, 0) && size != (width, height) {
                    decoder.flush();
                }
                size = (width, height);
                need_keyframe = true;
            }
            Item::Reset { generation: item_generation } => {
                if item_generation != generation {
                    continue;
                }
                decoder.flush();
                need_keyframe = true;
            }
            Item::Unit { generation: item_generation, keyframe, annex_b } => {
                waiting.fetch_sub(1, Ordering::AcqRel);
                if item_generation != generation || (need_keyframe && !keyframe) {
                    continue;
                }
                need_keyframe = false;
                #[cfg(windows)]
                let decoded = decoder.decode_frames(&annex_b, 0);
                #[cfg(not(windows))]
                let decoded = decoder.decode(&annex_b, 0);
                let pictures = match decoded {
                    Ok(pictures) => pictures,
                    Err(error) => {
                        tracing::debug!(%error, "a security camera packet didn't decode");
                        decoder.flush();
                        need_keyframe = true;
                        continue;
                    }
                };
                let show = should_show(waiting.load(Ordering::Acquire), last_shown.elapsed());
                let Some(picture) = pictures.last().filter(|_| show) else {
                    continue;
                };
                #[cfg(windows)]
                let cpu_picture = match decoder.read_frame(picture) {
                    Ok(picture) => picture,
                    Err(error) => {
                        tracing::warn!(%error, "security camera frame readback failed");
                        decoder.flush();
                        need_keyframe = true;
                        continue;
                    }
                };
                #[cfg(windows)]
                let picture = &cpu_picture;
                let (w, h) = if size.0 > 0 { size } else { (picture.width, picture.height) };
                let (src_w, src_h) = (w.min(picture.width), h.min(picture.height));
                if src_w == 0 || src_h == 0 {
                    continue;
                }
                let bgrx = to_bgrx(picture, w, h);
                ffi::video_frame(STREAM, src_w, src_h, &bgrx);
                last_shown = Instant::now();
                set_phase(generation, Phase::Live);
            }
        }
    }
}

fn place_path() -> PathBuf {
    core_host::host().data_dir.join("security-camera-window.json")
}

fn load_place() -> Place {
    std::fs::read_to_string(place_path())
        .ok()
        .and_then(|s| serde_json::from_str::<Place>(&s).ok())
        .map(Place::checked)
        .unwrap_or_default()
}

/// The saved place, as JSON for the window (`x`, `y`, `width`, `height`,
/// `onTop`; `turn` is the phone camera window's and stays 0 here).
pub fn place_json() -> String {
    let place = with(|v| *v.place.get_or_insert_with(load_place));
    serde_json::to_string(&place).unwrap_or_default()
}

/// Keeps the window's place for the next time it opens, here and on disk.
pub fn save_place(place: Place) {
    let changed = with(|v| {
        let changed = v.place != Some(place);
        v.place = Some(place);
        changed
    });
    if !changed {
        return;
    }
    let path = place_path();
    let Ok(json) = serde_json::to_string_pretty(&place) else { return };
    let tmp = path.with_extension("json.tmp");
    if let Err(error) = std::fs::write(&tmp, json).and_then(|()| std::fs::rename(&tmp, &path)) {
        tracing::warn!(%error, "can't save the security camera window's place");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phases_read_as_the_window_expects() {
        assert_eq!(Phase::Closed.as_str(), "closed");
        assert_eq!(Phase::Connecting.as_str(), "connecting");
        assert_eq!(Phase::Live.as_str(), "live");
        assert_eq!(Phase::Ended.as_str(), "ended");
    }

    #[test]
    fn catching_up_shows_the_newest_and_never_looks_frozen() {
        assert!(should_show(0, Duration::ZERO));
        assert!(!should_show(5, Duration::from_millis(10)));
        assert!(should_show(5, SHOW_AT_LEAST_EVERY));
    }
}
