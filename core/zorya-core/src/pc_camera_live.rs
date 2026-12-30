// SPDX-License-Identifier: MPL-2.0
//! The PC's camera, live (`docs/protocol/deck.md` §2.12): a phone whose
//! camera page is on screen asks with `pc.camera.stream.start`, and the
//! PC opens a data stream of its own (`pc-camera`/`video`) carrying
//! H.264 access units — the mirror/webcam pattern turned around, PC →
//! phone. The stills of `pc.camera.frame` stay exactly as they were: a
//! PC without a live source never offers `pc.camera.live`, and a phone
//! that doesn't see it keeps polling stills.
//!
//! The capability is the registration, as with the stills: the desktop
//! app registers a [`PcCameraLiveSource`] only while a camera is
//! configured there, and clearing it withdraws `pc.camera.live` and ends
//! every stream. On the phone, a stream is only ever accepted for a
//! subscription [`start`] made — an unsolicited stream is refused, so
//! the camera can only run while the page that asked for it is up, and
//! [`stop`] (leaving the page) ends it on both sides.

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

use iroh::endpoint::{RecvStream, SendStream, VarInt};
use tokio::sync::Notify;
use zorya_protocol::{
    DeviceId, Envelope, ErrorCode, PacketKind,
    messages::{
        PcCameraLiveConfig, PcCameraStreamKeyframe, PcCameraStreamStart, PcCameraStreamStop, StreamHeader,
        is_valid_pc_camera_access_unit, pc_camera_live, types,
    },
    read_video_packet, write_frame,
};

use crate::{
    Error, MirrorSend, MirrorStream, Result,
    mirror::StreamLog,
    node::Shared,
    session::{REQUEST_TIMEOUT, Session},
};

/// What the phone's app gets of a live camera stream. Called from the
/// core's threads; must return quickly (hand decoding off to a dedicated
/// thread, as with [`crate::MirrorSink`]).
pub trait PcCameraLiveSink: Send + Sync {
    /// The stream's format: first, and again when it changes. A keyframe
    /// access unit follows every config.
    fn config(&self, config: PcCameraLiveConfig);
    /// One H.264 access unit, Annex B. `keyframe` when it holds an IDR
    /// slice with SPS/PPS in band; `pts_us` is its presentation timestamp
    /// in microseconds on the PC's clock (only differences mean anything).
    fn packet(&self, keyframe: bool, pts_us: u64, data: Vec<u8>);
    /// The stream ended without this phone asking: the PC stopped, the
    /// camera went away, or the connection dropped. Not called for a
    /// local [`stop`] or a replacing [`start`] — the caller already knows.
    fn ended(&self);
}

impl std::fmt::Debug for dyn PcCameraLiveSink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PcCameraLiveSink")
    }
}

/// Where a PC's live camera comes from. The desktop app registers one
/// only while a camera is configured there; registering it is what
/// offers `pc.camera.live`, and clearing it withdraws the capability and
/// ends every stream. The camera itself, its address and any credentials
/// for it stay on the PC; only encoded access units cross.
pub trait PcCameraLiveSource: Send + Sync {
    /// A phone that may see the Deck asked for the live camera, within
    /// `options`' ceilings. The data stream to that phone is already
    /// open: send a config ([`PcCameraLiveStream::send_config`]) and then
    /// access units on it from a thread of your own, starting with a
    /// keyframe. Called on a blocking thread; return once the stream is
    /// under way (or `Err`, a reason for the log, and the phone is told
    /// the camera didn't answer) — don't wait on the camera here, the
    /// phone's request times out. A second `start` for the same phone
    /// replaces the first: its stream is already closed and `stop` was
    /// called for it, so the new one is the only one to feed.
    fn start(
        &self,
        peer: DeviceId,
        options: PcCameraStreamStart,
        stream: PcCameraLiveStream,
    ) -> std::result::Result<(), String>;
    /// The phone stopped watching (or left, or the camera was removed):
    /// stop feeding its stream. Must return quickly and be idempotent —
    /// it can arrive for a phone whose `start` already failed or ended.
    fn stop(&self, _peer: DeviceId) {}
    /// The phone's decoder needs the next access unit to be a keyframe.
    /// Must return quickly.
    fn keyframe(&self, _peer: DeviceId) {}
}

impl std::fmt::Debug for dyn PcCameraLiveSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PcCameraLiveSource")
    }
}

/// One phone's live camera stream, handed to [`PcCameraLiveSource::start`].
/// Packets queue without waiting, exactly as a mirroring stream's do:
/// when the link falls behind, frames are dropped rather than delayed
/// and [`MirrorSend::NeedKeyframe`] says the next access unit sent must
/// be a keyframe (frames are dropped until one comes).
#[derive(Debug, Clone)]
pub struct PcCameraLiveStream {
    inner: Arc<MirrorStream>,
}

impl PcCameraLiveStream {
    /// Queues the stream's format. First, and again when it changes; a
    /// keyframe access unit must follow. An invalid config (not H.264,
    /// outside the limits, no real SPS/PPS) is [`MirrorSend::Dropped`]
    /// and nothing is queued — check [`PcCameraLiveConfig::is_valid`]
    /// first if the difference matters.
    pub fn send_config(&self, config: &PcCameraLiveConfig) -> MirrorSend {
        if !config.is_valid() {
            return MirrorSend::Dropped;
        }
        self.inner.send(PacketKind::Config, 0, config.to_cbor())
    }

    /// Queues one H.264 access unit, Annex B, at presentation timestamp
    /// `pts_us` (microseconds, the PC's clock; only differences mean
    /// anything). `keyframe` must say whether it holds an IDR slice —
    /// with SPS/PPS in band — or the unit is [`MirrorSend::Dropped`], as
    /// is one that isn't Annex B or is over the size cap.
    pub fn send_access_unit(&self, keyframe: bool, pts_us: u64, data: Vec<u8>) -> MirrorSend {
        if !is_valid_pc_camera_access_unit(&data, keyframe) {
            return MirrorSend::Dropped;
        }
        let kind = if keyframe { PacketKind::Keyframe } else { PacketKind::Frame };
        self.inner.send(kind, pts_us, data)
    }

    /// Ends the stream (the camera stopped or failed). The phone hears
    /// its sink's `ended`.
    pub fn close(&self) {
        self.inner.close();
    }

    /// Whether the stream is over: closed here, or the phone stopped
    /// watching, or the connection went. Stop encoding when it is.
    pub fn is_closed(&self) -> bool {
        self.inner.is_closed()
    }
}

/// One phone subscription to a PC's live camera, waiting for or holding
/// its data stream.
struct Incoming {
    generation: u64,
    sink: Arc<dyn PcCameraLiveSink>,
    stop: Arc<Notify>,
    claimed: bool,
}

/// Both sides' live-camera state: the PC's registered source and the
/// streams it is feeding, and the phone's subscriptions.
#[derive(Default)]
pub(crate) struct State {
    source: Mutex<Option<Arc<dyn PcCameraLiveSource>>>,
    outgoing: Mutex<HashMap<DeviceId, Arc<MirrorStream>>>,
    incoming: Mutex<HashMap<DeviceId, Incoming>>,
    next_generation: AtomicU64,
}

impl std::fmt::Debug for State {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PcCameraLiveState").finish_non_exhaustive()
    }
}

impl State {
    fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
        mutex.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Whether a live source is registered: the whole of what offers
    /// `pc.camera.live`.
    pub(crate) fn has_source(&self) -> bool {
        Self::lock(&self.source).is_some()
    }

    fn source(&self) -> Option<Arc<dyn PcCameraLiveSource>> {
        Self::lock(&self.source).clone()
    }

    /// Registers (or replaces) the live source. Whether one was already
    /// registered: the capability appears with the first, so only that
    /// change needs announcing. Replacing ends the old source's streams.
    pub(crate) fn set_source(&self, source: Arc<dyn PcCameraLiveSource>) -> bool {
        let old = Self::lock(&self.source).replace(source);
        if let Some(old) = &old {
            self.end_outgoing(old);
        }
        old.is_some()
    }

    /// Drops the live source, withdrawing `pc.camera.live` and ending
    /// every stream it was feeding. Whether one was registered.
    pub(crate) fn clear_source(&self) -> bool {
        match Self::lock(&self.source).take() {
            Some(old) => {
                self.end_outgoing(&old);
                true
            }
            None => false,
        }
    }

    /// Closes every outgoing stream and tells `source` each phone is done.
    fn end_outgoing(&self, source: &Arc<dyn PcCameraLiveSource>) {
        let streams: Vec<(DeviceId, Arc<MirrorStream>)> = Self::lock(&self.outgoing).drain().collect();
        for (peer, stream) in streams {
            stream.close();
            source.stop(peer);
        }
    }

    /// Stops feeding `peer`'s stream, if any, and tells the source.
    pub(crate) fn stop_outgoing(&self, peer: &DeviceId) {
        if let Some(stream) = Self::lock(&self.outgoing).remove(peer) {
            stream.close();
            if let Some(source) = self.source() {
                source.stop(*peer);
            }
        }
    }

    /// Subscribes `sink` to `peer`'s live camera, replacing any earlier
    /// subscription (whose stream, if it arrived, is stopped without an
    /// `ended`: the caller replaced it). The generation names this
    /// subscription for the cleanup checks.
    fn subscribe(&self, peer: DeviceId, sink: Arc<dyn PcCameraLiveSink>) -> u64 {
        let generation = self.next_generation.fetch_add(1, Ordering::Relaxed) + 1;
        let incoming = Incoming { generation, sink, stop: Arc::new(Notify::new()), claimed: false };
        if let Some(old) = Self::lock(&self.incoming).insert(peer, incoming) {
            old.stop.notify_one();
        }
        generation
    }

    /// Drops `peer`'s subscription without an `ended` (a local stop, a
    /// failed start, a replacement): its stream, if it arrived, ends.
    fn unsubscribe(&self, peer: &DeviceId, generation: Option<u64>) {
        let mut incoming = Self::lock(&self.incoming);
        if generation.is_some_and(|g| incoming.get(peer).is_none_or(|cur| cur.generation != g)) {
            return;
        }
        if let Some(old) = incoming.remove(peer) {
            old.stop.notify_one();
        }
    }

    fn subscribed(&self, peer: &DeviceId) -> bool {
        Self::lock(&self.incoming).contains_key(peer)
    }

    /// Claims `peer`'s subscription for the data stream that just
    /// arrived. `None` — no subscription, or its stream already came —
    /// refuses the stream: the camera only runs for a page that asked.
    fn claim(&self, peer: &DeviceId) -> Option<(u64, Arc<dyn PcCameraLiveSink>, Arc<Notify>)> {
        let mut incoming = Self::lock(&self.incoming);
        let cur = incoming.get_mut(peer)?;
        if cur.claimed {
            return None;
        }
        cur.claimed = true;
        Some((cur.generation, cur.sink.clone(), cur.stop.clone()))
    }

    /// A claimed stream ended. Whether it was still the current
    /// subscription, and so its sink hears `ended` (a stream a local
    /// stop or a replacement already disowned stays silent).
    fn finish_incoming(&self, peer: &DeviceId, generation: u64) -> bool {
        let mut incoming = Self::lock(&self.incoming);
        if incoming.get(peer).is_some_and(|cur| cur.generation == generation) {
            incoming.remove(peer);
            true
        } else {
            false
        }
    }

    /// The peer went away (session ended, unpaired): its outgoing stream
    /// stops and its incoming subscription ends, sink told.
    pub(crate) fn peer_gone(&self, peer: &DeviceId) {
        self.stop_outgoing(peer);
        let old = Self::lock(&self.incoming).remove(peer);
        if let Some(old) = old {
            old.stop.notify_one();
            old.sink.ended();
        }
    }
}

// ---- The phone ----

/// Phone side: asks a paired PC to stream its camera live
/// (`pc.camera.stream.start`), delivering config and access units to
/// `sink`. Call only while the camera page is on screen, and [`stop`]
/// when it leaves. A PC that never offered `pc.camera.live` (an older
/// PC, or no camera configured) answers [`Error::Unsupported`] without
/// anything being sent, so the page falls back to stills; the same
/// answer from a PC that did offer it means the camera was removed
/// meanwhile, and stills are the fallback too. The stream may deliver
/// its first config before this returns.
pub(crate) async fn start(
    shared: &Arc<Shared>,
    session: &Arc<Session>,
    options: PcCameraStreamStart,
    sink: Arc<dyn PcCameraLiveSink>,
) -> Result<()> {
    if !options.is_valid() {
        return Err(Error::Protocol("invalid pc.camera.stream.start options".into()));
    }
    let peer_caps = shared.store.get_peer(&session.peer)?.map(|p| p.caps).unwrap_or_default();
    if !peer_caps.contains(pc_camera_live::LIVE) {
        return Err(Error::Unsupported);
    }
    // Subscribed before the ask, so the stream the PC opens can be
    // claimed the moment it arrives, ahead of the reply.
    let generation = shared.pc_camera_live.subscribe(session.peer, sink);
    let ask = async {
        let env = Envelope::new(types::PC_CAMERA_STREAM_START, &options)?;
        session.request(env, REQUEST_TIMEOUT).await?.expect(types::OK)?;
        Ok::<(), Error>(())
    };
    if let Err(error) = ask.await {
        shared.pc_camera_live.unsubscribe(&session.peer, Some(generation));
        return Err(error);
    }
    Ok(())
}

/// Phone side: stops watching `peer`'s live camera. The subscription
/// goes first, so nothing more reaches the sink, then the PC is told
/// (`pc.camera.stream.stop`) when there's a session to tell it on.
/// Best effort and always done: leaving the page must never fail, and a
/// PC that never hears it sees its stream refused or closed anyway.
pub(crate) async fn stop(shared: &Arc<Shared>, peer: DeviceId) {
    shared.pc_camera_live.unsubscribe(&peer, None);
    if let Some(session) = shared.session(&peer)
        && let Ok(env) = Envelope::new(types::PC_CAMERA_STREAM_STOP, &PcCameraStreamStop::default())
    {
        let _ = session.send(env).await;
    }
}

/// Phone side: the decoder needs a fresh keyframe
/// (`pc.camera.stream.keyframe`). A no-op with no subscription, so a
/// decoder can ask whenever it loses sync.
pub(crate) async fn keyframe(shared: &Arc<Shared>, peer: DeviceId) {
    if !shared.pc_camera_live.subscribed(&peer) {
        return;
    }
    if let Some(session) = shared.session(&peer)
        && let Ok(env) = Envelope::new(types::PC_CAMERA_STREAM_KEYFRAME, &PcCameraStreamKeyframe::default())
    {
        let _ = session.send(env).await;
    }
}

/// A PC opened a `pc-camera`/`video` stream (its header already read).
/// Accepted only for a subscription [`start`] made; anything else is
/// refused, so a camera can never run unasked on this phone.
pub(crate) async fn receive(shared: Arc<Shared>, peer: DeviceId, mut send: SendStream, recv: RecvStream) {
    let refuse = |mut send: SendStream, mut recv: RecvStream| {
        let _ = send.reset(VarInt::from_u32(pc_camera_live::STOPPED));
        let _ = recv.stop(VarInt::from_u32(pc_camera_live::STOPPED));
    };
    let Some((generation, sink, stopped)) = shared.pc_camera_live.claim(&peer) else {
        tracing::debug!("refusing a live camera stream nobody asked for");
        return refuse(send, recv);
    };
    let mut recv = tokio::io::BufReader::with_capacity(64 * 1024, recv);
    let first = tokio::select! {
        _ = stopped.notified() => None,
        packet = read_video_packet(&mut recv) => match packet {
            Ok(Some(p)) if p.kind == PacketKind::Config => {
                PcCameraLiveConfig::from_cbor(&p.data).ok().filter(PcCameraLiveConfig::is_valid)
            }
            _ => None,
        },
    };
    let Some(config) = first else {
        tracing::warn!("a live camera stream started without a usable format");
        let _ = recv.into_inner().stop(VarInt::from_u32(pc_camera_live::STOPPED));
        let _ = send.finish();
        if shared.pc_camera_live.finish_incoming(&peer, generation) {
            sink.ended();
        }
        return;
    };
    sink.config(config);
    loop {
        let packet = tokio::select! {
            _ = stopped.notified() => break,
            packet = read_video_packet(&mut recv) => packet,
        };
        match packet {
            Ok(Some(p)) if p.kind == PacketKind::Config => {
                match PcCameraLiveConfig::from_cbor(&p.data).ok().filter(PcCameraLiveConfig::is_valid) {
                    Some(config) => sink.config(config),
                    None => {
                        tracing::warn!("a live camera stream changed to a format this phone can't show");
                        break;
                    }
                }
            }
            Ok(Some(p)) => {
                let keyframe = p.kind == PacketKind::Keyframe;
                if is_valid_pc_camera_access_unit(&p.data, keyframe) {
                    sink.packet(keyframe, p.time_us, p.data);
                } else {
                    // Dropped, not fed on: the decoder asks for a
                    // keyframe when it notices the gap, and the next
                    // keyframe starts it clean.
                    tracing::debug!("dropping a live camera access unit that isn't what it claims");
                }
            }
            Ok(None) => break,
            Err(e) => {
                tracing::debug!(error = %e, "live camera stream ended");
                break;
            }
        }
    }
    let _ = recv.into_inner().stop(VarInt::from_u32(pc_camera_live::STOPPED));
    let _ = send.finish();
    if shared.pc_camera_live.finish_incoming(&peer, generation) {
        sink.ended();
    }
}

// ---- The PC ----

/// Handles `pc.camera.stream.start`, `.stop` and `.keyframe` from a
/// phone. Start and stop are answered `ok` (or an error) when they carry
/// an id; keyframe never is. Handled in control-stream order, so a stop
/// sent after a start always lands after it.
pub(crate) async fn handle(shared: &Arc<Shared>, session: &Arc<Session>, env: &Envelope) -> Result<bool> {
    let peer = session.peer;
    match env.t.as_str() {
        types::PC_CAMERA_STREAM_START => {
            let reply = match env.body::<PcCameraStreamStart>() {
                Ok(options) => start_stream(shared, session, options).await,
                Err(_) => Envelope::error(ErrorCode::BadMessage, "invalid pc.camera.stream.start body"),
            };
            session.send(reply.reply_to(env.id)).await?;
        }
        types::PC_CAMERA_STREAM_STOP => {
            // Stopping is always allowed, stream or no stream, Deck
            // toggles or not: leaving the page must never fail to stop
            // a camera.
            let reply = if env.body::<PcCameraStreamStop>().is_err() {
                Envelope::error(ErrorCode::BadMessage, "invalid pc.camera.stream.stop body")
            } else {
                shared.pc_camera_live.stop_outgoing(&peer);
                Envelope::empty(types::OK)
            };
            if env.id.is_some() {
                session.send(reply.reply_to(env.id)).await?;
            }
        }
        types::PC_CAMERA_STREAM_KEYFRAME => {
            if env.body::<PcCameraStreamKeyframe>().is_ok()
                && State::lock(&shared.pc_camera_live.outgoing).contains_key(&peer)
                && let Some(source) = shared.pc_camera_live.source()
            {
                tokio::task::spawn_blocking(move || source.keyframe(peer));
            }
        }
        _ => return Ok(false),
    }
    Ok(true)
}

/// Answers a phone's `pc.camera.stream.start`: opens the data stream to
/// it and hands it to the registered source. The same permission as a
/// still — a phone the Deck goes to — and no source, no stream: a PC
/// with no camera configured never offered the capability, and one whose
/// camera was just removed answers unsupported, so the phone falls back
/// to stills instead of retrying a stream that can't come.
async fn start_stream(
    shared: &Arc<Shared>,
    session: &Arc<Session>,
    options: PcCameraStreamStart,
) -> Envelope {
    let peer = session.peer;
    if !options.is_valid() {
        return Envelope::error(ErrorCode::BadMessage, "invalid pc.camera.stream.start options");
    }
    let Some(source) = shared.pc_camera_live.source() else {
        return Envelope::error(ErrorCode::Unsupported, "no live camera here");
    };
    if !shared.deck_allowed(&peer) {
        return Envelope::error(ErrorCode::Denied, "the Deck is turned off for this device");
    }
    let (mut send, recv) = match session.open_bi().await {
        Ok(pair) => pair,
        // Bluetooth carries no streams: the stills are the way there.
        Err(Error::Unsupported) => {
            return Envelope::error(ErrorCode::Unsupported, "no live camera over Bluetooth");
        }
        Err(_) => return Envelope::error(ErrorCode::Internal, "can't open the camera stream"),
    };
    let header = StreamHeader {
        svc: pc_camera_live::SERVICE.into(),
        op: pc_camera_live::OP_VIDEO.into(),
        v: pc_camera_live::VERSION,
    };
    let written = match Envelope::new(types::STREAM, &header) {
        Ok(env) => write_frame(&mut send, &env.to_cbor()).await.is_ok(),
        Err(_) => false,
    };
    if !written {
        return Envelope::error(ErrorCode::Internal, "can't open the camera stream");
    }
    let stream = Arc::new(MirrorStream::spawn_stream(
        send,
        recv,
        false,
        false,
        None,
        Some(StreamLog { peer, kind: "pc_camera_live" }),
    ));
    // A restart replaces the phone's earlier stream: closed, and the
    // source told, before the new start reaches it.
    if let Some(old) = State::lock(&shared.pc_camera_live.outgoing).insert(peer, stream.clone()) {
        old.close();
        source.stop(peer);
    }
    let live = PcCameraLiveStream { inner: stream.clone() };
    let started = tokio::task::spawn_blocking(move || source.start(peer, options, live))
        .await
        .unwrap_or_else(|e| Err(e.to_string()));
    match started {
        Ok(()) => Envelope::empty(types::OK),
        Err(reason) => {
            tracing::warn!(reason, "the live camera didn't start");
            let mut outgoing = State::lock(&shared.pc_camera_live.outgoing);
            if outgoing.get(&peer).is_some_and(|cur| Arc::ptr_eq(cur, &stream)) {
                outgoing.remove(&peer);
            }
            drop(outgoing);
            stream.close();
            Envelope::error(ErrorCode::Internal, "the camera didn't answer")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[derive(Default)]
    struct FakeSink {
        configs: AtomicUsize,
        packets: AtomicUsize,
        ended: AtomicUsize,
    }

    impl PcCameraLiveSink for FakeSink {
        fn config(&self, _config: PcCameraLiveConfig) {
            self.configs.fetch_add(1, Ordering::Relaxed);
        }
        fn packet(&self, _keyframe: bool, _pts_us: u64, _data: Vec<u8>) {
            self.packets.fetch_add(1, Ordering::Relaxed);
        }
        fn ended(&self) {
            self.ended.fetch_add(1, Ordering::Relaxed);
        }
    }

    #[derive(Default)]
    struct FakeSource {
        starts: AtomicUsize,
        stops: AtomicUsize,
        keyframes: AtomicUsize,
    }

    impl PcCameraLiveSource for FakeSource {
        fn start(
            &self,
            _peer: DeviceId,
            _options: PcCameraStreamStart,
            _stream: PcCameraLiveStream,
        ) -> std::result::Result<(), String> {
            self.starts.fetch_add(1, Ordering::Relaxed);
            Ok(())
        }
        fn stop(&self, _peer: DeviceId) {
            self.stops.fetch_add(1, Ordering::Relaxed);
        }
        fn keyframe(&self, _peer: DeviceId) {
            self.keyframes.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn peer(byte: u8) -> DeviceId {
        DeviceId([byte; 32])
    }

    #[test]
    fn a_stream_is_only_accepted_for_a_subscription_that_asked() {
        let state = State::default();
        // Nobody asked: nothing to claim.
        assert!(state.claim(&peer(1)).is_none());
        let sink = Arc::new(FakeSink::default());
        let generation = state.subscribe(peer(1), sink.clone());
        assert!(state.subscribed(&peer(1)));
        // The stream that was asked for claims it, once.
        let (claimed, _, _) = state.claim(&peer(1)).unwrap();
        assert_eq!(claimed, generation);
        assert!(state.claim(&peer(1)).is_none(), "a second stream for one ask is refused");
        // It ends on its own: the sink hears it, and the subscription is gone.
        assert!(state.finish_incoming(&peer(1), generation));
        assert!(!state.subscribed(&peer(1)));
        assert!(!state.finish_incoming(&peer(1), generation), "ended is said once");
    }

    #[test]
    fn a_local_stop_and_a_replacement_stay_silent() {
        let state = State::default();
        let first = Arc::new(FakeSink::default());
        let generation = state.subscribe(peer(1), first.clone());
        let (_, _, stopped) = state.claim(&peer(1)).unwrap();
        // Leaving the page: unsubscribed, stream woken, no `ended`.
        state.unsubscribe(&peer(1), None);
        assert!(futures_poll(&stopped), "the arriving stream was woken to end");
        assert!(!state.finish_incoming(&peer(1), generation));
        assert_eq!(first.ended.load(Ordering::Relaxed), 0);

        // A new start replaces the old subscription the same way, and a
        // stale cleanup for the old generation can't take the new one.
        let old_generation = state.subscribe(peer(1), first.clone());
        let second = Arc::new(FakeSink::default());
        let new_generation = state.subscribe(peer(1), second.clone());
        assert_ne!(old_generation, new_generation);
        state.unsubscribe(&peer(1), Some(old_generation));
        assert!(state.subscribed(&peer(1)));
        assert!(state.finish_incoming(&peer(1), new_generation));
        assert_eq!(first.ended.load(Ordering::Relaxed), 0);
    }

    fn futures_poll(notify: &Notify) -> bool {
        // `notified()` with a stored permit completes on first poll.
        use std::future::Future as _;
        let mut fut = Box::pin(notify.notified());
        let waker = std::task::Waker::noop();
        let mut cx = std::task::Context::from_waker(waker);
        fut.as_mut().poll(&mut cx).is_ready()
    }

    #[test]
    fn the_peer_going_away_ends_the_subscription_and_says_so() {
        let state = State::default();
        let sink = Arc::new(FakeSink::default());
        state.subscribe(peer(1), sink.clone());
        state.peer_gone(&peer(1));
        assert!(!state.subscribed(&peer(1)));
        assert_eq!(sink.ended.load(Ordering::Relaxed), 1);
        // Again, with nothing there: no second `ended`.
        state.peer_gone(&peer(1));
        assert_eq!(sink.ended.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn the_capability_is_the_registration() {
        let state = State::default();
        assert!(!state.has_source(), "no camera configured, no pc.camera.live");
        let source = Arc::new(FakeSource::default());
        assert!(!state.set_source(source.clone()), "the first registration is the capability appearing");
        assert!(state.has_source());
        assert!(state.set_source(Arc::new(FakeSource::default())), "replacing is not");
        assert!(state.clear_source());
        assert!(!state.has_source(), "removing the camera withdraws it");
        assert!(!state.clear_source());
        assert_eq!(source.stops.load(Ordering::Relaxed), 0, "no streams were running to stop");
    }
}
