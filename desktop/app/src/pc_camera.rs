// SPDX-License-Identifier: GPL-3.0-or-later
//! An Intelbras Mibo (Dahua) camera on this PC's network, for the phone's
//! Deck: the PC fetches a JPEG snapshot from the camera and hands the phone
//! the picture, never the camera's address or access key.
//!
//! The configuration lives only on this PC, in the `camera` section of
//! `deck.json` (see `crate::deck`): it is not part of `DeckConfig`, so
//! `DeckConfig::to_wire_layout` cannot carry it, and the access key is
//! sealed with the platform protector (DPAPI on Windows) before it is
//! written, the same way the OBS password is kept. A hand-edited plain
//! `access_key` is read once and re-sealed on the next save.
//!
//! Deliberately lazy, like `crate::pc_stats`: nothing talks to the camera
//! until someone asks for a snapshot, and asks inside [`CACHE_TTL`] share
//! the last picture, so a phone showing the camera page at a few frames a
//! second costs the camera at most one snapshot per [`CACHE_TTL`]. A
//! snapshot is a still JPEG, not a video stream, and the frame rate is
//! whatever repeated snapshots give (a few fps at best, with the camera's
//! own snapshot latency on top). Live video is [`rtsp`]: a minimal RTSP
//! client pulling the camera's H.264 sub-stream (thumbnail) or main
//! stream (page) as Annex-B access units, only while a stream handle is
//! alive, never re-encoded and never carrying the key to the phone.
//!
//! No new dependencies: the HTTP client is a hand-rolled TCP request (the
//! camera speaks plain HTTP on the LAN; there is no TLS to negotiate),
//! and MD5 for Digest authentication is implemented here because the app
//! links no MD5 crate. SHA-256 Digest is used when the camera offers it.
//! The RTSP client shares this Digest code, method by method.

use std::{
    collections::HashMap,
    fmt,
    io::{Read, Write},
    net::{TcpStream, ToSocketAddrs},
    ops::ControlFlow,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zorya_core::{
    DeviceId, MirrorSend, PcCameraLiveConfig, PcCameraLiveSource, PcCameraLiveStream, PcCameraStreamStart,
};

/// The live-stream client, driven by [`LiveSource`] below.
pub mod rtsp;

/// The Dahua/Mibo snapshot endpoint, channel 1 (the camera's main stream).
pub const SNAPSHOT_PATH: &str = "/cgi-bin/snapshot.cgi?channel=1";
/// The user the access key belongs to on these cameras.
pub const USERNAME: &str = "admin";
/// Shortest gap between two real snapshot fetches; closer asks get the
/// cached picture.
pub const CACHE_TTL: Duration = Duration::from_millis(400);
/// How long connecting to the camera may take.
const CONNECT_TIMEOUT: Duration = Duration::from_millis(1500);
/// How long one read or write on the camera socket may wait.
const IO_TIMEOUT: Duration = Duration::from_secs(2);
/// The whole fetch (both requests, with authentication, and the
/// sub-stream retry) gives up after this: well inside the core's 10 s
/// request timeout, even queued behind another ask.
const FETCH_DEADLINE: Duration = Duration::from_secs(4);
/// Response headers bigger than this are not a camera answering.
const MAX_HEADER_BYTES: usize = 16 * 1024;
/// A snapshot bigger than this is refused while downloading: main-stream
/// JPEGs are well under it, and whatever comes back still has to fit the
/// frame the phone accepts (below).
const MAX_JPEG_BYTES: usize = 8 * 1024 * 1024;
/// The sub-stream snapshot, asked only when the main stream's picture
/// wouldn't fit the phone's frame limits: the camera scales it down
/// itself, which no re-encode on this PC could do as cheaply.
const SUB_SNAPSHOT_PATH: &str = "/cgi-bin/snapshot.cgi?channel=1&subtype=1";

/// Why a snapshot (or a configuration) didn't work. The bridge turns these
/// into the words the Deck page shows; nothing here carries the access key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CameraError {
    /// No host or no access key saved yet.
    NotConfigured,
    /// The host field isn't an IP address or host name (optionally `:port`).
    InvalidHost,
    /// The host was given as an `https://` address; snapshots are plain HTTP.
    HttpsNotSupported,
    /// The host name didn't resolve.
    Resolve,
    /// The camera didn't accept a connection (off, wrong IP, another network).
    Connect,
    /// The camera took too long to answer.
    Timeout,
    /// The connection broke mid-answer.
    Io,
    /// The camera refused the access key (401/403 after authentication).
    Unauthorized,
    /// The camera has no snapshot endpoint (404): an old firmware, or not
    /// a Dahua/Mibo at that address.
    NotFound,
    /// Any other HTTP status from the camera.
    HttpStatus(u16),
    /// What came back isn't a JPEG (a login page, an error page).
    NotImage,
    /// The snapshot is bigger than [`MAX_JPEG_BYTES`].
    TooLarge,
    /// The camera only offers an authentication scheme we don't speak.
    UnsupportedAuth,
    /// The answer wasn't HTTP we can make sense of.
    BadResponse,
}

impl fmt::Display for CameraError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CameraError::NotConfigured => write!(f, "camera is not configured"),
            CameraError::InvalidHost => write!(f, "invalid camera host"),
            CameraError::HttpsNotSupported => write!(f, "https camera addresses are not supported"),
            CameraError::Resolve => write!(f, "camera host did not resolve"),
            CameraError::Connect => write!(f, "could not connect to the camera"),
            CameraError::Timeout => write!(f, "camera timed out"),
            CameraError::Io => write!(f, "camera connection broke"),
            CameraError::Unauthorized => write!(f, "camera refused the access key"),
            CameraError::NotFound => write!(f, "camera has no snapshot endpoint"),
            CameraError::HttpStatus(status) => write!(f, "camera answered HTTP {status}"),
            CameraError::NotImage => write!(f, "camera did not return a JPEG"),
            CameraError::TooLarge => write!(f, "camera snapshot is too large"),
            CameraError::UnsupportedAuth => write!(f, "unsupported camera authentication"),
            CameraError::BadResponse => write!(f, "unreadable camera response"),
        }
    }
}

impl std::error::Error for CameraError {}

/// The camera as configured on this PC. `access_key` is the clear key in
/// memory only; on disk it is sealed (see [`CameraConfig::stored_value`]),
/// and it never leaves this PC: the Deck layout and panel sent to phones
/// are built from `DeckConfig`, which has no camera fields at all.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct CameraConfig {
    /// IP address or host name, optionally with `:port` (no scheme, no path).
    #[serde(default)]
    pub host: String,
    /// The camera's access key, in clear while in memory. Never serialized
    /// as part of this struct's stored form; see `stored_value`.
    #[serde(skip)]
    pub access_key: String,
    /// The sealed key exactly as read from `deck.json`, kept so saving an
    /// unrelated Deck edit writes back the same sealed bytes instead of
    /// re-sealing (or, if sealing ever failed, dropping the key).
    #[serde(skip)]
    pub(crate) sealed_key: Option<String>,
}

impl fmt::Debug for CameraConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CameraConfig")
            .field("host", &self.host)
            .field("access_key", &if self.access_key.is_empty() { "<unset>" } else { "<set>" })
            .finish()
    }
}

impl PartialEq for CameraConfig {
    fn eq(&self, other: &Self) -> bool {
        // The sealed bytes are a storage detail, not part of the setting:
        // re-sealing the same key must not read as a change.
        self.host == other.host && self.access_key == other.access_key
    }
}

impl Eq for CameraConfig {}

impl CameraConfig {
    /// Whether a snapshot can be attempted at all.
    pub fn is_configured(&self) -> bool {
        !self.host.trim().is_empty() && !self.access_key.is_empty()
    }

    /// Whether nothing was ever chosen: the `camera` section is then left
    /// out of `deck.json` entirely.
    pub fn is_default(&self) -> bool {
        self.host.trim().is_empty() && self.access_key.is_empty()
    }

    /// This configuration with the host tidied and checked, ready to save.
    /// The toggles ride along untouched.
    pub fn validated(mut self) -> Result<Self, CameraError> {
        self.host = normalize_host(&self.host)?;
        // Pasted keys often carry a stray space or newline; the key
        // itself is case-sensitive and kept exactly, only the edges go.
        self.access_key = self.access_key.trim().to_owned();
        if self.access_key.is_empty() {
            return Err(CameraError::NotConfigured);
        }
        // A changed key must not keep the old key's sealed bytes.
        if self
            .sealed_key
            .as_deref()
            .is_some_and(|sealed| unseal_key(sealed).as_deref() != Some(&self.access_key))
        {
            self.sealed_key = None;
        }
        Ok(self)
    }

    /// The `camera` section of `deck.json`: host, toggles, and the access
    /// key sealed with the platform protector (DPAPI on Windows), base64.
    /// The clear key is never written. If sealing fails the key is left
    /// out rather than written in clear, and the loss is logged.
    pub fn stored_value(&self) -> serde_json::Value {
        let mut map = serde_json::Map::new();
        if !self.host.trim().is_empty() {
            map.insert("host".into(), self.host.trim().into());
        }
        if !self.access_key.is_empty() {
            match self.sealed_key.clone().or_else(|| seal_key(&self.access_key)) {
                Some(sealed) => {
                    map.insert("access_key_protected".into(), sealed.into());
                }
                None => {
                    tracing::warn!("could not seal the camera access key; not saving it");
                }
            }
        }
        serde_json::Value::Object(map)
    }

    /// Reads the `camera` section of `deck.json` (the whole file's text).
    /// Anything unreadable is simply "not configured": a broken camera
    /// section must never take the Deck layout down with it. A hand-edited
    /// plain `access_key` is accepted here and re-sealed on the next save.
    pub fn from_deck_json(text: &str) -> Self {
        let Ok(root) = serde_json::from_str::<serde_json::Value>(text) else {
            return Self::default();
        };
        let Some(camera) = root.get("camera") else {
            return Self::default();
        };
        Self::from_stored_value(camera)
    }

    fn from_stored_value(camera: &serde_json::Value) -> Self {
        let text = |key: &str| camera.get(key).and_then(serde_json::Value::as_str).unwrap_or_default();
        let sealed = text("access_key_protected");
        let (access_key, sealed_key) = if !sealed.is_empty() {
            (unseal_key(sealed).unwrap_or_default(), Some(sealed.to_owned()))
        } else {
            (text("access_key").to_owned(), None)
        };
        CameraConfig { host: text("host").trim().to_owned(), access_key, sealed_key }
    }

    /// A fingerprint of which camera and key a cached picture belongs to,
    /// so changing the configuration never serves the old camera's frame.
    fn fingerprint(&self) -> String {
        let digest = Sha256::digest(format!("{}\0{}", self.host.trim(), self.access_key).as_bytes());
        data_encoding::HEXLOWER.encode(&digest[..8])
    }
}

/// Seals the access key for `deck.json` (DPAPI on Windows, as the OBS
/// password is sealed), base64. `None` when the platform protector refuses.
pub(crate) fn seal_key(key: &str) -> Option<String> {
    let sealed = zorya_core::default_protector().protect(key.as_bytes()).ok()?;
    Some(data_encoding::BASE64.encode(&sealed))
}

/// The clear key behind a sealed `deck.json` value, when it still unseals
/// on this PC (a file copied from another PC or user won't).
pub(crate) fn unseal_key(sealed: &str) -> Option<String> {
    let bytes = data_encoding::BASE64.decode(sealed.as_bytes()).ok()?;
    let plain = zorya_core::default_protector().unprotect(&bytes).ok()?;
    String::from_utf8(plain).ok()
}

/// Tidies what the user typed as the camera's address: an optional
/// `http://` and trailing slashes come off, and what remains must be an IP
/// address or host name with an optional `:port`. Paths, credentials and
/// `https://` are refused with a reason the page can show.
pub fn normalize_host(input: &str) -> Result<String, CameraError> {
    let mut host = input.trim();
    if host.is_empty() {
        return Err(CameraError::InvalidHost);
    }
    if let Some(rest) = host.strip_prefix("https://") {
        let _ = rest;
        return Err(CameraError::HttpsNotSupported);
    }
    if let Some(rest) = host.strip_prefix("http://") {
        host = rest;
    }
    host = host.trim_end_matches('/');
    parse_authority(host)?;
    Ok(host.to_owned())
}

/// Splits a normalized host into (authority for the `Host` header, host to
/// resolve, port). Accepts `192.168.1.10`, `camera.local:8080`, a bare
/// IPv6 address, and `[::1]:8080`.
pub(crate) fn parse_authority(host: &str) -> Result<(String, String, u16), CameraError> {
    let invalid = || CameraError::InvalidHost;
    if host.is_empty() || host.chars().any(|c| c.is_whitespace() || matches!(c, '/' | '?' | '#' | '@' | '\\'))
    {
        return Err(invalid());
    }
    if let Some(rest) = host.strip_prefix('[') {
        let (addr, tail) = rest.split_once(']').ok_or_else(invalid)?;
        let port = match tail {
            "" => 80,
            _ => tail
                .strip_prefix(':')
                .and_then(|p| p.parse::<u16>().ok())
                .filter(|p| *p > 0)
                .ok_or_else(invalid)?,
        };
        if addr.is_empty() || !addr.chars().all(|c| c.is_ascii_hexdigit() || matches!(c, ':' | '.')) {
            return Err(invalid());
        }
        return Ok((host.to_owned(), addr.to_owned(), port));
    }
    let (name, port) = match host.rsplit_once(':') {
        // One colon with a numeric tail is a port; several colons are a
        // bare IPv6 address, which takes the default port.
        Some((name, tail)) if !name.contains(':') => {
            let port = tail.parse::<u16>().ok().filter(|p| *p > 0).ok_or_else(invalid)?;
            (name, port)
        }
        _ if host.contains(':') => {
            if !host.chars().all(|c| c.is_ascii_hexdigit() || matches!(c, ':' | '.')) {
                return Err(invalid());
            }
            return Ok((format!("[{host}]"), host.to_owned(), 80));
        }
        _ => (host, 80),
    };
    if name.is_empty()
        || name.len() > 253
        || !name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        || name.starts_with(['.', '-'])
        || name.ends_with(['.', '-'])
        || name.contains("..")
    {
        return Err(invalid());
    }
    Ok((host.to_owned(), name.to_owned(), port))
}

/// One fetched still: the JPEG and when this PC fetched it, which is
/// what the phone is told (`PcCameraFrame::timestamp_ms`) so it can say
/// how old the picture is instead of presenting a still as live.
#[derive(Debug, Clone)]
pub struct Snapshot {
    pub jpeg: Arc<Vec<u8>>,
    pub fetched_at_ms: u64,
}

/// One snapshot collector: the cache and the lock that keeps a burst of
/// asks (the camera page and the panel thumbnail together) to one fetch.
#[derive(Debug, Default)]
pub struct Collector {
    cache: Mutex<Option<(Instant, String, Snapshot)>>,
    fetching: Mutex<()>,
}

impl Collector {
    /// A snapshot of `config`'s camera: the cached picture when it is
    /// younger than [`CACHE_TTL`], else a fresh fetch. Only ever called
    /// because someone asked; nothing polls the camera in the background.
    pub fn snapshot(&self, config: &CameraConfig) -> Result<Snapshot, CameraError> {
        self.snapshot_inner(config, false)
    }

    /// A snapshot fetched now, cache or not: the Deck page's Test button,
    /// which must prove the camera answers with the key just typed. The
    /// result still refreshes the cache.
    pub fn snapshot_fresh(&self, config: &CameraConfig) -> Result<Snapshot, CameraError> {
        self.snapshot_inner(config, true)
    }

    fn snapshot_inner(&self, config: &CameraConfig, fresh: bool) -> Result<Snapshot, CameraError> {
        if !config.is_configured() {
            return Err(CameraError::NotConfigured);
        }
        let fingerprint = config.fingerprint();
        if !fresh && let Some(picture) = self.cached(&fingerprint) {
            return Ok(picture);
        }
        // One fetch at a time; whoever waited re-checks the cache before
        // fetching again, so a burst still costs one snapshot.
        let _fetching = self.fetching.lock().unwrap_or_else(|e| e.into_inner());
        if !fresh && let Some(picture) = self.cached(&fingerprint) {
            return Ok(picture);
        }
        let picture = Snapshot {
            jpeg: Arc::new(fetch_snapshot(config)?),
            fetched_at_ms: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|since| since.as_millis() as u64)
                .unwrap_or_default(),
        };
        *self.cache.lock().unwrap_or_else(|e| e.into_inner()) =
            Some((Instant::now(), fingerprint, picture.clone()));
        Ok(picture)
    }

    fn cached(&self, fingerprint: &str) -> Option<Snapshot> {
        let cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        let (at, belongs_to, picture) = cache.as_ref()?;
        (belongs_to == fingerprint && at.elapsed() < CACHE_TTL).then(|| picture.clone())
    }

    /// Forgets the cached picture (the configuration changed).
    pub fn clear_cache(&self) {
        *self.cache.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

/// The one collector the app shares.
pub fn collector() -> &'static Collector {
    static COLLECTOR: OnceLock<Collector> = OnceLock::new();
    COLLECTOR.get_or_init(Collector::default)
}

/// Which of the camera's streams a phone's ceilings ask for: a
/// thumbnail-sized ask (at most 640×360) gets the sub-stream the camera
/// scales down itself, anything bigger the main stream for the camera
/// page. The ceilings are the whole signal — the phone sends no
/// "thumbnail" flag — so a small page ask is served the sub-stream too,
/// which is the picture it said it can show.
pub fn live_stream_kind(options: &PcCameraStreamStart) -> rtsp::StreamKind {
    if options.max_width <= 640 && options.max_height <= 360 {
        rtsp::StreamKind::Thumbnail
    } else {
        rtsp::StreamKind::Page
    }
}

/// Where [`LiveSource`] gets the camera to stream: the configuration as
/// it stands when a phone asks, or `None` when no camera is configured
/// or the Deck surface that stream belongs to is off — the same gate
/// the stills answer `None` behind, so turning the camera page or
/// thumbnail off on this PC stops new streams of that kind too. The
/// deck module owns the configuration and the toggles; this is its one
/// hand-off, and the access key inside never leaves this PC.
pub type LiveCameraConfig = Arc<dyn Fn(rtsp::StreamKind) -> Option<CameraConfig> + Send + Sync>;

/// The core's live camera source (`pc.camera.live`), registered only
/// while a camera is configured here, alongside the stills: a phone
/// asking to watch starts one RTSP pull of the sub- or main stream (by
/// its ceilings, see [`live_stream_kind`]) and its access units are
/// handed to the core stream as they arrive — config first, then units
/// starting from an IDR. One pull per phone; a phone leaving, the
/// camera being removed, or the configuration changing ends it, so the
/// camera streams only while someone is watching it.
pub struct LiveSource {
    config: LiveCameraConfig,
    peers: Mutex<HashMap<DeviceId, LivePeer>>,
}

/// One phone's running pull: the RTSP handle (dropping it stops the
/// camera session), the core stream it feeds, and the IDR gate a
/// keyframe request raises.
struct LivePeer {
    handle: rtsp::StreamHandle,
    stream: PcCameraLiveStream,
    awaiting_idr: Arc<AtomicBool>,
}

impl LiveSource {
    pub fn new(config: LiveCameraConfig) -> Self {
        LiveSource { config, peers: Mutex::new(HashMap::new()) }
    }

    /// Ends every running pull and closes its core stream, so each
    /// watching phone hears the stream ended and asks again — against
    /// the configuration as it now stands. For a camera change under a
    /// source that stays registered; removing the camera goes through
    /// the core's clear, which stops each peer itself.
    pub fn stop_all(&self) {
        let peers: Vec<LivePeer> = self.lock_peers().drain().map(|(_, peer)| peer).collect();
        for peer in peers {
            peer.stream.close();
            drop(peer.handle);
        }
    }

    fn lock_peers(&self) -> std::sync::MutexGuard<'_, HashMap<DeviceId, LivePeer>> {
        self.peers.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl fmt::Debug for LiveSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LiveSource").field("watching", &self.lock_peers().len()).finish_non_exhaustive()
    }
}

impl PcCameraLiveSource for LiveSource {
    fn start(
        &self,
        peer: DeviceId,
        options: PcCameraStreamStart,
        stream: PcCameraLiveStream,
    ) -> Result<(), String> {
        let kind = live_stream_kind(&options);
        let config = (self.config)(kind)
            .ok_or_else(|| "no camera configured, or its Deck surface is off".to_owned())?;
        let awaiting_idr = Arc::new(AtomicBool::new(true));
        let sink = LiveSink {
            stream: stream.clone(),
            options,
            awaiting_idr: awaiting_idr.clone(),
            have_config: false,
            clock: PtsClock::default(),
        };
        // Only configuration failures come back here; everything the
        // camera does after that is the sink's state callbacks, with
        // reconnects while the handle lives.
        let handle = rtsp::start(&config, kind, sink).map_err(|error| error.to_string())?;
        // The core stops a replaced stream before this start, so an
        // entry already here is a race with our own stop: the new pull
        // wins and the old one ends.
        if let Some(old) = self.lock_peers().insert(peer, LivePeer { handle, stream, awaiting_idr }) {
            old.stream.close();
            drop(old.handle);
        }
        Ok(())
    }

    fn stop(&self, peer: DeviceId) {
        if let Some(old) = self.lock_peers().remove(&peer) {
            old.stream.close();
            drop(old.handle);
        }
    }

    fn keyframe(&self, peer: DeviceId) {
        // The camera can't be asked for an IDR over RTSP; the next one
        // it sends is the resync point, and everything before it is
        // dropped rather than fed to a decoder that lost its chain.
        if let Some(watching) = self.lock_peers().get(&peer) {
            watching.awaiting_idr.store(true, Ordering::SeqCst);
        }
    }
}

/// One pull's sink: RTSP access units in, core stream packets out, on
/// the RTSP thread. A config goes out first (and again whenever the
/// format changes or the session reconnects), and units only follow it
/// from an IDR — at the start, after a config, after the phone asks
/// for a keyframe, and after the link drops frames and the core says
/// [`MirrorSend::NeedKeyframe`].
struct LiveSink {
    stream: PcCameraLiveStream,
    options: PcCameraStreamStart,
    awaiting_idr: Arc<AtomicBool>,
    have_config: bool,
    clock: PtsClock,
}

/// The core config for one announced RTSP format. The frame rate is the
/// camera's own when the SPS declares one — the units are never
/// re-encoded or thinned, so that is the rate actually sent — else the
/// phone's ceiling, which is all that is known.
fn live_config(format: &rtsp::StreamFormat, options: &PcCameraStreamStart) -> PcCameraLiveConfig {
    PcCameraLiveConfig {
        codec: "h264".into(),
        width: format.width,
        height: format.height,
        fps: format.fps.unwrap_or(options.fps).clamp(1, 60),
        sps: format.sps.clone(),
        pps: format.pps.clone(),
    }
}

impl rtsp::AccessUnitSink for LiveSink {
    fn on_access_unit(&mut self, unit: rtsp::AccessUnit) -> ControlFlow<()> {
        if self.stream.is_closed() {
            return ControlFlow::Break(());
        }
        if !self.have_config {
            return ControlFlow::Continue(());
        }
        if self.awaiting_idr.load(Ordering::SeqCst) && !unit.keyframe {
            return ControlFlow::Continue(());
        }
        let pts_us = self.clock.pts_us(unit.rtp_timestamp);
        match self.stream.send_access_unit(unit.keyframe, pts_us, unit.annex_b) {
            MirrorSend::Queued => {
                if unit.keyframe {
                    self.awaiting_idr.store(false, Ordering::SeqCst);
                }
                ControlFlow::Continue(())
            }
            // The link fell behind, or the unit wasn't what it claimed:
            // either way the chain has a hole, and only the next IDR
            // starts it clean.
            MirrorSend::NeedKeyframe | MirrorSend::Dropped => {
                self.awaiting_idr.store(true, Ordering::SeqCst);
                ControlFlow::Continue(())
            }
            MirrorSend::Closed => ControlFlow::Break(()),
        }
    }

    fn on_format(&mut self, format: &rtsp::StreamFormat) {
        match self.stream.send_config(&live_config(format, &self.options)) {
            MirrorSend::Queued | MirrorSend::NeedKeyframe => {
                self.have_config = true;
                // A keyframe must follow a config: hold everything
                // until the next IDR, as at the start.
                self.awaiting_idr.store(true, Ordering::SeqCst);
            }
            MirrorSend::Dropped => {
                // A format the phone can't be offered (no real
                // parameter sets, a size outside the limits): ending
                // the stream tells the phone at once instead of
                // leaving it connecting to a picture that can't come.
                tracing::warn!("the camera's live format can't be offered to the phone");
                self.have_config = false;
                self.stream.close();
            }
            MirrorSend::Closed => {}
        }
    }

    fn on_state(&mut self, state: &rtsp::StreamState) {
        match state {
            // A fresh session announces its format again before units
            // flow; until then nothing is sent, and its RTP clock
            // starts over, so the presentation clock re-bases.
            rtsp::StreamState::Connecting | rtsp::StreamState::Reconnecting { .. } => {
                self.have_config = false;
                self.awaiting_idr.store(true, Ordering::SeqCst);
                self.clock.reset_session();
            }
            rtsp::StreamState::Playing => {}
            rtsp::StreamState::Ended { error: Some(error) } => {
                // Fatal (a refused key, a non-H.264 stream): the pull
                // is over, so close the core stream and the phone
                // hears it ended and shows why, instead of connecting
                // forever.
                tracing::warn!(%error, "the camera's live stream ended");
                self.stream.close();
            }
            // Ended because the handle dropped or the sink broke: the
            // core stream is already closed by whoever stopped it.
            rtsp::StreamState::Ended { error: None } => {}
        }
    }
}

/// RTP timestamps (90 kHz, wrapping) as presentation microseconds that
/// only move forward: differences accumulate across the wrap, and a
/// reconnected session — whose RTP clock restarts wherever the camera
/// likes — continues from the last timestamp sent instead of jumping.
#[derive(Debug, Default)]
struct PtsClock {
    last_rtp: Option<u32>,
    ticks: i64,
    base_us: u64,
    last_us: u64,
}

impl PtsClock {
    fn pts_us(&mut self, rtp_timestamp: u32) -> u64 {
        if let Some(last) = self.last_rtp {
            self.ticks += i64::from(rtp_timestamp.wrapping_sub(last) as i32);
        }
        self.last_rtp = Some(rtp_timestamp);
        let us = self.base_us + (self.ticks.max(0) as u64) * 1_000_000 / 90_000;
        self.last_us = us.max(self.last_us);
        self.last_us
    }

    /// The next session's first unit lands where the last one left off.
    fn reset_session(&mut self) {
        self.base_us = self.last_us;
        self.ticks = 0;
        self.last_rtp = None;
    }
}

/// Fetches one snapshot JPEG from the camera, authenticating as
/// [`USERNAME`] with the access key when the camera asks (Digest first,
/// Basic only when that is all it offers). Blocking, with short timeouts:
/// call it off the UI thread, as the phone's request path does.
pub fn fetch_snapshot(config: &CameraConfig) -> Result<Vec<u8>, CameraError> {
    if !config.is_configured() {
        return Err(CameraError::NotConfigured);
    }
    let host = normalize_host(&config.host)?;
    let deadline = Instant::now() + FETCH_DEADLINE;
    let picture = fetch_path(&host, SNAPSHOT_PATH, &config.access_key, deadline)?;
    if fits_frame(&picture) {
        return Ok(picture);
    }
    // The main stream is bigger than a phone frame may be: the camera's
    // own sub-stream is the same picture scaled down by the camera. If
    // that doesn't fit either (or isn't offered), there is no frame to
    // send, and saying so beats sending one the phone must drop.
    match fetch_path(&host, SUB_SNAPSHOT_PATH, &config.access_key, deadline) {
        Ok(smaller) if fits_frame(&smaller) => Ok(smaller),
        _ => Err(CameraError::TooLarge),
    }
}

/// One snapshot JPEG at the camera's main-stream size, for saving to
/// disk (`crate::camera_features`): unlike [`fetch_snapshot`] it does
/// not shrink to a phone frame's limits, because a saved photo should
/// be the picture the camera took. Blocking, same timeouts.
pub(crate) fn fetch_snapshot_jpeg(config: &CameraConfig) -> Result<Vec<u8>, CameraError> {
    if !config.is_configured() {
        return Err(CameraError::NotConfigured);
    }
    let host = normalize_host(&config.host)?;
    let deadline = Instant::now() + FETCH_DEADLINE;
    fetch_path(&host, SNAPSHOT_PATH, &config.access_key, deadline)
}

/// Whether a 401 challenge says the nonce went stale (`stale=true`):
/// the key may be right and only the nonce old, so one more try with
/// the fresh nonce is owed before calling the key refused. Dahua
/// firmwares do this when their nonce clock rolls.
pub(crate) fn challenge_is_stale<'a>(challenges: impl Iterator<Item = &'a str>) -> bool {
    challenges.flat_map(parse_challenges).any(|(scheme, params)| {
        scheme.eq_ignore_ascii_case("digest")
            && params.iter().any(|(key, value)| key == "stale" && value.eq_ignore_ascii_case("true"))
    })
}

/// One snapshot path fetched and authenticated.
fn fetch_path(host: &str, path: &str, access_key: &str, deadline: Instant) -> Result<Vec<u8>, CameraError> {
    let mut response = http_get(host, path, None, deadline)?;
    // The first 401 is the challenge; a second one marked stale earns
    // one retry with its fresh nonce, and no more.
    for attempt in 0..2 {
        if response.status != 401 {
            break;
        }
        if attempt == 1 && !challenge_is_stale(response.headers_all("www-authenticate")) {
            break;
        }
        let authorization = authorization_for(&response, access_key, path)?;
        response = http_get(host, path, Some(&authorization), deadline)?;
    }
    match response.status {
        200 => jpeg_body(response),
        401 | 403 => Err(CameraError::Unauthorized),
        404 => Err(CameraError::NotFound),
        status => Err(CameraError::HttpStatus(status)),
    }
}

/// One authenticated CGI request against the camera (`configManager.cgi`
/// and friends, for `crate::camera_features`): the same Digest dance as
/// the snapshot fetch, any method, the whole answer returned whatever
/// its status — the caller decides what a 404 or a refused setting
/// means. Blocking; `timeout` bounds the whole exchange.
pub(crate) fn cgi_request(
    config: &CameraConfig,
    method: &str,
    path: &str,
    content_type: Option<&str>,
    body: &[u8],
    timeout: Duration,
) -> Result<HttpResponse, CameraError> {
    if !config.is_configured() {
        return Err(CameraError::NotConfigured);
    }
    let host = normalize_host(&config.host)?;
    let deadline = Instant::now() + timeout;
    let mut response = http_request(&host, method, path, None, content_type, body, deadline)?;
    for attempt in 0..2 {
        if response.status != 401 {
            break;
        }
        if attempt == 1 && !challenge_is_stale(response.headers_all("www-authenticate")) {
            break;
        }
        let authorization = authorization_for_method(&response, method, &config.access_key, path)?;
        response = http_request(&host, method, path, Some(&authorization), content_type, body, deadline)?;
    }
    Ok(response)
}

/// A streaming CGI answer left open for the caller (the event attach):
/// the socket positioned just past the response headers, whatever body
/// bytes arrived with them, and whether the body is chunked (the caller
/// undoes the framing; these cameras send the event stream both ways).
#[derive(Debug)]
pub(crate) struct CgiStream {
    pub(crate) stream: TcpStream,
    pub(crate) buffered: Vec<u8>,
    pub(crate) chunked: bool,
    pub(crate) content_type: String,
}

/// Connects to the camera's HTTP port, trying each resolved address.
/// Returns the socket and the `Host` authority to send.
fn connect_http(host: &str, deadline: Instant) -> Result<(TcpStream, String), CameraError> {
    let (authority, name, port) = parse_authority(host)?;
    let addresses: Vec<_> =
        (name.as_str(), port).to_socket_addrs().map_err(|_| CameraError::Resolve)?.collect();
    if addresses.is_empty() {
        return Err(CameraError::Resolve);
    }
    let mut last_error = CameraError::Connect;
    for address in addresses {
        let timeout = CONNECT_TIMEOUT.min(deadline.saturating_duration_since(Instant::now()));
        if timeout.is_zero() {
            return Err(CameraError::Timeout);
        }
        match TcpStream::connect_timeout(&address, timeout) {
            Ok(stream) => {
                let _ = stream.set_nodelay(true);
                return Ok((stream, authority));
            }
            Err(error) => {
                last_error = if error.kind() == std::io::ErrorKind::TimedOut {
                    CameraError::Timeout
                } else {
                    CameraError::Connect
                };
            }
        }
    }
    Err(last_error)
}

/// Reads one response head (status and headers) off `stream`, leaving
/// any body bytes that arrived with it in `buffered`.
fn read_response_head(
    stream: &mut TcpStream,
    buffered: &mut Vec<u8>,
    deadline: Instant,
) -> Result<HttpResponse, CameraError> {
    let _ = stream.set_read_timeout(Some(IO_TIMEOUT));
    loop {
        if let Some(end) = header_end(buffered) {
            if end > MAX_HEADER_BYTES {
                return Err(CameraError::BadResponse);
            }
            // Parse the head alone (parse_response would want the body,
            // and a chunked head has none yet).
            let text = std::str::from_utf8(&buffered[..end]).map_err(|_| CameraError::BadResponse)?;
            let mut lines = text.lines();
            let status = lines
                .next()
                .and_then(|line| line.split_whitespace().nth(1))
                .and_then(|code| code.parse::<u16>().ok())
                .ok_or(CameraError::BadResponse)?;
            let headers = lines
                .filter_map(|line| line.split_once(':'))
                .map(|(name, value)| (name.trim().to_ascii_lowercase(), value.trim().to_owned()))
                .collect();
            buffered.drain(..end);
            return Ok(HttpResponse { status, headers, body: Vec::new() });
        }
        if buffered.len() > MAX_HEADER_BYTES {
            return Err(CameraError::BadResponse);
        }
        if Instant::now() >= deadline {
            return Err(CameraError::Timeout);
        }
        let mut chunk = [0u8; 4096];
        match stream.read(&mut chunk) {
            Ok(0) => return Err(CameraError::Io),
            Ok(read) => buffered.extend_from_slice(&chunk[..read]),
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(error) => return Err(io_error(&error)),
        }
    }
}

/// Opens a long-lived authenticated GET stream (the Dahua event attach).
/// The first ask goes without credentials; a 401 is answered on a fresh
/// connection (the challenged one is simply dropped — `Connection:
/// close` was asked for, and its body is of no interest). A stale-nonce
/// second 401 earns one more try, as everywhere else here. The returned
/// socket has a one-second read timeout so the caller can tick.
pub(crate) fn cgi_open_stream(
    config: &CameraConfig,
    path: &str,
    timeout: Duration,
) -> Result<CgiStream, CameraError> {
    if !config.is_configured() {
        return Err(CameraError::NotConfigured);
    }
    let host = normalize_host(&config.host)?;
    let deadline = Instant::now() + timeout;
    let mut authorization: Option<String> = None;
    for attempt in 0..3 {
        let (mut stream, authority) = connect_http(&host, deadline)?;
        let _ = stream.set_write_timeout(Some(IO_TIMEOUT));
        let mut request =
            format!("GET {path} HTTP/1.1\r\nHost: {authority}\r\nAccept: */*\r\nConnection: close\r\n");
        if let Some(authorization) = &authorization {
            request.push_str(&format!("Authorization: {authorization}\r\n"));
        }
        request.push_str("\r\n");
        stream.write_all(request.as_bytes()).map_err(|error| io_error(&error))?;
        let mut buffered = Vec::new();
        let head = read_response_head(&mut stream, &mut buffered, deadline)?;
        match head.status {
            200 => {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(1)));
                return Ok(CgiStream {
                    chunked: head
                        .header("transfer-encoding")
                        .is_some_and(|value| value.to_ascii_lowercase().contains("chunked")),
                    content_type: head.header("content-type").unwrap_or_default().to_owned(),
                    stream,
                    buffered,
                });
            }
            401 => {
                if attempt == 2 || (attempt == 1 && !challenge_is_stale(head.headers_all("www-authenticate")))
                {
                    return Err(CameraError::Unauthorized);
                }
                authorization = Some(authorization_for(&head, &config.access_key, path)?);
            }
            403 => return Err(CameraError::Unauthorized),
            404 => return Err(CameraError::NotFound),
            status => return Err(CameraError::HttpStatus(status)),
        }
    }
    Err(CameraError::Unauthorized)
}

/// Opens a long-lived authenticated POST whose body the caller streams
/// chunked (the Dahua talk path, `audio.cgi?action=postAudio`): the
/// headers go out here, the caller writes `Transfer-Encoding: chunked`
/// frames and the closing `0` chunk. Credentials are sorted out before
/// the body starts — a cheap unauthenticated GET asks the camera for
/// its Digest challenge, and the answer is computed for this POST's
/// URI, since a body already flowing can't be replayed after a 401.
/// Whether the camera accepted is the caller's to learn: it may answer
/// at once (an error head) or only when the body ends.
#[cfg(any(windows, target_os = "macos"))]
pub(crate) fn cgi_open_post_stream(
    config: &CameraConfig,
    path: &str,
    content_type: &str,
    timeout: Duration,
) -> Result<TcpStream, CameraError> {
    if !config.is_configured() {
        return Err(CameraError::NotConfigured);
    }
    let host = normalize_host(&config.host)?;
    let deadline = Instant::now() + timeout;
    // Ask for the challenge with a harmless read-only CGI.
    let probe =
        http_request(&host, "GET", "/cgi-bin/magicBox.cgi?action=getDeviceType", None, None, &[], deadline)?;
    let authorization = if probe.status == 401 {
        Some(authorization_for_method(&probe, "POST", &config.access_key, path)?)
    } else {
        None
    };
    let (mut stream, authority) = connect_http(&host, deadline)?;
    let _ = stream.set_write_timeout(Some(IO_TIMEOUT));
    let _ = stream.set_read_timeout(Some(Duration::from_millis(50)));
    let mut request = format!(
        "POST {path} HTTP/1.1\r\nHost: {authority}\r\nContent-Type: {content_type}\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n"
    );
    if let Some(authorization) = &authorization {
        request.push_str(&format!("Authorization: {authorization}\r\n"));
    }
    request.push_str("\r\n");
    stream.write_all(request.as_bytes()).map_err(|error| io_error(&error))?;
    Ok(stream)
}

/// Whether a picture fits the frame a phone accepts
/// (`PcCameraFrame`'s byte and side limits).
fn fits_frame(jpeg: &[u8]) -> bool {
    jpeg.len() <= zorya_core::MAX_PC_CAMERA_FRAME_BYTES
        && jpeg_dimensions(jpeg).is_some_and(|(width, height)| {
            width <= zorya_core::MAX_PC_CAMERA_FRAME_SIDE && height <= zorya_core::MAX_PC_CAMERA_FRAME_SIDE
        })
}

/// A JPEG's dimensions from its start-of-frame marker, without decoding
/// any pixels. `None` when the header can't be read that far.
fn jpeg_dimensions(jpeg: &[u8]) -> Option<(u32, u32)> {
    let mut at = 2; // past the start-of-image marker
    while at + 4 <= jpeg.len() {
        if jpeg[at] != 0xFF {
            return None;
        }
        let marker = jpeg[at + 1];
        at += 2;
        // Standalone markers carry no length; the rest do.
        if marker == 0x01 || (0xD0..=0xD9).contains(&marker) {
            continue;
        }
        let length = usize::from(u16::from_be_bytes([jpeg[at], jpeg[at + 1]]));
        if length < 2 || at + length > jpeg.len() {
            return None;
        }
        // Start of frame, every flavour except DHT/JPG/DAC.
        if (0xC0..=0xCF).contains(&marker) && !matches!(marker, 0xC4 | 0xC8 | 0xCC) {
            if length < 7 {
                return None;
            }
            let height = u32::from(u16::from_be_bytes([jpeg[at + 3], jpeg[at + 4]]));
            let width = u32::from(u16::from_be_bytes([jpeg[at + 5], jpeg[at + 6]]));
            return (width > 0 && height > 0).then_some((width, height));
        }
        at += length;
    }
    None
}

/// The picture out of a 200 answer, checked to actually be a JPEG: some
/// firmwares answer a login or error page with a 200.
fn jpeg_body(response: HttpResponse) -> Result<Vec<u8>, CameraError> {
    if let Some(content_type) = response.header("content-type")
        && !content_type.to_ascii_lowercase().starts_with("image/")
    {
        return Err(CameraError::NotImage);
    }
    let body = response.body;
    if body.len() > MAX_JPEG_BYTES {
        return Err(CameraError::TooLarge);
    }
    if !body.starts_with(&[0xFF, 0xD8]) {
        return Err(CameraError::NotImage);
    }
    // Anything after the end-of-image marker is not part of the picture.
    let end = body.windows(2).rposition(|pair| pair == [0xFF, 0xD9]).map_or(body.len(), |at| at + 2);
    Ok(body[..end].to_vec())
}

/// One HTTP answer: status, headers (lower-cased names), and the body with
/// chunked encoding already undone.
#[derive(Debug)]
pub(crate) struct HttpResponse {
    pub(crate) status: u16,
    pub(crate) headers: Vec<(String, String)>,
    pub(crate) body: Vec<u8>,
}

impl HttpResponse {
    pub(crate) fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(key, _)| key == name).map(|(_, value)| value.as_str())
    }

    pub(crate) fn headers_all(&self, name: &str) -> impl Iterator<Item = &str> {
        self.headers.iter().filter(move |(key, _)| key == name).map(|(_, value)| value.as_str())
    }
}

/// One `GET SNAPSHOT_PATH` over a fresh TCP connection. The camera is on
/// the LAN and speaks plain HTTP; `Connection: close` plus reading exactly
/// the announced body keeps a keep-alive camera from holding us up.
fn http_get(
    host: &str,
    path: &str,
    authorization: Option<&str>,
    deadline: Instant,
) -> Result<HttpResponse, CameraError> {
    http_request(host, "GET", path, authorization, None, &[], deadline)
}

/// One request of any method over a fresh TCP connection, reading the
/// whole answer (the streaming endpoints use [`cgi_open_stream`] and
/// [`cgi_open_post_stream`] instead). `body` is sent with a
/// `Content-Length`; an empty body sends neither length nor type.
#[allow(clippy::too_many_arguments)]
fn http_request(
    host: &str,
    method: &str,
    path: &str,
    authorization: Option<&str>,
    content_type: Option<&str>,
    body: &[u8],
    deadline: Instant,
) -> Result<HttpResponse, CameraError> {
    let (authority, name, port) = parse_authority(host)?;
    let addresses: Vec<_> =
        (name.as_str(), port).to_socket_addrs().map_err(|_| CameraError::Resolve)?.collect();
    if addresses.is_empty() {
        return Err(CameraError::Resolve);
    }
    let mut last_error = CameraError::Connect;
    let mut stream = None;
    for address in addresses {
        let timeout = CONNECT_TIMEOUT.min(deadline.saturating_duration_since(Instant::now()));
        if timeout.is_zero() {
            return Err(CameraError::Timeout);
        }
        match TcpStream::connect_timeout(&address, timeout) {
            Ok(connected) => {
                stream = Some(connected);
                break;
            }
            Err(error) => {
                last_error = if error.kind() == std::io::ErrorKind::TimedOut {
                    CameraError::Timeout
                } else {
                    CameraError::Connect
                };
            }
        }
    }
    let mut stream = stream.ok_or(last_error)?;
    let _ = stream.set_read_timeout(Some(IO_TIMEOUT));
    let _ = stream.set_write_timeout(Some(IO_TIMEOUT));
    let _ = stream.set_nodelay(true);
    let accept = if method == "GET" && path.starts_with(SNAPSHOT_PATH) { "image/jpeg" } else { "*/*" };
    let mut request =
        format!("{method} {path} HTTP/1.1\r\nHost: {authority}\r\nAccept: {accept}\r\nConnection: close\r\n");
    if let Some(authorization) = authorization {
        request.push_str(&format!("Authorization: {authorization}\r\n"));
    }
    if !body.is_empty() {
        if let Some(content_type) = content_type {
            request.push_str(&format!("Content-Type: {content_type}\r\n"));
        }
        request.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    request.push_str("\r\n");
    stream.write_all(request.as_bytes()).map_err(|error| io_error(&error))?;
    if !body.is_empty() {
        stream.write_all(body).map_err(|error| io_error(&error))?;
    }

    let mut raw = Vec::new();
    let mut chunk = [0u8; 16 * 1024];
    loop {
        if response_complete(&raw) {
            break;
        }
        if Instant::now() >= deadline {
            return Err(CameraError::Timeout);
        }
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(read) => {
                raw.extend_from_slice(&chunk[..read]);
                if raw.len() > MAX_HEADER_BYTES + MAX_JPEG_BYTES + 64 * 1024 {
                    return Err(CameraError::TooLarge);
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(error) => {
                // A camera that holds the connection open past its own
                // announced body has still answered; anything less is a
                // timeout or a broken connection.
                if response_complete(&raw) {
                    break;
                }
                return Err(io_error(&error));
            }
        }
    }
    parse_response(&raw)
}

fn io_error(error: &std::io::Error) -> CameraError {
    match error.kind() {
        std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock => CameraError::Timeout,
        _ => CameraError::Io,
    }
}

/// Where the headers end in `raw`, when they have all arrived.
fn header_end(raw: &[u8]) -> Option<usize> {
    raw.windows(4).position(|window| window == b"\r\n\r\n").map(|at| at + 4)
}

/// Whether `raw` already holds a whole answer: headers plus the announced
/// body (content-length, or the closing chunk). An answer announcing
/// neither is complete only when the camera closes, which the read loop
/// sees as EOF.
fn response_complete(raw: &[u8]) -> bool {
    let Some(end) = header_end(raw) else { return false };
    if end > MAX_HEADER_BYTES {
        return true; // parse_response refuses it; no point reading more
    }
    let Ok(head) = std::str::from_utf8(&raw[..end]) else { return true };
    let body = &raw[end..];
    let mut content_length = None;
    let mut chunked = false;
    for line in head.lines().skip(1) {
        if let Some((name, value)) = line.split_once(':') {
            match name.trim().to_ascii_lowercase().as_str() {
                "content-length" => content_length = value.trim().parse::<usize>().ok(),
                "transfer-encoding" => chunked = value.to_ascii_lowercase().contains("chunked"),
                _ => {}
            }
        }
    }
    if chunked {
        return decode_chunked(body).is_some();
    }
    content_length.is_some_and(|length| body.len() >= length)
}

/// Parses a whole answer out of `raw`.
fn parse_response(raw: &[u8]) -> Result<HttpResponse, CameraError> {
    let end = header_end(raw).ok_or(CameraError::BadResponse)?;
    if end > MAX_HEADER_BYTES {
        return Err(CameraError::BadResponse);
    }
    let head = std::str::from_utf8(&raw[..end]).map_err(|_| CameraError::BadResponse)?;
    let mut lines = head.lines();
    let status_line = lines.next().ok_or(CameraError::BadResponse)?;
    let status = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse::<u16>().ok())
        .ok_or(CameraError::BadResponse)?;
    let mut headers = Vec::new();
    for line in lines {
        if line.is_empty() {
            continue;
        }
        // A folded header line continues the previous one.
        if (line.starts_with(' ') || line.starts_with('\t')) && !headers.is_empty() {
            let last: &mut (String, String) = headers.last_mut().expect("checked non-empty");
            last.1.push(' ');
            last.1.push_str(line.trim());
            continue;
        }
        if let Some((name, value)) = line.split_once(':') {
            headers.push((name.trim().to_ascii_lowercase(), value.trim().to_owned()));
        }
    }
    let rest = &raw[end..];
    let response = HttpResponse { status, headers, body: Vec::new() };
    let body = if response
        .header("transfer-encoding")
        .is_some_and(|value| value.to_ascii_lowercase().contains("chunked"))
    {
        decode_chunked(rest).ok_or(CameraError::BadResponse)?
    } else if let Some(length) =
        response.header("content-length").and_then(|value| value.trim().parse::<usize>().ok())
    {
        if length > MAX_JPEG_BYTES && status == 200 {
            return Err(CameraError::TooLarge);
        }
        rest[..length.min(rest.len())].to_vec()
    } else {
        rest.to_vec()
    };
    Ok(HttpResponse { body, ..response })
}

/// Undoes `Transfer-Encoding: chunked`; `None` while the closing chunk
/// hasn't arrived (or the framing is broken).
fn decode_chunked(raw: &[u8]) -> Option<Vec<u8>> {
    let mut body = Vec::new();
    let mut rest = raw;
    loop {
        let line_end = rest.windows(2).position(|window| window == b"\r\n")?;
        let size_text = std::str::from_utf8(&rest[..line_end]).ok()?;
        let size = usize::from_str_radix(size_text.split(';').next()?.trim(), 16).ok()?;
        rest = &rest[line_end + 2..];
        if size == 0 {
            return Some(body);
        }
        if rest.len() < size + 2 || &rest[size..size + 2] != b"\r\n" {
            return None;
        }
        body.extend_from_slice(&rest[..size]);
        if body.len() > MAX_JPEG_BYTES {
            return Some(body); // jpeg_body refuses it; stop growing
        }
        rest = &rest[size + 2..];
    }
}

/// The `Authorization` header answering a snapshot 401.
fn authorization_for(challenge: &HttpResponse, access_key: &str, uri: &str) -> Result<String, CameraError> {
    authorization_for_method(challenge, "GET", access_key, uri)
}

/// The `Authorization` header answering a 401 for `method` on `uri`: the
/// Digest answer is method-bound, so a POST (the talk path) needs its own.
pub(crate) fn authorization_for_method(
    challenge: &HttpResponse,
    method: &str,
    access_key: &str,
    uri: &str,
) -> Result<String, CameraError> {
    authorization_from_headers(
        challenge.headers_all("www-authenticate"),
        method,
        access_key,
        uri,
        1,
        &new_cnonce(),
    )
}

/// A fresh Digest client nonce, hex.
pub(crate) fn new_cnonce() -> String {
    data_encoding::HEXLOWER.encode(&rand::random::<[u8; 8]>())
}

/// The `Authorization` header answering a 401 challenge for one request:
/// Digest when offered (MD5, MD5-sess, SHA-256 and SHA-256-sess), Basic
/// only when that is all the camera speaks. The key itself is never sent
/// under Digest. Shared by the snapshot GET and the RTSP client's
/// DESCRIBE/SETUP/PLAY, which keep one cnonce per challenge and count
/// `nc` up per request as the RFC wants.
pub(crate) fn authorization_from_headers<'a>(
    challenges: impl Iterator<Item = &'a str>,
    method: &str,
    access_key: &str,
    uri: &str,
    nc: u32,
    cnonce: &str,
) -> Result<String, CameraError> {
    let mut basic = false;
    for header in challenges {
        for (scheme, params) in parse_challenges(header) {
            match scheme.to_ascii_lowercase().as_str() {
                "digest" => {
                    return digest_authorization(&params, USERNAME, access_key, method, uri, nc, cnonce);
                }
                "basic" => basic = true,
                _ => {}
            }
        }
    }
    if basic {
        let credentials = data_encoding::BASE64.encode(format!("{USERNAME}:{access_key}").as_bytes());
        return Ok(format!("Basic {credentials}"));
    }
    Err(CameraError::UnsupportedAuth)
}

/// Splits a `WWW-Authenticate` value into its challenges. Cameras send
/// one header per scheme or both comma-joined; a comma inside a quoted
/// realm is not a separator.
fn parse_challenges(header: &str) -> Vec<(String, Vec<(String, String)>)> {
    // A new challenge starts where a bare word (the scheme) is followed by
    // a space and then either a parameter (`key=`) or the end. Parameters
    // themselves are `key=value` or `key="value"`.
    let mut challenges: Vec<(String, Vec<(String, String)>)> = Vec::new();
    let bytes = header.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        // Skip separators between challenges/parameters.
        while at < bytes.len() && matches!(bytes[at], b' ' | b'\t' | b',') {
            at += 1;
        }
        if at >= bytes.len() {
            break;
        }
        let word_start = at;
        while at < bytes.len() && (bytes[at].is_ascii_alphanumeric() || matches!(bytes[at], b'-' | b'_')) {
            at += 1;
        }
        if at == word_start {
            break; // not a word: nothing more we can read
        }
        let word = &header[word_start..at];
        let mut probe = at;
        while probe < bytes.len() && matches!(bytes[probe], b' ' | b'\t') {
            probe += 1;
        }
        if probe < bytes.len() && bytes[probe] == b'=' {
            // A parameter of the current challenge.
            at = probe + 1;
            while at < bytes.len() && matches!(bytes[at], b' ' | b'\t') {
                at += 1;
            }
            let value = if at < bytes.len() && bytes[at] == b'"' {
                at += 1;
                let mut value = String::new();
                while at < bytes.len() && bytes[at] != b'"' {
                    if bytes[at] == b'\\' && at + 1 < bytes.len() {
                        at += 1;
                    }
                    // Bytes of a UTF-8 value pass through one by one; the
                    // header was already text, so collect char-wise.
                    let ch_len = utf8_len(bytes[at]);
                    value.push_str(&header[at..(at + ch_len).min(header.len())]);
                    at += ch_len;
                }
                at = (at + 1).min(bytes.len()); // the closing quote
                value
            } else {
                let value_start = at;
                while at < bytes.len() && !matches!(bytes[at], b',' | b' ' | b'\t') {
                    at += 1;
                }
                header[value_start..at].to_owned()
            };
            if let Some((_, params)) = challenges.last_mut() {
                params.push((word.to_ascii_lowercase(), value));
            }
        } else {
            // A scheme word: a new challenge begins.
            challenges.push((word.to_owned(), Vec::new()));
        }
    }
    challenges
}

fn utf8_len(first: u8) -> usize {
    match first {
        0x00..=0x7F => 1,
        0xC0..=0xDF => 2,
        0xE0..=0xEF => 3,
        _ => 4,
    }
}

/// Which hash a Digest challenge asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DigestAlgorithm {
    Md5,
    Md5Sess,
    Sha256,
    Sha256Sess,
}

impl DigestAlgorithm {
    fn parse(value: Option<&str>) -> Result<Self, CameraError> {
        match value.map(|v| v.trim().to_ascii_uppercase()).as_deref() {
            None | Some("MD5") => Ok(Self::Md5),
            Some("MD5-SESS") => Ok(Self::Md5Sess),
            Some("SHA-256") | Some("SHA256") => Ok(Self::Sha256),
            Some("SHA-256-SESS") | Some("SHA256-SESS") => Ok(Self::Sha256Sess),
            Some(_) => Err(CameraError::UnsupportedAuth),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Md5 => "MD5",
            Self::Md5Sess => "MD5-sess",
            Self::Sha256 => "SHA-256",
            Self::Sha256Sess => "SHA-256-sess",
        }
    }

    fn hash(self, text: &str) -> String {
        match self {
            Self::Md5 | Self::Md5Sess => md5_hex(text.as_bytes()),
            Self::Sha256 | Self::Sha256Sess => {
                data_encoding::HEXLOWER.encode(&Sha256::digest(text.as_bytes()))
            }
        }
    }

    fn is_sess(self) -> bool {
        matches!(self, Self::Md5Sess | Self::Sha256Sess)
    }
}

/// Builds the Digest `Authorization` header for one challenge and one
/// request (`method` and `uri` are hashed into the answer, `nc` counts
/// the requests made under this challenge with this `cnonce`).
fn digest_authorization(
    params: &[(String, String)],
    username: &str,
    access_key: &str,
    method: &str,
    uri: &str,
    nc: u32,
    cnonce: &str,
) -> Result<String, CameraError> {
    let param = |name: &str| params.iter().find(|(key, _)| key == name).map(|(_, value)| value.as_str());
    let realm = param("realm").unwrap_or_default();
    let nonce = param("nonce").ok_or(CameraError::UnsupportedAuth)?;
    let algorithm = DigestAlgorithm::parse(param("algorithm"))?;
    // qop, when offered, must include auth; auth-int alone we don't speak.
    let qop = match param("qop") {
        None => None,
        Some(offered) if offered.split(',').any(|q| q.trim() == "auth") => Some("auth"),
        Some(_) => return Err(CameraError::UnsupportedAuth),
    };
    let nc = format!("{nc:08x}");
    let mut ha1 = algorithm.hash(&format!("{username}:{realm}:{access_key}"));
    if algorithm.is_sess() {
        ha1 = algorithm.hash(&format!("{ha1}:{nonce}:{cnonce}"));
    }
    let ha2 = algorithm.hash(&format!("{method}:{uri}"));
    let response = match qop {
        Some(qop) => algorithm.hash(&format!("{ha1}:{nonce}:{nc}:{cnonce}:{qop}:{ha2}")),
        None => algorithm.hash(&format!("{ha1}:{nonce}:{ha2}")),
    };
    let quote = |value: &str| value.replace('\\', "\\\\").replace('"', "\\\"");
    let mut header = format!(
        "Digest username=\"{}\", realm=\"{}\", nonce=\"{}\", uri=\"{}\", response=\"{response}\", algorithm={}",
        quote(username),
        quote(realm),
        quote(nonce),
        quote(uri),
        algorithm.name(),
    );
    if let Some(qop) = qop {
        header.push_str(&format!(", qop={qop}, nc={nc}, cnonce=\"{cnonce}\""));
    }
    if let Some(opaque) = param("opaque") {
        header.push_str(&format!(", opaque=\"{}\"", quote(opaque)));
    }
    Ok(header)
}

/// MD5 (RFC 1321) as lowercase hex, implemented here because the app
/// links no MD5 crate and Digest authentication is its only use.
fn md5_hex(input: &[u8]) -> String {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, //
        5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, //
        4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, //
        6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501,
        0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821,
        0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d, 0x02441453, 0xd8a1e681, 0xe7d3fbc8,
        0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed, 0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a,
        0xfffa3942, 0x8771f681, 0x6d9d6122, 0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70,
        0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665,
        0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb, 0xeb86d391,
    ];
    let mut message = input.to_vec();
    let bit_len = (input.len() as u64).wrapping_mul(8);
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&bit_len.to_le_bytes());
    let (mut a0, mut b0, mut c0, mut d0) = (0x67452301u32, 0xefcdab89u32, 0x98badcfeu32, 0x10325476u32);
    for block in message.as_chunks::<64>().0 {
        let mut words = [0u32; 16];
        for (word, bytes) in words.iter_mut().zip(block.as_chunks::<4>().0) {
            *word = u32::from_le_bytes(*bytes);
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let sum = a.wrapping_add(f).wrapping_add(K[i]).wrapping_add(words[g]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(sum.rotate_left(S[i]));
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }
    let mut digest = Vec::with_capacity(16);
    for word in [a0, b0, c0, d0] {
        digest.extend_from_slice(&word.to_le_bytes());
    }
    data_encoding::HEXLOWER.encode(&digest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn md5_matches_the_rfc_vectors() {
        assert_eq!(md5_hex(b""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(md5_hex(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(md5_hex(b"message digest"), "f96b697d7cb7938d525a2f31aaf161d0");
        assert_eq!(md5_hex(b"abcdefghijklmnopqrstuvwxyz"), "c3fcd3d76192e4007dfb496cca67e13b");
        assert_eq!(
            md5_hex(b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789"),
            "d174ab98d277d9f5a5611c2c9f419d9f"
        );
        assert_eq!(
            md5_hex(b"12345678901234567890123456789012345678901234567890123456789012345678901234567890"),
            "57edf4a22be3c955ac49da2e2107b67a"
        );
    }

    #[test]
    fn digest_response_matches_the_rfc_example() {
        // RFC 7616 §3.9.1, with the example's cnonce forced by checking
        // the hash chain directly: the header builder picks its own.
        let ha1 = md5_hex(b"Mufasa:http-auth@example.org:Circle of Life");
        let ha2 = md5_hex(b"GET:/dir/index.html");
        let response = md5_hex(
            format!(
                "{ha1}:7ypf/xlj9XXwfDPEoM4URrv/xwf94BcCAzFZH4GiTo0v:00000001:\
                 f2/wE4q74E6zIJEtWaHKaf5wv/H5QzzpXusqGemxURZJ:auth:{ha2}"
            )
            .as_bytes(),
        );
        assert_eq!(response, "8ca523f5e9506fed4657c9700eebdbec");
    }

    fn ceilings(max_width: u32, max_height: u32) -> PcCameraStreamStart {
        PcCameraStreamStart { max_width, max_height, fps: 30, bitrate: 2_500_000 }
    }

    #[test]
    fn thumbnail_ceilings_pull_the_sub_stream_and_page_ceilings_the_main() {
        assert_eq!(live_stream_kind(&ceilings(640, 360)), rtsp::StreamKind::Thumbnail);
        assert_eq!(live_stream_kind(&ceilings(320, 240)), rtsp::StreamKind::Thumbnail);
        assert_eq!(live_stream_kind(&ceilings(1280, 720)), rtsp::StreamKind::Page);
        assert_eq!(live_stream_kind(&ceilings(1920, 1080)), rtsp::StreamKind::Page);
        // One side over the thumbnail box is a page ask.
        assert_eq!(live_stream_kind(&ceilings(641, 360)), rtsp::StreamKind::Page);
        assert_eq!(live_stream_kind(&ceilings(640, 361)), rtsp::StreamKind::Page);
        assert_eq!(rtsp::StreamKind::Thumbnail.subtype(), 1);
        assert_eq!(rtsp::StreamKind::Page.subtype(), 0);
    }

    #[test]
    fn the_presentation_clock_survives_the_rtp_wrap_and_a_reconnect() {
        let mut clock = PtsClock::default();
        assert_eq!(clock.pts_us(90_000), 0);
        assert_eq!(clock.pts_us(93_600), 40_000); // 25 fps
        // Across the u32 wrap the difference is still one frame.
        let mut clock = PtsClock::default();
        assert_eq!(clock.pts_us(u32::MAX - 1_799), 0);
        assert_eq!(clock.pts_us(1_800), 40_000);
        // A reconnected session's clock restarts anywhere; the
        // presentation time continues from the last unit sent.
        clock.reset_session();
        assert_eq!(clock.pts_us(7_777_777), 40_000);
        assert_eq!(clock.pts_us(7_777_777 + 3_600), 80_000);
    }

    #[test]
    fn the_live_config_carries_the_camera_format() {
        let format = rtsp::StreamFormat {
            width: 1920,
            height: 1080,
            fps: Some(25),
            sps: vec![0x67, 0x64, 0x00, 0x28],
            pps: vec![0x68, 0xEE, 0x3C, 0x80],
        };
        let config = live_config(&format, &ceilings(1920, 1080));
        assert_eq!(config.codec, "h264");
        assert_eq!((config.width, config.height, config.fps), (1920, 1080, 25));
        assert_eq!(config.sps, format.sps);
        assert_eq!(config.pps, format.pps);
        // No declared rate: the phone's ceiling is what is said.
        let undeclared = rtsp::StreamFormat { fps: None, ..format };
        assert_eq!(live_config(&undeclared, &ceilings(640, 360)).fps, 30);
    }

    #[test]
    fn hosts_are_tidied_and_checked() {
        assert_eq!(normalize_host("192.168.1.10").unwrap(), "192.168.1.10");
        assert_eq!(normalize_host(" http://camera.local:8080/ ").unwrap(), "camera.local:8080");
        assert_eq!(normalize_host("[::1]:8080").unwrap(), "[::1]:8080");
        assert_eq!(normalize_host("::1").unwrap(), "::1");
        assert_eq!(normalize_host("https://192.168.1.10"), Err(CameraError::HttpsNotSupported));
        for bad in [
            "",
            "192.168.1.10/cgi-bin",
            "admin@192.168.1.10",
            "host name",
            "host:0",
            "host:99999",
            "-host",
            "a..b",
        ] {
            assert_eq!(normalize_host(bad), Err(CameraError::InvalidHost), "{bad}");
        }
        assert_eq!(
            parse_authority("camera.local:8080").unwrap(),
            ("camera.local:8080".into(), "camera.local".into(), 8080)
        );
        assert_eq!(parse_authority("::1").unwrap(), ("[::1]".into(), "::1".into(), 80));
    }

    #[test]
    fn challenges_parse_quoted_commas_and_two_schemes() {
        let challenges = parse_challenges(
            "Digest realm=\"Login to, camera\", nonce=\"abc123\", qop=\"auth,auth-int\", algorithm=MD5, opaque=\"xyz\", Basic realm=\"camera\"",
        );
        assert_eq!(challenges.len(), 2);
        assert_eq!(challenges[0].0, "Digest");
        let param =
            |name: &str| challenges[0].1.iter().find(|(key, _)| key == name).map(|(_, value)| value.as_str());
        assert_eq!(param("realm"), Some("Login to, camera"));
        assert_eq!(param("nonce"), Some("abc123"));
        assert_eq!(param("qop"), Some("auth,auth-int"));
        assert_eq!(param("algorithm"), Some("MD5"));
        assert_eq!(param("opaque"), Some("xyz"));
        assert_eq!(challenges[1].0, "Basic");
    }

    #[test]
    fn dahua_digest_variants_and_stale_nonces() {
        // The shape Dahua/Mibo firmware sends: no spaces after commas,
        // realm naming the serial, qop and opaque quoted, no algorithm.
        let header = "Digest realm=\"Login to 7K0EXAMPLE\",qop=\"auth\",nonce=\"2109503158\",opaque=\"c030d02c0c128144ebfd5edcf11b54ffad75c010\"";
        let authorization =
            authorization_from_headers([header].into_iter(), "GET", "ChAvE123", SNAPSHOT_PATH, 1, "0a1b2c3d")
                .unwrap();
        let ha1 = md5_hex(b"admin:Login to 7K0EXAMPLE:ChAvE123");
        let ha2 = md5_hex(format!("GET:{SNAPSHOT_PATH}").as_bytes());
        let response = md5_hex(format!("{ha1}:2109503158:00000001:0a1b2c3d:auth:{ha2}").as_bytes());
        assert!(authorization.contains(&format!("response=\"{response}\"")), "{authorization}");
        assert!(authorization.contains("opaque=\"c030d02c0c128144ebfd5edcf11b54ffad75c010\""));
        assert!(!authorization.contains("ChAvE123"), "the key itself is never sent");
        // Case matters: a lower-cased key answers differently.
        let other =
            authorization_from_headers([header].into_iter(), "GET", "chave123", SNAPSHOT_PATH, 1, "0a1b2c3d")
                .unwrap();
        assert_ne!(authorization, other);
        // stale=true is read in its Dahua spellings, and only then.
        assert!(challenge_is_stale(
            ["Digest realm=\"camera\", nonce=\"n2\", qop=\"auth\", stale=true"].into_iter()
        ));
        assert!(challenge_is_stale(["Digest stale=\"TRUE\", nonce=\"n2\""].into_iter()));
        assert!(!challenge_is_stale(["Digest nonce=\"n2\", qop=\"auth\""].into_iter()));
        assert!(!challenge_is_stale(["Basic realm=\"camera\""].into_iter()));
    }

    #[test]
    fn a_pasted_key_is_trimmed_but_never_case_folded() {
        let config =
            CameraConfig { host: "192.168.1.10".into(), access_key: "  ChAvE123\n".into(), sealed_key: None }
                .validated()
                .unwrap();
        assert_eq!(config.access_key, "ChAvE123");
    }

    #[test]
    fn a_stale_nonce_earns_one_more_snapshot_try() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let host = listener.local_addr().unwrap().to_string();
        let requests = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = requests.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { break };
                let seen = counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let mut request = Vec::new();
                let mut buf = [0u8; 4096];
                loop {
                    match stream.read(&mut buf) {
                        Ok(0) => break,
                        Ok(read) => {
                            request.extend_from_slice(&buf[..read]);
                            if header_end(&request).is_some() {
                                break;
                            }
                        }
                        Err(_) => break,
                    }
                }
                let answer: &[u8] = match seen {
                    0 => b"HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Digest realm=\"Login to 7K0EXAMPLE\",qop=\"auth\",nonce=\"old\",opaque=\"op\"\r\nContent-Length: 0\r\n\r\n",
                    1 => b"HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Digest realm=\"Login to 7K0EXAMPLE\",qop=\"auth\",nonce=\"fresh\",opaque=\"op\",stale=true\r\nContent-Length: 0\r\n\r\n",
                    _ => b"HTTP/1.1 200 OK\r\nContent-Type: image/jpeg\r\nContent-Length: 4\r\n\r\n\xff\xd8\xff\xd9",
                };
                let _ = stream.write_all(answer);
            }
        });
        let config = CameraConfig { host, access_key: "segredo".into(), sealed_key: None };
        // Too small to carry dimensions, so the sub-stream fallback
        // asks again and also fails the frame check: what matters is
        // the stale retry got past authentication at all.
        let _ = fetch_snapshot(&config);
        assert!(requests.load(std::sync::atomic::Ordering::SeqCst) >= 3);
    }

    #[test]
    fn responses_parse_by_length_and_by_chunks() {
        let jpeg = [0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 0xFF, 0xD9];
        let mut raw =
            format!("HTTP/1.1 200 OK\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\n\r\n", jpeg.len())
                .into_bytes();
        raw.extend_from_slice(&jpeg);
        raw.extend_from_slice(b"trailing");
        let response = parse_response(&raw).unwrap();
        assert_eq!(response.status, 200);
        assert_eq!(jpeg_body(response).unwrap(), jpeg);
        assert!(response_complete(&raw));

        let mut raw = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n4\r\n".to_vec();
        raw.extend_from_slice(&jpeg[..4]);
        raw.extend_from_slice(b"\r\n4\r\n");
        raw.extend_from_slice(&jpeg[4..]);
        raw.extend_from_slice(b"\r\n0\r\n\r\n");
        assert!(response_complete(&raw));
        assert_eq!(parse_response(&raw).unwrap().body, jpeg);
        // Half a chunked answer is not complete.
        assert!(!response_complete(&raw[..raw.len() - 8]));

        let login =
            parse_response(b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 5\r\n\r\nhello")
                .unwrap();
        assert_eq!(jpeg_body(login), Err(CameraError::NotImage));
    }

    #[test]
    fn the_stored_section_never_holds_the_clear_key() {
        let config = CameraConfig {
            host: "192.168.1.10".into(),
            access_key: "segredo-da-camera".into(),
            sealed_key: None,
        };
        let stored = config.stored_value();
        let text = stored.to_string();
        assert!(!text.contains("segredo-da-camera"), "{text}");
        assert!(stored.get("access_key").is_none());
        let back = CameraConfig::from_deck_json(&format!("{{\"camera\":{stored}}}"));
        assert_eq!(back, config);
        // Debug doesn't leak it either.
        assert!(!format!("{config:?}").contains("segredo-da-camera"));
    }

    #[test]
    fn a_hand_edited_plain_key_is_read_and_the_defaults_are_off() {
        let config = CameraConfig::from_deck_json(
            r#"{"pages":[],"camera":{"host":"192.168.1.10","access_key":"abc123"}}"#,
        );
        assert_eq!(config.access_key, "abc123");
        assert!(config.is_configured());
        // No section, broken JSON, and a section of the wrong shape all
        // read as "not configured", never as an error.
        for text in ["{}", "not json", r#"{"camera":42}"#, r#"{"camera":{"host":7}}"#] {
            assert!(!CameraConfig::from_deck_json(text).is_configured(), "{text}");
        }
        assert!(CameraConfig::default().is_default());
    }

    /// A one-camera stand-in: 401 with a Digest challenge first, then the
    /// JPEG once an Authorization header shows up. Counts the requests.
    fn mock_camera() -> (String, Arc<std::sync::atomic::AtomicUsize>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let host = listener.local_addr().unwrap().to_string();
        let requests = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = requests.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { break };
                counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let mut request = Vec::new();
                let mut buf = [0u8; 4096];
                // Read the request head.
                loop {
                    match stream.read(&mut buf) {
                        Ok(0) => break,
                        Ok(read) => {
                            request.extend_from_slice(&buf[..read]);
                            if header_end(&request).is_some() {
                                break;
                            }
                        }
                        Err(_) => break,
                    }
                }
                let request = String::from_utf8_lossy(&request);
                assert!(request.starts_with(&format!("GET {SNAPSHOT_PATH} ")), "{request}");
                if request.contains("Authorization: Digest ") {
                    assert!(request.contains("username=\"admin\""), "{request}");
                    assert!(!request.contains("segredo"), "the key itself is never sent");
                    // SOI, a start-of-frame saying 1280x720, EOI.
                    let jpeg: [u8; 21] = [
                        0xFF, 0xD8, 0xFF, 0xC0, 0x00, 0x11, 0x08, 0x02, 0xD0, 0x05, 0x00, 0x03, 0x01, 0x22,
                        0x00, 0x02, 0x11, 0x01, 0x03, 0x11, 0x01,
                    ];
                    let mut jpeg = jpeg.to_vec();
                    jpeg.extend_from_slice(&[0xFF, 0xD9]);
                    let head = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\n\r\n",
                        jpeg.len()
                    );
                    let _ = stream.write_all(head.as_bytes());
                    let _ = stream.write_all(&jpeg);
                } else {
                    let _ = stream.write_all(
                        b"HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Digest realm=\"camera\", nonce=\"0123456789abcdef\", qop=\"auth\", algorithm=MD5\r\nContent-Length: 0\r\n\r\n",
                    );
                }
            }
        });
        (host, requests)
    }

    #[test]
    fn a_snapshot_authenticates_once_and_then_comes_from_the_cache() {
        let (host, requests) = mock_camera();
        let config = CameraConfig { host, access_key: "segredo".into(), sealed_key: None };
        let collector = Collector::default();
        let picture = collector.snapshot(&config).unwrap();
        assert_eq!(&picture.jpeg[..2], &[0xFF, 0xD8]);
        assert!(picture.fetched_at_ms > 0);
        // The 401 and the authenticated retry.
        assert_eq!(requests.load(std::sync::atomic::Ordering::SeqCst), 2);
        // Inside the cache window the camera is not asked again.
        let again = collector.snapshot(&config).unwrap();
        assert!(Arc::ptr_eq(&picture.jpeg, &again.jpeg));
        assert_eq!(picture.fetched_at_ms, again.fetched_at_ms);
        assert_eq!(requests.load(std::sync::atomic::Ordering::SeqCst), 2);
        // A fresh ask (the Test button) goes back to the camera.
        collector.snapshot_fresh(&config).unwrap();
        assert_eq!(requests.load(std::sync::atomic::Ordering::SeqCst), 4);
        // Another camera never gets this one's cached frame.
        let other = CameraConfig { access_key: "outra".into(), ..config.clone() };
        collector.snapshot(&other).unwrap();
        assert_eq!(requests.load(std::sync::atomic::Ordering::SeqCst), 6);
    }

    #[test]
    fn jpeg_dimensions_come_from_the_header() {
        // APP0 segment first, then SOF0: 1920x1080.
        let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, 1, 2];
        jpeg.extend_from_slice(&[
            0xFF, 0xC0, 0x00, 0x11, 0x08, 0x04, 0x38, 0x07, 0x80, 0x03, 0x01, 0x22, 0x00, 0x02, 0x11, 0x01,
            0x03, 0x11, 0x01, 0xFF, 0xD9,
        ]);
        assert_eq!(jpeg_dimensions(&jpeg), Some((1920, 1080)));
        assert!(fits_frame(&jpeg));
        assert_eq!(jpeg_dimensions(&[0xFF, 0xD8, 0xFF, 0xD9]), None);
        assert!(!fits_frame(&[0xFF, 0xD8, 0xFF, 0xD9]));
    }

    #[test]
    fn an_oversized_main_stream_falls_back_to_the_sub_stream() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let host = listener.local_addr().unwrap().to_string();
        let paths = Arc::new(Mutex::new(Vec::new()));
        let seen = paths.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { break };
                let mut request = Vec::new();
                let mut buf = [0u8; 4096];
                loop {
                    match stream.read(&mut buf) {
                        Ok(0) => break,
                        Ok(read) => {
                            request.extend_from_slice(&buf[..read]);
                            if header_end(&request).is_some() {
                                break;
                            }
                        }
                        Err(_) => break,
                    }
                }
                let request = String::from_utf8_lossy(&request).into_owned();
                seen.lock().unwrap().push(request.clone());
                // SOI + SOF0 (1280x720) + padding + EOI; the main stream
                // pads past the frame limit, the sub-stream doesn't.
                let mut jpeg = vec![
                    0xFF, 0xD8, 0xFF, 0xC0, 0x00, 0x11, 0x08, 0x02, 0xD0, 0x05, 0x00, 0x03, 0x01, 0x22, 0x00,
                    0x02, 0x11, 0x01, 0x03, 0x11, 0x01,
                ];
                if !request.contains("subtype=1") {
                    jpeg.resize(zorya_core::MAX_PC_CAMERA_FRAME_BYTES + 1024, 0x11);
                }
                jpeg.extend_from_slice(&[0xFF, 0xD9]);
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\n\r\n",
                    jpeg.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(&jpeg);
            }
        });
        let config = CameraConfig { host, access_key: "segredo".into(), ..CameraConfig::default() };
        let picture = fetch_snapshot(&config).unwrap();
        assert!(picture.len() <= zorya_core::MAX_PC_CAMERA_FRAME_BYTES);
        let paths = paths.lock().unwrap();
        assert_eq!(paths.len(), 2);
        assert!(paths[0].contains("channel=1 "), "{}", paths[0]);
        assert!(paths[1].contains("channel=1&subtype=1"), "{}", paths[1]);
    }

    #[test]
    fn an_unconfigured_camera_is_never_asked() {
        let collector = Collector::default();
        assert_eq!(collector.snapshot(&CameraConfig::default()).unwrap_err(), CameraError::NotConfigured);
        assert_eq!(fetch_snapshot(&CameraConfig::default()), Err(CameraError::NotConfigured));
    }
}
