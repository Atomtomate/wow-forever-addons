//! Shared helpers of the integration tests: the golden files, fakes for the seams, a fixture.
#![allow(dead_code)]

use forever_friends_core::config::{ConfigDir, Store};
#[allow(unused_imports)]
pub use forever_friends_core::fake_hub::{FakeClock, FakeHub, FakeSleeper, FixedKeys, MemSeq, StepClock};
use forever_friends_core::key::DeviceKey;
use forever_friends_core::link::Env;
use forever_friends_core::transport::{Request, Response, Transport, TransportError};
use serde_json::Value;
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub const ORIGIN: &str = "https://hub.test";
pub const USER_AGENT: &str = "ForeverFriendsCompanion/0.0.1";
pub const DEVICE: &str = "0123456789abcdef";

pub fn golden_path(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("golden")
        .join(rel)
}

pub fn golden(rel: &str) -> Vec<u8> {
    std::fs::read(golden_path(rel)).unwrap_or_else(|e| panic!("golden {rel}: {e}"))
}

/// The `cases` array of a golden table.
pub fn cases(rel: &str) -> Vec<Value> {
    let v: Value = serde_json::from_slice(&golden(rel)).unwrap_or_else(|e| panic!("golden {rel}: {e}"));
    match v.get("cases") {
        Some(Value::Array(a)) => a.clone(),
        _ => panic!("golden {rel}: no cases array"),
    }
}

/// A whole golden table (for tables that are an object).
pub fn table(rel: &str) -> Value {
    let v: Value = serde_json::from_slice(&golden(rel)).unwrap_or_else(|e| panic!("golden {rel}: {e}"));
    v.get("cases").cloned().unwrap_or(Value::Null)
}

pub fn s<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key)
        .and_then(Value::as_str)
        .unwrap_or_else(|| panic!("no string {key} in {v}"))
}

pub fn contract_seed() -> [u8; 32] {
    let mut seed = [0u8; 32];
    for (i, b) in seed.iter_mut().enumerate() {
        *b = u8::try_from(i).expect("small");
    }
    seed
}

pub fn contract_key() -> DeviceKey {
    DeviceKey::from_seed(&contract_seed())
}

/// Remove `null` values from objects, as the golden vectors' inputs use them to mean "left out".
pub fn strip_nulls(v: &mut Value) {
    match v {
        Value::Object(m) => {
            m.retain(|_, x| !x.is_null());
            m.values_mut().for_each(strip_nulls);
        }
        Value::Array(a) => a.iter_mut().for_each(strip_nulls),
        _ => {}
    }
}

/// A transport that gives the same answer to every request.
pub struct OneShot(pub Result<Response, TransportError>);

impl OneShot {
    pub fn answer(status: u16, body: &str) -> Self {
        Self(Ok(Response {
            status,
            body: body.as_bytes().to_vec(),
        }))
    }
}

impl Transport for OneShot {
    fn post(&self, _req: &Request<'_>) -> Result<Response, TransportError> {
        self.0.clone()
    }
}

/// Replays recorded exchanges, checking that every request is the recorded one.
pub struct Scripted {
    steps: Mutex<VecDeque<Value>>,
}

impl Scripted {
    pub fn new(steps: Vec<Value>) -> Self {
        Self {
            steps: Mutex::new(steps.into()),
        }
    }
    pub fn finished(&self) -> bool {
        self.steps.lock().expect("lock").is_empty()
    }
}

impl Transport for Scripted {
    fn post(&self, req: &Request<'_>) -> Result<Response, TransportError> {
        let step = self
            .steps
            .lock()
            .expect("lock")
            .pop_front()
            .expect("a request beyond the recording");
        let want = &step["request"];
        assert_eq!(req.path(), s(want, "path"), "path");
        assert!(req.url.starts_with(ORIGIN), "url {}", req.url);
        let sent: BTreeMap<String, String> = req
            .headers
            .iter()
            .map(|(k, v)| (k.to_ascii_lowercase(), (*v).to_owned()))
            .collect();
        let recorded: BTreeMap<String, String> = want["headers"]
            .as_object()
            .expect("headers")
            .iter()
            .map(|(k, v)| (k.to_ascii_lowercase(), v.as_str().expect("text").to_owned()))
            .collect();
        assert_eq!(sent, recorded, "headers of {}", req.path());
        assert_eq!(
            String::from_utf8_lossy(req.body),
            s(want, "body"),
            "body of {}",
            req.path()
        );
        let got = &step["response"];
        Ok(Response {
            status: u16::try_from(got["status"].as_u64().expect("status")).expect("status"),
            body: s(got, "body").as_bytes().to_vec(),
        })
    }
}

/// A fake hub, a temporary config folder, clock and sleeper: what the link flow runs against.
pub struct Fixture {
    pub hub: Arc<FakeHub>,
    pub tmp: tempfile::TempDir,
    pub dir: ConfigDir,
    pub store: Store,
    pub clock: Arc<FakeClock>,
    pub sleeper: Arc<FakeSleeper>,
    pub keys: FixedKeys,
}

impl Fixture {
    pub fn new() -> Self {
        let tmp = tempfile::tempdir().expect("temp dir");
        let dir = ConfigDir::new(tmp.path().join("cfg"));
        let store = dir.open_store().expect("store");
        let clock = Arc::new(FakeClock::new(1_000_000));
        let sleeper = Arc::new(FakeSleeper::new(clock.clone()));
        Self {
            hub: Arc::new(FakeHub::new()),
            tmp,
            dir,
            store,
            clock,
            sleeper,
            keys: FixedKeys(contract_seed()),
        }
    }

    pub fn env(&self) -> Env<'_> {
        Env {
            transport: &*self.hub,
            user_agent: USER_AGENT,
            clock: &*self.clock,
            sleeper: &*self.sleeper,
            keys: &self.keys,
        }
    }
}
