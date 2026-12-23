//! The only code that sends anything to the hub: it signs requests as `docs/CONTRACT.md` §3.2
//! says, spends sequence numbers and reduces every answer to one [`Outcome`]. The port of Go's
//! `hubapi`.
//!
//! A [`Client`] is made per call from borrowed parts: the origin and device from the config, the
//! [`DeviceKey`], a [`SeqStore`] and a [`Transport`] that the caller keeps alive (long-lived
//! holders share those through `Arc`; see the crate docs). Callers must pass the contract's
//! `User-Agent` (`ForeverFriendsCompanion/<version>`) as `user_agent`; an empty one sends none.
//!
//! The reachability and outage report is not here: [`wire::Outage`] is its shape, and the sync
//! loop of a later piece fills it.
//!
//! Differences from `docs/CONTRACT.md` that follow Go and are listed for the owner:
//! - contract: §3.2 limits `X-FF-Seq` to 15 digits; the client never caps it.
//! - contract: §3.2 says to continue from the returned number plus one; the client adopts the
//!   number the hub names even when it is lower than its own, then reserves the next one.
#![deny(missing_docs, clippy::unwrap_used, clippy::expect_used)]

pub mod origin;

use crate::jsonio::{self, Node};
use crate::key::DeviceKey;
use crate::transport::{Request, Transport};
pub use crate::wire::signing_string;
use crate::wire::{self, LinkRequest, LinkResponse, StatusResponse, SyncRequest, SyncResponse, VersionOnly};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
pub use origin::{OriginError, parse_origin};
use serde::Serialize;

/// What a request came to, in the terms the contract's status table uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// 200 with `"ok": true`.
    Ok,
    /// 400 or 413: the hub read the request and refused the body. (contract: §3.1 step 4 says a
    /// status other than 200, 400 and 401 is asked again; the link poll here stops on 413 too.)
    Rejected,
    /// 401: the device is unknown, removed or not linked.
    Unlinked,
    /// 429: something in front of the hub asks for less.
    Throttled,
    /// Anything else, including a redirect, a malformed 200 and a failed transport.
    Unreachable,
}

/// The reduced answer of one request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    /// What it came to.
    pub outcome: Outcome,
    /// The HTTP status, 0 when there was no answer.
    pub status: u16,
    /// The hub's one-sentence error when it sent one, or a local reason.
    pub error: String,
    /// The body as received.
    pub body: Vec<u8>,
}

impl Answer {
    fn unreachable(error: impl Into<String>) -> Self {
        Self {
            outcome: Outcome::Unreachable,
            status: 0,
            error: error.into(),
            body: Vec::new(),
        }
    }
}

/// A sequence store could not do its job.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct SeqError(pub String);

/// Hands out sequence numbers and keeps them across restarts. `Send + Sync`: one store is shared.
pub trait SeqStore: Send + Sync {
    /// Store and return the next number, before the request that uses it is sent.
    fn reserve(&self) -> Result<u64, SeqError>;
    /// Continue from a number the hub reported as the last it accepted.
    fn adopt(&self, last: u64) -> Result<(), SeqError>;
}

/// Talks to one hub as one device.
#[derive(Clone, Copy)]
pub struct Client<'a> {
    /// The hub's origin, as [`parse_origin`] returns it.
    pub origin: &'a str,
    /// The device id the hub made.
    pub device: &'a str,
    /// The device's key.
    pub key: &'a DeviceKey,
    /// The sequence numbers.
    pub seq: &'a dyn SeqStore,
    /// The way to the hub.
    pub transport: &'a dyn Transport,
    /// The contract's `User-Agent`, `ForeverFriendsCompanion/<version>`; empty sends none.
    pub user_agent: &'a str,
}

/// The base64 signature for a request.
pub fn sign(key: &DeviceKey, method: &str, path: &str, device: &str, seq: u64, body: &[u8]) -> String {
    STANDARD.encode(key.sign(&signing_string(method, path, device, seq, body)))
}

/// How a request is signed: the device id, its key and the sequence number.
type Auth<'a> = Option<(&'a str, &'a DeviceKey, u64)>;

/// Send one request and reduce the answer. `Err` is a reason with no answer.
fn send(
    transport: &dyn Transport,
    origin: &str,
    user_agent: &str,
    path: &str,
    body: &[u8],
    auth: Auth<'_>,
) -> Result<Answer, String> {
    let url = format!("{origin}{path}");
    let signature;
    let seq_text;
    let mut headers: Vec<(&str, &str)> = vec![("Content-Type", "application/json")];
    if !user_agent.is_empty() {
        headers.push(("User-Agent", user_agent));
    }
    if let Some((device, key, seq)) = auth {
        seq_text = seq.to_string();
        signature = sign(key, "POST", path, device, seq, body);
        headers.push(("X-FF-Device", device));
        headers.push(("X-FF-Seq", &seq_text));
        headers.push(("X-FF-Signature", &signature));
    }
    let resp = transport
        .post(&Request {
            url: &url,
            headers: &headers,
            body,
        })
        .map_err(|e| e.to_string())?;
    if resp.body.len() > wire::MAX_ANSWER_BYTES {
        return Err(crate::transport::TransportError::TooLarge.to_string());
    }
    Ok(reduce(resp.status, resp.body))
}

/// Reduce a status and body to an [`Answer`]: 200 with `"ok": true` is OK, 400 and 413 Rejected,
/// 401 Unlinked, 429 Throttled, anything else (a redirect, a 5xx, a 200 that is not the
/// envelope) Unreachable. The hub's `error` is kept when the body is a JSON object with one.
pub fn reduce(status: u16, body: Vec<u8>) -> Answer {
    let mut a = Answer {
        outcome: Outcome::Unreachable,
        status,
        error: String::new(),
        body,
    };
    // Go's struct {OK bool; Error string}: a wrong type anywhere means the body counts as unparsed.
    let envelope = jsonio::parse(&a.body).ok().and_then(|n| {
        let e = jsonio::object(&n).ok()?;
        let ok = jsonio::bool_field(e, "ok").ok()?.unwrap_or(false);
        let error = jsonio::str_field(e, "error").ok()?.unwrap_or("").to_owned();
        Some((ok, error))
    });
    let parsed_ok = envelope.as_ref().is_some_and(|(ok, _)| *ok);
    if let Some((_, error)) = envelope {
        a.error = error;
    }
    match status {
        200 if parsed_ok => a.outcome = Outcome::Ok,
        400 | 413 => a.outcome = Outcome::Rejected,
        401 => a.outcome = Outcome::Unlinked,
        429 => a.outcome = Outcome::Throttled,
        _ => {}
    }
    a
}

impl Client<'_> {
    /// Send one signed request. It spends a new sequence number for each attempt; on 409 it
    /// continues from the number the hub names and sends once more, and a second 409 is
    /// Unreachable.
    pub fn post<T: Serialize>(&self, path: &str, payload: &T) -> Answer {
        let body = match wire::to_body(payload) {
            Ok(b) => b,
            Err(e) => return Answer::unreachable(e.to_string()),
        };
        for _ in 0..2 {
            let seq = match self.seq.reserve() {
                Ok(n) => n,
                Err(e) => return Answer::unreachable(e.to_string()),
            };
            let res = match send(
                self.transport,
                self.origin,
                self.user_agent,
                path,
                &body,
                Some((self.device, self.key, seq)),
            ) {
                Ok(r) => r,
                Err(e) => return Answer::unreachable(e),
            };
            if res.status != 409 {
                return res;
            }
            // The hub names the last number it accepted: `{"seq": N}`. An unreadable body, or a
            // store that cannot keep it, ends the attempts.
            let Some(last) = conflict_seq(&res.body) else { break };
            if self.seq.adopt(last).is_err() {
                break;
            }
        }
        Answer {
            outcome: Outcome::Unreachable,
            status: 409,
            error: "stale sequence".to_owned(),
            body: Vec::new(),
        }
    }

    /// Ask whether the member has approved this device yet.
    pub fn link_status(&self) -> (StatusResponse, Answer) {
        decode(
            self.post("/api/companion/link/status", &VersionOnly { v: wire::VERSION }),
            |b| read_status(b).ok_or(None),
        )
    }

    /// Remove this device on the hub; a 401 means it is already gone.
    pub fn unlink(&self) -> Answer {
        self.post("/api/companion/unlink", &VersionOnly { v: wire::VERSION })
    }

    /// Upload and fetch the member list. A 200 whose member list has the wrong shape is
    /// Unreachable; entries out of bounds are skipped ([`wire::parse_roster`]).
    pub fn sync(&self, req: &SyncRequest) -> (SyncResponse, Answer) {
        decode(self.post("/api/companion/sync", req), read_sync)
    }
}

/// The OK-path rule of every call: an answer that is not OK is returned as it is with a default
/// value; an OK answer is read with `read`, and a body it cannot read turns the answer
/// Unreachable, with `Some(text)` replacing the error and `None` keeping the hub's own.
fn decode<T: Default>(mut res: Answer, read: impl FnOnce(&[u8]) -> Result<T, Option<String>>) -> (T, Answer) {
    if res.outcome != Outcome::Ok {
        return (T::default(), res);
    }
    match read(&res.body) {
        Ok(out) => (out, res),
        Err(reason) => {
            res.outcome = Outcome::Unreachable;
            if let Some(r) = reason {
                res.error = r;
            }
            (T::default(), res)
        }
    }
}

fn conflict_seq(body: &[u8]) -> Option<u64> {
    let n = jsonio::parse(body).ok()?;
    let e = jsonio::object(&n).ok()?;
    Some(jsonio::u64_field(e, "seq").ok()?.unwrap_or(0))
}

fn read_status(body: &[u8]) -> Option<StatusResponse> {
    let n = jsonio::parse(body).ok()?;
    let e = jsonio::object(&n).ok()?;
    let linked = jsonio::bool_field(e, "linked").ok()?.unwrap_or(false);
    let member = jsonio::str_field(e, "member").ok()?.unwrap_or("").to_owned();
    if linked && member.is_empty() {
        return None;
    }
    Some(StatusResponse { linked, member })
}

/// `Err(None)` is unreachable with the hub's own error kept, `Err(Some(text))` replaces it.
fn read_sync(body: &[u8]) -> Result<SyncResponse, Option<String>> {
    let n = jsonio::parse(body).map_err(|_| None)?;
    let e = jsonio::object(&n).map_err(|_| None)?;
    let roster_etag = jsonio::str_field(e, "roster_etag")
        .map_err(|_| None)?
        .unwrap_or("")
        .to_owned();
    let roster = match jsonio::last_field(e, "roster") {
        None | Some(Node::Null) => None,
        Some(r) => Some(wire::parse_roster_node(r).map_err(|err| Some(err.to_string()))?),
    };
    let in_game = jsonio::last_field(e, "in_game").and_then(wire::parse_in_game);
    Ok(SyncResponse {
        roster_etag,
        roster,
        in_game,
    })
}

/// Ask the hub for a short code. It is the one request that is not signed (sequence 0, no
/// device headers). `device_name` goes out as given; [`crate::link::start`] cuts it first.
pub fn start_link(
    transport: &dyn Transport,
    origin: &str,
    user_agent: &str,
    device_name: &str,
    public_b64: &str,
) -> (LinkResponse, Answer) {
    let body = match wire::to_body(&LinkRequest {
        v: wire::VERSION,
        device_name: device_name.to_owned(),
        public_key: public_b64.to_owned(),
        connect_code: String::new(),
    }) {
        Ok(b) => b,
        Err(e) => return (LinkResponse::default(), Answer::unreachable(e.to_string())),
    };
    match send(transport, origin, user_agent, "/api/companion/link", &body, None) {
        Ok(res) => decode(res, |b| read_link(b).ok_or(None)),
        Err(e) => (LinkResponse::default(), Answer::unreachable(e)),
    }
}

/// Redeem a connect code (`docs/CONTRACT.md` §3.4): the unsigned link request with one more field.
/// The device id is empty unless the answer is a 200 with `"linked": true`; the caller decides on
/// the status, never on [`Outcome`], because 413 and 400 share one outcome there.
pub fn redeem_code(
    transport: &dyn Transport,
    origin: &str,
    user_agent: &str,
    device_name: &str,
    public_b64: &str,
    code: &str,
) -> (String, Answer) {
    let body = match wire::to_body(&LinkRequest {
        v: wire::VERSION,
        device_name: device_name.to_owned(),
        public_key: public_b64.to_owned(),
        connect_code: code.to_owned(),
    }) {
        Ok(b) => b,
        Err(e) => return (String::new(), Answer::unreachable(e.to_string())),
    };
    match send(transport, origin, user_agent, "/api/companion/link", &body, None) {
        Ok(res) => decode(res, |b| read_redeemed(b).ok_or(None)),
        Err(e) => (String::new(), Answer::unreachable(e)),
    }
}

fn read_redeemed(body: &[u8]) -> Option<String> {
    let n = jsonio::parse(body).ok()?;
    let e = jsonio::object(&n).ok()?;
    let device = jsonio::str_field(e, "device").ok()?.unwrap_or("");
    let linked = jsonio::bool_field(e, "linked").ok()?.unwrap_or(false);
    (linked && !device.is_empty()).then(|| device.to_owned())
}

fn read_link(body: &[u8]) -> Option<LinkResponse> {
    let n = jsonio::parse(body).ok()?;
    let e = jsonio::object(&n).ok()?;
    let out = LinkResponse {
        device: jsonio::str_field(e, "device").ok()?.unwrap_or("").to_owned(),
        user_code: jsonio::str_field(e, "user_code").ok()?.unwrap_or("").to_owned(),
        expires_in: jsonio::i64_field(e, "expires_in").ok()?.unwrap_or(0),
        interval: jsonio::i64_field(e, "interval").ok()?.unwrap_or(0),
    };
    (!out.device.is_empty() && !out.user_code.is_empty()).then_some(out)
}
