// SPDX-License-Identifier: GPL-3.0-or-later
//! Live video from the same Intelbras Mibo (Dahua) camera the snapshot
//! path in [`super`] reads stills from: a minimal RTSP client over TCP
//! with interleaved RTP, depacketizing H.264 into Annex-B access units.
//! Nothing is decoded or re-encoded here; the units are the camera's own
//! bitstream, reframed, so whoever consumes them (the core stream front,
//! when it lands) pays no transcode and loses no quality.
//!
//! Deliberately lazy, like the snapshot collector: the camera is only
//! contacted while a [`StreamHandle`] is alive. Dropping the handle (or
//! the sink answering [`ControlFlow::Break`]) tears the session down, so
//! "someone is watching" and "the camera is streaming" stay the same
//! fact. While the handle lives, a dropped connection is retried with
//! backoff; a refused key or a non-H.264 stream ends the stream instead
//! of hammering the camera.
//!
//! The access key never leaves this PC except to the camera itself, as a
//! Digest answer (the same code the snapshot path uses, in [`super`]);
//! the sink only ever sees access units and state, never the camera's
//! address or key. No new dependencies: RTSP, SDP, RTP and the H.264
//! depacketizer (single NAL, STAP-A, FU-A) are implemented here on `std`
//! alone, the way the snapshot HTTP client is hand-rolled in [`super`].
//!
//! Two stream shapes, matching the two Deck surfaces: the camera's
//! sub-stream for the panel thumbnail, its main stream for the camera
//! page. The camera scales the sub-stream itself, which no re-encode on
//! this PC could do as cheaply.
//!
//! ```ignore
//! let handle = pc_camera::rtsp::start(&config, StreamKind::Page, |unit| {
//!     // Hand `unit.annex_b` to the core stream; Break ends the stream.
//!     std::ops::ControlFlow::Continue(())
//! })?;
//! // Dropping `handle` stops the stream.
//! ```

use std::{
    collections::VecDeque,
    fmt,
    io::{Read, Write},
    net::{TcpStream, ToSocketAddrs},
    ops::ControlFlow,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

use super::{CameraConfig, CameraError};

/// The RTSP port these cameras listen on. The configured host's port, if
/// any, is the snapshot HTTP port and is not reused here.
pub const RTSP_PORT: u16 = 554;
/// The Dahua/Mibo live endpoint, channel 1, main stream.
pub const MAIN_STREAM_PATH: &str = "/cam/realmonitor?channel=1&subtype=0";
/// The same endpoint's sub-stream: the camera's own scaled-down picture.
pub const SUB_STREAM_PATH: &str = "/cam/realmonitor?channel=1&subtype=1";

/// Response headers bigger than this are not a camera answering.
const MAX_HEADER_BYTES: usize = 16 * 1024;
/// An SDP body bigger than this is not a camera answering.
const MAX_BODY_BYTES: usize = 256 * 1024;
/// One interleaved RTP packet bigger than this is refused: even a main
/// stream's FU-A fragments stay far under it.
const MAX_RTP_BYTES: usize = 2 * 1024 * 1024;
/// One access unit bigger than this is dropped (and the stream waits for
/// the next keyframe): a 1080p keyframe is well under it, and it is the
/// cap the core stream puts on one unit, so a bigger one could never be
/// handed on anyway.
const MAX_ACCESS_UNIT_BYTES: usize = 4 * 1024 * 1024;
/// How often the streaming loop wakes to check the stop flag and the
/// keepalive clock while no picture is arriving.
const READ_TICK: Duration = Duration::from_millis(250);

/// Which of the camera's streams to pull.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StreamKind {
    /// The sub-stream (`subtype=1`), for the panel thumbnail.
    Thumbnail,
    /// The main stream (`subtype=0`), for the camera page.
    Page,
}

impl StreamKind {
    /// The Dahua `subtype` this kind asks for.
    #[cfg(test)]
    pub fn subtype(self) -> u8 {
        match self {
            StreamKind::Thumbnail => 1,
            StreamKind::Page => 0,
        }
    }

    /// The RTSP path this kind asks for (host and port are added).
    pub fn path(self) -> &'static str {
        match self {
            StreamKind::Thumbnail => SUB_STREAM_PATH,
            StreamKind::Page => MAIN_STREAM_PATH,
        }
    }
}

/// One picture out of the camera: Annex-B H.264 (`00 00 00 01` before
/// every NAL unit), exactly the camera's bitstream, depacketized but
/// never re-encoded. A keyframe unit carries SPS and PPS (from the SDP
/// or in band), so a decoder can start on any unit with
/// [`AccessUnit::keyframe`] set; units before the first keyframe of a
/// session are held back rather than handed over undecodable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessUnit {
    /// The Annex-B bytes.
    pub annex_b: Vec<u8>,
    /// Whether this unit holds an IDR slice, with SPS/PPS in band: the
    /// one kind of unit a decoder can start from alone, and exactly what
    /// the core stream means by a keyframe. (An intra slice without IDR
    /// can restart this client's chain, but is not flagged: downstream
    /// gates wait for IDR.)
    pub keyframe: bool,
    /// The RTP timestamp (90 kHz clock) the camera stamped on the unit:
    /// differences between units are the camera's own frame timing.
    pub rtp_timestamp: u32,
    /// When this PC finished receiving the unit, milliseconds since the
    /// Unix epoch, as the snapshot path stamps its stills.
    pub received_at_ms: u64,
}

/// The sound codecs these cameras offer on the RTSP audio track. G.711
/// (PCMA/PCMU, 8 kHz) is what the Mibo line sends and what
/// `crate::camera_features` decodes; AAC is reported honestly and left
/// undecoded there rather than faked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioCodec {
    /// G.711 A-law (`PCMA`, static payload type 8).
    Pcma,
    /// G.711 mu-law (`PCMU`, static payload type 0).
    Pcmu,
    /// AAC (`MPEG4-GENERIC`, RFC 3640 framing already undone).
    Aac,
}

impl AudioCodec {
    /// The SDP `rtpmap` name, for messages.
    pub fn name(self) -> &'static str {
        match self {
            AudioCodec::Pcma => "PCMA",
            AudioCodec::Pcmu => "PCMU",
            AudioCodec::Aac => "AAC",
        }
    }
}

/// One packet of camera sound: the RTP payload with its headers (and,
/// for AAC, its AU headers) stripped, still encoded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioPacket {
    /// How `payload` is encoded.
    pub codec: AudioCodec,
    /// The encoded sound (for G.711, one byte per sample).
    pub payload: Vec<u8>,
    /// Sample rate from the SDP (8000 for G.711).
    pub sample_rate: u32,
    /// Channel count from the SDP (1 on these cameras).
    pub channels: u16,
    /// The RTP timestamp the camera stamped on the packet.
    pub rtp_timestamp: u32,
    /// When this PC finished receiving it, milliseconds since the epoch.
    pub received_at_ms: u64,
}

/// Why a stream didn't start, or ended. Wraps the snapshot path's
/// [`CameraError`] for everything the two paths share (configuration,
/// connection, authentication), and adds the two failures only a live
/// stream has. Nothing here carries the access key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamError {
    /// A failure the snapshot path also knows (see [`CameraError`]).
    Camera(CameraError),
    /// The camera's video track is not H.264 (the name it offered, e.g.
    /// `"H265"`): this client depacketizes H.264 only, and transcoding
    /// on the PC is exactly what the live path exists to avoid.
    UnsupportedCodec(String),
    /// The camera answered an RTSP status we can't proceed past (other
    /// than the 401 authentication dance, which is handled inside).
    RtspStatus(u16),
}

impl StreamError {
    /// Whether retrying could ever help. A refused key, a missing
    /// endpoint, an authentication scheme or codec we don't speak, and a
    /// camera that refuses TCP-interleaved transport (461) end the
    /// stream; connection, timeout and transient status failures are
    /// retried with backoff while the handle lives.
    pub fn is_fatal(&self) -> bool {
        match self {
            StreamError::Camera(error) => matches!(
                error,
                CameraError::NotConfigured
                    | CameraError::InvalidHost
                    | CameraError::HttpsNotSupported
                    | CameraError::Unauthorized
                    | CameraError::NotFound
                    | CameraError::UnsupportedAuth
            ),
            StreamError::UnsupportedCodec(_) => true,
            StreamError::RtspStatus(status) => matches!(status, 400 | 403 | 404 | 461),
        }
    }
}

impl fmt::Display for StreamError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StreamError::Camera(error) => write!(f, "{error}"),
            StreamError::UnsupportedCodec(codec) => {
                write!(f, "camera streams {codec}, not H.264")
            }
            StreamError::RtspStatus(status) => write!(f, "camera answered RTSP {status}"),
        }
    }
}

impl std::error::Error for StreamError {}

impl From<CameraError> for StreamError {
    fn from(error: CameraError) -> Self {
        StreamError::Camera(error)
    }
}

/// The picture format behind the access units: what a decoder (and the
/// core stream's config packet) needs before the first keyframe. Width
/// and height are the SPS's cropped picture size; `fps` is the SPS's VUI
/// timing when the camera writes it, else `None` (the units' RTP
/// timestamps still say the real rate). Announced through
/// [`AccessUnitSink::on_format`] when first known — from the SDP, before
/// [`StreamState::Playing`] when the SDP carries parameter sets — and
/// again whenever it changes, including after a reconnect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamFormat {
    /// Picture width in pixels.
    pub width: u32,
    /// Picture height in pixels.
    pub height: u32,
    /// Frames per second the SPS declares, when it declares any.
    pub fps: Option<u32>,
    /// The SPS NAL unit, raw (no start code), header byte included.
    pub sps: Vec<u8>,
    /// The PPS NAL unit, the same way.
    pub pps: Vec<u8>,
}

/// Where a stream stands, reported to the sink as it changes. The core
/// stream front turns these into whatever the phone is told; the words
/// are not chosen here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamState {
    /// A connection attempt (the first, or a retry) has started.
    Connecting,
    /// DESCRIBE/SETUP/PLAY are done and access units are flowing (the
    /// first may still wait for the camera's next keyframe).
    Playing,
    /// The session dropped; the next attempt is in `retry_in`, for as
    /// long as the handle lives.
    Reconnecting {
        /// Why the session dropped.
        error: StreamError,
        /// How long until the next attempt.
        retry_in: Duration,
    },
    /// The stream is over: `error` is `None` when it ended because the
    /// handle was dropped or the sink asked to stop, and `Some` for a
    /// fatal failure (see [`StreamError::is_fatal`]).
    Ended {
        /// The fatal failure, when there was one.
        error: Option<StreamError>,
    },
}

/// Whoever consumes a stream: access units as the camera produces them,
/// and state changes as they happen. Called on the stream's own thread;
/// a slow sink slows the reading of the camera socket, so handing units
/// to a queue and returning is the intended shape. Answering
/// [`ControlFlow::Break`] ends the stream (the handle then just needs
/// dropping). A plain `FnMut(AccessUnit) -> ControlFlow<()>` closure is
/// a sink that ignores state.
pub trait AccessUnitSink: Send {
    /// One access unit. `Break` ends the stream after this unit.
    fn on_access_unit(&mut self, unit: AccessUnit) -> ControlFlow<()>;

    /// The picture format, first known and on every change; a keyframe
    /// access unit follows it. The default ignores it.
    fn on_format(&mut self, _format: &StreamFormat) {}

    /// A state change; the default ignores it.
    fn on_state(&mut self, _state: &StreamState) {}

    /// Whether this session carries sound, said once after PLAY when
    /// [`StreamOptions::want_audio`] was set: the codec, rate and
    /// channels the SDP offered, or `None` when the camera offered no
    /// audio track this client speaks (or its SETUP was refused) — so
    /// a listener can say so instead of waiting in silence. The
    /// default ignores it.
    fn on_audio_track(&mut self, _codec: Option<AudioCodec>, _sample_rate: u32, _channels: u16) {}

    /// One packet of camera sound, when the audio track was set up.
    /// The default ignores it.
    fn on_audio(&mut self, _packet: AudioPacket) {}
}

impl<F> AccessUnitSink for F
where
    F: FnMut(AccessUnit) -> ControlFlow<()> + Send,
{
    fn on_access_unit(&mut self, unit: AccessUnit) -> ControlFlow<()> {
        self(unit)
    }
}

/// The knobs a stream runs with. The defaults are the camera-on-the-LAN
/// values; the port override exists for cameras (and tests) whose RTSP
/// does not listen on [`RTSP_PORT`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreamOptions {
    /// RTSP port; `None` means [`RTSP_PORT`], whatever port the
    /// configured host carries for snapshot HTTP.
    pub rtsp_port: Option<u16>,
    /// How long connecting to the camera may take.
    pub connect_timeout: Duration,
    /// How long the DESCRIBE/SETUP/PLAY handshake may take, whole.
    pub handshake_timeout: Duration,
    /// No video packet for longer than this mid-stream counts as a
    /// dropped session and reconnects. RTCP alone doesn't reset it: a
    /// camera whose encoder froze still sends RTCP, and that is exactly
    /// the session to restart.
    pub stall_timeout: Duration,
    /// First reconnect delay; doubles per failed attempt.
    pub initial_backoff: Duration,
    /// Longest reconnect delay.
    pub max_backoff: Duration,
    /// Also SETUP the SDP's audio track (G.711 or AAC) and hand its
    /// packets to [`AccessUnitSink::on_audio`]. Off by default: the
    /// Deck's picture surfaces never asked for sound, and a camera
    /// session that carries it costs the camera (and this PC) for
    /// nothing. A refused or absent audio track never ends the
    /// picture; it is reported through
    /// [`AccessUnitSink::on_audio_track`].
    pub want_audio: bool,
}

impl Default for StreamOptions {
    fn default() -> Self {
        StreamOptions {
            rtsp_port: None,
            connect_timeout: Duration::from_secs(2),
            handshake_timeout: Duration::from_secs(5),
            stall_timeout: Duration::from_secs(10),
            initial_backoff: Duration::from_millis(500),
            max_backoff: Duration::from_secs(30),
            want_audio: false,
        }
    }
}

/// A running stream: the camera is contacted only while this is alive.
/// Dropping it stops the stream (the session is torn down on the
/// stream's thread, which then ends).
#[derive(Debug)]
pub struct StreamHandle {
    stop: Arc<AtomicBool>,
    // Read by `stop`/`is_running` in tests; in production the handle is
    // dropped, which signals the thread without joining it.
    #[cfg_attr(not(test), allow(dead_code))]
    thread: Option<JoinHandle<()>>,
}

impl StreamHandle {
    /// Whether the stream's thread is still running (it ends on its own
    /// after a fatal failure or a sink `Break`).
    #[cfg(test)]
    pub fn is_running(&self) -> bool {
        self.thread.as_ref().is_some_and(|thread| !thread.is_finished())
    }

    /// Stops the stream and waits for its thread to tear the session
    /// down and end.
    #[cfg(test)]
    pub fn stop(mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for StreamHandle {
    fn drop(&mut self) {
        // Signal only: joining here could deadlock a sink that drops the
        // handle from its own callback, and the thread ends on its own
        // within a read tick plus the teardown write.
        self.stop.store(true, Ordering::SeqCst);
    }
}

/// Starts streaming `kind` from `config`'s camera to `sink`, on a thread
/// of its own. Only configuration failures are returned here (no host,
/// no key, a host that isn't one); everything the camera does after that
/// is reported through [`AccessUnitSink::on_state`], with reconnects
/// while the returned handle lives. The configuration is copied: later
/// edits to it do not move a running stream, so a changed camera means
/// dropping the handle and starting again.
pub fn start(
    config: &CameraConfig,
    kind: StreamKind,
    sink: impl AccessUnitSink + 'static,
) -> Result<StreamHandle, StreamError> {
    start_with_options(config, kind, StreamOptions::default(), sink)
}

/// [`start`] with explicit [`StreamOptions`].
pub fn start_with_options(
    config: &CameraConfig,
    kind: StreamKind,
    options: StreamOptions,
    sink: impl AccessUnitSink + 'static,
) -> Result<StreamHandle, StreamError> {
    if !config.is_configured() {
        return Err(CameraError::NotConfigured.into());
    }
    // Checked now so a mistyped host fails at the call, not in a state
    // callback on another thread.
    let host = super::normalize_host(&config.host)?;
    let config = CameraConfig { host, access_key: config.access_key.trim().to_owned(), sealed_key: None };
    let stop = Arc::new(AtomicBool::new(false));
    let thread_stop = stop.clone();
    let thread = std::thread::Builder::new()
        .name("pc-camera-rtsp".into())
        .spawn(move || run(config, kind, options, Box::new(sink), &thread_stop))
        .map_err(|_| StreamError::Camera(CameraError::Io))?;
    Ok(StreamHandle { stop, thread: Some(thread) })
}

/// One live handshake for the Deck page's Test button: connect,
/// DESCRIBE the main stream with the access key, and read the SDP.
/// This is the authoritative test — the snapshot endpoint some Mibo
/// firmwares answer (or refuse) is a different door than the RTSP
/// stream the phone actually watches, so a snapshot refusal must not
/// read as a refused key here. Blocking, with the handshake timeout.
pub fn probe(config: &CameraConfig) -> Result<(), StreamError> {
    probe_with_options(config, StreamOptions::default())
}

/// [`probe`] with explicit [`StreamOptions`] (tests point it at a mock).
pub fn probe_with_options(config: &CameraConfig, options: StreamOptions) -> Result<(), StreamError> {
    if !config.is_configured() {
        return Err(CameraError::NotConfigured.into());
    }
    let host = super::normalize_host(&config.host)?;
    let (_, name, _) = super::parse_authority(&host)?;
    let port = options.rtsp_port.unwrap_or(RTSP_PORT);
    let stream = connect(&name, port, options.connect_timeout)?;
    let authority = if name.contains(':') { format!("[{name}]:{port}") } else { format!("{name}:{port}") };
    let base_url = format!("rtsp://{authority}{MAIN_STREAM_PATH}");
    let mut client = Client {
        connection: Connection { stream, buffered: Vec::new() },
        cseq: 0,
        auth: None,
        access_key: config.access_key.trim().to_owned(),
        pending: VecDeque::new(),
    };
    let stop = AtomicBool::new(false);
    let deadline = Instant::now() + options.handshake_timeout;
    let describe = client.request(
        "DESCRIBE",
        &base_url,
        &[("Accept", "application/sdp".to_owned())],
        deadline,
        &stop,
    )?;
    let Some(describe) = describe else { return Err(CameraError::Io.into()) };
    expect_ok(&describe)?;
    let sdp = String::from_utf8_lossy(&describe.body);
    let content_base = describe.header("content-base").unwrap_or(&base_url).to_owned();
    parse_sdp(&sdp, &content_base)?;
    client.teardown(&base_url, None);
    Ok(())
}

/// The stream thread: attempt, and while the handle lives and the
/// failure is not fatal, back off and attempt again. A session that
/// reached PLAY resets the backoff, so a camera that drops after hours
/// is retried as promptly as a fresh start.
fn run(
    config: CameraConfig,
    kind: StreamKind,
    options: StreamOptions,
    mut sink: Box<dyn AccessUnitSink>,
    stop: &AtomicBool,
) {
    let mut backoff = options.initial_backoff;
    loop {
        if stop.load(Ordering::SeqCst) {
            sink.on_state(&StreamState::Ended { error: None });
            return;
        }
        sink.on_state(&StreamState::Connecting);
        let mut streamed_for = Duration::ZERO;
        match session(&config, kind, &options, sink.as_mut(), stop, &mut streamed_for) {
            Ok(()) => {
                sink.on_state(&StreamState::Ended { error: None });
                return;
            }
            Err(error) if error.is_fatal() => {
                sink.on_state(&StreamState::Ended { error: Some(error) });
                return;
            }
            Err(error) => {
                if stop.load(Ordering::SeqCst) {
                    sink.on_state(&StreamState::Ended { error: None });
                    return;
                }
                // Only a session that streamed a while earns the fast
                // retry; one that drops right after PLAY backs off like
                // any other failure, or a sick camera gets hammered.
                if streamed_for >= Duration::from_secs(30) {
                    backoff = options.initial_backoff;
                }
                sink.on_state(&StreamState::Reconnecting { error, retry_in: backoff });
                if !sleep_unless_stopped(backoff, stop) {
                    sink.on_state(&StreamState::Ended { error: None });
                    return;
                }
                backoff = (backoff * 2).min(options.max_backoff);
            }
        }
    }
}

/// Sleeps `delay` in slices so a dropped handle is noticed promptly.
/// `false` when the stop flag cut the sleep short.
fn sleep_unless_stopped(delay: Duration, stop: &AtomicBool) -> bool {
    let deadline = Instant::now() + delay;
    loop {
        if stop.load(Ordering::SeqCst) {
            return false;
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return true;
        }
        std::thread::sleep(left.min(Duration::from_millis(20)));
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| since.as_millis() as u64)
        .unwrap_or_default()
}

/// One connection to the camera, DESCRIBE through PLAY and then picture
/// until the handle drops, the sink says Break, or the session fails.
/// `Ok` is the first two; `streamed_for` is how long PLAY had been
/// answered when the session ended, so the caller can reset its backoff
/// only for a session that really streamed.
fn session(
    config: &CameraConfig,
    kind: StreamKind,
    options: &StreamOptions,
    sink: &mut dyn AccessUnitSink,
    stop: &AtomicBool,
    streamed_for: &mut Duration,
) -> Result<(), StreamError> {
    let (_, name, _) = super::parse_authority(&config.host)?;
    let port = options.rtsp_port.unwrap_or(RTSP_PORT);
    let stream = connect(&name, port, options.connect_timeout)?;
    let authority = if name.contains(':') { format!("[{name}]:{port}") } else { format!("{name}:{port}") };
    let base_url = format!("rtsp://{authority}{}", kind.path());
    let mut client = Client {
        connection: Connection { stream, buffered: Vec::new() },
        cseq: 0,
        auth: None,
        access_key: config.access_key.clone(),
        pending: VecDeque::new(),
    };
    let deadline = Instant::now() + options.handshake_timeout;

    let describe =
        client.request("DESCRIBE", &base_url, &[("Accept", "application/sdp".to_owned())], deadline, stop)?;
    let Some(describe) = describe else { return Ok(()) };
    expect_ok(&describe)?;
    let sdp = String::from_utf8_lossy(&describe.body);
    let content_base = describe.header("content-base").unwrap_or(&base_url).to_owned();
    let track = parse_sdp(&sdp, &content_base)?;

    let setup = client.request(
        "SETUP",
        &track.control_url,
        &[("Transport", "RTP/AVP/TCP;unicast;interleaved=0-1".to_owned())],
        deadline,
        stop,
    )?;
    let Some(setup) = setup else { return Ok(()) };
    expect_ok(&setup)?;
    let (session_id, session_timeout) = parse_session(setup.header("session"));
    let rtp_channel = parse_interleaved(setup.header("transport")).unwrap_or(0);
    let rtcp_channel = rtp_channel.saturating_add(1);

    // The audio track, when asked for and offered: a second SETUP on
    // the same session, interleaved after the video's channels. Its
    // refusal (or absence) never ends the picture — a listener is told
    // through `on_audio_track` and decides for itself.
    let mut audio: Option<(AudioTrack, u8)> = None;
    if options.want_audio
        && let Some(track) = &track.audio
    {
        let mut headers = vec![("Transport", "RTP/AVP/TCP;unicast;interleaved=2-3".to_owned())];
        if let Some(id) = &session_id {
            headers.push(("Session", id.clone()));
        }
        match client.request("SETUP", &track.control_url, &headers, deadline, stop) {
            Ok(Some(answer)) if answer.status == 200 => {
                let channel = parse_interleaved(answer.header("transport")).unwrap_or(2);
                audio = Some((track.clone(), channel));
            }
            Ok(Some(_)) | Err(_) => {}
            Ok(None) => return Ok(()),
        }
    }

    let mut play_headers = vec![("Range", "npt=0.000-".to_owned())];
    if let Some(id) = &session_id {
        play_headers.push(("Session", id.clone()));
    }
    let play = client.request("PLAY", &base_url, &play_headers, deadline, stop)?;
    let Some(play) = play else { return Ok(()) };
    expect_ok(&play)?;
    let play_started = Instant::now();

    let mut depacketizer = H264Depacketizer::new();
    depacketizer.set_payload_type(track.payload_type);
    if let (Some(sps), Some(pps)) = (&track.sps, &track.pps) {
        depacketizer.set_parameter_sets(sps.clone(), pps.clone());
    }
    // The format from the SDP goes out before Playing, so a sink can
    // configure its decoder (or the core stream's config) ahead of the
    // first keyframe; in-band parameter sets announce later if the SDP
    // carried none, or the picture changes.
    let mut announced_format: Option<StreamFormat> = None;
    announce_format(sink, &depacketizer, &mut announced_format);
    if options.want_audio {
        match &audio {
            Some((track, _)) => sink.on_audio_track(Some(track.codec), track.sample_rate, track.channels),
            None => sink.on_audio_track(None, 0, 0),
        }
    }
    sink.on_state(&StreamState::Playing);
    // Keep the session alive well inside the camera's own timeout; a
    // camera that names none gets the usual half-minute cadence.
    let keepalive_every = session_timeout
        .map(|timeout| (timeout / 2).clamp(Duration::from_secs(5), Duration::from_secs(25)))
        .unwrap_or(Duration::from_secs(25));
    let mut last_video = Instant::now();
    let mut next_keepalive = Instant::now() + keepalive_every;

    let outcome = 'streaming: loop {
        if stop.load(Ordering::SeqCst) {
            break Ok(());
        }
        // Frames that arrived interleaved with the handshake answers
        // (a camera may start sending before its PLAY answer) come
        // first; they are the oldest picture there is.
        let message = match client.pending.pop_front() {
            Some((channel, payload)) => Some(Message::Interleaved { channel, payload }),
            None => match client.connection.poll_message() {
                Ok(message) => message,
                Err(error) => break Err(error),
            },
        };
        match message {
            Some(Message::Interleaved { channel, payload }) => {
                if channel == rtcp_channel && payload.get(1) == Some(&203) {
                    // RTCP BYE: the camera ended the session itself.
                    break Err(StreamError::Camera(CameraError::Io));
                }
                if let Some((track, audio_channel)) = &audio
                    && channel == *audio_channel
                {
                    if let Some(packet) = audio_packet(track, &payload) {
                        sink.on_audio(packet);
                    }
                    continue;
                }
                if channel != rtp_channel {
                    continue;
                }
                last_video = Instant::now();
                let units = depacketizer.push(&payload, now_ms());
                if !units.is_empty() {
                    announce_format(sink, &depacketizer, &mut announced_format);
                }
                for unit in units {
                    if sink.on_access_unit(unit).is_break() {
                        break 'streaming Ok(());
                    }
                }
            }
            Some(Message::Response(_)) => {
                // A keepalive answer (or anything else unsolicited):
                // nothing to act on, and not picture, so the stall
                // clock keeps running.
            }
            Some(Message::Request { cseq }) => {
                client.answer_server_request(cseq.as_deref());
            }
            None => {
                if last_video.elapsed() > options.stall_timeout {
                    break Err(StreamError::Camera(CameraError::Timeout));
                }
                if Instant::now() >= next_keepalive {
                    next_keepalive = Instant::now() + keepalive_every;
                    client.keepalive(&base_url, session_id.as_deref());
                }
            }
        }
    };
    *streamed_for = play_started.elapsed();
    client.teardown(&base_url, session_id.as_deref());
    outcome
}

/// One interleaved RTP packet as an [`AudioPacket`]: headers stripped,
/// and for AAC the RFC 3640 AU-header section too (the access units
/// themselves are handed on concatenated; decoding them is not this
/// client's job). `None` for a packet that isn't the track's payload
/// type or doesn't parse.
fn audio_packet(track: &AudioTrack, packet: &[u8]) -> Option<AudioPacket> {
    let (payload_type, timestamp, payload) = rtp_payload(packet)?;
    if payload_type != track.payload_type || payload.is_empty() {
        return None;
    }
    let payload = match track.codec {
        AudioCodec::Pcma | AudioCodec::Pcmu => payload.to_vec(),
        AudioCodec::Aac => {
            // AU-headers-length (in bits), then that many bits of
            // headers; the sound starts at the next whole byte.
            if payload.len() < 2 {
                return None;
            }
            let header_bits = usize::from(u16::from_be_bytes([payload[0], payload[1]]));
            let start = 2 + header_bits.div_ceil(8);
            if start >= payload.len() {
                return None;
            }
            payload[start..].to_vec()
        }
    };
    Some(AudioPacket {
        codec: track.codec,
        payload,
        sample_rate: track.sample_rate,
        channels: track.channels,
        rtp_timestamp: timestamp,
        received_at_ms: now_ms(),
    })
}

/// An RTP packet's payload type, timestamp and payload, past the fixed
/// header, any CSRCs and extension, and any padding.
fn rtp_payload(packet: &[u8]) -> Option<(u8, u32, &[u8])> {
    if packet.len() < 12 || packet[0] >> 6 != 2 {
        return None;
    }
    let padding = packet[0] & 0x20 != 0;
    let extension = packet[0] & 0x10 != 0;
    let csrc_count = usize::from(packet[0] & 0x0F);
    let payload_type = packet[1] & 0x7F;
    let timestamp = u32::from_be_bytes([packet[4], packet[5], packet[6], packet[7]]);
    let mut at = 12 + csrc_count * 4;
    if extension {
        if packet.len() < at + 4 {
            return None;
        }
        let words = usize::from(u16::from_be_bytes([packet[at + 2], packet[at + 3]]));
        at += 4 + words * 4;
    }
    if at > packet.len() {
        return None;
    }
    let mut payload = &packet[at..];
    if padding {
        let pad = usize::from(*payload.last()?);
        if pad == 0 || pad > payload.len() {
            return None;
        }
        payload = &payload[..payload.len() - pad];
    }
    Some((payload_type, timestamp, payload))
}

/// Announces the depacketizer's current format when it is known and
/// differs from the last one announced this session.
fn announce_format(
    sink: &mut dyn AccessUnitSink,
    depacketizer: &H264Depacketizer,
    announced: &mut Option<StreamFormat>,
) {
    if let Some(format) = depacketizer.format()
        && announced.as_ref() != Some(&format)
    {
        sink.on_format(&format);
        *announced = Some(format);
    }
}

/// A handshake answer that isn't 200, as the error it means. 401 never
/// reaches here: the request path answers the challenge or turns a
/// second 401 into [`CameraError::Unauthorized`].
fn expect_ok(response: &Response) -> Result<(), StreamError> {
    match response.status {
        200 => Ok(()),
        404 => Err(CameraError::NotFound.into()),
        401 | 403 => Err(CameraError::Unauthorized.into()),
        status => Err(StreamError::RtspStatus(status)),
    }
}

/// Connects to the camera's RTSP port, trying each resolved address.
fn connect(name: &str, port: u16, timeout: Duration) -> Result<TcpStream, StreamError> {
    let addresses: Vec<_> =
        (name, port).to_socket_addrs().map_err(|_| StreamError::Camera(CameraError::Resolve))?.collect();
    if addresses.is_empty() {
        return Err(CameraError::Resolve.into());
    }
    let mut last_error = StreamError::Camera(CameraError::Connect);
    for address in addresses {
        match TcpStream::connect_timeout(&address, timeout) {
            Ok(stream) => {
                let _ = stream.set_read_timeout(Some(READ_TICK));
                let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
                let _ = stream.set_nodelay(true);
                return Ok(stream);
            }
            Err(error) => {
                last_error = if error.kind() == std::io::ErrorKind::TimedOut {
                    CameraError::Timeout.into()
                } else {
                    CameraError::Connect.into()
                };
            }
        }
    }
    Err(last_error)
}

/// The Digest challenge the camera issued, kept so SETUP, PLAY and
/// keepalives authenticate preemptively, with the nonce count the RFC
/// wants: one cnonce per challenge, `nc` counting up per request.
#[derive(Debug)]
struct AuthState {
    challenges: Vec<String>,
    cnonce: String,
    nc: u32,
}

/// The RTSP conversation on one connection: requests with their 401
/// dance, and the interleaved frames that arrive while an answer is
/// being waited for.
#[derive(Debug)]
struct Client {
    connection: Connection,
    cseq: u32,
    auth: Option<AuthState>,
    access_key: String,
    pending: VecDeque<(u8, Vec<u8>)>,
}

impl Client {
    /// One request and its answer, authenticating when the camera asks
    /// (and preemptively once it has). `Ok(None)` means the handle was
    /// dropped while waiting: the caller just ends the session.
    fn request(
        &mut self,
        method: &str,
        uri: &str,
        headers: &[(&str, String)],
        deadline: Instant,
        stop: &AtomicBool,
    ) -> Result<Option<Response>, StreamError> {
        let mut auth_retries = 0;
        loop {
            self.cseq += 1;
            let mut text = format!("{method} {uri} RTSP/1.0\r\nCSeq: {}\r\n", self.cseq);
            text.push_str("User-Agent: Zorya\r\n");
            for (name, value) in headers {
                text.push_str(&format!("{name}: {value}\r\n"));
            }
            if let Some(auth) = &mut self.auth {
                auth.nc += 1;
                let authorization = super::authorization_from_headers(
                    auth.challenges.iter().map(String::as_str),
                    method,
                    &self.access_key,
                    uri,
                    auth.nc,
                    &auth.cnonce,
                )?;
                text.push_str(&format!("Authorization: {authorization}\r\n"));
            }
            text.push_str("\r\n");
            self.connection.write(text.as_bytes())?;
            let Some(response) = self.read_response(deadline, stop)? else {
                return Ok(None);
            };
            if response.status != 401 {
                return Ok(Some(response));
            }
            let challenges: Vec<String> =
                response.headers_all("www-authenticate").map(str::to_owned).collect();
            // One retry for the challenge itself, and one more when
            // the camera says the nonce went stale (the key may be
            // right); a plain second 401 is a refused key.
            auth_retries += 1;
            if auth_retries > 2
                || (auth_retries == 2 && !super::challenge_is_stale(challenges.iter().map(String::as_str)))
            {
                return Err(CameraError::Unauthorized.into());
            }
            if challenges.is_empty() {
                return Err(CameraError::Unauthorized.into());
            }
            self.auth = Some(AuthState { challenges, cnonce: super::new_cnonce(), nc: 0 });
        }
    }

    /// Waits for the next response, queueing interleaved frames and
    /// answering server requests on the way. `Ok(None)` on stop.
    fn read_response(
        &mut self,
        deadline: Instant,
        stop: &AtomicBool,
    ) -> Result<Option<Response>, StreamError> {
        loop {
            if stop.load(Ordering::SeqCst) {
                return Ok(None);
            }
            if Instant::now() >= deadline {
                return Err(CameraError::Timeout.into());
            }
            match self.connection.poll_message()? {
                Some(Message::Response(response)) => return Ok(Some(response)),
                Some(Message::Interleaved { channel, payload }) => {
                    self.pending.push_back((channel, payload));
                }
                Some(Message::Request { cseq }) => self.answer_server_request(cseq.as_deref()),
                None => {}
            }
        }
    }

    /// A camera may send its own requests (an OPTIONS keepalive of its
    /// own); answering 200 keeps it from dropping the session over one.
    fn answer_server_request(&mut self, cseq: Option<&str>) {
        let mut text = "RTSP/1.0 200 OK\r\n".to_owned();
        if let Some(cseq) = cseq {
            text.push_str(&format!("CSeq: {cseq}\r\n"));
        }
        text.push_str("\r\n");
        let _ = self.connection.write(text.as_bytes());
    }

    /// An OPTIONS with the session id, not waited on: its answer is
    /// consumed (and ignored) by the streaming loop.
    fn keepalive(&mut self, base_url: &str, session_id: Option<&str>) {
        self.cseq += 1;
        let mut text = format!("OPTIONS {base_url} RTSP/1.0\r\nCSeq: {}\r\n", self.cseq);
        if let Some(id) = session_id {
            text.push_str(&format!("Session: {id}\r\n"));
        }
        if let Some(auth) = &mut self.auth {
            auth.nc += 1;
            if let Ok(authorization) = super::authorization_from_headers(
                auth.challenges.iter().map(String::as_str),
                "OPTIONS",
                &self.access_key,
                base_url,
                auth.nc,
                &auth.cnonce,
            ) {
                text.push_str(&format!("Authorization: {authorization}\r\n"));
            }
        }
        text.push_str("\r\n");
        let _ = self.connection.write(text.as_bytes());
    }

    /// Best-effort TEARDOWN so the camera frees the session at once
    /// instead of at its own timeout; the socket closing right after
    /// says the same thing to a camera that doesn't listen.
    fn teardown(&mut self, base_url: &str, session_id: Option<&str>) {
        self.cseq += 1;
        let mut text = format!("TEARDOWN {base_url} RTSP/1.0\r\nCSeq: {}\r\n", self.cseq);
        if let Some(id) = session_id {
            text.push_str(&format!("Session: {id}\r\n"));
        }
        text.push_str("\r\n");
        let _ = self.connection.write(text.as_bytes());
    }
}

/// One thing read off the wire: an RTSP answer, a request the camera
/// sent us, or an interleaved RTP/RTCP frame (`$`, channel, length).
#[derive(Debug)]
enum Message {
    Response(Response),
    Request { cseq: Option<String> },
    Interleaved { channel: u8, payload: Vec<u8> },
}

/// One RTSP answer: status, headers (lower-cased names), body.
#[derive(Debug)]
struct Response {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Response {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(key, _)| key == name).map(|(_, value)| value.as_str())
    }

    fn headers_all(&self, name: &str) -> impl Iterator<Item = &str> {
        self.headers.iter().filter(move |(key, _)| key == name).map(|(_, value)| value.as_str())
    }
}

/// The socket plus whatever arrived past the last whole message: RTSP
/// answers and interleaved frames share the one TCP stream, and a read
/// can hold the end of one and the start of the next.
#[derive(Debug)]
struct Connection {
    stream: TcpStream,
    buffered: Vec<u8>,
}

impl Connection {
    fn write(&mut self, bytes: &[u8]) -> Result<(), StreamError> {
        self.stream.write_all(bytes).map_err(|error| io_error(&error))
    }

    /// The next whole message, or `Ok(None)` when the read tick passed
    /// with nothing whole yet (the caller checks its clocks then).
    fn poll_message(&mut self) -> Result<Option<Message>, StreamError> {
        if let Some(message) = self.take_message()? {
            return Ok(Some(message));
        }
        let mut chunk = [0u8; 64 * 1024];
        match self.stream.read(&mut chunk) {
            Ok(0) => Err(StreamError::Camera(CameraError::Io)),
            Ok(read) => {
                self.buffered.extend_from_slice(&chunk[..read]);
                self.take_message()
            }
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::WouldBlock
                        | std::io::ErrorKind::TimedOut
                        | std::io::ErrorKind::Interrupted
                ) =>
            {
                Ok(None)
            }
            Err(error) => Err(io_error(&error)),
        }
    }

    /// A whole message out of the buffer, when one has arrived.
    fn take_message(&mut self) -> Result<Option<Message>, StreamError> {
        let Some(&first) = self.buffered.first() else { return Ok(None) };
        if first == b'$' {
            if self.buffered.len() < 4 {
                return Ok(None);
            }
            let channel = self.buffered[1];
            let length = usize::from(u16::from_be_bytes([self.buffered[2], self.buffered[3]]));
            if length > MAX_RTP_BYTES {
                return Err(CameraError::BadResponse.into());
            }
            if self.buffered.len() < 4 + length {
                return Ok(None);
            }
            let payload = self.buffered[4..4 + length].to_vec();
            self.buffered.drain(..4 + length);
            return Ok(Some(Message::Interleaved { channel, payload }));
        }
        let Some(head_end) = header_end(&self.buffered) else {
            if self.buffered.len() > MAX_HEADER_BYTES {
                return Err(CameraError::BadResponse.into());
            }
            return Ok(None);
        };
        if head_end > MAX_HEADER_BYTES {
            return Err(CameraError::BadResponse.into());
        }
        let head = std::str::from_utf8(&self.buffered[..head_end])
            .map_err(|_| StreamError::Camera(CameraError::BadResponse))?;
        let mut lines = head.lines();
        let first_line = lines.next().ok_or(CameraError::BadResponse)?.to_owned();
        let mut headers = Vec::new();
        for line in lines {
            if let Some((name, value)) = line.split_once(':') {
                headers.push((name.trim().to_ascii_lowercase(), value.trim().to_owned()));
            }
        }
        let content_length = headers
            .iter()
            .find(|(name, _)| name == "content-length")
            .and_then(|(_, value)| value.parse::<usize>().ok())
            .unwrap_or(0);
        if content_length > MAX_BODY_BYTES {
            return Err(CameraError::BadResponse.into());
        }
        if self.buffered.len() < head_end + content_length {
            return Ok(None);
        }
        let body = self.buffered[head_end..head_end + content_length].to_vec();
        self.buffered.drain(..head_end + content_length);
        if let Some(rest) = first_line.strip_prefix("RTSP/") {
            let status = rest
                .split_whitespace()
                .nth(1)
                .and_then(|code| code.parse::<u16>().ok())
                .ok_or(CameraError::BadResponse)?;
            Ok(Some(Message::Response(Response { status, headers, body })))
        } else if first_line.contains(" RTSP/") {
            let cseq = headers.iter().find(|(name, _)| name == "cseq").map(|(_, value)| value.clone());
            Ok(Some(Message::Request { cseq }))
        } else {
            Err(CameraError::BadResponse.into())
        }
    }
}

fn io_error(error: &std::io::Error) -> StreamError {
    match error.kind() {
        std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock => CameraError::Timeout.into(),
        _ => CameraError::Io.into(),
    }
}

/// Where the headers end in `raw`, when they have all arrived.
fn header_end(raw: &[u8]) -> Option<usize> {
    raw.windows(4).position(|window| window == b"\r\n\r\n").map(|at| at + 4)
}

/// The session id and the camera's own session timeout out of a SETUP
/// answer's `Session: <id>;timeout=<seconds>` header.
fn parse_session(header: Option<&str>) -> (Option<String>, Option<Duration>) {
    let Some(header) = header else { return (None, None) };
    let mut parts = header.split(';');
    let id = parts.next().map(str::trim).filter(|id| !id.is_empty()).map(str::to_owned);
    let timeout = parts.find_map(|part| {
        part.trim()
            .strip_prefix("timeout=")
            .and_then(|seconds| seconds.trim().parse::<u64>().ok())
            .map(Duration::from_secs)
    });
    (id, timeout)
}

/// The RTP channel the camera chose, out of a SETUP answer's
/// `Transport: ...;interleaved=<rtp>-<rtcp>`.
fn parse_interleaved(header: Option<&str>) -> Option<u8> {
    header?.split(';').find_map(|part| {
        part.trim().strip_prefix("interleaved=")?.split('-').next()?.trim().parse::<u8>().ok()
    })
}

/// The video track out of a DESCRIBE answer's SDP: where to SETUP, which
/// payload type is H.264, and the SPS/PPS the SDP carries so the first
/// keyframe is decodable even before any in-band parameter sets.
#[derive(Debug)]
struct VideoTrack {
    control_url: String,
    payload_type: u8,
    sps: Option<Vec<u8>>,
    pps: Option<Vec<u8>>,
    /// The audio track the same SDP offered, when it offered one this
    /// client speaks. Only SETUP when [`StreamOptions::want_audio`].
    audio: Option<AudioTrack>,
}

/// The audio track out of a DESCRIBE answer's SDP.
#[derive(Debug, Clone)]
struct AudioTrack {
    control_url: String,
    payload_type: u8,
    codec: AudioCodec,
    sample_rate: u32,
    channels: u16,
}

fn parse_sdp(sdp: &str, base_url: &str) -> Result<VideoTrack, StreamError> {
    // One media section's worth of lines at a time: the video track
    // (always) and the audio track beside it (kept, but only SETUP
    // when the caller asked for sound).
    #[derive(PartialEq)]
    enum Section {
        Other,
        Video,
        Audio,
    }
    let mut section = Section::Other;
    let mut payload_types: Vec<u8> = Vec::new();
    let mut rtpmap: Vec<(u8, String)> = Vec::new();
    let mut fmtp: Vec<(u8, String)> = Vec::new();
    let mut control: Option<String> = None;
    let mut audio_pts: Vec<u8> = Vec::new();
    // pt -> (encoding, rate, channels) from the audio rtpmap lines.
    let mut audio_rtpmap: Vec<(u8, String, u32, u16)> = Vec::new();
    let mut audio_control: Option<String> = None;
    for line in sdp.lines().map(str::trim) {
        if let Some(media) = line.strip_prefix("m=") {
            let mut fields = media.split_whitespace();
            section = match fields.next() {
                Some("video") => Section::Video,
                Some("audio") => Section::Audio,
                _ => Section::Other,
            };
            // m=<kind> <port> <proto> <pt> [<pt>...]
            let pts: Vec<u8> = fields.skip(2).filter_map(|pt| pt.parse::<u8>().ok()).collect();
            match section {
                Section::Video => payload_types = pts,
                Section::Audio => audio_pts = pts,
                Section::Other => {}
            }
            continue;
        }
        if section == Section::Other {
            continue;
        }
        let Some(attribute) = line.strip_prefix("a=") else { continue };
        if let Some(value) = attribute.strip_prefix("control:") {
            match section {
                Section::Video => control = Some(value.trim().to_owned()),
                Section::Audio => audio_control = Some(value.trim().to_owned()),
                Section::Other => {}
            }
        } else if let Some(value) = attribute.strip_prefix("rtpmap:")
            && let Some((pt, encoding)) = value.split_once(char::is_whitespace)
            && let Ok(pt) = pt.trim().parse::<u8>()
        {
            // <codec>/<rate>[/<channels>]
            let mut parts = encoding.trim().split('/');
            let codec = parts.next().unwrap_or_default().to_owned();
            if section == Section::Audio {
                let rate = parts.next().and_then(|rate| rate.parse::<u32>().ok()).unwrap_or(8000);
                let channels = parts.next().and_then(|n| n.parse::<u16>().ok()).unwrap_or(1);
                audio_rtpmap.push((pt, codec, rate, channels));
            } else {
                rtpmap.push((pt, codec));
            }
        } else if section == Section::Video
            && let Some(value) = attribute.strip_prefix("fmtp:")
            && let Some((pt, params)) = value.split_once(char::is_whitespace)
            && let Ok(pt) = pt.trim().parse::<u8>()
        {
            fmtp.push((pt, params.trim().to_owned()));
        }
    }
    if payload_types.is_empty() {
        return Err(CameraError::BadResponse.into());
    }
    let payload_type = payload_types
        .iter()
        .copied()
        .find(|pt| rtpmap.iter().any(|(mapped, codec)| mapped == pt && codec.eq_ignore_ascii_case("H264")))
        .ok_or_else(|| match rtpmap.first() {
            Some((_, codec)) => StreamError::UnsupportedCodec(codec.clone()),
            None => StreamError::Camera(CameraError::BadResponse),
        })?;
    let (mut sps, mut pps) = (None, None);
    if let Some((_, params)) = fmtp.iter().find(|(pt, _)| *pt == payload_type) {
        for param in params.split(';') {
            if let Some(sets) = param.trim().strip_prefix("sprop-parameter-sets=") {
                for set in sets.split(',') {
                    if let Some(nal) = base64_decode(set.trim()) {
                        match nal.first().map(|header| header & 0x1F) {
                            Some(7) => sps = Some(nal),
                            Some(8) => pps = Some(nal),
                            _ => {}
                        }
                    }
                }
            }
        }
    }
    let resolve = |control: Option<&str>| match control {
        None | Some("*") => base_url.to_owned(),
        Some(url) if url.starts_with("rtsp://") => url.to_owned(),
        // Dahua's shape: Content-Base ends in the stream URL and the
        // track is `trackID=0` under it, query and all.
        Some(track) => format!("{}/{}", base_url.trim_end_matches('/'), track),
    };
    let control_url = resolve(control.as_deref());
    // The first audio payload type this client speaks. G.711's static
    // types (0 = PCMU, 8 = PCMA) may come without an rtpmap line.
    let audio = audio_pts.iter().copied().find_map(|pt| {
        let mapped = audio_rtpmap.iter().find(|(mapped, ..)| *mapped == pt);
        let (codec, sample_rate, channels) = match mapped {
            Some((_, name, rate, channels)) => {
                let codec = if name.eq_ignore_ascii_case("PCMA") {
                    AudioCodec::Pcma
                } else if name.eq_ignore_ascii_case("PCMU") {
                    AudioCodec::Pcmu
                } else if name.eq_ignore_ascii_case("MPEG4-GENERIC") {
                    AudioCodec::Aac
                } else {
                    return None;
                };
                (codec, *rate, *channels)
            }
            None => match pt {
                0 => (AudioCodec::Pcmu, 8000, 1),
                8 => (AudioCodec::Pcma, 8000, 1),
                _ => return None,
            },
        };
        Some(AudioTrack {
            control_url: resolve(audio_control.as_deref()),
            payload_type: pt,
            codec,
            sample_rate,
            channels,
        })
    });
    Ok(VideoTrack { control_url, payload_type, sps, pps, audio })
}

/// Standard base64, padding optional, for SDP parameter sets. `None` on
/// anything that isn't base64.
fn base64_decode(text: &str) -> Option<Vec<u8>> {
    fn value(byte: u8) -> Option<u32> {
        match byte {
            b'A'..=b'Z' => Some(u32::from(byte - b'A')),
            b'a'..=b'z' => Some(u32::from(byte - b'a') + 26),
            b'0'..=b'9' => Some(u32::from(byte - b'0') + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let mut out = Vec::new();
    let mut accumulator: u32 = 0;
    let mut bits = 0;
    for byte in text.bytes() {
        if byte == b'=' {
            break;
        }
        accumulator = (accumulator << 6) | value(byte)?;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((accumulator >> bits) as u8);
        }
    }
    (!out.is_empty()).then_some(out)
}

/// H.264 RTP (RFC 6184) in, Annex-B access units out: single NAL units,
/// STAP-A aggregations and FU-A fragments, which is what these cameras
/// send at packetization-mode 1. Pure and synchronous, so it is tested
/// with synthetic packets and could be reused by any other transport.
///
/// A unit is emitted when the marker bit ends it or the next unit's
/// timestamp begins. Sequence gaps (the camera dropped picture, or the
/// session restarted) discard the unit being built and hold everything
/// back until the next keyframe, so the sink never receives a picture
/// chain with a hole in it. The same holds at the start: P-frames
/// before the first keyframe are dropped, not delivered undecodable.
#[derive(Debug, Default)]
pub struct H264Depacketizer {
    /// The payload type to accept, once the SDP has named it; other
    /// payload types (an audio track sharing the connection) are ignored.
    payload_type: Option<u8>,
    /// SPS/PPS last seen, from the SDP or in band, attached to keyframes
    /// that arrive without them.
    sps: Option<Vec<u8>>,
    pps: Option<Vec<u8>>,
    /// The unit being built, Annex-B.
    current: Vec<u8>,
    current_timestamp: Option<u32>,
    current_has_slice: bool,
    current_has_idr: bool,
    current_has_intra: bool,
    current_has_sps: bool,
    current_has_pps: bool,
    /// An FU-A NAL being reassembled (header byte already restored).
    fragment: Option<Vec<u8>>,
    last_sequence: Option<u16>,
    ssrc: Option<u32>,
    /// Holding units back until a keyframe (start, or after a gap).
    waiting_for_keyframe: bool,
    /// A unit timestamp known to have a hole in it: dropped at finish
    /// even if a later slice of the same unit is an IDR, which would
    /// otherwise restart the chain with half a picture.
    poisoned_timestamp: Option<u32>,
}

impl H264Depacketizer {
    /// A depacketizer waiting for its first keyframe.
    pub fn new() -> Self {
        H264Depacketizer { waiting_for_keyframe: true, ..Default::default() }
    }

    /// Accepts only this RTP payload type (the SDP's H.264 one).
    pub fn set_payload_type(&mut self, payload_type: u8) {
        self.payload_type = Some(payload_type);
    }

    /// The SPS/PPS from the SDP's `sprop-parameter-sets`, attached to
    /// keyframes that don't carry their own.
    pub fn set_parameter_sets(&mut self, sps: Vec<u8>, pps: Vec<u8>) {
        self.sps = Some(sps);
        self.pps = Some(pps);
    }

    /// The current picture format, when SPS and PPS are known (from the
    /// SDP or in band) and the SPS parses. See [`StreamFormat`].
    pub fn format(&self) -> Option<StreamFormat> {
        let (sps, pps) = (self.sps.as_ref()?, self.pps.as_ref()?);
        let (width, height, fps) = sps_dimensions(sps)?;
        Some(StreamFormat { width, height, fps, sps: sps.clone(), pps: pps.clone() })
    }

    /// Forgets the picture chain (a new session): the next unit handed
    /// out is a keyframe again. Parameter sets are kept.
    pub fn reset(&mut self) {
        self.current.clear();
        self.current_timestamp = None;
        self.fragment = None;
        self.last_sequence = None;
        self.ssrc = None;
        self.waiting_for_keyframe = true;
        self.poisoned_timestamp = None;
        self.clear_current_flags();
    }

    /// One RTP packet in; the access units it completed out (usually
    /// none or one, two when a timestamp boundary and a marker land in
    /// the same packet). Malformed packets complete nothing and, where
    /// they might have carried picture, break the chain to the next
    /// keyframe rather than let a holed unit through.
    pub fn push(&mut self, packet: &[u8], received_at_ms: u64) -> Vec<AccessUnit> {
        let mut completed = Vec::new();
        let Some(rtp) = RtpPacket::parse(packet) else {
            self.break_chain();
            return completed;
        };
        if self.payload_type.is_some_and(|expected| rtp.payload_type != expected) {
            return completed;
        }
        if self.ssrc.is_some_and(|ssrc| ssrc != rtp.ssrc) {
            // A new source on the same connection is a new picture chain.
            self.reset();
        }
        self.ssrc = Some(rtp.ssrc);
        match self.last_sequence {
            Some(last) if rtp.sequence == last => return completed, // a duplicate
            Some(last) if rtp.sequence != last.wrapping_add(1) => self.break_chain(),
            _ => {}
        }
        self.last_sequence = Some(rtp.sequence);

        if self.current_timestamp.is_some_and(|timestamp| timestamp != rtp.timestamp) {
            // The previous unit never got its marker; its timestamp
            // ending is boundary enough.
            if let Some(unit) = self.finish_unit(received_at_ms) {
                completed.push(unit);
            }
            self.fragment = None;
        }
        self.current_timestamp = Some(rtp.timestamp);
        self.push_payload(rtp.payload);
        if rtp.marker {
            // A fragment still open at the marker never completed.
            self.fragment = None;
            if let Some(unit) = self.finish_unit(received_at_ms) {
                completed.push(unit);
            }
        }
        completed
    }

    /// The NAL-unit payload of one RTP packet, by RFC 6184 type.
    fn push_payload(&mut self, payload: &[u8]) {
        let Some(&header) = payload.first() else {
            self.break_chain();
            return;
        };
        if header & 0x80 != 0 {
            self.break_chain(); // forbidden_zero_bit set: not H.264 we trust
            return;
        }
        match header & 0x1F {
            1..=23 => self.push_nal(payload),
            24 => {
                // STAP-A: header, then (length, NAL) pairs.
                let mut rest = &payload[1..];
                while rest.len() >= 2 {
                    let length = usize::from(u16::from_be_bytes([rest[0], rest[1]]));
                    rest = &rest[2..];
                    if length == 0 || length > rest.len() {
                        self.break_chain();
                        return;
                    }
                    self.push_nal(&rest[..length]);
                    rest = &rest[length..];
                }
                if !rest.is_empty() {
                    self.break_chain();
                }
            }
            28 => self.push_fragment(payload),
            // STAP-B, MTAP, FU-B and reserved types carry picture we
            // can't reassemble (they need a decoding-order number these
            // cameras don't send); the chain breaks to the next keyframe.
            _ => self.break_chain(),
        }
    }

    /// One FU-A fragment: indicator, FU header (start/end/type), slice
    /// of the NAL. The original NAL header is restored from the two.
    fn push_fragment(&mut self, payload: &[u8]) {
        if payload.len() < 2 {
            self.break_chain();
            return;
        }
        let (indicator, fu_header) = (payload[0], payload[1]);
        let (start, end) = (fu_header & 0x80 != 0, fu_header & 0x40 != 0);
        if start {
            if self.fragment.is_some() {
                // A new fragmented NAL while the previous never ended:
                // that NAL, and the unit holding it, have a hole.
                self.break_chain();
                return;
            }
            let mut nal = Vec::with_capacity(payload.len());
            nal.push((indicator & 0xE0) | (fu_header & 0x1F));
            nal.extend_from_slice(&payload[2..]);
            self.fragment = Some(nal);
        } else if let Some(fragment) = &mut self.fragment {
            fragment.extend_from_slice(&payload[2..]);
            if fragment.len() > MAX_ACCESS_UNIT_BYTES {
                self.fragment = None;
                self.break_chain();
                return;
            }
        } else {
            // A middle or end fragment whose start never arrived.
            self.break_chain();
            return;
        }
        if end {
            if let Some(nal) = self.fragment.take() {
                self.push_nal(&nal);
            } else {
                self.break_chain();
            }
        }
    }

    /// One whole NAL unit into the unit being built.
    fn push_nal(&mut self, nal: &[u8]) {
        let Some(&header) = nal.first() else { return };
        if self.current.len() + nal.len() + 4 > MAX_ACCESS_UNIT_BYTES {
            self.break_chain();
            return;
        }
        match header & 0x1F {
            1 => {
                self.current_has_slice = true;
                self.current_has_intra |= is_intra_slice(nal);
            }
            5 => {
                self.current_has_slice = true;
                self.current_has_idr = true;
                self.current_has_intra = true;
            }
            7 => {
                self.current_has_sps = true;
                self.sps = Some(nal.to_vec());
            }
            8 => {
                self.current_has_pps = true;
                self.pps = Some(nal.to_vec());
            }
            _ => {}
        }
        self.current.extend_from_slice(&[0, 0, 0, 1]);
        self.current.extend_from_slice(nal);
    }

    /// The unit being built, when it is a picture worth handing over:
    /// it has a slice, and either the chain is unbroken or this unit
    /// restarts it (keyframe, with SPS/PPS attached when it lacks them).
    fn finish_unit(&mut self, received_at_ms: u64) -> Option<AccessUnit> {
        let timestamp = self.current_timestamp.take()?;
        if self.poisoned_timestamp.take() == Some(timestamp) {
            self.current.clear();
            self.clear_current_flags();
            return None;
        }
        let annex_b = std::mem::take(&mut self.current);
        let (has_slice, has_idr, has_intra) =
            (self.current_has_slice, self.current_has_idr, self.current_has_intra);
        let (has_sps, has_pps) = (self.current_has_sps, self.current_has_pps);
        self.clear_current_flags();
        if !has_slice {
            return None;
        }
        // An intra slice with parameter sets can restart the chain here
        // even without IDR; only IDR is flagged `keyframe` (see
        // [`AccessUnit::keyframe`]).
        let restarts = has_idr || (has_intra && self.sps.is_some() && self.pps.is_some());
        if self.waiting_for_keyframe && !restarts {
            return None;
        }
        self.waiting_for_keyframe = false;
        let annex_b = if restarts && !(has_sps && has_pps) {
            let mut with_sets = Vec::with_capacity(annex_b.len() + 64);
            if let Some(sps) = &self.sps {
                with_sets.extend_from_slice(&[0, 0, 0, 1]);
                with_sets.extend_from_slice(sps);
            }
            if let Some(pps) = &self.pps {
                with_sets.extend_from_slice(&[0, 0, 0, 1]);
                with_sets.extend_from_slice(pps);
            }
            with_sets.extend_from_slice(&annex_b);
            with_sets
        } else {
            annex_b
        };
        Some(AccessUnit { annex_b, keyframe: has_idr, rtp_timestamp: timestamp, received_at_ms })
    }

    /// The chain has a hole: discard what's built and hold back
    /// everything until the next keyframe.
    fn break_chain(&mut self) {
        if let Some(timestamp) = self.current_timestamp.take() {
            self.poisoned_timestamp = Some(timestamp);
        }
        self.current.clear();
        self.fragment = None;
        self.waiting_for_keyframe = true;
        self.clear_current_flags();
    }

    fn clear_current_flags(&mut self) {
        self.current_has_slice = false;
        self.current_has_idr = false;
        self.current_has_intra = false;
        self.current_has_sps = false;
        self.current_has_pps = false;
    }
}

/// One parsed RTP packet (RFC 3550 header, payload after CSRCs and any
/// extension, padding trimmed).
#[derive(Debug)]
struct RtpPacket<'a> {
    marker: bool,
    payload_type: u8,
    sequence: u16,
    timestamp: u32,
    ssrc: u32,
    payload: &'a [u8],
}

impl<'a> RtpPacket<'a> {
    fn parse(packet: &'a [u8]) -> Option<Self> {
        if packet.len() < 12 || packet[0] >> 6 != 2 {
            return None;
        }
        let padding = packet[0] & 0x20 != 0;
        let extension = packet[0] & 0x10 != 0;
        let csrc_count = usize::from(packet[0] & 0x0F);
        let mut at = 12 + 4 * csrc_count;
        if packet.len() < at {
            return None;
        }
        if extension {
            if packet.len() < at + 4 {
                return None;
            }
            let words = usize::from(u16::from_be_bytes([packet[at + 2], packet[at + 3]]));
            at += 4 + 4 * words;
            if packet.len() < at {
                return None;
            }
        }
        let mut payload = &packet[at..];
        if padding {
            let pad = usize::from(*payload.last()?);
            if pad == 0 || pad > payload.len() {
                return None;
            }
            payload = &payload[..payload.len() - pad];
        }
        if payload.is_empty() {
            return None;
        }
        Some(RtpPacket {
            marker: packet[1] & 0x80 != 0,
            payload_type: packet[1] & 0x7F,
            sequence: u16::from_be_bytes([packet[2], packet[3]]),
            timestamp: u32::from_be_bytes([packet[4], packet[5], packet[6], packet[7]]),
            ssrc: u32::from_be_bytes([packet[8], packet[9], packet[10], packet[11]]),
            payload,
        })
    }
}

/// Whether a slice NAL is intra-coded, from its slice header:
/// `first_mb_in_slice` then `slice_type` (2/7 = I, 4/9 = SI, the
/// "all slices" variants included), both Exp-Golomb coded after the
/// emulation-prevention bytes come out. An intra unit with SPS/PPS can
/// start a decoder even without an IDR, which is how a thumbnail
/// appears before the camera's next IDR when it joins mid-GOP.
fn is_intra_slice(nal: &[u8]) -> bool {
    let rbsp = rbsp_bytes(nal, 24);
    let mut reader = BitReader { bytes: &rbsp, at: 0 };
    let Some(_first_mb) = reader.exp_golomb() else { return false };
    matches!(reader.exp_golomb(), Some(2 | 7 | 4 | 9))
}

/// A NAL unit's RBSP: the bytes after its header with emulation
/// prevention (`00 00 03` → `00 00`) undone, at most `limit` of them.
fn rbsp_bytes(nal: &[u8], limit: usize) -> Vec<u8> {
    let mut rbsp = Vec::with_capacity(limit.min(nal.len()));
    let mut zeros = 0;
    for &byte in nal.iter().skip(1) {
        if rbsp.len() >= limit {
            break;
        }
        if zeros >= 2 && byte == 0x03 {
            zeros = 0;
            continue;
        }
        zeros = if byte == 0 { zeros + 1 } else { 0 };
        rbsp.push(byte);
    }
    rbsp
}

/// The picture size (and declared frame rate, when the VUI carries
/// timing) out of an SPS NAL unit: `seq_parameter_set_rbsp` read as far
/// as the cropping offsets and the VUI timing, nothing decoded. `None`
/// for anything that doesn't parse as an SPS or sizes outside what a
/// camera could mean. Public so the desktop glue can size a config from
/// parameter sets it already holds.
pub fn sps_dimensions(sps: &[u8]) -> Option<(u32, u32, Option<u32>)> {
    if sps.len() > 4096 || sps.first().is_none_or(|header| header & 0x1F != 7) {
        return None;
    }
    let rbsp = rbsp_bytes(sps, 4096);
    let mut reader = BitReader { bytes: &rbsp, at: 0 };
    let profile = reader.bits(8)?;
    reader.bits(16)?; // constraint flags and level
    reader.exp_golomb()?; // seq_parameter_set_id
    let mut chroma_format = 1;
    let mut separate_colour_plane = false;
    if matches!(profile, 100 | 110 | 122 | 244 | 44 | 83 | 86 | 118 | 128 | 138 | 139 | 134 | 135) {
        chroma_format = reader.exp_golomb()?;
        if chroma_format == 3 {
            separate_colour_plane = reader.bit()? == 1;
        }
        reader.exp_golomb()?; // bit_depth_luma_minus8
        reader.exp_golomb()?; // bit_depth_chroma_minus8
        reader.bit()?; // qpprime_y_zero_transform_bypass_flag
        if reader.bit()? == 1 {
            // seq_scaling_matrix_present: skip the scaling lists.
            let lists = if chroma_format != 3 { 8 } else { 12 };
            for list in 0..lists {
                if reader.bit()? == 1 {
                    let size = if list < 6 { 16 } else { 64 };
                    let (mut last, mut next) = (8i32, 8i32);
                    for _ in 0..size {
                        if next != 0 {
                            next = (last + reader.signed_exp_golomb()? + 256) % 256;
                        }
                        if next != 0 {
                            last = next;
                        }
                    }
                }
            }
        }
    }
    reader.exp_golomb()?; // log2_max_frame_num_minus4
    match reader.exp_golomb()? {
        // pic_order_cnt_type
        0 => {
            reader.exp_golomb()?;
        }
        1 => {
            reader.bit()?;
            reader.signed_exp_golomb()?;
            reader.signed_exp_golomb()?;
            let cycle = reader.exp_golomb()?;
            if cycle > 255 {
                return None;
            }
            for _ in 0..cycle {
                reader.signed_exp_golomb()?;
            }
        }
        2 => {}
        _ => return None,
    }
    reader.exp_golomb()?; // max_num_ref_frames
    reader.bit()?; // gaps_in_frame_num_value_allowed_flag
    let width_mbs = u64::from(reader.exp_golomb()?) + 1;
    let height_map_units = u64::from(reader.exp_golomb()?) + 1;
    let frame_mbs_only = reader.bit()? == 1;
    if !frame_mbs_only {
        reader.bit()?; // mb_adaptive_frame_field_flag
    }
    reader.bit()?; // direct_8x8_inference_flag
    let (mut crop_left, mut crop_right, mut crop_top, mut crop_bottom) = (0u64, 0u64, 0u64, 0u64);
    if reader.bit()? == 1 {
        crop_left = u64::from(reader.exp_golomb()?);
        crop_right = u64::from(reader.exp_golomb()?);
        crop_top = u64::from(reader.exp_golomb()?);
        crop_bottom = u64::from(reader.exp_golomb()?);
    }
    let fps = if reader.bit()? == 1 { sps_vui_fps(&mut reader) } else { None };
    let frame_height_factor = if frame_mbs_only { 1 } else { 2 };
    let (crop_unit_x, crop_unit_y) = if chroma_format == 0 || separate_colour_plane {
        (1, frame_height_factor)
    } else {
        let (sub_width, sub_height) = match chroma_format {
            1 => (2, 2),
            2 => (2, 1),
            3 => (1, 1),
            _ => return None,
        };
        (sub_width, sub_height * frame_height_factor)
    };
    let width = width_mbs * 16;
    let height = frame_height_factor * height_map_units * 16;
    let width = width.checked_sub((crop_left + crop_right) * crop_unit_x)?;
    let height = height.checked_sub((crop_top + crop_bottom) * crop_unit_y)?;
    if !(16..=8192).contains(&width) || !(16..=8192).contains(&height) {
        return None;
    }
    Some((width as u32, height as u32, fps))
}

/// The VUI's declared frame rate, reading `vui_parameters` as far as its
/// timing info. `None` when there is no timing or it doesn't parse; the
/// picture size stands either way, so this never fails the SPS.
fn sps_vui_fps(reader: &mut BitReader<'_>) -> Option<u32> {
    if reader.bit()? == 1 {
        // aspect_ratio_info_present
        if reader.bits(8)? == 255 {
            reader.bits(16)?; // sar_width
            reader.bits(16)?; // sar_height
        }
    }
    if reader.bit()? == 1 {
        reader.bit()?; // overscan_appropriate_flag
    }
    if reader.bit()? == 1 {
        // video_signal_type_present
        reader.bits(3)?; // video_format
        reader.bit()?; // video_full_range_flag
        if reader.bit()? == 1 {
            reader.bits(24)?; // colour primaries, transfer, matrix
        }
    }
    if reader.bit()? == 1 {
        reader.exp_golomb()?; // chroma_sample_loc_type_top_field
        reader.exp_golomb()?; // chroma_sample_loc_type_bottom_field
    }
    if reader.bit()? != 1 {
        return None; // timing_info_present_flag
    }
    let num_units_in_tick = reader.bits(32)?;
    let time_scale = reader.bits(32)?;
    if num_units_in_tick == 0 || time_scale == 0 {
        return None;
    }
    // A frame is two clock ticks in the SPS's own accounting.
    let fps = (f64::from(time_scale) / (2.0 * f64::from(num_units_in_tick))).round();
    (1.0..=120.0).contains(&fps).then_some(fps as u32)
}

/// MSB-first bits with Exp-Golomb, for slice and SPS headers.
#[derive(Debug)]
struct BitReader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl BitReader<'_> {
    fn bit(&mut self) -> Option<u32> {
        let byte = *self.bytes.get(self.at / 8)?;
        let bit = u32::from(byte >> (7 - self.at % 8)) & 1;
        self.at += 1;
        Some(bit)
    }

    fn bits(&mut self, count: usize) -> Option<u32> {
        let mut value = 0u32;
        for _ in 0..count {
            value = (value << 1) | self.bit()?;
        }
        Some(value)
    }

    fn exp_golomb(&mut self) -> Option<u32> {
        let mut zeros = 0;
        loop {
            match self.bit()? {
                1 => break,
                _ => {
                    zeros += 1;
                    if zeros > 31 {
                        return None;
                    }
                }
            }
        }
        let mut suffix = 0u32;
        for _ in 0..zeros {
            suffix = (suffix << 1) | self.bit()?;
        }
        Some((1u32 << zeros) + suffix - 1)
    }

    fn signed_exp_golomb(&mut self) -> Option<i32> {
        let code = self.exp_golomb()? as i32;
        Some(if code % 2 == 1 { (code + 1) / 2 } else { -(code / 2) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::sync::Mutex;
    use std::sync::mpsc;

    /// A real 1280x720 High-profile SPS/PPS pair (x264), so format
    /// announcement has something true to announce.
    const SPS: &[u8] = &[
        0x67, 0x64, 0x00, 0x1F, 0xAC, 0xD9, 0x40, 0x50, 0x05, 0xBB, 0x01, 0x10, 0x00, 0x00, 0x03, 0x00, 0x10,
        0x00, 0x00, 0x03, 0x01, 0xE0, 0xF1, 0x83, 0x19, 0x60,
    ];
    const PPS: &[u8] = &[0x68, 0xEB, 0xE3, 0xCB, 0x22, 0xC0];
    /// IDR slice: header, then first_mb=0 / slice_type=7 in Exp-Golomb.
    const IDR: &[u8] = &[0x65, 0x88, 0x84, 0x21, 0xA0, 0x11, 0x22, 0x33];
    /// Non-IDR P slice: first_mb=0 / slice_type=0.
    const P_SLICE: &[u8] = &[0x41, 0xC0, 0x44, 0x55, 0x66];
    /// Non-IDR intra slice: first_mb=0 / slice_type=2.
    const I_SLICE: &[u8] = &[0x41, 0xB0, 0x77, 0x18];

    fn rtp(sequence: u16, timestamp: u32, marker: bool, payload: &[u8]) -> Vec<u8> {
        let mut packet = vec![
            0x80,
            if marker { 0xE0 } else { 0x60 }, // marker + payload type 96
            (sequence >> 8) as u8,
            sequence as u8,
        ];
        packet.extend_from_slice(&timestamp.to_be_bytes());
        packet.extend_from_slice(&0x1122_3344u32.to_be_bytes());
        packet.extend_from_slice(payload);
        packet
    }

    fn annex_b(nals: &[&[u8]]) -> Vec<u8> {
        let mut out = Vec::new();
        for nal in nals {
            out.extend_from_slice(&[0, 0, 0, 1]);
            out.extend_from_slice(nal);
        }
        out
    }

    fn depacketizer() -> H264Depacketizer {
        let mut depacketizer = H264Depacketizer::new();
        depacketizer.set_payload_type(96);
        depacketizer.set_parameter_sets(SPS.to_vec(), PPS.to_vec());
        depacketizer
    }

    #[test]
    fn stream_kinds_ask_for_their_subtype() {
        assert_eq!(StreamKind::Thumbnail.subtype(), 1);
        assert_eq!(StreamKind::Thumbnail.path(), "/cam/realmonitor?channel=1&subtype=1");
        assert_eq!(StreamKind::Page.subtype(), 0);
        assert_eq!(StreamKind::Page.path(), "/cam/realmonitor?channel=1&subtype=0");
    }

    #[test]
    fn single_nals_wait_for_the_keyframe_then_flow() {
        let mut depacketizer = depacketizer();
        // Joining mid-GOP: the P picture before any keyframe is dropped.
        assert!(depacketizer.push(&rtp(1, 0, true, P_SLICE), 100).is_empty());
        let units = depacketizer.push(&rtp(2, 3000, true, IDR), 133);
        assert_eq!(units.len(), 1);
        assert!(units[0].keyframe);
        assert_eq!(units[0].rtp_timestamp, 3000);
        assert_eq!(units[0].received_at_ms, 133);
        // SPS/PPS from the SDP are attached ahead of the IDR.
        assert_eq!(units[0].annex_b, annex_b(&[SPS, PPS, IDR]));
        let units = depacketizer.push(&rtp(3, 6000, true, P_SLICE), 166);
        assert_eq!(units.len(), 1);
        assert!(!units[0].keyframe);
        assert_eq!(units[0].annex_b, annex_b(&[P_SLICE]));
    }

    #[test]
    fn stap_a_carries_the_parameter_sets_in_band() {
        let mut depacketizer = H264Depacketizer::new();
        let mut stap = vec![0x78]; // NRI 3, type 24
        for nal in [SPS, PPS] {
            stap.extend_from_slice(&(nal.len() as u16).to_be_bytes());
            stap.extend_from_slice(nal);
        }
        assert!(depacketizer.push(&rtp(1, 9000, false, &stap), 0).is_empty());
        let units = depacketizer.push(&rtp(2, 9000, true, IDR), 0);
        assert_eq!(units.len(), 1);
        assert!(units[0].keyframe);
        // In band already: not duplicated from anywhere.
        assert_eq!(units[0].annex_b, annex_b(&[SPS, PPS, IDR]));
    }

    #[test]
    fn fu_a_fragments_reassemble_the_nal() {
        let mut depacketizer = depacketizer();
        // IDR split in three: indicator 0x7C (NRI 3, type 28), FU header
        // start/middle/end with the original type 5.
        let fragments: [&[u8]; 3] =
            [&[0x7C, 0x85, 0x88, 0x84], &[0x7C, 0x05, 0x21, 0xA0], &[0x7C, 0x45, 0x11, 0x22, 0x33]];
        assert!(depacketizer.push(&rtp(1, 0, false, fragments[0]), 0).is_empty());
        assert!(depacketizer.push(&rtp(2, 0, false, fragments[1]), 0).is_empty());
        let units = depacketizer.push(&rtp(3, 0, true, fragments[2]), 0);
        assert_eq!(units.len(), 1);
        assert!(units[0].keyframe);
        assert_eq!(units[0].annex_b, annex_b(&[SPS, PPS, IDR]));
    }

    #[test]
    fn a_sequence_gap_breaks_the_chain_to_the_next_keyframe() {
        let mut depacketizer = depacketizer();
        assert_eq!(depacketizer.push(&rtp(1, 0, true, IDR), 0).len(), 1);
        assert_eq!(depacketizer.push(&rtp(2, 3000, true, P_SLICE), 0).len(), 1);
        // Sequence 3 never arrives; 4 and 5 are pictures with a hole
        // behind them and are held back.
        assert!(depacketizer.push(&rtp(4, 9000, true, P_SLICE), 0).is_empty());
        assert!(depacketizer.push(&rtp(5, 12000, true, P_SLICE), 0).is_empty());
        let units = depacketizer.push(&rtp(6, 15000, true, IDR), 0);
        assert_eq!(units.len(), 1);
        assert!(units[0].keyframe);
        // A duplicate packet completes nothing and breaks nothing.
        assert!(depacketizer.push(&rtp(6, 15000, true, IDR), 0).is_empty());
        assert_eq!(depacketizer.push(&rtp(7, 18000, true, P_SLICE), 0).len(), 1);
    }

    #[test]
    fn a_timestamp_boundary_flushes_a_unit_without_a_marker() {
        let mut depacketizer = depacketizer();
        assert!(depacketizer.push(&rtp(1, 0, false, IDR), 0).is_empty());
        // The next picture's marker completes both units in one packet.
        let units = depacketizer.push(&rtp(2, 3000, true, P_SLICE), 0);
        assert_eq!(units.len(), 2);
        assert!(units[0].keyframe);
        assert_eq!(units[0].rtp_timestamp, 0);
        assert!(!units[1].keyframe);
        assert_eq!(units[1].rtp_timestamp, 3000);
    }

    #[test]
    fn a_fragment_without_its_start_breaks_the_chain() {
        let mut depacketizer = depacketizer();
        assert_eq!(depacketizer.push(&rtp(1, 0, true, IDR), 0).len(), 1);
        // FU-A end fragment with no start before it.
        assert!(depacketizer.push(&rtp(2, 3000, true, &[0x7C, 0x45, 0x11]), 0).is_empty());
        assert!(depacketizer.push(&rtp(3, 6000, true, P_SLICE), 0).is_empty());
        assert_eq!(depacketizer.push(&rtp(4, 9000, true, IDR), 0).len(), 1);
    }

    #[test]
    fn a_restarted_fragment_poisons_its_unit() {
        let mut depacketizer = depacketizer();
        assert_eq!(depacketizer.push(&rtp(1, 0, true, IDR), 0).len(), 1);
        // An IDR fragment starts, then another starts before it ends:
        // the unit is holed and dropped whole, IDR slice and all.
        assert!(depacketizer.push(&rtp(2, 3000, false, &[0x7C, 0x85, 0x88]), 0).is_empty());
        assert!(depacketizer.push(&rtp(3, 3000, false, &[0x7C, 0x85, 0x88]), 0).is_empty());
        assert!(depacketizer.push(&rtp(4, 3000, true, &[0x7C, 0x45, 0x11]), 0).is_empty());
        assert!(depacketizer.push(&rtp(5, 6000, true, P_SLICE), 0).is_empty());
        assert_eq!(depacketizer.push(&rtp(6, 9000, true, IDR), 0).len(), 1);
    }

    #[test]
    fn an_intra_slice_starts_the_chain_only_with_parameter_sets() {
        let mut with_sets = depacketizer();
        let units = with_sets.push(&rtp(1, 0, true, I_SLICE), 0);
        assert_eq!(units.len(), 1);
        // Released to restart the chain, but not flagged keyframe: only
        // IDR is, downstream.
        assert!(!units[0].keyframe);
        assert_eq!(units[0].annex_b, annex_b(&[SPS, PPS, I_SLICE]));

        let mut without_sets = H264Depacketizer::new();
        assert!(without_sets.push(&rtp(1, 0, true, I_SLICE), 0).is_empty());
    }

    #[test]
    fn rtp_headers_with_csrc_extension_and_padding_parse() {
        // V=2, padding, extension, one CSRC; marker, PT 96.
        let mut packet = vec![0xB1, 0xE0, 0x00, 0x07];
        packet.extend_from_slice(&42u32.to_be_bytes()); // timestamp
        packet.extend_from_slice(&0xAABB_CCDDu32.to_be_bytes()); // SSRC
        packet.extend_from_slice(&0x0102_0304u32.to_be_bytes()); // CSRC
        packet.extend_from_slice(&[0xBE, 0xDE, 0x00, 0x01, 9, 9, 9, 9]); // extension
        packet.extend_from_slice(IDR);
        packet.extend_from_slice(&[0, 0, 3]); // padding, count last
        let mut depacketizer = depacketizer();
        let units = depacketizer.push(&packet, 0);
        assert_eq!(units.len(), 1);
        assert_eq!(units[0].annex_b, annex_b(&[SPS, PPS, IDR]));
        // Another payload type (the audio track) is not picture, and
        // ignoring it doesn't disturb the video sequence.
        let mut audio = rtp(8, 6000, true, P_SLICE);
        audio[1] = 0x80 | 97;
        audio[8..12].copy_from_slice(&0xAABB_CCDDu32.to_be_bytes());
        assert!(depacketizer.push(&audio, 0).is_empty());
        let mut next = rtp(8, 6000, true, P_SLICE);
        next[8..12].copy_from_slice(&0xAABB_CCDDu32.to_be_bytes());
        assert_eq!(depacketizer.push(&next, 0).len(), 1);
    }

    fn base64_encode(bytes: &[u8]) -> String {
        const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in bytes.chunks(3) {
            let value =
                chunk.iter().fold(0u32, |acc, &byte| (acc << 8) | u32::from(byte)) << (8 * (3 - chunk.len()));
            for at in 0..4 {
                if at <= chunk.len() {
                    out.push(ALPHABET[(value >> (18 - 6 * at)) as usize & 0x3F] as char);
                } else {
                    out.push('=');
                }
            }
        }
        out
    }

    #[test]
    fn sdp_names_the_h264_track_and_its_parameter_sets() {
        let sdp = format!(
            "v=0\r\no=- 1 1 IN IP4 192.168.1.10\r\ns=Media Presentation\r\n\
             m=video 0 RTP/AVP 96\r\na=rtpmap:96 H264/90000\r\n\
             a=fmtp:96 packetization-mode=1;sprop-parameter-sets={},{}\r\n\
             a=control:trackID=0\r\n\
             m=audio 0 RTP/AVP 97\r\na=rtpmap:97 MPEG4-GENERIC/8000\r\na=control:trackID=1\r\n",
            base64_encode(SPS),
            base64_encode(PPS),
        );
        let track = parse_sdp(&sdp, "rtsp://192.168.1.10:554/cam/realmonitor?channel=1&subtype=1/").unwrap();
        assert_eq!(
            track.control_url,
            "rtsp://192.168.1.10:554/cam/realmonitor?channel=1&subtype=1/trackID=0"
        );
        assert_eq!(track.payload_type, 96);
        assert_eq!(track.sps.as_deref(), Some(SPS));
        assert_eq!(track.pps.as_deref(), Some(PPS));

        // An H.265-only camera is named, not silently mishandled.
        let sdp = "m=video 0 RTP/AVP 96\r\na=rtpmap:96 H265/90000\r\na=control:trackID=0\r\n";
        assert_eq!(
            parse_sdp(sdp, "rtsp://192.168.1.10:554/cam/realmonitor?channel=1&subtype=0").unwrap_err(),
            StreamError::UnsupportedCodec("H265".into())
        );
        assert!(StreamError::UnsupportedCodec("H265".into()).is_fatal());
        assert!(!StreamError::Camera(CameraError::Connect).is_fatal());
    }

    #[test]
    fn sdp_names_the_audio_track_beside_the_video() {
        // G.711 A-law with an rtpmap, the Mibo shape.
        let sdp = "m=video 0 RTP/AVP 96\r\na=rtpmap:96 H264/90000\r\na=control:trackID=0\r\n\
                   m=audio 0 RTP/AVP 8\r\na=rtpmap:8 PCMA/8000/1\r\na=control:trackID=1\r\n";
        let track = parse_sdp(sdp, "rtsp://192.168.1.10:554/cam/realmonitor?channel=1&subtype=1").unwrap();
        let audio = track.audio.expect("an audio track");
        assert_eq!(audio.codec, AudioCodec::Pcma);
        assert_eq!((audio.payload_type, audio.sample_rate, audio.channels), (8, 8000, 1));
        assert!(audio.control_url.ends_with("/trackID=1"), "{}", audio.control_url);

        // The static mu-law type needs no rtpmap; AAC is named as AAC;
        // a codec this client doesn't speak is no track at all.
        let sdp = "m=video 0 RTP/AVP 96\r\na=rtpmap:96 H264/90000\r\n\
                   m=audio 0 RTP/AVP 0\r\na=control:trackID=1\r\n";
        let audio = parse_sdp(sdp, "rtsp://h/cam").unwrap().audio.unwrap();
        assert_eq!(audio.codec, AudioCodec::Pcmu);
        let sdp = "m=video 0 RTP/AVP 96\r\na=rtpmap:96 H264/90000\r\n\
                   m=audio 0 RTP/AVP 97\r\na=rtpmap:97 MPEG4-GENERIC/16000/1\r\na=control:trackID=1\r\n";
        let audio = parse_sdp(sdp, "rtsp://h/cam").unwrap().audio.unwrap();
        assert_eq!((audio.codec, audio.sample_rate), (AudioCodec::Aac, 16000));
        let sdp = "m=video 0 RTP/AVP 96\r\na=rtpmap:96 H264/90000\r\n\
                   m=audio 0 RTP/AVP 98\r\na=rtpmap:98 G726-40/8000\r\na=control:trackID=1\r\n";
        assert!(parse_sdp(sdp, "rtsp://h/cam").unwrap().audio.is_none());
    }

    #[test]
    fn audio_packets_strip_their_headers() {
        let track = AudioTrack {
            control_url: String::new(),
            payload_type: 8,
            codec: AudioCodec::Pcma,
            sample_rate: 8000,
            channels: 1,
        };
        // RTP v2, no CSRC/extension/padding, PT 8, then A-law bytes.
        let mut packet = vec![0x80, 8, 0, 1, 0, 0, 0x10, 0, 1, 2, 3, 4];
        packet.extend_from_slice(&[0xD5, 0x55, 0xD5]);
        let audio = audio_packet(&track, &packet).unwrap();
        assert_eq!(audio.payload, [0xD5, 0x55, 0xD5]);
        assert_eq!(audio.rtp_timestamp, 0x1000);
        // Another payload type is not this track's sound.
        packet[1] = 96;
        assert!(audio_packet(&track, &packet).is_none());
        // AAC: AU-headers-length 16 bits, two header bytes, then sound.
        let track = AudioTrack { payload_type: 97, codec: AudioCodec::Aac, ..track };
        let mut packet = vec![0x80, 97, 0, 1, 0, 0, 0, 0, 1, 2, 3, 4, 0, 16, 0x10, 0x00];
        packet.extend_from_slice(&[0xFF, 0xF1, 0x50]);
        assert_eq!(audio_packet(&track, &packet).unwrap().payload, [0xFF, 0xF1, 0x50]);
    }

    #[test]
    fn sps_dimensions_read_the_cropped_picture_size() {
        // Real SPSs (x264 High profile; the 1080p one is coded 1088
        // high and cropped, the case a naive mbs*16 gets wrong), plus
        // the repo's 320x240 baseline fixture SPS.
        let cases: [(&[u8], u32, u32); 4] = [
            (
                &[
                    0x67, 0x64, 0x00, 0x28, 0xAC, 0xD9, 0x40, 0x78, 0x02, 0x27, 0xE5, 0xC0, 0x44, 0x00, 0x00,
                    0x03, 0x00, 0x04, 0x00, 0x00, 0x03, 0x00, 0x78, 0x3C, 0x60, 0xC6, 0x58,
                ],
                1920,
                1080,
            ),
            (SPS, 1280, 720),
            (
                &[
                    0x67, 0x64, 0x00, 0x1E, 0xAC, 0xD9, 0x40, 0xB0, 0x12, 0x6C, 0x04, 0x40, 0x00, 0x00, 0x03,
                    0x00, 0x04, 0x00, 0x00, 0x07, 0x83, 0xC5, 0x8B, 0x65, 0x80,
                ],
                704,
                576,
            ),
            (
                &[
                    0x67, 0x42, 0xC0, 0x0D, 0xD9, 0x01, 0x41, 0xFB, 0x01, 0x6A, 0x04, 0x04, 0x02, 0x80, 0x00,
                    0x00, 0x03, 0x00, 0x80, 0x00, 0x00, 0x1E, 0x07, 0x8A, 0x15, 0x24,
                ],
                320,
                240,
            ),
        ];
        for (sps, width, height) in cases {
            let (parsed_width, parsed_height, _fps) = sps_dimensions(sps).unwrap();
            assert_eq!((parsed_width, parsed_height), (width, height));
        }
        // Not an SPS, and a truncated one, parse as nothing.
        assert_eq!(sps_dimensions(PPS), None);
        assert_eq!(sps_dimensions(&SPS[..4]), None);
        assert_eq!(sps_dimensions(&[]), None);
        // The depacketizer's format carries the sets themselves.
        let format = depacketizer().format().unwrap();
        assert_eq!((format.width, format.height), (1280, 720));
        assert_eq!(format.sps, SPS);
        assert_eq!(format.pps, PPS);
    }

    #[test]
    fn session_and_transport_headers_parse() {
        let (id, timeout) = parse_session(Some("12345678;timeout=60"));
        assert_eq!(id.as_deref(), Some("12345678"));
        assert_eq!(timeout, Some(Duration::from_secs(60)));
        assert_eq!(parse_session(None), (None, None));
        assert_eq!(parse_interleaved(Some("RTP/AVP/TCP;unicast;interleaved=0-1")), Some(0));
        assert_eq!(parse_interleaved(Some("RTP/AVP;unicast")), None);
    }

    #[test]
    fn starting_validates_the_configuration_first() {
        let sink = |_unit: AccessUnit| ControlFlow::Continue(());
        assert_eq!(
            start(&CameraConfig::default(), StreamKind::Page, sink).unwrap_err(),
            StreamError::Camera(CameraError::NotConfigured)
        );
        let bad =
            CameraConfig { host: "192.168.1.10/path".into(), access_key: "segredo".into(), sealed_key: None };
        let sink = |_unit: AccessUnit| ControlFlow::Continue(());
        assert_eq!(
            start(&bad, StreamKind::Page, sink).unwrap_err(),
            StreamError::Camera(CameraError::InvalidHost)
        );
    }

    /// Reads one RTSP request head off a mock connection.
    fn read_request(stream: &mut TcpStream, buffered: &mut Vec<u8>) -> Option<String> {
        loop {
            if let Some(end) = header_end(buffered) {
                let request = String::from_utf8_lossy(&buffered[..end]).into_owned();
                buffered.drain(..end);
                return Some(request);
            }
            let mut chunk = [0u8; 4096];
            match stream.read(&mut chunk) {
                Ok(0) | Err(_) => return None,
                Ok(read) => buffered.extend_from_slice(&chunk[..read]),
            }
        }
    }

    fn cseq_of(request: &str) -> &str {
        request.lines().find_map(|line| line.strip_prefix("CSeq: ")).unwrap_or("0")
    }

    /// A one-camera stand-in speaking just enough RTSP: Digest challenge
    /// on DESCRIBE, SDP, SETUP, PLAY, then interleaved picture (STAP-A
    /// parameter sets, an FU-A IDR, a P slice), TEARDOWN. Records every
    /// request head it receives.
    fn mock_camera() -> (u16, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let recorded = requests.clone();
        std::thread::spawn(move || {
            let Ok((mut stream, _)) = listener.accept() else { return };
            let mut buffered = Vec::new();
            while let Some(request) = read_request(&mut stream, &mut buffered) {
                recorded.lock().unwrap().push(request.clone());
                let cseq = cseq_of(&request).to_owned();
                let method = request.split_whitespace().next().unwrap_or_default().to_owned();
                let answer = match method.as_str() {
                    "DESCRIBE" if !request.contains("Authorization:") => format!(
                        "RTSP/1.0 401 Unauthorized\r\nCSeq: {cseq}\r\n\
                         WWW-Authenticate: Digest realm=\"Login to camera\", \
                         nonce=\"0123456789abcdef\", qop=\"auth\", algorithm=MD5\r\n\
                         Content-Length: 0\r\n\r\n"
                    ),
                    "DESCRIBE" => {
                        let sdp = format!(
                            "v=0\r\no=- 1 1 IN IP4 127.0.0.1\r\ns=Media Presentation\r\n\
                             m=video 0 RTP/AVP 96\r\na=rtpmap:96 H264/90000\r\n\
                             a=fmtp:96 packetization-mode=1;sprop-parameter-sets={},{}\r\n\
                             a=control:trackID=0\r\n",
                            base64_encode(SPS),
                            base64_encode(PPS),
                        );
                        format!(
                            "RTSP/1.0 200 OK\r\nCSeq: {cseq}\r\n\
                             Content-Base: rtsp://127.0.0.1:{port}/cam/realmonitor?channel=1&subtype=1/\r\n\
                             Content-Type: application/sdp\r\nContent-Length: {}\r\n\r\n{sdp}",
                            sdp.len()
                        )
                    }
                    "SETUP" => format!(
                        "RTSP/1.0 200 OK\r\nCSeq: {cseq}\r\nSession: 12345678;timeout=60\r\n\
                         Transport: RTP/AVP/TCP;unicast;interleaved=0-1\r\nContent-Length: 0\r\n\r\n"
                    ),
                    "PLAY" => {
                        let answer = format!(
                            "RTSP/1.0 200 OK\r\nCSeq: {cseq}\r\nSession: 12345678\r\n\
                             Content-Length: 0\r\n\r\n"
                        );
                        if stream.write_all(answer.as_bytes()).is_err() {
                            return;
                        }
                        let mut stap = vec![0x78];
                        for nal in [SPS, PPS] {
                            stap.extend_from_slice(&(nal.len() as u16).to_be_bytes());
                            stap.extend_from_slice(nal);
                        }
                        let frames = [
                            rtp(1, 9000, false, &stap),
                            rtp(2, 9000, false, &[0x7C, 0x85, 0x88, 0x84, 0x21]),
                            rtp(3, 9000, true, &[0x7C, 0x45, 0xA0, 0x11, 0x22, 0x33]),
                            rtp(4, 12000, true, P_SLICE),
                        ];
                        for frame in frames {
                            let mut interleaved = vec![b'$', 0];
                            interleaved.extend_from_slice(&(frame.len() as u16).to_be_bytes());
                            interleaved.extend_from_slice(&frame);
                            if stream.write_all(&interleaved).is_err() {
                                return;
                            }
                        }
                        continue;
                    }
                    _ => format!("RTSP/1.0 200 OK\r\nCSeq: {cseq}\r\nContent-Length: 0\r\n\r\n"),
                };
                if stream.write_all(answer.as_bytes()).is_err() {
                    return;
                }
                if method == "TEARDOWN" {
                    return;
                }
            }
        });
        (port, requests)
    }

    #[test]
    fn a_stream_authenticates_plays_and_tears_down() {
        let (port, requests) = mock_camera();
        let config =
            CameraConfig { host: "127.0.0.1".into(), access_key: "segredo".into(), sealed_key: None };
        let options = StreamOptions { rtsp_port: Some(port), ..Default::default() };
        let (sender, receiver) = mpsc::channel::<AccessUnit>();
        let (format_sender, format_receiver) = mpsc::channel::<StreamFormat>();
        struct CollectSink {
            units: mpsc::Sender<AccessUnit>,
            formats: mpsc::Sender<StreamFormat>,
            seen: usize,
        }
        impl AccessUnitSink for CollectSink {
            fn on_access_unit(&mut self, unit: AccessUnit) -> ControlFlow<()> {
                self.seen += 1;
                let _ = self.units.send(unit);
                if self.seen >= 2 { ControlFlow::Break(()) } else { ControlFlow::Continue(()) }
            }

            fn on_format(&mut self, format: &StreamFormat) {
                let _ = self.formats.send(format.clone());
            }
        }
        let sink = CollectSink { units: sender, formats: format_sender, seen: 0 };
        let handle = start_with_options(&config, StreamKind::Thumbnail, options, sink).unwrap();
        // The SDP's parameter sets announce the format ahead of picture.
        let format = format_receiver.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!((format.width, format.height), (1280, 720));
        assert_eq!(format.sps, SPS);
        assert_eq!(format.pps, PPS);
        let first = receiver.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(first.keyframe);
        assert_eq!(first.annex_b, annex_b(&[SPS, PPS, IDR]));
        assert_eq!(first.rtp_timestamp, 9000);
        let second = receiver.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(!second.keyframe);
        assert_eq!(second.annex_b, annex_b(&[P_SLICE]));
        handle.stop();

        // The TEARDOWN is written before the stream thread ends, but the
        // mock records it on its own thread: wait for it to land.
        let deadline = Instant::now() + Duration::from_secs(5);
        while requests.lock().unwrap().len() < 5 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        let requests = requests.lock().unwrap();
        let methods: Vec<&str> = requests.iter().map(|r| r.split_whitespace().next().unwrap()).collect();
        assert_eq!(methods, ["DESCRIBE", "DESCRIBE", "SETUP", "PLAY", "TEARDOWN"]);
        assert!(
            requests[0].starts_with(&format!(
                "DESCRIBE rtsp://127.0.0.1:{port}/cam/realmonitor?channel=1&subtype=1 "
            )),
            "{}",
            requests[0]
        );
        // Digest as admin, the key itself never on the wire, nc counting.
        assert!(requests[1].contains("Authorization: Digest username=\"admin\""), "{}", requests[1]);
        assert!(requests[1].contains("nc=00000001"), "{}", requests[1]);
        assert!(requests[2].contains("/trackID=0 "), "{}", requests[2]);
        assert!(requests[2].contains("Transport: RTP/AVP/TCP;unicast;interleaved=0-1"));
        assert!(requests[2].contains("nc=00000002"), "{}", requests[2]);
        assert!(requests[3].contains("Session: 12345678"), "{}", requests[3]);
        assert!(requests[3].contains("nc=00000003"), "{}", requests[3]);
        for request in requests.iter() {
            assert!(!request.contains("segredo"), "the key itself is never sent: {request}");
        }
    }

    /// A sink that only reports state, for the failure-path tests.
    struct StateSink(mpsc::Sender<StreamState>);

    impl AccessUnitSink for StateSink {
        fn on_access_unit(&mut self, _unit: AccessUnit) -> ControlFlow<()> {
            ControlFlow::Continue(())
        }

        fn on_state(&mut self, state: &StreamState) {
            let _ = self.0.send(state.clone());
        }
    }

    #[test]
    fn the_live_probe_authenticates_by_describe() {
        let (port, requests) = mock_camera();
        let config =
            CameraConfig { host: "127.0.0.1".into(), access_key: " segredo ".into(), sealed_key: None };
        let options = StreamOptions { rtsp_port: Some(port), ..Default::default() };
        probe_with_options(&config, options).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while requests.lock().unwrap().len() < 3 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        let requests = requests.lock().unwrap();
        let methods: Vec<&str> = requests.iter().map(|r| r.split_whitespace().next().unwrap()).collect();
        assert_eq!(methods, ["DESCRIBE", "DESCRIBE", "TEARDOWN"]);
        assert!(requests[0].contains("channel=1&subtype=0"), "{}", requests[0]);
        assert!(requests[1].contains("username=\"admin\""), "{}", requests[1]);
        assert!(!requests[1].contains("segredo"), "the key itself is never sent");
    }

    #[test]
    fn a_refused_key_ends_the_stream_instead_of_retrying() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let connections = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = connections.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { break };
                counted.fetch_add(1, Ordering::SeqCst);
                let mut buffered = Vec::new();
                while let Some(request) = read_request(&mut stream, &mut buffered) {
                    let answer = format!(
                        "RTSP/1.0 401 Unauthorized\r\nCSeq: {}\r\n\
                         WWW-Authenticate: Digest realm=\"camera\", nonce=\"abc\", qop=\"auth\"\r\n\
                         Content-Length: 0\r\n\r\n",
                        cseq_of(&request)
                    );
                    if stream.write_all(answer.as_bytes()).is_err() {
                        break;
                    }
                }
            }
        });
        let config = CameraConfig { host: "127.0.0.1".into(), access_key: "errada".into(), sealed_key: None };
        let options = StreamOptions {
            rtsp_port: Some(port),
            initial_backoff: Duration::from_millis(10),
            ..Default::default()
        };
        let (sender, receiver) = mpsc::channel();
        let handle = start_with_options(&config, StreamKind::Page, options, StateSink(sender)).unwrap();
        let ended = loop {
            if let StreamState::Ended { error } = receiver.recv_timeout(Duration::from_secs(5)).unwrap() {
                break error;
            }
        };
        assert_eq!(ended, Some(StreamError::Camera(CameraError::Unauthorized)));
        // `Ended` is sent from inside the stream thread, just before it
        // returns: wait for the thread itself to finish.
        let deadline = Instant::now() + Duration::from_secs(5);
        while handle.is_running() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!handle.is_running());
        handle.stop();
        assert_eq!(connections.load(Ordering::SeqCst), 1, "no retry against a refused key");
    }

    #[test]
    fn a_dropping_camera_is_retried_with_backoff_while_watched() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            // Accept, read the DESCRIBE, then drop the connection: a
            // camera rebooting, over and over.
            for mut stream in listener.incoming().flatten() {
                let mut buffered = Vec::new();
                let _ = read_request(&mut stream, &mut buffered);
            }
        });
        let config =
            CameraConfig { host: "127.0.0.1".into(), access_key: "segredo".into(), sealed_key: None };
        let options = StreamOptions {
            rtsp_port: Some(port),
            initial_backoff: Duration::from_millis(10),
            max_backoff: Duration::from_millis(40),
            ..Default::default()
        };
        let (sender, receiver) = mpsc::channel();
        let handle = start_with_options(&config, StreamKind::Thumbnail, options, StateSink(sender)).unwrap();
        let mut reconnects = Vec::new();
        while reconnects.len() < 3 {
            if let StreamState::Reconnecting { retry_in, .. } =
                receiver.recv_timeout(Duration::from_secs(5)).unwrap()
            {
                reconnects.push(retry_in);
            }
        }
        handle.stop();
        // Backoff doubles from the initial delay, capped.
        assert_eq!(
            reconnects,
            [Duration::from_millis(10), Duration::from_millis(20), Duration::from_millis(40)]
        );
    }
}
