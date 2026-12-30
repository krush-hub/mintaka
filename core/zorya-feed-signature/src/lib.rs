// SPDX-License-Identifier: MPL-2.0
//! Signed update feeds.
//!
//! Each channel's feed (`desktop/app/src/feed.rs`) lists the files of the
//! newest build with their SHA-256, so whoever can change the feed decides
//! what the apps install. The release workflows therefore also publish the
//! feed signed, as `<channel>.sig.json` beside it:
//!
//! ```json
//! { "v": 1, "key": "2026-12", "feed": "<the feed's exact text>",
//!   "ed25519": "<base64>", "ml_dsa_65": "<base64>" }
//! ```
//!
//! Both signatures cover the same message (see [`message`]) and both must
//! hold against a key built into the app ([`PINNED`]): Ed25519 is the
//! long-proven one, ML-DSA-65 (FIPS 204) the one a quantum computer can't
//! forge. Feed and signatures travel in one file, so a cache can never pair
//! a new feed with an old signature.
//!
//! The private key never touches the apps or the repository: it's a GitHub
//! secret the workflows read (see the `zorya-feed-signature` tool).
//!
//! The feed itself says when it was signed (see [`Stamp`]), so whoever
//! serves it can't hand out an older one than an install already took, and
//! one that has sat too long reads as "no update known" ([`freshness`]).

use std::fmt;

use aws_lc_rs::{
    rand::{SecureRandom, SystemRandom},
    signature::{self, Ed25519KeyPair, KeyPair, ML_DSA_65_SIGNING, PqdsaKeyPair, UnparsedPublicKey},
};
use data_encoding::BASE64;
use serde::{Deserialize, Serialize};

/// The envelope format this version writes and reads.
pub const FORMAT: u32 = 1;
/// A signed feed is a few KB; anything near this is not one.
pub const MAX_ENVELOPE: usize = 64 * 1024;
/// Keeps these signatures from meaning anything anywhere else.
const CONTEXT: &[u8] = b"zorya-update-feed-v1";
/// Bridge: pre-rename clients verify against this context and the stored
/// signing secret carries the old prefix. Signing stays on the legacy
/// context until no pre-rename install remains; opening accepts both.
const LEGACY_CONTEXT: &[u8] = b"nectarlink-update-feed-v1";
const SECRET_PREFIX: &str = "zorya-feed-key-v1";
const LEGACY_SECRET_PREFIX: &str = "nectarlink-feed-key-v1";
const SEED: usize = 32;

/// A signing key's public halves, base64.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PublicKeys<'a> {
    /// Names the key in an envelope, so a new key can join before the old
    /// one is retired.
    pub id: &'a str,
    pub ed25519: &'a str,
    pub ml_dsa_65: &'a str,
}

/// The keys feeds may be signed with. The release workflows sign with the
/// first; the backup's secret is only kept offline, so if the first is lost,
/// feeds move to the backup without waiting for an app update. A key that
/// leaks stays trusted by every install until a release that drops it
/// reaches it, so then that release comes first, signed with the backup.
pub const PINNED: &[PublicKeys<'static>] = &[
    PublicKeys {
        id: "2026-12-zorya",
        ed25519: "RP3mG8sxYwaHEswQuemLSTFJ1qqcGyc9xdvjPLLT0ro=",
        ml_dsa_65: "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",
    },
    PublicKeys {
        id: "2026-12-zorya-backup",
        ed25519: "+qqmSI25uuC5jNAOSCwaowYzR4KcNb5rR9GIc+HwqAk=",
        ml_dsa_65: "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",
    },
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Not a signed feed this version reads.
    Malformed(&'static str),
    /// Signed with a key this app doesn't know.
    UnknownKey(String),
    /// A signature doesn't hold: the feed was changed or forged.
    BadSignature,
    /// A key (pinned or secret) isn't one.
    Key(&'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed(what) => write!(f, "not a signed feed: {what}"),
            Self::UnknownKey(id) => write!(f, "signed with an unknown key ({id})"),
            Self::BadSignature => f.write_str("the feed's signature doesn't match"),
            Self::Key(what) => write!(f, "bad key: {what}"),
        }
    }
}

impl std::error::Error for Error {}

/// Format 1. Anything else in it is refused: a change bumps `v`.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    v: u32,
    key: String,
    feed: String,
    ed25519: String,
    ml_dsa_65: String,
}

/// What both signatures cover: the context, the key's name and the feed.
fn message(key: &str, feed: &str) -> Vec<u8> {
    message_with(LEGACY_CONTEXT, key, feed)
}

fn message_with(context: &[u8], key: &str, feed: &str) -> Vec<u8> {
    let mut message = Vec::with_capacity(context.len() + key.len() + feed.len() + 2);
    message.extend_from_slice(context);
    message.push(0);
    message.extend_from_slice(key.as_bytes());
    message.push(0);
    message.extend_from_slice(feed.as_bytes());
    message
}

/// Bridge: the stored signing secret still names the key
/// `2026-12-mintaka` (backup `2026-12-mintaka-backup`), while PINNED uses
/// the Zorya names. Either name opens against the same pinned key; the
/// signed message keeps the envelope's own name, so old clients verify too.
pub fn canonical_key_id(id: &str) -> &str {
    match id {
        "2026-12-mintaka" => "2026-12-zorya",
        "2026-12-mintaka-backup" => "2026-12-zorya-backup",
        other => other,
    }
}

fn is_key_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 32 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// The feed inside a signed envelope, once both signatures hold against a
/// [`PINNED`] key.
pub fn open(envelope: &[u8]) -> Result<String, Error> {
    open_with(envelope, PINNED)
}

/// [`open`], against `keys`.
pub fn open_with(envelope: &[u8], keys: &[PublicKeys<'_>]) -> Result<String, Error> {
    if envelope.len() > MAX_ENVELOPE {
        return Err(Error::Malformed("too large"));
    }
    let envelope: Envelope = serde_json::from_slice(envelope).map_err(|_| Error::Malformed("not JSON"))?;
    if envelope.v != FORMAT {
        return Err(Error::Malformed("an unknown format"));
    }
    let key =
        keys.iter().find(|k| canonical_key_id(k.id) == canonical_key_id(&envelope.key)).ok_or_else(|| {
            Error::UnknownKey(envelope.key.chars().filter(|c| !c.is_control()).take(32).collect())
        })?;
    let ed25519 =
        BASE64.decode(envelope.ed25519.as_bytes()).map_err(|_| Error::Malformed("Ed25519 signature"))?;
    let ml_dsa_65 =
        BASE64.decode(envelope.ml_dsa_65.as_bytes()).map_err(|_| Error::Malformed("ML-DSA-65 signature"))?;
    let ed25519_key = BASE64.decode(key.ed25519.as_bytes()).map_err(|_| Error::Key("Ed25519 public key"))?;
    let ml_dsa_65_key =
        BASE64.decode(key.ml_dsa_65.as_bytes()).map_err(|_| Error::Key("ML-DSA-65 public key"))?;
    let verified = [LEGACY_CONTEXT, CONTEXT].iter().any(|context| {
        let message = message_with(context, &envelope.key, &envelope.feed);
        UnparsedPublicKey::new(&signature::ED25519, &ed25519_key).verify(&message, &ed25519).is_ok()
            && UnparsedPublicKey::new(&signature::ML_DSA_65, &ml_dsa_65_key)
                .verify(&message, &ml_dsa_65)
                .is_ok()
    });
    if !verified {
        return Err(Error::BadSignature);
    }
    Ok(envelope.feed)
}

/// How long a stable feed stays news: releases can legitimately be months
/// apart.
pub const STABLE_MAX_AGE: u64 = 180 * 24 * 3600;
/// How long a nightly (or any other) feed stays news: nightlies come every
/// few days.
pub const NIGHTLY_MAX_AGE: u64 = 60 * 24 * 3600;

/// When a feed was signed, from the feed's own JSON (`"seq"` and
/// `"signed_at"`, Unix seconds), so both signatures cover it. Feeds signed
/// before these existed have neither, and are read as before.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stamp {
    /// Only grows from one feed of a channel to the next: the publish time,
    /// so a workflow needs no state to make one.
    pub seq: Option<u64>,
    /// When it was signed.
    pub signed_at: Option<u64>,
}

impl Stamp {
    /// The stamp in an opened feed's text. Anything that isn't a whole
    /// number of seconds counts as missing.
    pub fn of(feed: &str) -> Self {
        let Ok(serde_json::Value::Object(json)) = serde_json::from_str(feed) else {
            return Self::default();
        };
        Self {
            seq: json.get("seq").and_then(serde_json::Value::as_u64),
            signed_at: json.get("signed_at").and_then(serde_json::Value::as_u64),
        }
    }
}

/// What a feed's stamp says about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Freshness {
    /// News: read it, and remember its `seq` (if it has one) as the
    /// channel's highest.
    Fresh,
    /// Older than a feed this install already took for the channel: someone
    /// is serving an old one again. Refused.
    Replayed { seq: u64, highest: u64 },
    /// Signed longer ago than the channel's limit: read as "no update
    /// known", never as an error. Its `seq` still counts as seen.
    Stale { days: u64 },
}

/// The limit for `channel` (`"stable"`, `"nightly"`).
pub fn max_age(channel: &str) -> u64 {
    if channel == "stable" { STABLE_MAX_AGE } else { NIGHTLY_MAX_AGE }
}

/// Judges a feed's stamp against the highest `seq` this install took for
/// the channel before, at `now` (Unix seconds). A feed without a `seq` or a
/// `signed_at` passes that check, as feeds did before them; a clock behind
/// the signer's makes nothing stale.
pub fn freshness(stamp: Stamp, highest: Option<u64>, now: u64, max_age: u64) -> Freshness {
    if let (Some(seq), Some(highest)) = (stamp.seq, highest)
        && seq < highest
    {
        return Freshness::Replayed { seq, highest };
    }
    match stamp.signed_at {
        Some(signed_at) if now.saturating_sub(signed_at) > max_age => {
            Freshness::Stale { days: (now - signed_at) / (24 * 3600) }
        }
        _ => Freshness::Fresh,
    }
}

/// What the channel's highest `seq` becomes after a feed that wasn't
/// [`Freshness::Replayed`].
pub fn highest_after(stamp: Stamp, highest: Option<u64>) -> Option<u64> {
    match (stamp.seq, highest) {
        (Some(seq), Some(highest)) => Some(seq.max(highest)),
        (seq, highest) => seq.or(highest),
    }
}

/// A signing key: two 32-byte seeds, one per algorithm, kept as a single
/// line of text (`zorya-feed-key-v1:<id>:<base64>`).
pub struct SigningKey {
    id: String,
    ed25519: Ed25519KeyPair,
    ml_dsa_65: PqdsaKeyPair,
}

impl fmt::Debug for SigningKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SigningKey").field("id", &self.id).finish_non_exhaustive()
    }
}

impl SigningKey {
    /// A new key named `id`, and its secret line. The line is the only copy.
    pub fn generate(id: &str) -> Result<(Self, String), Error> {
        if !is_key_id(id) {
            return Err(Error::Key("the name takes letters, digits and dashes, up to 32"));
        }
        let mut seeds = [0u8; 2 * SEED];
        SystemRandom::new().fill(&mut seeds).map_err(|_| Error::Key("no randomness"))?;
        let line = format!("{SECRET_PREFIX}:{id}:{}", BASE64.encode(&seeds));
        let key = Self::from_seeds(id, &seeds);
        seeds.fill(0);
        Ok((key?, line))
    }

    /// The key in a secret line.
    pub fn parse(line: &str) -> Result<Self, Error> {
        let mut parts = line.trim().splitn(3, ':');
        let (Some(prefix), Some(id), Some(seeds)) = (parts.next(), parts.next(), parts.next()) else {
            return Err(Error::Key("not a Zorya feed key"));
        };
        if prefix != SECRET_PREFIX && prefix != LEGACY_SECRET_PREFIX {
            return Err(Error::Key("not a Zorya feed key"));
        };
        if !is_key_id(id) {
            return Err(Error::Key("a key name"));
        }
        let mut seeds = BASE64.decode(seeds.as_bytes()).map_err(|_| Error::Key("the seeds' encoding"))?;
        let key = if seeds.len() == 2 * SEED {
            Self::from_seeds(id, &seeds)
        } else {
            Err(Error::Key("the seeds' length"))
        };
        seeds.fill(0);
        key
    }

    fn from_seeds(id: &str, seeds: &[u8]) -> Result<Self, Error> {
        let (ed25519, ml_dsa_65) = seeds.split_at(SEED);
        Ok(Self {
            id: id.to_owned(),
            ed25519: Ed25519KeyPair::from_seed_unchecked(ed25519).map_err(|_| Error::Key("Ed25519 seed"))?,
            ml_dsa_65: PqdsaKeyPair::from_seed(&ML_DSA_65_SIGNING, ml_dsa_65)
                .map_err(|_| Error::Key("ML-DSA-65 seed"))?,
        })
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    /// The public halves, base64, for [`PINNED`].
    pub fn public_keys(&self) -> (String, String) {
        (
            BASE64.encode(self.ed25519.public_key().as_ref()),
            BASE64.encode(self.ml_dsa_65.public_key().as_ref()),
        )
    }

    /// `feed`, signed: the envelope to publish as `<channel>.sig.json`.
    pub fn seal(&self, feed: &str) -> Result<String, Error> {
        let message = message(&self.id, feed);
        let ed25519 = self.ed25519.sign(&message);
        let mut ml_dsa_65 = vec![0u8; ML_DSA_65_SIGNING.signature_len()];
        let len = self
            .ml_dsa_65
            .sign(&message, &mut ml_dsa_65)
            .map_err(|_| Error::Key("ML-DSA-65 signing failed"))?;
        ml_dsa_65.truncate(len);
        let envelope = Envelope {
            v: FORMAT,
            key: self.id.clone(),
            feed: feed.to_owned(),
            ed25519: BASE64.encode(ed25519.as_ref()),
            ml_dsa_65: BASE64.encode(&ml_dsa_65),
        };
        let mut text =
            serde_json::to_string_pretty(&envelope).map_err(|_| Error::Malformed("unserializable"))?;
        text.push('\n');
        if text.len() > MAX_ENVELOPE {
            return Err(Error::Malformed("too large"));
        }
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FEED: &str = "{\"schema\":1,\"channel\":\"nightly\",\"version\":\"0.1.7-nightly.1\"}\n";

    fn key(id: &str) -> (SigningKey, String, String) {
        let (key, _) = SigningKey::generate(id).unwrap();
        let (ed, ml) = key.public_keys();
        (key, ed, ml)
    }

    fn rewrite(envelope: &str, field: &str, value: serde_json::Value) -> Vec<u8> {
        let mut json: serde_json::Value = serde_json::from_str(envelope).unwrap();
        json[field] = value;
        serde_json::to_vec(&json).unwrap()
    }

    #[test]
    fn a_sealed_feed_opens_to_its_exact_text() {
        let (key, ed, ml) = key("2026-12");
        let keys = [PublicKeys { id: "2026-12", ed25519: &ed, ml_dsa_65: &ml }];
        let envelope = key.seal(FEED).unwrap();
        assert_eq!(open_with(envelope.as_bytes(), &keys).unwrap(), FEED);
        assert!(envelope.len() < 16 * 1024, "{} bytes", envelope.len());
    }

    #[test]
    fn an_envelope_with_more_in_it_is_refused() {
        let (key, ed, ml) = key("k1");
        let keys = [PublicKeys { id: "k1", ed25519: &ed, ml_dsa_65: &ml }];
        let envelope = key.seal(FEED).unwrap();
        let more = rewrite(&envelope, "expires", "2027-01-01".into());
        assert_eq!(open_with(&more, &keys), Err(Error::Malformed("not JSON")));
    }

    #[test]
    fn a_changed_feed_or_signature_is_refused() {
        let (key, ed, ml) = key("k1");
        let keys = [PublicKeys { id: "k1", ed25519: &ed, ml_dsa_65: &ml }];
        let envelope = key.seal(FEED).unwrap();
        let changed = rewrite(&envelope, "feed", FEED.replace("nightly.1", "nightly.9").into());
        assert_eq!(open_with(&changed, &keys), Err(Error::BadSignature));

        // Each signature counts on its own: the other one holding isn't enough.
        let (other, _, _) = self::key("k1");
        let forged = other.seal(FEED).unwrap();
        let forged: serde_json::Value = serde_json::from_str(&forged).unwrap();
        for field in ["ed25519", "ml_dsa_65"] {
            let swapped = rewrite(&envelope, field, forged[field].clone());
            assert_eq!(open_with(&swapped, &keys), Err(Error::BadSignature), "{field}");
        }
    }

    #[test]
    fn only_a_pinned_key_opens_it() {
        let (key, ed, ml) = key("old");
        let (_, other_ed, other_ml) = self::key("new");
        let envelope = key.seal(FEED).unwrap();
        assert_eq!(
            open_with(
                envelope.as_bytes(),
                &[PublicKeys { id: "new", ed25519: &other_ed, ml_dsa_65: &other_ml }]
            ),
            Err(Error::UnknownKey("old".into()))
        );
        // The right name with another key's halves.
        assert_eq!(
            open_with(
                envelope.as_bytes(),
                &[PublicKeys { id: "old", ed25519: &other_ed, ml_dsa_65: &other_ml }]
            ),
            Err(Error::BadSignature)
        );
        // While a key is replaced, both are pinned.
        let both = [
            PublicKeys { id: "new", ed25519: &other_ed, ml_dsa_65: &other_ml },
            PublicKeys { id: "old", ed25519: &ed, ml_dsa_65: &ml },
        ];
        assert_eq!(open_with(envelope.as_bytes(), &both).unwrap(), FEED);
        // The name is signed too: relabelling the envelope breaks it.
        let relabelled = rewrite(&envelope, "key", "new".into());
        assert_eq!(open_with(&relabelled, &both), Err(Error::BadSignature));
    }

    #[test]
    fn bridge_key_names_open_against_the_same_pinned_key() {
        // Secret still named mintaka, PINNED named zorya (and the reverse).
        let (signing, ed, ml) = key("2026-12-mintaka");
        let envelope = signing.seal(FEED).unwrap();
        let pinned = [PublicKeys { id: "2026-12-zorya", ed25519: &ed, ml_dsa_65: &ml }];
        assert_eq!(open_with(envelope.as_bytes(), &pinned).unwrap(), FEED);
        let (backup, ed, ml) = key("2026-12-zorya-backup");
        let envelope = backup.seal(FEED).unwrap();
        let pinned = [PublicKeys { id: "2026-12-mintaka-backup", ed25519: &ed, ml_dsa_65: &ml }];
        assert_eq!(open_with(envelope.as_bytes(), &pinned).unwrap(), FEED);
    }

    #[test]
    fn what_isnt_a_signed_feed_is_refused() {
        let (key, ed, ml) = key("k");
        let keys = [PublicKeys { id: "k", ed25519: &ed, ml_dsa_65: &ml }];
        assert!(matches!(open_with(FEED.as_bytes(), &keys), Err(Error::Malformed(_))));
        assert!(matches!(open_with(b"", &keys), Err(Error::Malformed(_))));
        assert!(matches!(open_with(&vec![b' '; MAX_ENVELOPE + 1], &keys), Err(Error::Malformed(_))));
        let envelope = key.seal(FEED).unwrap();
        assert!(matches!(open_with(&rewrite(&envelope, "v", 2.into()), &keys), Err(Error::Malformed(_))));
        assert!(matches!(
            open_with(&rewrite(&envelope, "ml_dsa_65", "%%".into()), &keys),
            Err(Error::Malformed(_))
        ));
        // No pinned keys: nothing opens.
        assert!(matches!(open_with(envelope.as_bytes(), &[]), Err(Error::UnknownKey(_))));
    }

    #[test]
    fn a_secret_line_round_trips_and_never_shows() {
        let (key, line) = SigningKey::generate("2026-12").unwrap();
        assert!(line.starts_with("zorya-feed-key-v1:2026-12:"));
        let again = SigningKey::parse(&format!("  {line}\n")).unwrap();
        assert_eq!(again.id(), "2026-12");
        assert_eq!(again.public_keys(), key.public_keys());
        let seeds = line.rsplit(':').next().unwrap();
        assert!(!format!("{again:?}").contains(seeds));

        for bad in [
            "",
            "zorya-feed-key-v1:2026-12",
            "zorya-feed-key-v2:2026-12:AAAA",
            "zorya-feed-key-v1:bad id:AAAA",
            "zorya-feed-key-v1:k:AAAA",
            "zorya-feed-key-v1:k:%%%%",
        ] {
            let error = SigningKey::parse(bad).unwrap_err();
            assert!(matches!(error, Error::Key(_)), "{bad}: {error}");
        }
        assert!(SigningKey::generate("has space").is_err());
        assert!(SigningKey::generate("").is_err());
    }

    const DAY: u64 = 24 * 3600;
    const NOW: u64 = 1_800_000_000;

    #[test]
    fn a_stamp_is_read_from_the_feed_and_old_feeds_have_none() {
        let stamped = r#"{"schema":1,"seq":1799999000,"signed_at":1799999001,"later":"ignored"}"#;
        assert_eq!(Stamp::of(stamped), Stamp { seq: Some(1_799_999_000), signed_at: Some(1_799_999_001) });
        assert_eq!(Stamp::of(FEED), Stamp::default());
        // Not whole seconds, or not a feed: as if missing.
        assert_eq!(Stamp::of(r#"{"seq":"12","signed_at":-1}"#), Stamp::default());
        assert_eq!(Stamp::of(r#"{"seq":1.5}"#), Stamp::default());
        assert_eq!(Stamp::of("[1,2]"), Stamp::default());
        assert_eq!(Stamp::of(""), Stamp::default());
    }

    #[test]
    fn the_stamp_is_signed_with_the_feed() {
        let (key, ed, ml) = key("k1");
        let keys = [PublicKeys { id: "k1", ed25519: &ed, ml_dsa_65: &ml }];
        let feed = format!("{{\"schema\":1,\"seq\":{NOW},\"signed_at\":{NOW}}}\n");
        let envelope = key.seal(&feed).unwrap();
        let opened = open_with(envelope.as_bytes(), &keys).unwrap();
        assert_eq!(Stamp::of(&opened).seq, Some(NOW));
        // Moving the stamp forward breaks the signatures.
        let moved = rewrite(&envelope, "feed", feed.replace(&NOW.to_string(), &(NOW + 1).to_string()).into());
        assert_eq!(open_with(&moved, &keys), Err(Error::BadSignature));
    }

    #[test]
    fn a_feed_older_than_one_already_taken_is_a_replay() {
        let stamp = |seq| Stamp { seq: Some(seq), signed_at: Some(seq) };
        assert_eq!(
            freshness(stamp(NOW - 10), Some(NOW), NOW, NIGHTLY_MAX_AGE),
            Freshness::Replayed { seq: NOW - 10, highest: NOW }
        );
        // The same feed again (an unchanged feed, checked again) and newer ones are news.
        assert_eq!(freshness(stamp(NOW), Some(NOW), NOW, NIGHTLY_MAX_AGE), Freshness::Fresh);
        assert_eq!(freshness(stamp(NOW + 5), Some(NOW), NOW, NIGHTLY_MAX_AGE), Freshness::Fresh);
        // Nothing taken before: anything goes.
        assert_eq!(freshness(stamp(1), None, NOW, u64::MAX), Freshness::Fresh);
    }

    #[test]
    fn a_feed_signed_too_long_ago_is_stale_not_an_error() {
        let signed = |at| Stamp { seq: Some(at), signed_at: Some(at) };
        assert_eq!(max_age("stable"), STABLE_MAX_AGE);
        assert_eq!(max_age("nightly"), NIGHTLY_MAX_AGE);
        // A stable feed sits for months.
        assert_eq!(freshness(signed(NOW - 179 * DAY), None, NOW, max_age("stable")), Freshness::Fresh);
        assert_eq!(
            freshness(signed(NOW - 181 * DAY), None, NOW, max_age("stable")),
            Freshness::Stale { days: 181 }
        );
        assert_eq!(freshness(signed(NOW - 59 * DAY), None, NOW, max_age("nightly")), Freshness::Fresh);
        assert_eq!(
            freshness(signed(NOW - 61 * DAY), None, NOW, max_age("nightly")),
            Freshness::Stale { days: 61 }
        );
        // A clock behind the signer's: signed "in the future" is fresh.
        assert_eq!(freshness(signed(NOW + DAY), None, NOW, max_age("nightly")), Freshness::Fresh);
        // A replay is said before staleness.
        assert_eq!(
            freshness(signed(NOW - 200 * DAY), Some(NOW), NOW, max_age("stable")),
            Freshness::Replayed { seq: NOW - 200 * DAY, highest: NOW }
        );
    }

    #[test]
    fn an_unstamped_feed_is_read_as_before() {
        assert_eq!(freshness(Stamp::default(), Some(NOW), NOW, NIGHTLY_MAX_AGE), Freshness::Fresh);
        assert_eq!(freshness(Stamp::default(), None, NOW, NIGHTLY_MAX_AGE), Freshness::Fresh);
        // And it doesn't forget the highest seen.
        assert_eq!(highest_after(Stamp::default(), Some(NOW)), Some(NOW));
        assert_eq!(highest_after(Stamp::default(), None), None);
    }

    #[test]
    fn the_highest_seq_only_grows() {
        let seq = |seq| Stamp { seq: Some(seq), signed_at: None };
        assert_eq!(highest_after(seq(NOW), None), Some(NOW));
        assert_eq!(highest_after(seq(NOW + 1), Some(NOW)), Some(NOW + 1));
        assert_eq!(highest_after(seq(NOW - 1), Some(NOW)), Some(NOW));
    }

    #[test]
    fn the_public_keys_have_the_algorithms_sizes() {
        let (_, ed, ml) = key("k");
        assert_eq!(BASE64.decode(ed.as_bytes()).unwrap().len(), 32);
        assert_eq!(BASE64.decode(ml.as_bytes()).unwrap().len(), 1952);
    }

    // Without a pinned key the apps refuse every feed, so no build could ever
    // update itself again.
    #[test]
    fn a_key_is_pinned() {
        assert!(!PINNED.is_empty(), "pin the release key: zorya-feed-signature new-key");
    }

    #[test]
    fn pinned_keys_are_well_formed() {
        for key in PINNED {
            assert!(is_key_id(key.id), "{}", key.id);
            assert_eq!(BASE64.decode(key.ed25519.as_bytes()).unwrap().len(), 32, "{}", key.id);
            assert_eq!(BASE64.decode(key.ml_dsa_65.as_bytes()).unwrap().len(), 1952, "{}", key.id);
        }
        let mut ids: Vec<_> = PINNED.iter().map(|k| k.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), PINNED.len(), "key names are unique");
    }
}
