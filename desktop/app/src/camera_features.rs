// SPDX-License-Identifier: GPL-3.0-or-later
//! The security camera's features beyond the live picture: motion /
//! person / zone alerts from the Dahua event attach, an event history
//! with photos, continuous or motion-triggered recording to this PC,
//! quick snapshots, privacy mode (with optional hours), night vision,
//! listening and talking through the camera, and a second camera.
//!
//! Everything here is off until its toggle is turned on, and the
//! engine pieces (event stream, recorder, listener, talk) run only
//! while a consumer wants them, the active camera is configured, and
//! privacy is off. Nothing polls the camera in the background for its
//! own sake: the one supervisor tick reads `deck.json`'s mtime (the
//! primary camera lives there, owned by `crate::deck`), evaluates the
//! privacy schedule, and reconciles the engine against the toggles.
//!
//! State lives in `camera-features.json` in the data dir: the toggles
//! plus the second camera's host and its access key sealed with the
//! platform protector, exactly as the primary's is sealed in
//! `deck.json`. The clear key never reaches disk, a log, or QML:
//! [`second_camera_json`] and [`status_json`] carry no key material.
//! History, photos and recordings live under `camera/` in the data
//! dir (`events.jsonl`, `photos/`, `recordings/`), pruned by the
//! retention setting.
//!
//! Honesty rules, because a toggle that silently does nothing is
//! worse than no toggle: a capability the camera doesn't offer (no
//! smart-motion table, no IVS rule to move, no audio track, AAC-only
//! sound, a lens mask the firmware won't take) lands in
//! [`status_json`]'s `error` and the `personSupported` /
//! `zoneSupported` fields instead of being faked. Enabling motion /
//! person / zone asks the camera to turn its own detection on (a
//! partial `configManager` set, preserving the rest); turning a
//! toggle off does not turn the camera's detection off, because the
//! Mibo app may be relying on it — Zorya just stops listening.
//! Night vision off does go back to `Brightness` (auto), and privacy
//! off does release the lens mask, since Zorya set those.

mod dahua;
mod g711;

#[cfg(any(windows, target_os = "macos"))]
use std::net::TcpStream;
use std::{
    collections::{BTreeMap, VecDeque},
    io::{BufWriter, Read, Write},
    ops::ControlFlow,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc,
    },
    time::{Duration, Instant, SystemTime},
};

use serde::{Deserialize, Serialize};

use crate::pc_camera::{
    self, CameraConfig, CameraError,
    rtsp::{self, AccessUnit, AudioCodec, AudioPacket, StreamKind, StreamOptions, StreamState},
};
use dahua::EventKind;

/// The event attach this engine listens to: motion, smart-motion
/// human, and the IVS region/line rules, with a five-second heartbeat
/// so a dead stream is noticed instead of waited on forever.
const EVENT_PATH: &str = "/cgi-bin/eventManager.cgi?action=attach&codes=[VideoMotion,SmartMotionHuman,CrossRegionDetection,CrossLineDetection]&heartbeat=5";
/// The talk endpoint: G.711 A-law in, single-part.
#[cfg(any(windows, target_os = "macos"))]
const TALK_PATH: &str = "/cgi-bin/audio.cgi?action=postAudio&httptype=singlepart&channel=1";
/// Repeated starts of the same kind inside this window are one event.
const DEBOUNCE: Duration = Duration::from_secs(10);
/// No bytes (not even a heartbeat) for this long means the event
/// stream is dead and should be reopened.
const HEARTBEAT_TIMEOUT: Duration = Duration::from_secs(16);
/// One continuous recording segment before it rotates.
const SEGMENT_MAX: Duration = Duration::from_secs(10 * 60);
/// A segment also rotates past this size, whatever the clock says.
const SEGMENT_MAX_BYTES: u64 = 512 * 1024 * 1024;
/// Motion recording keeps this much picture from before the event.
const PRE_BUFFER: Duration = Duration::from_secs(10);
/// …and at most this many bytes of it, so a fat main stream can't
/// grow the ring without bound.
const PRE_BUFFER_MAX_BYTES: usize = 24 * 1024 * 1024;
/// Motion recording runs this long past the event's Stop.
const MOTION_TAIL: Duration = Duration::from_secs(30);
/// A motion window with no Stop (the camera lost it, or motion never
/// ends) is capped here from the last Start; the segment rotation
/// still applies inside it.
const MOTION_WINDOW_MAX: Duration = Duration::from_secs(180);
/// Recordings are pruned by age and by this total size, oldest first.
const RECORDINGS_MAX_BYTES: u64 = 20 * 1024 * 1024 * 1024;
/// The history keeps at most this many events, whatever retention says.
const EVENTS_MAX: usize = 5000;
/// How long one camera CGI exchange may take, whole.
const CGI_TIMEOUT: Duration = Duration::from_secs(6);

/// The camera feature toggles and their settings, as the Deck page
/// shows them. Serialized camelCase; every bool defaults off.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CameraFeatures {
    pub motion_alert: bool,
    pub person_alert: bool,
    pub zone_alert: bool,
    pub jump_to_camera: bool,
    pub alert_photo: bool,
    pub record_continuous: bool,
    pub record_motion: bool,
    pub quick_snapshot: bool,
    pub timeline: bool,
    pub listen_audio: bool,
    pub talk_audio: bool,
    pub privacy_mode: bool,
    pub night_vision: bool,
    pub history: bool,
    pub second_camera: bool,
    /// Days of history/photos/recordings to keep, 1..=90.
    pub retention_days: u32,
    /// The alert zone, permille of the picture (0..=1000).
    pub zone_x: u16,
    pub zone_y: u16,
    pub zone_w: u16,
    pub zone_h: u16,
    /// `"auto"`, `"color"` or `"blackwhite"`.
    pub night_mode: String,
    /// Privacy schedule, local hours 0..=23; both set or neither.
    pub privacy_start_hour: Option<u8>,
    pub privacy_end_hour: Option<u8>,
    /// Which camera is active: 1 (the Deck page's) or 2.
    pub active_camera: u8,
}

impl Default for CameraFeatures {
    fn default() -> CameraFeatures {
        CameraFeatures {
            motion_alert: false,
            person_alert: false,
            zone_alert: false,
            jump_to_camera: false,
            alert_photo: false,
            record_continuous: false,
            record_motion: false,
            quick_snapshot: false,
            timeline: false,
            listen_audio: false,
            talk_audio: false,
            privacy_mode: false,
            night_vision: false,
            history: false,
            second_camera: false,
            retention_days: 7,
            zone_x: 250,
            zone_y: 250,
            zone_w: 500,
            zone_h: 500,
            night_mode: "auto".into(),
            privacy_start_hour: None,
            privacy_end_hour: None,
            active_camera: 1,
        }
    }
}

impl CameraFeatures {
    /// Every value brought inside its range: a hand-edited or stale
    /// file must not put the engine somewhere the UI can't show.
    fn sanitize(&mut self) {
        self.retention_days = self.retention_days.clamp(1, 90);
        let (x, y, w, h) = clamp_zone(self.zone_x, self.zone_y, self.zone_w, self.zone_h);
        (self.zone_x, self.zone_y, self.zone_w, self.zone_h) = (x, y, w, h);
        if !matches!(self.night_mode.as_str(), "auto" | "color" | "blackwhite") {
            self.night_mode = "auto".into();
        }
        self.privacy_start_hour = self.privacy_start_hour.filter(|hour| *hour < 24);
        self.privacy_end_hour = self.privacy_end_hour.filter(|hour| *hour < 24);
        if self.active_camera != 2 {
            self.active_camera = 1;
        }
    }

    /// Whether anything wants the event stream running.
    fn wants_events(&self) -> bool {
        self.motion_alert
            || self.person_alert
            || self.zone_alert
            || self.jump_to_camera
            || self.alert_photo
            || self.history
            || self.record_motion
    }

    /// Whether the camera's own motion detection should be on: any
    /// consumer of motion events, not just the alert toggle.
    fn wants_motion_detect(&self) -> bool {
        self.motion_alert || self.jump_to_camera || self.alert_photo || self.history || self.record_motion
    }
}

/// A zone rectangle clamped inside the picture: origin within it, size
/// at least a sliver, never spilling past the far edge.
fn clamp_zone(x: u16, y: u16, w: u16, h: u16) -> (u16, u16, u16, u16) {
    let x = x.min(999);
    let y = y.min(999);
    let w = w.clamp(1, 1000 - x);
    let h = h.clamp(1, 1000 - y);
    (x, y, w, h)
}

/// `camera-features.json` as written. The second camera's key is here
/// only sealed; there is no field a clear key could land in.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct StoredFile {
    features: CameraFeatures,
    second_camera: StoredSecond,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct StoredSecond {
    host: String,
    access_key_protected: Option<String>,
}

/// Which camera an engine piece is bound to, for change detection.
/// Holds the key in memory only; never logged (no `Debug`).
#[derive(PartialEq)]
struct Bound {
    host: String,
    access_key: String,
    /// A mode word distinguishing e.g. continuous from motion-only.
    mode: &'static str,
}

impl Bound {
    fn of(config: &CameraConfig, mode: &'static str) -> Bound {
        Bound { host: config.host.clone(), access_key: config.access_key.clone(), mode }
    }
}

/// What the recorder's sink and the event thread share: whether to
/// write, and until when a motion window runs.
#[derive(Debug, Default)]
struct RecorderControl {
    continuous: AtomicBool,
    motion: AtomicBool,
    motion_until_ms: AtomicU64,
    writing: AtomicBool,
}

struct Inner {
    data_dir: Option<PathBuf>,
    features: CameraFeatures,
    /// Toggles changed before `init`: they win over the file.
    dirty_before_init: bool,
    second: CameraConfig,
    /// The primary camera, read from `deck.json` (owned by
    /// `crate::deck`) and refreshed when that file changes.
    primary: CameraConfig,
    deck_mtime: Option<SystemTime>,
    privacy_active: bool,
    listening: bool,
    last_event: String,
    last_event_at_ms: u64,
    person_supported: Option<bool>,
    zone_supported: Option<bool>,
    /// Honest failures by area ("events", "person", "record", …),
    /// joined into the status `error`.
    errors: BTreeMap<&'static str, String>,
    listen_wanted: bool,
    talk_wanted: bool,
    listen_active: bool,
    talk_active: bool,
    /// Last heard loudness, 0..=1 (proof of sound; not in the status
    /// contract, kept for whoever wires a meter later).
    #[allow(dead_code)]
    audio_level: f32,
    event_stop: Option<Arc<AtomicBool>>,
    event_bound: Option<Bound>,
    recorder: Option<rtsp::StreamHandle>,
    recorder_bound: Option<Bound>,
    recorder_control: Arc<RecorderControl>,
    listener: Option<rtsp::StreamHandle>,
    listener_bound: Option<Bound>,
    talk_stop: Option<Arc<AtomicBool>>,
    talk_bound: Option<Bound>,
    /// The camera-config signature last applied (or being applied).
    applied: Option<String>,
    applied_at: Option<Instant>,
    /// Night vision was pushed to the camera and not yet handed back.
    night_applied: bool,
    supervisor_started: bool,
    last_prune_ms: u64,
    seq: u64,
}

impl Default for Inner {
    fn default() -> Inner {
        Inner {
            data_dir: None,
            features: CameraFeatures::default(),
            dirty_before_init: false,
            second: CameraConfig::default(),
            primary: CameraConfig::default(),
            deck_mtime: None,
            privacy_active: false,
            listening: false,
            last_event: String::new(),
            last_event_at_ms: 0,
            person_supported: None,
            zone_supported: None,
            errors: BTreeMap::new(),
            listen_wanted: false,
            talk_wanted: false,
            listen_active: false,
            talk_active: false,
            audio_level: 0.0,
            event_stop: None,
            event_bound: None,
            recorder: None,
            recorder_bound: None,
            recorder_control: Arc::new(RecorderControl::default()),
            listener: None,
            listener_bound: None,
            talk_stop: None,
            talk_bound: None,
            applied: None,
            applied_at: None,
            night_applied: false,
            supervisor_started: false,
            last_prune_ms: 0,
            seq: 0,
        }
    }
}

impl Inner {
    /// The camera the engine should use right now.
    fn active(&self) -> CameraConfig {
        active_config_of(&self.features, &self.second, self.primary.clone())
    }

    fn set_error(&mut self, area: &'static str, error: Option<String>) {
        match error {
            Some(error) => {
                self.errors.insert(area, error);
            }
            None => {
                self.errors.remove(area);
            }
        }
    }
}

fn active_config_of(features: &CameraFeatures, second: &CameraConfig, primary: CameraConfig) -> CameraConfig {
    if features.active_camera == 2 && second.is_configured() { second.clone() } else { primary }
}

type AlertHandler = Arc<dyn Fn(&str) + Send + Sync>;
type ChangeHandler = Arc<dyn Fn() + Send + Sync>;

struct Shared {
    inner: Mutex<Inner>,
    alert_handler: Mutex<Option<AlertHandler>>,
    change_handler: Mutex<Option<ChangeHandler>>,
}

fn shared() -> &'static Shared {
    static SHARED: OnceLock<Shared> = OnceLock::new();
    SHARED.get_or_init(|| Shared {
        inner: Mutex::new(Inner::default()),
        alert_handler: Mutex::new(None),
        change_handler: Mutex::new(None),
    })
}

fn lock() -> std::sync::MutexGuard<'static, Inner> {
    shared().inner.lock().unwrap_or_else(|e| e.into_inner())
}

/// Tells whoever wired the change handler that features or status
/// moved. Called with no lock held.
fn notify_change() {
    let handler = shared().change_handler.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some(handler) = handler {
        handler();
    }
}

fn set_error(area: &'static str, error: Option<String>) {
    let changed = {
        let mut inner = lock();
        let before = inner.errors.get(area).cloned();
        inner.set_error(area, error);
        inner.errors.get(area).cloned() != before
    };
    if changed {
        notify_change();
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|since| since.as_millis() as u64)
        .unwrap_or_default()
}

/// The local hour, 0..=23, through the platform's UTC offset.
fn local_hour() -> u8 {
    let now = now_ms() as i64;
    let local = now + crate::platform::local_offset_ms(now);
    (local.div_euclid(3_600_000).rem_euclid(24)) as u8
}

/// Whether `hour` is inside a privacy window. Equal start and end is
/// an empty window (never), not a whole day; a window may wrap
/// midnight (22 -> 7).
fn in_privacy_window(start: Option<u8>, end: Option<u8>, hour: u8) -> bool {
    match (start, end) {
        (Some(start), Some(end)) if start < end => hour >= start && hour < end,
        (Some(start), Some(end)) if start > end => hour >= start || hour < end,
        _ => false,
    }
}

fn privacy_now(features: &CameraFeatures) -> bool {
    features.privacy_mode
        || in_privacy_window(features.privacy_start_hour, features.privacy_end_hour, local_hour())
}

/// Loads `camera-features.json` from `data_dir`, reads the primary
/// camera out of `deck.json` beside it, starts the supervisor tick,
/// and brings the engine up to match the toggles. Safe to call again
/// (a changed data dir is picked up; the supervisor starts once).
pub fn init(data_dir: &Path) {
    {
        let mut inner = lock();
        inner.data_dir = Some(data_dir.to_path_buf());
        if !inner.dirty_before_init {
            let stored = load_stored(data_dir);
            inner.features = stored.features;
            inner.features.sanitize();
            inner.second = second_from_stored(&stored.second_camera);
        }
        inner.listen_wanted = inner.features.listen_audio;
        inner.talk_wanted = inner.features.talk_audio;
        refresh_primary(&mut inner, true);
        if !inner.supervisor_started {
            inner.supervisor_started = true;
            let spawned = std::thread::Builder::new().name("camera-features".into()).spawn(supervisor);
            if spawned.is_err() {
                inner.supervisor_started = false;
                tracing::warn!("could not start the camera features supervisor");
            }
        }
    }
    tracing::info!(configured = lock().active().is_configured(), "camera features engine up");
    reconcile();
    spawn_prune();
    notify_change();
}

/// The toggles as they stand.
pub fn features() -> CameraFeatures {
    lock().features.clone()
}

/// Whether privacy is in force right now, by toggle or by schedule:
/// the gate the live picture and snapshots must also respect.
pub fn privacy_active() -> bool {
    privacy_now(&lock().features)
}

/// Sets one bool toggle by name — camelCase (`"motionAlert"`) or
/// snake_case (`"motion_alert"`); an unknown name is ignored with a
/// log line, never a panic. Listen/talk toggles also start/stop the
/// sound itself.
pub fn set_feature(key: &str, on: bool) {
    tracing::info!(key, on, "camera feature toggle");
    {
        let mut inner = lock();
        let f = &mut inner.features;
        match key {
            "motionAlert" | "motion_alert" => f.motion_alert = on,
            "personAlert" | "person_alert" => f.person_alert = on,
            "zoneAlert" | "zone_alert" => f.zone_alert = on,
            "jumpToCamera" | "jump_to_camera" => f.jump_to_camera = on,
            "alertPhoto" | "alert_photo" => f.alert_photo = on,
            "recordContinuous" | "record_continuous" => f.record_continuous = on,
            "recordMotion" | "record_motion" => f.record_motion = on,
            "quickSnapshot" | "quick_snapshot" => f.quick_snapshot = on,
            "timeline" => f.timeline = on,
            "listenAudio" | "listen_audio" => {
                f.listen_audio = on;
                inner.listen_wanted = on;
            }
            "talkAudio" | "talk_audio" => {
                f.talk_audio = on;
                inner.talk_wanted = on;
            }
            "privacyMode" | "privacy_mode" => f.privacy_mode = on,
            "nightVision" | "night_vision" => f.night_vision = on,
            "history" => f.history = on,
            "secondCamera" | "second_camera" => f.second_camera = on,
            _ => {
                tracing::warn!(key, "unknown camera feature toggle");
                return;
            }
        }
        mark_dirty(&mut inner);
        persist(&mut inner);
    }
    reconcile();
    notify_change();
}

/// Days of history/photos/recordings to keep (clamped 1..=90);
/// pruning runs right away, not at the next tick.
pub fn set_retention_days(days: u32) {
    {
        let mut inner = lock();
        inner.features.retention_days = days.clamp(1, 90);
        mark_dirty(&mut inner);
        persist(&mut inner);
    }
    spawn_prune();
    notify_change();
}

/// The alert zone, permille of the picture; clamped inside it. When
/// the camera has an IVS rule, its region is moved to match.
pub fn set_zone(x: u16, y: u16, w: u16, h: u16) {
    {
        let mut inner = lock();
        let (x, y, w, h) = clamp_zone(x, y, w, h);
        inner.features.zone_x = x;
        inner.features.zone_y = y;
        inner.features.zone_w = w;
        inner.features.zone_h = h;
        mark_dirty(&mut inner);
        persist(&mut inner);
    }
    reconcile();
    notify_change();
}

/// `"auto"`, `"color"` or `"blackwhite"`; anything else is ignored.
pub fn set_night_mode(mode: &str) {
    if !matches!(mode, "auto" | "color" | "blackwhite") {
        tracing::warn!(mode, "unknown camera night mode");
        return;
    }
    {
        let mut inner = lock();
        inner.features.night_mode = mode.to_owned();
        mark_dirty(&mut inner);
        persist(&mut inner);
    }
    reconcile();
    notify_change();
}

/// The privacy schedule in local hours; either side `None` (or an
/// hour past 23) clears that side, and the window needs both.
pub fn set_privacy_hours(start: Option<u8>, end: Option<u8>) {
    {
        let mut inner = lock();
        inner.features.privacy_start_hour = start.filter(|hour| *hour < 24);
        inner.features.privacy_end_hour = end.filter(|hour| *hour < 24);
        mark_dirty(&mut inner);
        persist(&mut inner);
    }
    reconcile();
    notify_change();
}

/// Saves the second camera. An empty `key` keeps the saved one when
/// the host is unchanged (the page never receives the key back, so
/// its field starts empty); with nothing saved, an empty key is
/// `NotConfigured`. The key is sealed before it touches disk.
pub fn save_second_camera(host: &str, key: &str) -> Result<(), CameraError> {
    let mut camera = {
        let inner = lock();
        let mut camera = inner.second.clone();
        camera.host = host.to_owned();
        if !key.is_empty() {
            camera.access_key = key.to_owned();
            camera.sealed_key = None;
        }
        camera
    };
    camera = camera.validated()?;
    {
        let mut inner = lock();
        inner.second = camera;
        inner.features.second_camera = true;
        mark_dirty(&mut inner);
        persist(&mut inner);
    }
    reconcile();
    notify_change();
    Ok(())
}

/// Forgets the second camera; if it was active, the primary takes over.
pub fn clear_second_camera() {
    {
        let mut inner = lock();
        inner.second = CameraConfig::default();
        if inner.features.active_camera == 2 {
            inner.features.active_camera = 1;
        }
        mark_dirty(&mut inner);
        persist(&mut inner);
    }
    reconcile();
    notify_change();
}

/// Picks the active camera: 1 or 2 (anything else is ignored). Camera
/// 2 with nothing saved falls back to the primary, and the status
/// says so, rather than pointing the engine at nothing.
pub fn set_active_camera(camera: u8) {
    if !matches!(camera, 1 | 2) {
        return;
    }
    {
        let mut inner = lock();
        inner.features.active_camera = camera;
        mark_dirty(&mut inner);
        persist(&mut inner);
    }
    reconcile();
    notify_change();
}

/// The camera to use given the primary from `deck.json`: the second
/// when it is active and configured, else the primary as passed.
pub fn active_config(primary: CameraConfig) -> CameraConfig {
    let inner = lock();
    active_config_of(&inner.features, &inner.second, primary)
}

/// The second camera for the page: `{host, configured, hasKey}` —
/// never the key.
pub fn second_camera_json() -> serde_json::Value {
    let inner = lock();
    serde_json::json!({
        "host": inner.second.host,
        "configured": inner.second.is_configured(),
        "hasKey": !inner.second.access_key.is_empty(),
    })
}

/// Where the engine stands: `{listening, lastEvent, lastEventAtMs,
/// recording, error, personSupported, zoneSupported, privacyActive,
/// talkActive, listenActive}`. `personSupported`/`zoneSupported` are
/// `null` until the camera has been asked.
pub fn status_json() -> serde_json::Value {
    let inner = lock();
    serde_json::json!({
        "configured": inner.active().is_configured(),
        "supervisorAlive": inner.supervisor_started,
        "listening": inner.listening,
        "lastEvent": inner.last_event,
        "lastEventAtMs": inner.last_event_at_ms,
        "recording": inner.recorder_control.writing.load(Ordering::SeqCst),
        "error": inner.errors.values().cloned().collect::<Vec<_>>().join("; "),
        "personSupported": inner.person_supported,
        "zoneSupported": inner.zone_supported,
        "privacyActive": privacy_now(&inner.features),
        "talkActive": inner.talk_active,
        "listenActive": inner.listen_active,
    })
}

/// The alert callback: called with `"motion"`, `"person"` or
/// `"zone"` on a valid event Start while `jump_to_camera` is on (the
/// caller shows the camera page). Called off the event thread's lock,
/// on that thread.
pub fn set_alert_handler(handler: AlertHandler) {
    *shared().alert_handler.lock().unwrap_or_else(|e| e.into_inner()) = Some(handler);
}

/// The change callback: features or status moved; re-read them.
pub fn set_change_handler(handler: ChangeHandler) {
    *shared().change_handler.lock().unwrap_or_else(|e| e.into_inner()) = Some(handler);
}

/// Starts or stops listening to the camera's sound on this PC. Syncs
/// the `listen_audio` toggle, so the page and the engine agree.
pub fn set_listen(on: bool) {
    {
        let mut inner = lock();
        inner.listen_wanted = on;
        inner.features.listen_audio = on;
        mark_dirty(&mut inner);
        persist(&mut inner);
    }
    reconcile();
    notify_change();
}

/// Starts or stops talking through the camera (this PC's microphone,
/// G.711 A-law to the camera's talk endpoint). Syncs the
/// `talk_audio` toggle. On a platform with no microphone capture in
/// Zorya yet (Linux), the status error says so instead of faking it.
pub fn set_talk(on: bool) {
    {
        let mut inner = lock();
        inner.talk_wanted = on;
        inner.features.talk_audio = on;
        mark_dirty(&mut inner);
        persist(&mut inner);
    }
    reconcile();
    notify_change();
}

fn mark_dirty(inner: &mut Inner) {
    if inner.data_dir.is_none() {
        inner.dirty_before_init = true;
    }
}

/// Writes `camera-features.json` (atomically, via a temp file). The
/// second camera's key goes in sealed or not at all.
fn persist(inner: &mut Inner) {
    let Some(data_dir) = &inner.data_dir else { return };
    let sealed = if inner.second.access_key.is_empty() {
        None
    } else {
        match inner.second.sealed_key.clone().or_else(|| pc_camera::seal_key(&inner.second.access_key)) {
            Some(sealed) => Some(sealed),
            None => {
                tracing::warn!("could not seal the second camera's key; not saving it");
                None
            }
        }
    };
    let stored = StoredFile {
        features: inner.features.clone(),
        second_camera: StoredSecond { host: inner.second.host.clone(), access_key_protected: sealed },
    };
    let Ok(text) = serde_json::to_string_pretty(&stored) else { return };
    let path = data_dir.join("camera-features.json");
    let tmp = data_dir.join("camera-features.json.tmp");
    // A failed save must not be silent: the toggle would work now and
    // quietly revert at the next start.
    let saved = std::fs::write(&tmp, text).and_then(|()| std::fs::rename(&tmp, &path));
    match saved {
        Ok(()) => inner.set_error("persist", None),
        Err(error) => {
            tracing::warn!(%error, "could not save camera feature toggles");
            inner.set_error(
                "persist",
                Some(format!("não foi possível salvar os interruptores da câmera: {error}")),
            );
        }
    }
}

fn load_stored(data_dir: &Path) -> StoredFile {
    let Ok(text) = std::fs::read_to_string(data_dir.join("camera-features.json")) else {
        return StoredFile::default();
    };
    match serde_json::from_str(&text) {
        Ok(stored) => stored,
        Err(error) => {
            tracing::warn!(%error, "camera-features.json unreadable; toggles start off");
            StoredFile::default()
        }
    }
}

fn second_from_stored(stored: &StoredSecond) -> CameraConfig {
    let (access_key, sealed_key) = match &stored.access_key_protected {
        Some(sealed) if !sealed.is_empty() => {
            (pc_camera::unseal_key(sealed).unwrap_or_default(), Some(sealed.clone()))
        }
        _ => (String::new(), None),
    };
    CameraConfig { host: stored.host.trim().to_owned(), access_key, sealed_key }
}

/// Re-reads the primary camera from `deck.json` when that file moved.
/// The Deck page owns it; this engine only borrows it.
fn refresh_primary(inner: &mut Inner, force: bool) {
    let Some(data_dir) = &inner.data_dir else { return };
    let path = data_dir.join("deck.json");
    let mtime = std::fs::metadata(&path).and_then(|meta| meta.modified()).ok();
    if !force && mtime == inner.deck_mtime {
        return;
    }
    inner.deck_mtime = mtime;
    if let Ok(text) = std::fs::read_to_string(&path) {
        inner.primary = CameraConfig::from_deck_json(&text);
    }
}

/// The supervisor tick: privacy schedule, `deck.json` edits, hourly
/// pruning, and a slow retry of camera settings that failed. One
/// second is plenty; nothing here talks to the camera directly.
fn supervisor() {
    loop {
        std::thread::sleep(Duration::from_secs(1));
        {
            let mut inner = lock();
            refresh_primary(&mut inner, false);
            // A failed camera-settings push is retried every five
            // minutes, not every tick: the camera may be rebooting,
            // and hammering it helps nobody.
            let config_failed = ["motion", "person", "zone", "night", "privacy"]
                .iter()
                .any(|area| inner.errors.contains_key(area));
            if config_failed && inner.applied_at.is_some_and(|at| at.elapsed() > Duration::from_secs(300)) {
                inner.applied = None;
            }
            if now_ms().saturating_sub(inner.last_prune_ms) > 3_600_000 && inner.last_prune_ms != 0 {
                drop(inner);
                spawn_prune();
            }
        }
        reconcile();
    }
}

/// Brings the engine pieces in line with the toggles, the active
/// camera and privacy: starts what should run, stops what shouldn't,
/// and pushes camera settings when they changed. Cheap when nothing
/// changed (the supervisor calls it every tick).
fn reconcile() {
    let mut apply: Option<(String, CameraConfig, CameraFeatures, bool, bool)> = None;
    let changed = {
        let mut inner = lock();
        let features = inner.features.clone();
        let privacy = privacy_now(&features);
        let mut changed = inner.privacy_active != privacy;
        inner.privacy_active = privacy;
        let config = inner.active();
        let configured = config.is_configured();
        let live = configured && !privacy;

        // A consumer with no camera to consume from is worth one
        // honest line, not silence.
        let any_consumer =
            features.wants_events() || features.record_continuous || inner.listen_wanted || inner.talk_wanted;
        let config_error = if features.active_camera == 2 && !inner.second.is_configured() {
            Some("segunda câmera ativa sem configuração; usando a principal".to_owned())
        } else if any_consumer && !configured {
            Some("câmera não configurada".to_owned())
        } else {
            None
        };
        if inner.errors.get("config") != config_error.as_ref() {
            inner.set_error("config", config_error);
            changed = true;
        }

        // Events.
        let want_events = (live && features.wants_events()).then(|| Bound::of(&config, "events"));
        if inner.event_bound != want_events {
            changed = true;
            if let Some(stop) = inner.event_stop.take() {
                stop.store(true, Ordering::SeqCst);
            }
            inner.listening = false;
            if want_events.is_some() {
                let stop = Arc::new(AtomicBool::new(false));
                let thread_stop = stop.clone();
                let thread_config = config.clone();
                let camera_no = features.active_camera;
                let spawned = std::thread::Builder::new()
                    .name("camera-events".into())
                    .spawn(move || event_thread(thread_config, camera_no, &thread_stop));
                match spawned {
                    Ok(_) => inner.event_stop = Some(stop),
                    Err(_) => inner.set_error("events", Some("não foi possível iniciar os alertas".into())),
                }
            } else {
                inner.set_error("events", None);
            }
            inner.event_bound = want_events;
        }

        // Recording: one RTSP main-stream pull while either recording
        // toggle is on. Motion-only still pulls (into the pre-buffer
        // ring) so the seconds before an event are kept; the sink
        // decides what reaches disk.
        let record_mode = if features.record_continuous {
            "continuous"
        } else if features.record_motion {
            "motion"
        } else {
            ""
        };
        let want_recorder = (live && !record_mode.is_empty()).then(|| Bound::of(&config, record_mode));
        inner.recorder_control.continuous.store(features.record_continuous, Ordering::SeqCst);
        inner.recorder_control.motion.store(features.record_motion, Ordering::SeqCst);
        if inner.recorder_bound != want_recorder {
            changed = true;
            inner.recorder = None; // dropping the handle stops the stream
            inner.recorder_control.writing.store(false, Ordering::SeqCst);
            if want_recorder.is_some() {
                match start_recorder(&inner, &config) {
                    Ok(handle) => inner.recorder = Some(handle),
                    Err(error) => inner.set_error("record", Some(error)),
                }
            } else {
                inner.set_error("record", None);
            }
            inner.recorder_bound = want_recorder;
        }

        // Listening: the sub-stream with its audio track (the picture
        // is discarded; the sub-stream is the cheap pull).
        let want_listener = (live && inner.listen_wanted).then(|| Bound::of(&config, "listen"));
        if inner.listener_bound != want_listener {
            changed = true;
            inner.listener = None;
            inner.listen_active = false;
            if want_listener.is_some() {
                match start_listener(&config) {
                    Ok(handle) => inner.listener = Some(handle),
                    Err(error) => inner.set_error("listen", Some(error)),
                }
            } else {
                inner.set_error("listen", None);
            }
            inner.listener_bound = want_listener;
        }

        // Talking.
        let want_talk = (live && inner.talk_wanted).then(|| Bound::of(&config, "talk"));
        if inner.talk_bound != want_talk {
            changed = true;
            if let Some(stop) = inner.talk_stop.take() {
                stop.store(true, Ordering::SeqCst);
            }
            inner.talk_active = false;
            if want_talk.is_some() {
                let stop = Arc::new(AtomicBool::new(false));
                let thread_stop = stop.clone();
                let thread_config = config.clone();
                let spawned = std::thread::Builder::new()
                    .name("camera-talk".into())
                    .spawn(move || talk_thread(thread_config, &thread_stop));
                match spawned {
                    Ok(_) => inner.talk_stop = Some(stop),
                    Err(_) => inner.set_error("talk", Some("não foi possível iniciar a conversa".into())),
                }
            } else {
                inner.set_error("talk", None);
            }
            inner.talk_bound = want_talk;
        }

        // Camera settings (detection enables, zone region, night
        // mode, lens mask) when their signature moved.
        if configured {
            let signature = apply_signature(&config, &features, privacy);
            if inner.applied.as_deref() != Some(&signature) {
                inner.applied = Some(signature.clone());
                inner.applied_at = Some(Instant::now());
                apply = Some((signature, config, features, privacy, inner.night_applied));
            }
        }
        changed
    };
    if let Some((_, config, features, privacy, night_was_applied)) = apply {
        let spawned = std::thread::Builder::new()
            .name("camera-config".into())
            .spawn(move || apply_camera_config(&config, &features, privacy, night_was_applied));
        if spawned.is_err() {
            lock().applied = None;
        }
    }
    if changed {
        notify_change();
    }
}

/// What the camera-settings push depends on, as one comparable string.
/// Holds the key in memory only; never logged.
fn apply_signature(config: &CameraConfig, f: &CameraFeatures, privacy: bool) -> String {
    format!(
        "{}|{}|privacy={privacy}|motion={}|person={}|zone={}|{}x{}+{}+{}|night={}/{}",
        config.host,
        config.access_key,
        f.wants_motion_detect(),
        f.person_alert,
        f.zone_alert,
        f.zone_x,
        f.zone_y,
        f.zone_w,
        f.zone_h,
        f.night_vision,
        f.night_mode,
    )
}

/// Pushes the settings the toggles imply to the camera itself, on its
/// own thread (each CGI exchange can take seconds). Every step is
/// read-before-write and partial: only the keys named here are set,
/// the rest of the camera's configuration is preserved. Failures land
/// in the status, area by area; a capability the camera doesn't have
/// is recorded as unsupported, not retried into existence.
fn apply_camera_config(
    config: &CameraConfig,
    features: &CameraFeatures,
    privacy: bool,
    night_was_applied: bool,
) {
    // Privacy first, and alone: while it is on, nothing else should
    // be asking the camera for anything.
    if privacy {
        match cgi_get(config, "LeLensMask") {
            Ok(text) if dahua::config_has_table(&text, "LeLensMask") => {
                let result = cgi_set(config, "LeLensMask[0].Enable=true");
                set_error("privacy", result.err());
            }
            Ok(_) => set_error(
                "privacy",
                Some(
                    "a câmera não expõe máscara de lente (LeLensMask); a privacidade vale só no Zorya".into(),
                ),
            ),
            Err(error) => {
                set_error("privacy", Some(format!("não foi possível fechar a lente da câmera: {error}")))
            }
        }
        return;
    }
    // Privacy off: release a lens mask we may have set. A camera
    // without the table has nothing to release and stays silent.
    if let Ok(text) = cgi_get(config, "LeLensMask")
        && dahua::config_has_table(&text, "LeLensMask")
        && dahua::config_value(&text, "LeLensMask[0].Enable") == Some("true")
    {
        let result = cgi_set(config, "LeLensMask[0].Enable=false");
        set_error("privacy", result.err());
    } else {
        set_error("privacy", None);
    }

    if features.wants_motion_detect() {
        let result = ensure_enabled(config, "MotionDetect", "MotionDetect[0].Enable");
        set_error("motion", result.err());
    } else {
        set_error("motion", None);
    }

    if features.person_alert {
        match cgi_get(config, "SmartMotionDetect") {
            Ok(text) if dahua::config_has_table(&text, "SmartMotionDetect") => {
                lock().person_supported = Some(true);
                // Enable, and name the object type these firmwares
                // gate human detection behind; if the combined set is
                // refused, the plain enable still counts.
                let combined = cgi_set(
                    config,
                    "SmartMotionDetect[0].Enable=true&SmartMotionDetect[0].ObjectTypes[0]=Human",
                );
                let result = match combined {
                    Ok(()) => Ok(()),
                    Err(_) => cgi_set(config, "SmartMotionDetect[0].Enable=true"),
                };
                set_error("person", result.err());
            }
            Ok(_) => {
                lock().person_supported = Some(false);
                set_error(
                    "person",
                    Some("esta câmera não oferece detecção de pessoa (SmartMotionDetect)".into()),
                );
            }
            Err(error) => {
                lock().person_supported = Some(false);
                set_error("person", Some(format!("detecção de pessoa indisponível: {error}")));
            }
        }
    } else {
        set_error("person", None);
    }

    if features.zone_alert {
        match cgi_get(config, "VideoAnalyseRule") {
            Ok(text) => match dahua::find_zone_rule(&text) {
                Some(rule) => {
                    lock().zone_supported = Some(true);
                    let points = dahua::zone_points(
                        features.zone_x,
                        features.zone_y,
                        features.zone_w,
                        features.zone_h,
                    );
                    // A region rule takes the four corners; a line
                    // rule takes two points, the rectangle's diagonal.
                    let count = if rule.rule_type == "CrossLineDetection" { 2 } else { 4 };
                    let picks: Vec<(u32, u32)> =
                        if count == 2 { vec![points[0], points[2]] } else { points.to_vec() };
                    let mut params = format!("VideoAnalyseRule[{}][{}].Enable=true", rule.channel, rule.rule);
                    for (index, (x, y)) in picks.iter().enumerate() {
                        params.push_str(&format!(
                            "&VideoAnalyseRule[{}][{}].DetectRegion[{index}][0]={x}&VideoAnalyseRule[{}][{}].DetectRegion[{index}][1]={y}",
                            rule.channel, rule.rule, rule.channel, rule.rule
                        ));
                    }
                    let result = cgi_set(config, &params);
                    set_error("zone", result.err());
                }
                None => {
                    lock().zone_supported = Some(false);
                    set_error(
                        "zone",
                        Some(
                            "a câmera não tem regra de zona (CrossRegion/CrossLine) configurada; crie uma no app Mibo ou na página da câmera — o retângulo fica guardado para quando houver"
                                .into(),
                        ),
                    );
                }
            },
            Err(error) => {
                lock().zone_supported = Some(false);
                set_error("zone", Some(format!("zona indisponível: {error}")));
            }
        }
    } else {
        set_error("zone", None);
    }

    // Night vision: pushed while on, handed back to auto once when it
    // goes off, and otherwise left alone (the Mibo app may own it).
    if features.night_vision || night_was_applied {
        let mode = if !features.night_vision {
            "Brightness"
        } else {
            match features.night_mode.as_str() {
                "color" => "Color",
                "blackwhite" => "BlackWhite",
                _ => "Brightness",
            }
        };
        let result = cgi_get(config, "VideoInDayNight").and_then(|text| {
            if dahua::config_has_table(&text, "VideoInDayNight") {
                cgi_set(config, &format!("VideoInDayNight[0][0].Mode={mode}"))
            } else {
                Err("a câmera não expõe o modo dia/noite (VideoInDayNight)".into())
            }
        });
        if result.is_ok() {
            lock().night_applied = features.night_vision;
        }
        set_error("night", result.err());
    } else {
        set_error("night", None);
    }
    notify_change();
}

/// `configManager.cgi?action=getConfig&name=…` as text.
fn cgi_get(config: &CameraConfig, name: &str) -> Result<String, String> {
    let path = format!("/cgi-bin/configManager.cgi?action=getConfig&name={name}");
    let response = pc_camera::cgi_request(config, "GET", &path, None, &[], CGI_TIMEOUT)
        .map_err(|error| error.to_string())?;
    match response.status {
        200 => Ok(String::from_utf8_lossy(&response.body).into_owned()),
        401 | 403 => Err("a câmera recusou a chave de acesso".into()),
        404 => Err(format!("a câmera não tem {name}")),
        status => Err(format!("a câmera respondeu HTTP {status}")),
    }
}

/// `configManager.cgi?action=setConfig&…`, checked: these firmwares
/// answer a refused set with HTTP 200 and an error body, so the body
/// has to say OK.
fn cgi_set(config: &CameraConfig, params: &str) -> Result<(), String> {
    let path = format!("/cgi-bin/configManager.cgi?action=setConfig&{params}");
    let response = pc_camera::cgi_request(config, "GET", &path, None, &[], CGI_TIMEOUT)
        .map_err(|error| error.to_string())?;
    let body = String::from_utf8_lossy(&response.body);
    match response.status {
        200 if body.trim_start().starts_with("OK") => Ok(()),
        200 => Err(format!("a câmera recusou o ajuste: {}", body.trim())),
        401 | 403 => Err("a câmera recusou a chave de acesso".into()),
        status => Err(format!("a câmera respondeu HTTP {status}")),
    }
}

/// Turns a detection table on if it is off, preserving everything
/// else in it. A missing table is an honest error.
fn ensure_enabled(config: &CameraConfig, table: &str, enable_key: &str) -> Result<(), String> {
    let text = cgi_get(config, table)?;
    if !dahua::config_has_table(&text, table) {
        return Err(format!("a câmera não oferece {table}"));
    }
    if dahua::config_value(&text, enable_key) == Some("true") {
        return Ok(());
    }
    cgi_set(config, &format!("{enable_key}=true"))
}

/// The event attach, held open while a consumer wants it: parse
/// parts, debounce, and hand starts to [`handle_event_start`].
/// Reconnects with backoff; a refused key backs off longest (the
/// supervisor restarts this thread at once when the key changes).
fn event_thread(config: CameraConfig, camera_no: u8, stop: &AtomicBool) {
    let mut backoff = Duration::from_secs(1);
    let mut last_start: BTreeMap<&'static str, Instant> = BTreeMap::new();
    let mut active: Vec<EventKind> = Vec::new();
    while !stop.load(Ordering::SeqCst) {
        match pc_camera::cgi_open_stream(&config, EVENT_PATH, CGI_TIMEOUT) {
            Ok(mut stream) => {
                {
                    let mut inner = lock();
                    inner.listening = true;
                    inner.set_error("events", None);
                }
                notify_change();
                tracing::debug!(content_type = %stream.content_type, "camera event stream open");
                backoff = Duration::from_secs(1);
                let outcome =
                    read_events(&mut stream, stop, &config, camera_no, &mut last_start, &mut active);
                {
                    let mut inner = lock();
                    inner.listening = false;
                    if !stop.load(Ordering::SeqCst) {
                        inner.set_error("events", Some(outcome));
                    }
                }
                notify_change();
            }
            Err(error) => {
                let message = match error {
                    CameraError::Unauthorized => {
                        backoff = Duration::from_secs(60);
                        "a câmera recusou a chave de acesso aos eventos".to_owned()
                    }
                    CameraError::NotFound => {
                        backoff = Duration::from_secs(60);
                        "a câmera não oferece o fluxo de eventos".to_owned()
                    }
                    other => format!("eventos indisponíveis: {other}"),
                };
                set_error("events", Some(message));
            }
        }
        sleep_unless_stopped(backoff, stop);
        backoff = (backoff * 2).min(Duration::from_secs(30));
    }
}

/// Reads one attach stream until it dies or `stop` is set; returns
/// why it ended, in words for the status.
fn read_events(
    stream: &mut pc_camera::CgiStream,
    stop: &AtomicBool,
    config: &CameraConfig,
    camera_no: u8,
    last_start: &mut BTreeMap<&'static str, Instant>,
    active: &mut Vec<EventKind>,
) -> String {
    let mut decoder = dahua::ChunkedDecoder::new();
    let mut text = String::new();
    let mut last_bytes = Instant::now();
    let mut pending = std::mem::take(&mut stream.buffered);
    loop {
        if stop.load(Ordering::SeqCst) {
            return "parado".into();
        }
        if !pending.is_empty() {
            last_bytes = Instant::now();
            let body = if stream.chunked {
                match decoder.feed(&pending) {
                    Some(body) => body,
                    None => return "o fluxo de eventos da câmera quebrou".into(),
                }
            } else {
                std::mem::take(&mut pending)
            };
            pending.clear();
            text.push_str(&String::from_utf8_lossy(&body));
            // Whole lines only; a part's Code line is what matters,
            // boundaries and heartbeats parse to nothing.
            while let Some(end) = text.find('\n') {
                let line: String = text.drain(..=end).collect();
                if let Some(event) = dahua::parse_event(line.trim()) {
                    handle_event(event, config, camera_no, last_start, active);
                }
            }
            if text.len() > 64 * 1024 {
                text.clear(); // no newline in 64 KB is not an event part
            }
            if stream.chunked && decoder.is_done() {
                return "a câmera encerrou o fluxo de eventos".into();
            }
            continue;
        }
        let mut chunk = [0u8; 4096];
        match stream.stream.read(&mut chunk) {
            Ok(0) => return "a câmera encerrou o fluxo de eventos".into(),
            Ok(read) => pending.extend_from_slice(&chunk[..read]),
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::WouldBlock
                        | std::io::ErrorKind::TimedOut
                        | std::io::ErrorKind::Interrupted
                ) =>
            {
                if last_bytes.elapsed() > HEARTBEAT_TIMEOUT {
                    return "a câmera parou de enviar eventos (sem heartbeat)".into();
                }
            }
            Err(_) => return "a conexão de eventos com a câmera caiu".into(),
        }
    }
}

/// One event from the camera, start or stop.
fn handle_event(
    event: dahua::CameraEvent,
    config: &CameraConfig,
    camera_no: u8,
    last_start: &mut BTreeMap<&'static str, Instant>,
    active: &mut Vec<EventKind>,
) {
    let features = features();
    if privacy_now(&features) {
        return;
    }
    let kind_on = match event.kind {
        EventKind::Motion => features.motion_alert,
        EventKind::Person => features.person_alert,
        EventKind::Zone => features.zone_alert,
    };
    let accepted = kind_on
        || features.history
        || features.record_motion
        || features.jump_to_camera
        || features.alert_photo;
    if !accepted {
        return;
    }
    if !event.started {
        if active.contains(&event.kind) {
            active.retain(|kind| *kind != event.kind);
            if features.record_motion && active.is_empty() {
                extend_motion_window(MOTION_TAIL);
            }
        }
        return;
    }
    if !active.contains(&event.kind) {
        active.push(event.kind);
    }
    if features.record_motion {
        extend_motion_window(MOTION_WINDOW_MAX);
    }
    // Debounce: a start repeated inside the window is the same event
    // still going (the motion window above still extends).
    let now = Instant::now();
    if last_start.get(event.kind.as_str()).is_some_and(|last| now.duration_since(*last) < DEBOUNCE) {
        return;
    }
    last_start.insert(event.kind.as_str(), now);

    {
        let mut inner = lock();
        inner.last_event = event.kind.as_str().to_owned();
        inner.last_event_at_ms = now_ms();
    }
    notify_change();

    if features.jump_to_camera {
        let handler = shared().alert_handler.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some(handler) = handler {
            handler(event.kind.as_str());
        }
    }

    if features.history || features.alert_photo || kind_on {
        let config = config.clone();
        let kind = event.kind;
        let want_photo = features.alert_photo || features.history;
        let _ = std::thread::Builder::new()
            .name("camera-event-photo".into())
            .spawn(move || record_history(&config, camera_no, kind, want_photo));
    }
}

/// Keeps motion recording writing until at least `span` from now.
fn extend_motion_window(span: Duration) {
    let until = now_ms() + span.as_millis() as u64;
    let control = lock().recorder_control.clone();
    control.motion_until_ms.fetch_max(until, Ordering::SeqCst);
}

/// One history entry, with its photo when asked: the snapshot fetch
/// can take seconds, so it never happens on the event thread.
fn record_history(config: &CameraConfig, camera_no: u8, kind: EventKind, want_photo: bool) {
    let at_ms = now_ms();
    let (data_dir, seq) = {
        let mut inner = lock();
        inner.seq += 1;
        (inner.data_dir.clone(), inner.seq)
    };
    let Some(data_dir) = data_dir else { return };
    let mut photo = String::new();
    if want_photo {
        match pc_camera::fetch_snapshot_jpeg(config) {
            Ok(jpeg) => {
                let name = format!("event-{at_ms}-{}-{seq}.jpg", kind.as_str());
                let dir = data_dir.join("camera").join("photos");
                if std::fs::create_dir_all(&dir).is_ok() && std::fs::write(dir.join(&name), &jpeg).is_ok() {
                    photo = name;
                }
            }
            Err(error) => {
                tracing::warn!(%error, "could not fetch the event photo");
            }
        }
    }
    let dir = data_dir.join("camera");
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let entry = serde_json::json!({
        "id": format!("{at_ms}-{seq}"),
        "atMs": at_ms,
        "kind": kind.as_str(),
        "camera": camera_no,
        "photo": photo,
    });
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("events.jsonl"))
        && writeln!(file, "{entry}").is_ok()
    {
        notify_change();
    }
}

/// The event history, newest first: `[{id, atMs, kind, camera,
/// photoUrl}]`, `photoUrl` a `file:` URL or empty.
pub fn events_json(limit: usize) -> serde_json::Value {
    let inner = lock();
    let Some(data_dir) = &inner.data_dir else {
        return serde_json::json!([]);
    };
    let photos = data_dir.join("camera").join("photos");
    let entries = read_history(&data_dir.join("camera").join("events.jsonl"));
    let limit = limit.clamp(1, 500);
    serde_json::Value::Array(
        entries
            .iter()
            .rev()
            .take(limit)
            .map(|entry| {
                let photo = entry.get("photo").and_then(|p| p.as_str()).unwrap_or_default();
                serde_json::json!({
                    "id": entry.get("id").cloned().unwrap_or_default(),
                    "atMs": entry.get("atMs").cloned().unwrap_or_default(),
                    "kind": entry.get("kind").cloned().unwrap_or_default(),
                    "camera": entry.get("camera").cloned().unwrap_or(serde_json::json!(1)),
                    "photoUrl": if photo.is_empty() {
                        String::new()
                    } else {
                        file_url(&photos.join(photo))
                    },
                })
            })
            .collect(),
    )
}

fn read_history(path: &Path) -> Vec<serde_json::Value> {
    std::fs::read_to_string(path)
        .map(|text| text.lines().filter_map(|line| serde_json::from_str(line).ok()).collect())
        .unwrap_or_default()
}

/// The recordings on disk, newest first: `[{id, startMs, endMs,
/// kind, path, bytes}]` with `path` a `file:` URL to the Annex-B
/// H.264 segment. This plus opening the file is the timeline.
pub fn recordings_json(limit: usize) -> serde_json::Value {
    let inner = lock();
    let Some(data_dir) = &inner.data_dir else {
        return serde_json::json!([]);
    };
    let dir = data_dir.join("camera").join("recordings");
    let mut segments = read_segments(&dir);
    segments.sort_by_key(|segment| std::cmp::Reverse(segment.start_ms));
    let limit = limit.clamp(1, 500);
    serde_json::Value::Array(
        segments
            .iter()
            .take(limit)
            .map(|segment| {
                serde_json::json!({
                    "id": segment.id,
                    "startMs": segment.start_ms,
                    "endMs": segment.end_ms,
                    "kind": segment.kind,
                    "path": file_url(&dir.join(&segment.file)),
                    "bytes": segment.bytes(&dir),
                })
            })
            .collect(),
    )
}

/// One recording segment's sidecar.
#[derive(Debug, Clone)]
struct Segment {
    id: String,
    start_ms: u64,
    end_ms: u64,
    kind: String,
    file: String,
    sidecar_bytes: u64,
    camera: u8,
}

impl Segment {
    /// The segment's size: the file's own, since a segment still
    /// being written outgrows its sidecar.
    fn bytes(&self, dir: &Path) -> u64 {
        std::fs::metadata(dir.join(&self.file)).map(|meta| meta.len()).unwrap_or(self.sidecar_bytes)
    }

    fn sidecar_json(&self) -> serde_json::Value {
        serde_json::json!({
            "id": self.id,
            "startMs": self.start_ms,
            "endMs": self.end_ms,
            "kind": self.kind,
            "file": self.file,
            "bytes": self.sidecar_bytes,
            "camera": self.camera,
        })
    }
}

fn read_segments(dir: &Path) -> Vec<Segment> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "json"))
        .filter_map(|entry| {
            let text = std::fs::read_to_string(entry.path()).ok()?;
            let value: serde_json::Value = serde_json::from_str(&text).ok()?;
            Some(Segment {
                id: value.get("id")?.as_str()?.to_owned(),
                start_ms: value.get("startMs")?.as_u64()?,
                end_ms: value.get("endMs").and_then(|v| v.as_u64()).unwrap_or_default(),
                kind: value.get("kind").and_then(|v| v.as_str()).unwrap_or("continuous").to_owned(),
                file: value.get("file")?.as_str()?.to_owned(),
                sidecar_bytes: value.get("bytes").and_then(|v| v.as_u64()).unwrap_or_default(),
                camera: value.get("camera").and_then(|v| v.as_u64()).unwrap_or(1) as u8,
            })
        })
        .collect()
}

/// A quick photo from the active camera, saved under
/// `camera/photos/`; returns its `file:` URL. Blocking (the fetch
/// takes what it takes) — call it off the UI thread. Privacy refuses
/// it, whatever the toggle says; the `quick_snapshot` toggle itself
/// gates the button, not this call, since asking is the intent.
pub fn take_snapshot() -> Result<String, String> {
    let (config, data_dir, seq) = {
        let mut inner = lock();
        if privacy_now(&inner.features) {
            return Err("a privacidade está ativa".into());
        }
        inner.seq += 1;
        (inner.active(), inner.data_dir.clone(), inner.seq)
    };
    let data_dir = data_dir.ok_or("o motor da câmera não foi iniciado")?;
    if !config.is_configured() {
        return Err("câmera não configurada".into());
    }
    let jpeg = pc_camera::fetch_snapshot_jpeg(&config).map_err(|error| error.to_string())?;
    let dir = data_dir.join("camera").join("photos");
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    let path = dir.join(format!("photo-{}-{seq}.jpg", now_ms()));
    std::fs::write(&path, &jpeg).map_err(|error| error.to_string())?;
    notify_change();
    Ok(file_url(&path))
}

/// A `file:` URL for a local path, percent-encoded where it must be
/// (spaces, `#`, non-ASCII), Windows drive and all.
fn file_url(path: &Path) -> String {
    let mut text = path.to_string_lossy().replace('\\', "/");
    if !text.starts_with('/') {
        text = format!("/{text}");
    }
    let mut url = String::from("file://");
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'.' | b'_' | b'~' | b'-' | b':' => {
                url.push(byte as char)
            }
            _ => url.push_str(&format!("%{byte:02X}")),
        }
    }
    url
}

fn sleep_unless_stopped(delay: Duration, stop: &AtomicBool) {
    let deadline = Instant::now() + delay;
    while Instant::now() < deadline {
        if stop.load(Ordering::SeqCst) {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Starts the recorder's RTSP pull (main stream). The sink writes
/// Annex-B H.264 segments under `camera/recordings/` with a JSON
/// sidecar each; see [`RecorderSink`].
fn start_recorder(inner: &Inner, config: &CameraConfig) -> Result<rtsp::StreamHandle, String> {
    let data_dir = inner.data_dir.clone().ok_or("o motor da câmera não foi iniciado")?;
    let sink = RecorderSink {
        control: inner.recorder_control.clone(),
        dir: data_dir.join("camera").join("recordings"),
        camera: inner.features.active_camera,
        writer: None,
        ring: VecDeque::new(),
        ring_bytes: 0,
    };
    rtsp::start(config, StreamKind::Page, sink).map_err(|error| error.to_string())
}

/// One open segment being written.
struct SegmentWriter {
    file: BufWriter<std::fs::File>,
    segment: Segment,
    dir: PathBuf,
}

impl SegmentWriter {
    fn open(dir: &Path, camera: u8, kind: &str, start_ms: u64) -> std::io::Result<SegmentWriter> {
        std::fs::create_dir_all(dir)?;
        let file_name = format!("{start_ms}-{kind}.h264");
        let file = std::fs::File::create(dir.join(&file_name))?;
        let segment = Segment {
            id: format!("{start_ms}-{kind}"),
            start_ms,
            end_ms: start_ms,
            kind: kind.to_owned(),
            file: file_name,
            sidecar_bytes: 0,
            camera,
        };
        // The sidecar exists from the first byte, so a crash or a
        // killed app still leaves a listed (if short) recording.
        write_sidecar(dir, &segment);
        Ok(SegmentWriter { file: BufWriter::new(file), segment, dir: dir.to_path_buf() })
    }

    fn write(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        self.file.write_all(bytes)?;
        self.segment.sidecar_bytes += bytes.len() as u64;
        Ok(())
    }

    fn close(mut self, end_ms: u64) {
        let _ = self.file.flush();
        self.segment.end_ms = end_ms.max(self.segment.start_ms);
        write_sidecar(&self.dir, &self.segment);
    }
}

fn write_sidecar(dir: &Path, segment: &Segment) {
    let path = dir.join(format!("{}.json", segment.id));
    let _ = std::fs::write(path, segment.sidecar_json().to_string());
}

/// The recorder: continuous segments rotating every ten minutes, or
/// motion windows with a pre-event ring. Writing always starts at a
/// keyframe, so every segment decodes from its first byte. A disk
/// failure is reported once and writing pauses for a minute rather
/// than erroring per frame.
struct RecorderSink {
    control: Arc<RecorderControl>,
    dir: PathBuf,
    camera: u8,
    writer: Option<SegmentWriter>,
    /// Recent access units for the motion pre-buffer:
    /// (received_ms, keyframe, annex_b).
    ring: VecDeque<(u64, bool, Vec<u8>)>,
    ring_bytes: usize,
}

impl RecorderSink {
    fn close_writer(&mut self, end_ms: u64) {
        if let Some(writer) = self.writer.take() {
            writer.close(end_ms);
        }
        self.control.writing.store(false, Ordering::SeqCst);
    }

    fn fail(&mut self, error: &std::io::Error) {
        self.close_writer(now_ms());
        set_error("record", Some(format!("gravação interrompida: {error}")));
    }
}

impl rtsp::AccessUnitSink for RecorderSink {
    fn on_access_unit(&mut self, unit: AccessUnit) -> ControlFlow<()> {
        let now = if unit.received_at_ms > 0 { unit.received_at_ms } else { now_ms() };
        let continuous = self.control.continuous.load(Ordering::SeqCst);
        let motion = self.control.motion.load(Ordering::SeqCst);
        let in_window = now < self.control.motion_until_ms.load(Ordering::SeqCst);
        let want_write = continuous || (motion && in_window);
        let kind = if continuous { "continuous" } else { "motion" };

        if want_write {
            // Rotate at a keyframe once the segment is old or fat.
            let rotate = self.writer.as_ref().is_some_and(|writer| {
                unit.keyframe
                    && (now.saturating_sub(writer.segment.start_ms) >= SEGMENT_MAX.as_millis() as u64
                        || writer.segment.sidecar_bytes >= SEGMENT_MAX_BYTES)
            });
            if rotate {
                self.close_writer(now);
            }
            if self.writer.is_none() {
                // Start from the pre-buffer's last keyframe when there
                // is one (motion), else wait for a keyframe live.
                let buffered: Vec<Vec<u8>> = if motion && !continuous {
                    match self.ring.iter().rposition(|(_, keyframe, _)| *keyframe) {
                        Some(at) => self.ring.iter().skip(at).map(|(_, _, bytes)| bytes.clone()).collect(),
                        None => Vec::new(),
                    }
                } else {
                    Vec::new()
                };
                if !buffered.is_empty() || unit.keyframe {
                    match SegmentWriter::open(&self.dir, self.camera, kind, now) {
                        Ok(mut writer) => {
                            let mut failed = None;
                            for bytes in &buffered {
                                if let Err(error) = writer.write(bytes) {
                                    failed = Some(error);
                                    break;
                                }
                            }
                            self.writer = Some(writer);
                            if let Some(error) = failed {
                                self.fail(&error);
                            } else {
                                set_error("record", None);
                            }
                        }
                        Err(error) => self.fail(&error),
                    }
                }
            }
            if let Some(writer) = &mut self.writer
                && let Err(error) = writer.write(&unit.annex_b)
            {
                self.fail(&error);
            }
            self.control.writing.store(self.writer.is_some(), Ordering::SeqCst);
        } else if self.writer.is_some() {
            self.close_writer(now);
        }

        // The pre-buffer ring, kept only while motion recording is on
        // (continuous already has everything on disk).
        if motion && !continuous {
            self.ring_bytes += unit.annex_b.len();
            self.ring.push_back((now, unit.keyframe, unit.annex_b));
            while self.ring.len() > 1
                && (now.saturating_sub(self.ring.front().map(|(at, _, _)| *at).unwrap_or(now))
                    > PRE_BUFFER.as_millis() as u64
                    || self.ring_bytes > PRE_BUFFER_MAX_BYTES)
            {
                if let Some((_, _, bytes)) = self.ring.pop_front() {
                    self.ring_bytes -= bytes.len();
                }
            }
        } else if !self.ring.is_empty() {
            self.ring.clear();
            self.ring_bytes = 0;
        }
        ControlFlow::Continue(())
    }

    fn on_state(&mut self, state: &StreamState) {
        match state {
            StreamState::Playing => set_error("record", None),
            StreamState::Reconnecting { error, .. } => {
                self.close_writer(now_ms());
                set_error("record", Some(format!("gravação reconectando: {error}")));
            }
            StreamState::Ended { error } => {
                self.close_writer(now_ms());
                if let Some(error) = error {
                    set_error("record", Some(format!("gravação encerrada: {error}")));
                }
            }
            StreamState::Connecting => {}
        }
    }
}

impl Drop for RecorderSink {
    fn drop(&mut self) {
        self.close_writer(now_ms());
    }
}

/// Starts listening: the sub-stream pull with its audio track. The
/// picture units are discarded by the sink; only sound is kept.
fn start_listener(config: &CameraConfig) -> Result<rtsp::StreamHandle, String> {
    let options = StreamOptions { want_audio: true, ..StreamOptions::default() };
    rtsp::start_with_options(config, StreamKind::Thumbnail, options, ListenSink::default())
        .map_err(|error| error.to_string())
}

/// Camera sound to this PC's speakers: G.711 decoded to PCM and
/// pushed to the platform player (the same one a mirrored phone's
/// sound uses). No audio track, or AAC-only, ends the pull with the
/// reason in the status — silence is never dressed up as listening.
#[derive(Default)]
struct ListenSink {
    player: Option<crate::platform::audio_out::Player>,
    codec: Option<AudioCodec>,
    dead: bool,
}

impl rtsp::AccessUnitSink for ListenSink {
    fn on_access_unit(&mut self, _unit: AccessUnit) -> ControlFlow<()> {
        if self.dead { ControlFlow::Break(()) } else { ControlFlow::Continue(()) }
    }

    fn on_audio_track(&mut self, codec: Option<AudioCodec>, _rate: u32, _channels: u16) {
        self.codec = codec;
        match codec {
            Some(AudioCodec::Pcma) | Some(AudioCodec::Pcmu) => set_error("listen", None),
            Some(AudioCodec::Aac) => {
                self.dead = true;
                set_error(
                    "listen",
                    Some("o som desta câmera é AAC, que o Zorya ainda não decodifica".into()),
                );
            }
            None => {
                self.dead = true;
                set_error(
                    "listen",
                    Some("a câmera não oferece faixa de áudio no RTSP (ative o áudio no app Mibo)".into()),
                );
            }
        }
    }

    fn on_audio(&mut self, packet: AudioPacket) {
        let pcm = match packet.codec {
            AudioCodec::Pcma => g711::alaw_to_pcm(&packet.payload),
            AudioCodec::Pcmu => g711::ulaw_to_pcm(&packet.payload),
            AudioCodec::Aac => return,
        };
        if self.player.is_none() {
            match crate::platform::audio_out::Player::start(packet.sample_rate, packet.channels.max(1)) {
                Ok(player) => self.player = Some(player),
                Err(error) => {
                    self.dead = true;
                    set_error("listen", Some(format!("sem saída de som neste PC: {error}")));
                    return;
                }
            }
        }
        if let Some(player) = &self.player {
            player.push(pcm.clone());
        }
        let level = g711::pcm_level(&pcm);
        let mut inner = lock();
        inner.audio_level = level;
        if !inner.listen_active {
            inner.listen_active = true;
            drop(inner);
            notify_change();
        }
    }

    fn on_state(&mut self, state: &StreamState) {
        match state {
            StreamState::Reconnecting { error, .. } if !self.dead => {
                set_error("listen", Some(format!("som reconectando: {error}")));
            }
            StreamState::Ended { error } => {
                let was = {
                    let mut inner = lock();
                    let was = inner.listen_active;
                    inner.listen_active = false;
                    was
                };
                if let Some(error) = error
                    && !self.dead
                {
                    set_error("listen", Some(format!("som encerrado: {error}")));
                }
                if was {
                    notify_change();
                }
            }
            _ => {}
        }
    }
}

/// Talking through the camera: this PC's microphone at 8 kHz, encoded
/// G.711 A-law, streamed chunked to the talk endpoint. The camera may
/// answer at once (a refused key, no talk support) or only at the
/// end; an early error head ends the session with the reason shown.
/// Platforms without microphone capture in Zorya (Linux today) say so.
fn talk_thread(config: CameraConfig, stop: &AtomicBool) {
    let (pcm_tx, pcm_rx) = mpsc::channel::<Vec<u8>>();
    #[cfg(any(windows, target_os = "macos"))]
    let recorder = match crate::platform::audio_in::Recorder::start(None, 8000, move |pcm| {
        let _ = pcm_tx.send(pcm);
    }) {
        Ok(recorder) => recorder,
        Err(error) => {
            set_error("talk", Some(format!("microfone indisponível: {error}")));
            return;
        }
    };
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = (config, stop, pcm_tx, pcm_rx);
        set_error(
            "talk",
            Some("falar pela câmera precisa da captura de microfone, que o Zorya ainda não tem nesta plataforma".into()),
        );
    }
    #[cfg(any(windows, target_os = "macos"))]
    {
        let mut stream =
            match pc_camera::cgi_open_post_stream(&config, TALK_PATH, "Audio/G.711A", CGI_TIMEOUT) {
                Ok(stream) => stream,
                Err(error) => {
                    set_error("talk", Some(format!("não foi possível falar pela câmera: {error}")));
                    return;
                }
            };
        {
            let mut inner = lock();
            inner.talk_active = true;
            inner.set_error("talk", None);
        }
        notify_change();
        let mut failure: Option<String> = None;
        let mut carry: Vec<u8> = Vec::new();
        while !stop.load(Ordering::SeqCst) {
            match pcm_rx.recv_timeout(Duration::from_millis(100)) {
                Ok(pcm) => carry.extend_from_slice(&pcm),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    failure = Some("o microfone parou".into());
                    break;
                }
            }
            // 20 ms frames (160 samples), the size talk endpoints pace by.
            while carry.len() >= 320 {
                let frame: Vec<u8> = carry.drain(..320).collect();
                let alaw = g711::pcm_to_alaw(&frame);
                if write_chunk(&mut stream, &alaw).is_err() {
                    failure = Some("a câmera encerrou a conversa".into());
                    break;
                }
            }
            if failure.is_some() {
                break;
            }
            // An early answer is an error (success answers at the
            // end, if at all): a refused key must not look like talk.
            if let Some(status) = early_response_status(&mut stream)
                && status >= 400
            {
                failure = Some(match status {
                    401 | 403 => "a câmera recusou a chave de acesso para falar".into(),
                    404 => "esta câmera não oferece o canal de fala (audio.cgi)".into(),
                    other => format!("a câmera respondeu HTTP {other} ao falar"),
                });
                break;
            }
        }
        let _ = stream.write_all(b"0\r\n\r\n");
        drop(recorder);
        {
            let mut inner = lock();
            inner.talk_active = false;
            if let Some(failure) = failure {
                inner.set_error("talk", Some(failure));
            }
        }
        notify_change();
    }
}

/// One chunked-transfer frame.
#[cfg(any(windows, target_os = "macos"))]
fn write_chunk(stream: &mut TcpStream, bytes: &[u8]) -> std::io::Result<()> {
    write!(stream, "{:x}\r\n", bytes.len())?;
    stream.write_all(bytes)?;
    stream.write_all(b"\r\n")
}

/// The status of a response head that already arrived, if any. The
/// socket's short read timeout makes this a poll, not a wait.
#[cfg(any(windows, target_os = "macos"))]
fn early_response_status(stream: &mut TcpStream) -> Option<u16> {
    let mut buf = [0u8; 512];
    match stream.read(&mut buf) {
        Ok(0) => Some(0),
        Ok(read) => {
            let text = String::from_utf8_lossy(&buf[..read]);
            text.split_whitespace().nth(1).and_then(|code| code.parse().ok())
        }
        Err(_) => None,
    }
}

/// Retention pruning on its own thread: history entries and their
/// photos, orphan photos, and recording segments older than the
/// setting, plus the recordings' total-size cap.
fn spawn_prune() {
    let (data_dir, retention_days) = {
        let mut inner = lock();
        inner.last_prune_ms = now_ms();
        (inner.data_dir.clone(), inner.features.retention_days)
    };
    let Some(data_dir) = data_dir else { return };
    let _ = std::thread::Builder::new()
        .name("camera-prune".into())
        .spawn(move || prune(&data_dir, retention_days, now_ms()));
}

fn prune(data_dir: &Path, retention_days: u32, now: u64) {
    let cutoff = now.saturating_sub(u64::from(retention_days) * 86_400_000);
    let camera_dir = data_dir.join("camera");
    prune_events(&camera_dir, cutoff);
    prune_photos(&camera_dir.join("photos"), cutoff);
    prune_recordings(&camera_dir.join("recordings"), cutoff, RECORDINGS_MAX_BYTES);
}

/// Drops history older than `cutoff` (and past the count cap),
/// deleting the dropped entries' photos with them.
fn prune_events(camera_dir: &Path, cutoff_ms: u64) {
    let path = camera_dir.join("events.jsonl");
    let entries = read_history(&path);
    if entries.is_empty() {
        return;
    }
    let keep_from = entries.len().saturating_sub(EVENTS_MAX);
    let mut kept = Vec::new();
    let mut dropped_photos = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let at_ms = entry.get("atMs").and_then(|v| v.as_u64()).unwrap_or_default();
        if index >= keep_from && at_ms >= cutoff_ms {
            kept.push(entry.clone());
        } else if let Some(photo) = entry.get("photo").and_then(|p| p.as_str())
            && !photo.is_empty()
        {
            dropped_photos.push(photo.to_owned());
        }
    }
    if kept.len() == entries.len() {
        return;
    }
    for photo in dropped_photos {
        let _ = std::fs::remove_file(camera_dir.join("photos").join(photo));
    }
    let text: String = kept.iter().map(|entry| format!("{entry}\n")).collect();
    let tmp = camera_dir.join("events.jsonl.tmp");
    if std::fs::write(&tmp, text).is_ok() {
        let _ = std::fs::rename(&tmp, &path);
    }
}

/// Photos older than the cutoff go, by the timestamp in their name
/// (event/photo names carry it) or the file's mtime.
fn prune_photos(dir: &Path, cutoff_ms: u64) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.filter_map(|entry| entry.ok()) {
        let path = entry.path();
        if path.extension().is_none_or(|ext| ext != "jpg") {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let named_ms =
            name.split('-').find_map(|part| part.parse::<u64>().ok()).filter(|ms| *ms > 1_000_000_000_000);
        let at_ms = named_ms.or_else(|| {
            entry
                .metadata()
                .and_then(|meta| meta.modified())
                .ok()
                .and_then(|mtime| mtime.duration_since(SystemTime::UNIX_EPOCH).ok())
                .map(|since| since.as_millis() as u64)
        });
        if at_ms.is_some_and(|at_ms| at_ms < cutoff_ms) {
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// Recording segments older than the cutoff, then oldest-first until
/// the total fits the cap. The newest segment is never deleted: it
/// may be the one being written.
fn prune_recordings(dir: &Path, cutoff_ms: u64, max_bytes: u64) {
    let mut segments = read_segments(dir);
    if segments.len() <= 1 {
        return;
    }
    segments.sort_by_key(|segment| segment.start_ms);
    let newest = segments.last().map(|segment| segment.id.clone());
    let mut total: u64 = segments.iter().map(|segment| segment.bytes(dir)).sum();
    for segment in &segments {
        if Some(&segment.id) == newest.as_ref() {
            continue;
        }
        if segment.start_ms < cutoff_ms || total > max_bytes {
            total = total.saturating_sub(segment.bytes(dir));
            let _ = std::fs::remove_file(dir.join(&segment.file));
            let _ = std::fs::remove_file(dir.join(format!("{}.json", segment.id)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn features_default_off_and_serialize_camel_case() {
        let features = CameraFeatures::default();
        assert!(!features.motion_alert && !features.privacy_mode && !features.second_camera);
        assert_eq!(features.retention_days, 7);
        assert_eq!(
            (features.zone_x, features.zone_y, features.zone_w, features.zone_h),
            (250, 250, 500, 500)
        );
        assert_eq!(features.night_mode, "auto");
        assert_eq!(features.active_camera, 1);
        let value = serde_json::to_value(&features).unwrap();
        assert_eq!(value["motionAlert"], false);
        assert_eq!(value["retentionDays"], 7);
        assert_eq!(value["zoneX"], 250);
        assert_eq!(value["nightMode"], "auto");
        assert_eq!(value["privacyStartHour"], serde_json::Value::Null);
        assert_eq!(value["activeCamera"], 1);
        // A partial file fills from the defaults, then sanitizes.
        let mut loaded: CameraFeatures =
            serde_json::from_str(r#"{"motionAlert":true,"retentionDays":999,"nightMode":"bogus"}"#).unwrap();
        loaded.sanitize();
        assert!(loaded.motion_alert);
        assert_eq!(loaded.retention_days, 90);
        assert_eq!(loaded.night_mode, "auto");
        assert_eq!(loaded.zone_w, 500);
    }

    #[test]
    fn zones_clamp_inside_the_picture() {
        assert_eq!(clamp_zone(250, 250, 500, 500), (250, 250, 500, 500));
        assert_eq!(clamp_zone(900, 900, 500, 500), (900, 900, 100, 100));
        assert_eq!(clamp_zone(2000, 0, 0, 0), (999, 0, 1, 1));
        assert_eq!(clamp_zone(0, 0, 2000, 2000), (0, 0, 1000, 1000));
    }

    #[test]
    fn privacy_windows_wrap_midnight() {
        assert!(in_privacy_window(Some(22), Some(7), 23));
        assert!(in_privacy_window(Some(22), Some(7), 3));
        assert!(!in_privacy_window(Some(22), Some(7), 12));
        assert!(in_privacy_window(Some(9), Some(17), 9));
        assert!(!in_privacy_window(Some(9), Some(17), 17));
        assert!(!in_privacy_window(Some(9), Some(9), 9));
        assert!(!in_privacy_window(None, Some(7), 3));
        assert!(!in_privacy_window(Some(22), None, 23));
    }

    #[test]
    fn file_urls_encode_what_they_must() {
        assert_eq!(
            file_url(Path::new("/home/user/camera/photos/a b#c.jpg")),
            "file:///home/user/camera/photos/a%20b%23c.jpg"
        );
        assert_eq!(file_url(Path::new(r"C:\Users\Rodrigo\foto.jpg")), "file:///C:/Users/Rodrigo/foto.jpg");
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("zorya-camera-features-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn retention_prunes_history_photos_and_recordings() {
        let dir = temp_dir("retention");
        let camera = dir.join("camera");
        let photos = camera.join("photos");
        let recordings = camera.join("recordings");
        std::fs::create_dir_all(&photos).unwrap();
        std::fs::create_dir_all(&recordings).unwrap();
        let now = 1_800_000_000_000u64;
        let old = now - 30 * 86_400_000;
        // History: one old (with photo), one fresh.
        std::fs::write(photos.join("event-old.jpg"), b"jpg").unwrap();
        std::fs::write(
            camera.join("events.jsonl"),
            format!(
                "{{\"id\":\"1\",\"atMs\":{old},\"kind\":\"motion\",\"camera\":1,\"photo\":\"event-old.jpg\"}}\n{{\"id\":\"2\",\"atMs\":{now},\"kind\":\"person\",\"camera\":1,\"photo\":\"\"}}\n"
            ),
        )
        .unwrap();
        // Recordings: old, fresh, newest (the one being written).
        for (start, bytes) in [(old, 10u64), (now - 1000, 10), (now, 10)] {
            let segment = Segment {
                id: format!("{start}-continuous"),
                start_ms: start,
                end_ms: start + 1,
                kind: "continuous".into(),
                file: format!("{start}-continuous.h264"),
                sidecar_bytes: bytes,
                camera: 1,
            };
            std::fs::write(recordings.join(&segment.file), vec![0u8; bytes as usize]).unwrap();
            write_sidecar(&recordings, &segment);
        }
        prune(&dir, 7, now);
        let kept = read_history(&camera.join("events.jsonl"));
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0]["kind"], "person");
        assert!(!photos.join("event-old.jpg").exists());
        let segments = read_segments(&recordings);
        assert_eq!(segments.len(), 2);
        assert!(segments.iter().all(|segment| segment.start_ms >= now - 1000));
        // The size cap takes the oldest next, never the newest.
        prune_recordings(&recordings, 0, 10);
        let segments = read_segments(&recordings);
        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].start_ms, now);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
