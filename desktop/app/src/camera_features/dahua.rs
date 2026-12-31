// SPDX-License-Identifier: GPL-3.0-or-later
//! The Dahua/Mibo wire shapes `crate::camera_features` reads: event
//! attach parts, `configManager.cgi` table text, and the chunked
//! framing some firmwares wrap the event stream in. Pure parsing, kept
//! apart from the engine so it can be tested without a camera.

/// What the camera just said happened, in the words the rest of Zorya
/// uses. `person` is the camera's smart-motion human detection,
/// `zone` its IVS region/line rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EventKind {
    Motion,
    Person,
    Zone,
}

impl EventKind {
    /// The name events, history and the alert callback carry.
    pub fn as_str(self) -> &'static str {
        match self {
            EventKind::Motion => "motion",
            EventKind::Person => "person",
            EventKind::Zone => "zone",
        }
    }

    /// The Dahua event code behind this kind, when it has exactly one.
    fn from_code(code: &str) -> Option<EventKind> {
        match code {
            "VideoMotion" => Some(EventKind::Motion),
            "SmartMotionHuman" => Some(EventKind::Person),
            "CrossRegionDetection" | "CrossLineDetection" => Some(EventKind::Zone),
            _ => None,
        }
    }
}

/// One parsed event-attach part: what happened, and whether it started
/// or stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CameraEvent {
    pub kind: EventKind,
    pub started: bool,
}

/// Parses one line (or part body) of the event attach stream:
/// `Code=VideoMotion;action=Start;index=0;data={...}`. Heartbeats,
/// boundary lines and codes we didn't ask for are `None`. The `data`
/// tail is never looked inside — it can hold anything, including text
/// that looks like another event.
pub fn parse_event(text: &str) -> Option<CameraEvent> {
    let code_at = text.find("Code=")? + "Code=".len();
    let rest = &text[code_at..];
    let code_end = rest.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(rest.len());
    let kind = EventKind::from_code(&rest[..code_end])?;
    // The action rides in the same `;`-separated run, before any data.
    let head = rest.split("data=").next().unwrap_or(rest);
    let started = if head.contains("action=Start") {
        true
    } else if head.contains("action=Stop") {
        false
    } else {
        return None;
    };
    Some(CameraEvent { kind, started })
}

/// The value of `key` in `configManager.cgi?action=getConfig` text:
/// lines of `table.MotionDetect[0].Enable=true`. The key is given
/// without the `table.` prefix.
pub fn config_value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines().find_map(|line| {
        let line = line.trim();
        let (name, value) = line.split_once('=')?;
        let name = name.trim().strip_prefix("table.").unwrap_or(name.trim());
        (name == key).then(|| value.trim())
    })
}

/// Whether a `getConfig` answer holds a table at all (some firmwares
/// answer an unknown name with an error page and HTTP 200).
pub fn config_has_table(text: &str, name: &str) -> bool {
    text.lines().any(|line| line.trim().strip_prefix("table.").is_some_and(|rest| rest.starts_with(name)))
}

/// One IVS rule found in a `VideoAnalyseRule` table: where it lives
/// (`[channel][rule]`), so its region can be set in place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZoneRule {
    pub channel: usize,
    pub rule: usize,
    /// `CrossRegionDetection` or `CrossLineDetection`.
    pub rule_type: String,
}

/// The first region/line rule in a `VideoAnalyseRule` getConfig answer,
/// if the camera has one configured. These cameras do not grow a rule
/// from a bare `setConfig` — the rule has to exist (created in the
/// Mibo app or the camera's web page) before its region can be moved,
/// and the engine says so instead of pretending.
pub fn find_zone_rule(text: &str) -> Option<ZoneRule> {
    for line in text.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("table.VideoAnalyseRule[") else { continue };
        let Some((channel, rest)) = rest.split_once(']') else { continue };
        let Some(rest) = rest.strip_prefix('[') else { continue };
        let Some((rule, rest)) = rest.split_once(']') else { continue };
        let Some(value) = rest.strip_prefix(".Type=") else { continue };
        let rule_type = value.trim();
        if matches!(rule_type, "CrossRegionDetection" | "CrossLineDetection") {
            return Some(ZoneRule {
                channel: channel.parse().ok()?,
                rule: rule.parse().ok()?,
                rule_type: rule_type.to_owned(),
            });
        }
    }
    None
}

/// A zone rectangle in permille (0..=1000 across the picture, the shape
/// the settings keep) as Dahua IVS points (0..=8192), four corners in
/// order. Only meaningful for a region rule; a line rule's two points
/// are the rectangle's diagonal ends, which is the best a rectangle
/// setting can say to it.
pub fn zone_points(x: u16, y: u16, w: u16, h: u16) -> [(u32, u32); 4] {
    let scale = |permille: u16| u32::from(permille.min(1000)) * 8192 / 1000;
    let (x0, y0) = (scale(x), scale(y));
    let (x1, y1) = (scale(x.saturating_add(w)), scale(y.saturating_add(h)));
    [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
}

/// Incremental `Transfer-Encoding: chunked` undoing for the event
/// stream: feed socket bytes, get body bytes. `None` from `feed` means
/// the framing broke and the stream should be reopened.
#[derive(Debug, Default)]
pub struct ChunkedDecoder {
    /// Bytes not yet consumed (a partial size line or chunk).
    pending: Vec<u8>,
    /// The current chunk's remaining body, once its size was read.
    remaining: Option<usize>,
    /// The closing chunk arrived; anything after it is not body.
    done: bool,
}

impl ChunkedDecoder {
    pub fn new() -> ChunkedDecoder {
        ChunkedDecoder::default()
    }

    /// Whether the closing chunk has arrived.
    pub fn is_done(&self) -> bool {
        self.done
    }

    /// Body bytes out of `bytes`; `None` on broken framing.
    pub fn feed(&mut self, bytes: &[u8]) -> Option<Vec<u8>> {
        if self.done {
            return Some(Vec::new());
        }
        self.pending.extend_from_slice(bytes);
        let mut body = Vec::new();
        loop {
            match self.remaining {
                None => {
                    // A size line, possibly with extensions. Not
                    // having it whole yet is patience, not breakage.
                    let Some(line_end) = self.pending.windows(2).position(|w| w == b"\r\n") else {
                        return if self.pending.len() > 64 { None } else { Some(body) };
                    };
                    let line = std::str::from_utf8(&self.pending[..line_end]).ok()?;
                    let size = usize::from_str_radix(line.split(';').next()?.trim(), 16).ok()?;
                    self.pending.drain(..line_end + 2);
                    if size == 0 {
                        self.done = true;
                        self.pending.clear();
                        return Some(body);
                    }
                    self.remaining = Some(size);
                }
                Some(remaining) => {
                    let take = remaining.min(self.pending.len());
                    body.extend_from_slice(&self.pending[..take]);
                    self.pending.drain(..take);
                    let left = remaining - take;
                    if left > 0 {
                        self.remaining = Some(left);
                        return Some(body);
                    }
                    // The chunk's trailing CRLF, which may itself be split.
                    if self.pending.len() < 2 {
                        self.remaining = Some(0);
                        return Some(body);
                    }
                    if &self.pending[..2] != b"\r\n" {
                        return None;
                    }
                    self.pending.drain(..2);
                    self.remaining = None;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_parse_by_code_and_action() {
        let motion = parse_event("Code=VideoMotion;action=Start;index=0;data={}").unwrap();
        assert_eq!(motion, CameraEvent { kind: EventKind::Motion, started: true });
        let person = parse_event("Code=SmartMotionHuman;action=Stop;index=0").unwrap();
        assert_eq!(person.kind, EventKind::Person);
        assert!(!person.started);
        assert_eq!(
            parse_event("Code=CrossRegionDetection;action=Start;index=0").unwrap().kind,
            EventKind::Zone
        );
        assert_eq!(
            parse_event("Code=CrossLineDetection;action=Start;index=0").unwrap().kind,
            EventKind::Zone
        );
        // Heartbeats, boundaries and unasked codes are not events, and a
        // data tail cannot smuggle a second action in.
        assert_eq!(parse_event("Heartbeat"), None);
        assert_eq!(parse_event("--myboundary"), None);
        assert_eq!(parse_event("Code=VideoBlind;action=Start"), None);
        assert!(!parse_event("Code=VideoMotion;action=Stop;data={\"x\":\"action=Start\"}").unwrap().started);
    }

    #[test]
    fn config_tables_read_back() {
        let text = "table.MotionDetect[0].Enable=true\ntable.MotionDetect[0].Level=3\n";
        assert_eq!(config_value(text, "MotionDetect[0].Enable"), Some("true"));
        assert_eq!(config_value(text, "MotionDetect[0].Missing"), None);
        assert!(config_has_table(text, "MotionDetect"));
        assert!(!config_has_table("Error: bad name", "MotionDetect"));
    }

    #[test]
    fn zone_rules_are_found_where_they_live() {
        let text = "\
table.VideoAnalyseRule[0][0].Type=FaceDetection
table.VideoAnalyseRule[0][1].Type=CrossRegionDetection
table.VideoAnalyseRule[0][1].Enable=true
";
        let rule = find_zone_rule(text).unwrap();
        assert_eq!((rule.channel, rule.rule), (0, 1));
        assert_eq!(find_zone_rule("table.VideoAnalyseRule[0][0].Type=FaceDetection"), None);
        assert_eq!(zone_points(250, 250, 500, 500)[0], (2048, 2048));
        assert_eq!(zone_points(250, 250, 500, 500)[2], (6144, 6144));
        assert_eq!(zone_points(900, 900, 500, 500)[2], (8192, 8192));
    }

    #[test]
    fn chunked_framing_undoes_across_feeds() {
        let mut decoder = ChunkedDecoder::new();
        assert_eq!(decoder.feed(b"5\r\nHel").unwrap(), b"Hel");
        assert_eq!(decoder.feed(b"lo\r\n6\r\n worl").unwrap(), b"lo worl");
        assert_eq!(decoder.feed(b"d\r\n0\r\n\r\n").unwrap(), b"d");
        assert!(decoder.is_done());
        let mut broken = ChunkedDecoder::new();
        assert_eq!(broken.feed(b"zz\r\nhello"), None);
    }
}
