// SPDX-License-Identifier: MPL-2.0
//! The Zorya wire protocol (version 0).
//!
//! This crate is pure protocol logic with no networking: device IDs, message
//! types, the CBOR envelope, length-prefixed framing and the pairing
//! primitives. It is specified in `docs/protocol/v0.md`.

mod envelope;
mod error;
mod frame;
mod id;
pub mod messages;
pub mod pairing;
pub mod pen;
mod video;
#[cfg(test)]
mod wire_compat;

pub use envelope::Envelope;
pub use error::{ErrorCode, ProtocolError};
pub use frame::{
    MAX_FRAME_LEN, MAX_FRAME_PREFIX_LEN, decode_frame, encode_frame, encode_frame_prefix, read_frame,
    read_frame_buf, write_frame,
};
pub use id::{DeviceId, ParseDeviceIdError};
pub use messages::LinuxUnlockChallenge;
pub use video::{MAX_VIDEO_PACKET, PacketKind, VideoPacket, read_video_packet, video_packet_header};

/// ALPN for normal sessions between paired devices.
pub const ALPN_SESSION: &[u8] = b"zorya/0";
/// ALPN for the pairing ceremony.
pub const ALPN_PAIR: &[u8] = b"zorya-pair/0";

// Transition (0.1.12, the bridge release): devices still on the old name
// dial and answer with these ALPNs. They are accepted, and dialed as a
// fallback when the new ALPN is refused, so a pair where only one side has
// updated keeps talking. Remove them once no supported release speaks
// them; nothing else may use the old strings.
pub const ALPN_SESSION_LEGACY: &[u8] = b"nectarlink/0";
pub const ALPN_PAIR_LEGACY: &[u8] = b"nectarlink-pair/0";

/// Every session ALPN this build accepts, newest first.
pub const ALPN_SESSIONS: [&[u8]; 2] = [ALPN_SESSION, ALPN_SESSION_LEGACY];
/// Every pairing ALPN this build accepts, newest first.
pub const ALPN_PAIRS: [&[u8]; 2] = [ALPN_PAIR, ALPN_PAIR_LEGACY];

/// Protocol version spoken by this implementation.
pub const PROTOCOL_VERSION: u32 = 0;
/// Oldest protocol version this implementation still accepts.
pub const MIN_PROTOCOL_VERSION: u32 = 0;

/// Negotiates the protocol version for a session.
///
/// Returns the version both sides will speak, or `None` if either side's
/// minimum is above what the other speaks.
pub fn negotiate_version(local: (u32, u32), remote: (u32, u32)) -> Option<u32> {
    let (local_proto, local_min) = local;
    let (remote_proto, remote_min) = remote;
    let version = local_proto.min(remote_proto);
    (version >= local_min && version >= remote_min).then_some(version)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn negotiates_lowest_common_version() {
        assert_eq!(negotiate_version((3, 1), (2, 0)), Some(2));
        assert_eq!(negotiate_version((0, 0), (0, 0)), Some(0));
    }

    #[test]
    fn the_new_alpns_come_first_and_the_old_ones_are_still_accepted() {
        // Transition (0.1.12): dialing tries the new name first; accepting
        // takes both, so a not-yet-updated device still gets in.
        assert_eq!(ALPN_SESSION, b"zorya/0");
        assert_eq!(ALPN_PAIR, b"zorya-pair/0");
        assert_eq!(ALPN_SESSIONS, [b"zorya/0".as_slice(), b"nectarlink/0".as_slice()]);
        assert_eq!(ALPN_PAIRS, [b"zorya-pair/0".as_slice(), b"nectarlink-pair/0".as_slice()]);
    }

    #[test]
    fn rejects_versions_below_minimum() {
        // Local speaks 5 but needs at least 4; remote only speaks 3.
        assert_eq!(negotiate_version((5, 4), (3, 0)), None);
        // Remote requires at least 2; local only speaks 1.
        assert_eq!(negotiate_version((1, 0), (4, 2)), None);
    }
}
