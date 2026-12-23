//! An in-process hub that checks requests the way `docs/CONTRACT.md` §3.2 says, for tests of this
//! crate and of later ones (enable the `fake-hub` feature as a dev-dependency). The port of Go's
//! `hubfake`, except that it is a [`Transport`] instead of a socket server: no ports, no threads,
//! the same ids and codes on every run. The fakes of the other seams (clock, sleeper, key source,
//! sequence store) are re-exported from here.
//!
//! It imports nothing from [`crate::hub`] or [`crate::key`], so its check of a signature is
//! independent of the code it tests; the one thing it shares is the signing string of
//! [`crate::wire::signing_string`], which `hub/signing.json` pins byte for byte. Read the `use`
//! lines to confirm. Answers are written out as text, field order and spacing as the Go
//! fake wrote them, because the link-flow golden files depend on what the client stores from them.
#![deny(missing_docs, clippy::unwrap_used, clippy::expect_used)]

mod seams;

use crate::jsonio;
use crate::transport::{Request, Response, Transport, TransportError};
use crate::wire::signing_string;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::{Signature, VerifyingKey};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard};

pub use seams::{FakeClock, FakeSleeper, FixedKeys, MemSeq, StepClock};

/// What [`FakeHub::set_override`] returns: the status and body to answer with instead of the
/// normal handler, or `None` for the normal handler.
pub type Override = Box<dyn Fn(&str) -> Option<(u16, String)> + Send + Sync>;

/// One PC the fake hub knows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    /// The 16-character id.
    pub id: String,
    /// The public key it linked with.
    pub key: [u8; 32],
    /// The last sequence number accepted.
    pub last_seq: u64,
    /// Whether the member approved it.
    pub linked: bool,
    /// The member who approved it.
    pub member: String,
    /// The code shown to the member.
    pub code: String,
}

/// A connect code (`docs/CONTRACT.md` §3.4): the member who minted it and the device it made.
struct Minted {
    member: String,
    used_by: Option<String>,
}

struct Inner {
    roster: String,
    etag: String,
    in_game: String,
    override_fn: Option<Override>,
    devices: BTreeMap<String, Device>,
    codes: BTreeMap<String, Minted>,
    syncs: Vec<Value>,
    requests: BTreeMap<String, usize>,
    next_id: usize,
}

/// The fake hub.
pub struct FakeHub {
    inner: Mutex<Inner>,
}

impl Default for FakeHub {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for FakeHub {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("FakeHub")
    }
}

impl FakeHub {
    /// A hub with no devices and an empty member list.
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(Inner {
                roster: r#"{"members":[]}"#.to_owned(),
                etag: "0000000000000001".to_owned(),
                in_game: "[]".to_owned(),
                override_fn: None,
                devices: BTreeMap::new(),
                codes: BTreeMap::new(),
                syncs: Vec::new(),
                requests: BTreeMap::new(),
                next_id: 0,
            }),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Set the member list (JSON text) that sync answers with.
    pub fn set_roster(&self, roster: &str) {
        self.lock().roster = roster.to_owned();
    }

    /// Set the `in_game` array (JSON text) that sync answers with.
    pub fn set_in_game(&self, raw: &str) {
        self.lock().in_game = raw.to_owned();
    }

    /// The member-list version sync answers with.
    pub fn etag(&self) -> String {
        self.lock().etag.clone()
    }

    /// Answer with `f`'s result instead of the normal handler, after the request is counted.
    pub fn set_override(&self, f: Option<Override>) {
        self.lock().override_fn = f;
    }

    /// Link the pending device that shows `code`; false when there is none.
    pub fn approve(&self, code: &str, member: &str) -> bool {
        let mut h = self.lock();
        for d in h.devices.values_mut() {
            if d.code == code && !d.linked {
                d.linked = true;
                d.member = member.to_owned();
                return true;
            }
        }
        false
    }

    /// Mint a connect code for `member`, as the site's Connect this PC button does. It lives until
    /// the test ends (the fake has no ten minutes) and is used up by the first device that holds it.
    pub fn mint_code(&self, code: &str, member: &str) {
        self.lock().codes.insert(
            code.to_owned(),
            Minted {
                member: member.to_owned(),
                used_by: None,
            },
        );
    }

    /// Delete a device, as the member's Remove on the profile does.
    pub fn remove(&self, id: &str) {
        self.lock().devices.remove(id);
    }

    /// How many requests reached `path`.
    pub fn count(&self, path: &str) -> usize {
        self.lock().requests.get(path).copied().unwrap_or(0)
    }

    /// The decoded body of every sync that passed the signature checks.
    pub fn sync_bodies(&self) -> Vec<Value> {
        self.lock().syncs.clone()
    }

    /// Any one device, for tests with a single PC.
    pub fn first_device(&self) -> Option<Device> {
        self.lock().devices.values().next().cloned()
    }

    /// Set the last sequence number a device has used, to put the hub ahead of the client.
    pub fn set_last_seq(&self, id: &str, last: u64) {
        if let Some(d) = self.lock().devices.get_mut(id) {
            d.last_seq = last;
        }
    }
}

fn reply(status: u16, body: impl Into<String>) -> Response {
    Response {
        status,
        body: body.into().into_bytes(),
    }
}

const UNAUTHORIZED: &str = r#"{"ok":false,"error":"unauthorized"}"#;
const NOT_FOUND: &str = r#"{"ok":false,"error":"not found"}"#;

impl Transport for FakeHub {
    fn post(&self, req: &Request<'_>) -> Result<Response, TransportError> {
        let path = req.path().to_owned();
        let mut h = self.lock();
        *h.requests.entry(path.clone()).or_insert(0) += 1;
        if let Some(f) = &h.override_fn
            && let Some((status, body)) = f(&path)
        {
            return Ok(reply(status, body));
        }
        if !path.starts_with("/api/companion/") {
            return Ok(reply(404, NOT_FOUND));
        }
        if path == "/api/companion/link" {
            return Ok(h.link(req.body));
        }
        let id = match h.verify(req, &path) {
            Ok(id) => id,
            Err(answer) => return Ok(answer),
        };
        Ok(match path.as_str() {
            "/api/companion/link/status" => match h.devices.get(&id) {
                Some(d) if d.linked => reply(
                    200,
                    format!(r#"{{"ok":true,"linked":true,"member":{}}}"#, jsonio::quote(&d.member)),
                ),
                _ => reply(200, r#"{"ok":true,"linked":false}"#),
            },
            "/api/companion/unlink" => {
                h.devices.remove(&id);
                reply(200, r#"{"ok":true}"#)
            }
            "/api/companion/sync" => h.sync(&id, req.body),
            _ => reply(404, NOT_FOUND),
        })
    }
}

impl Inner {
    fn link(&mut self, body: &[u8]) -> Response {
        let bad_body = || reply(400, r#"{"ok":false,"error":"bad body"}"#);
        let Ok(node) = jsonio::parse(body) else {
            return bad_body();
        };
        let Ok(e) = jsonio::object(&node) else {
            return bad_body();
        };
        let (Ok(v), Ok(key)) = (jsonio::i64_field(e, "v"), jsonio::str_field(e, "public_key")) else {
            return bad_body();
        };
        if jsonio::str_field(e, "device_name").is_err() || v != Some(1) {
            return bad_body();
        }
        let key: [u8; 32] = match STANDARD.decode(key.unwrap_or("")).ok().and_then(|k| k.try_into().ok()) {
            Some(k) => k,
            None => return reply(400, r#"{"ok":false,"error":"bad key"}"#),
        };
        let connect = match jsonio::str_field(e, "connect_code") {
            Ok(c) => c,
            Err(_) => return bad_body(),
        };
        if let Some(c) = connect {
            if c.len() != 32 || !c.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
                return bad_body();
            }
            return self.redeem(c, key);
        }
        if self.devices.values().any(|d| d.key == key) {
            return reply(400, r#"{"ok":false,"error":"key already known"}"#);
        }
        let (id, code) = self.add_device(key, "");
        reply(
            200,
            format!(r#"{{"ok":true,"device":"{id}","user_code":"{code}","expires_in":600,"interval":1}}"#),
        )
    }

    fn add_device(&mut self, key: [u8; 32], member: &str) -> (String, String) {
        self.next_id += 1;
        let id = format!("00000000000000{}", 10 + self.next_id);
        let letter = char::from(b"GHJKLMNPQRSTVWXZ"[self.next_id % 16]);
        let code = format!("BCDF-{letter}BCD");
        let device = Device {
            id: id.clone(),
            key,
            last_seq: 0,
            linked: !member.is_empty(),
            member: member.to_owned(),
            code: code.clone(),
        };
        self.devices.insert(id.clone(), device);
        (id, code)
    }

    /// §3.4's checks 3 to 5: an unused code makes a linked device; a used one answers the device it
    /// made again when the same key asks; any other is 410.
    fn redeem(&mut self, code: &str, key: [u8; 32]) -> Response {
        let gone = || reply(410, r#"{"ok":false,"error":"gone"}"#);
        let Some(m) = self.codes.get(code) else {
            return gone();
        };
        let (member, used_by) = (m.member.clone(), m.used_by.clone());
        let id = match used_by {
            Some(id) if self.devices.get(&id).is_some_and(|d| d.key == key) => id,
            Some(_) => return gone(),
            None if self.devices.values().any(|d| d.key == key) => {
                return reply(400, r#"{"ok":false,"error":"key already known"}"#);
            }
            None => {
                let (id, _) = self.add_device(key, &member);
                if let Some(m) = self.codes.get_mut(code) {
                    m.used_by = Some(id.clone());
                }
                id
            }
        };
        reply(
            200,
            format!(
                r#"{{"ok":true,"device":"{id}","linked":true,"member":{}}}"#,
                jsonio::quote(&member)
            ),
        )
    }

    /// The §3.2 checks in the contract's order; `Err` is the answer to send.
    fn verify(&mut self, req: &Request<'_>, path: &str) -> Result<String, Response> {
        let header = |n: &str| req.header(n).unwrap_or("");
        let (id, seq_text, sig_text) = (header("X-FF-Device"), header("X-FF-Seq"), header("X-FF-Signature"));
        let seq = seq_text.parse::<u64>().ok().filter(|n| n.to_string() == seq_text);
        let bad = seq.is_none_or(|n| n == 0) || seq_text.len() > 15 || id.len() != 16;
        let sig: Option<[u8; 64]> = STANDARD.decode(sig_text).ok().and_then(|s| s.try_into().ok());
        let unauthorized = || reply(401, UNAUTHORIZED);
        let (Some(seq), Some(sig), Some(d), false) = (seq, sig, self.devices.get_mut(id), bad) else {
            return Err(unauthorized());
        };
        let msg = signing_string("POST", path, id, seq, req.body);
        let verified = VerifyingKey::from_bytes(&d.key)
            .ok()
            .is_some_and(|k| k.verify_strict(&msg, &Signature::from_bytes(&sig)).is_ok());
        if !verified {
            return Err(unauthorized());
        }
        if seq <= d.last_seq {
            return Err(reply(
                409,
                format!(r#"{{"ok":false,"error":"stale sequence","seq":{}}}"#, d.last_seq),
            ));
        }
        d.last_seq = seq;
        Ok(id.to_owned())
    }

    fn sync(&mut self, id: &str, body: &[u8]) -> Response {
        let Some(d) = self.devices.get(id) else {
            return reply(401, UNAUTHORIZED);
        };
        if !d.linked {
            return reply(401, UNAUTHORIZED);
        }
        let member = d.member.clone();
        let m = match serde_json::from_slice::<Value>(body) {
            Ok(Value::Object(m)) if m.get("v").and_then(Value::as_f64) == Some(1.0) => m,
            _ => return reply(400, r#"{"ok":false,"error":"unsupported version"}"#),
        };
        let mut out = format!(
            r#"{{"ok":true,"member":{},"server_time":"2026-11-13T20:00:00Z","roster_etag":"{}","in_game":{}"#,
            jsonio::quote(&member),
            self.etag,
            self.in_game
        );
        if let Some(Value::Array(chars)) = m.get("characters") {
            out.push_str(&format!(r#","accepted":{},"ignored":[]"#, chars.len()));
        }
        if m.get("roster_etag").and_then(Value::as_str) != Some(self.etag.as_str()) {
            out.push_str(&format!(r#","roster":{}"#, self.roster));
        }
        self.syncs.push(Value::Object(m));
        out.push('}');
        reply(200, out)
    }
}
