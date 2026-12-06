//! Shared helpers of the integration tests: the golden files, fakes for the seams, a fixture.
#![allow(dead_code)]

use forever_friends_core::clock::{Cancelled, Clock, Sleeper};
use forever_friends_core::config::{ConfigDir, Store};
use forever_friends_core::fake_hub::FakeHub;
use forever_friends_core::key::{DeviceKey, KeyError, KeySource};
use forever_friends_core::link::Env;
use forever_friends_core::transport::{Request, Response, Transport, TransportError};
use serde_json::Value;
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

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

/// Remove `null` values from objects, as the Go generator's inputs use them to mean "left out".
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

#[derive(Debug)]
pub struct FakeClock(pub AtomicI64);

impl FakeClock {
    pub fn new(t: i64) -> Self {
        Self(AtomicI64::new(t))
    }
    pub fn advance(&self, secs: i64) {
        self.0.fetch_add(secs, Ordering::SeqCst);
    }
}

impl Clock for FakeClock {
    fn now_unix(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }
}

/// A clock that returns `next` and then moves on by `step` at every reading.
#[derive(Debug)]
pub struct StepClock {
    next: AtomicI64,
    step: i64,
}

impl StepClock {
    pub fn new(start: i64, step: i64) -> Self {
        Self {
            next: AtomicI64::new(start),
            step,
        }
    }
}

impl Clock for StepClock {
    fn now_unix(&self) -> i64 {
        self.next.fetch_add(self.step, Ordering::SeqCst)
    }
}

type PollHook = Box<dyn Fn(usize) + Send + Sync>;

/// A sleeper that never sleeps: it advances the fake clock, counts the polls and runs a hook.
pub struct FakeSleeper {
    clock: Arc<FakeClock>,
    pub polls: AtomicUsize,
    hook: Mutex<Option<PollHook>>,
    cancel_at: AtomicUsize,
}

impl FakeSleeper {
    pub fn new(clock: Arc<FakeClock>) -> Self {
        Self {
            clock,
            polls: AtomicUsize::new(0),
            hook: Mutex::new(None),
            cancel_at: AtomicUsize::new(0),
        }
    }
    pub fn on_poll(&self, f: impl Fn(usize) + Send + Sync + 'static) {
        *self.hook.lock().expect("lock") = Some(Box::new(f));
    }
    /// Return `Cancelled` from the n-th sleep (1-based).
    pub fn cancel_at(&self, n: usize) {
        self.cancel_at.store(n, Ordering::SeqCst);
    }
    pub fn count(&self) -> usize {
        self.polls.load(Ordering::SeqCst)
    }
}

impl Sleeper for FakeSleeper {
    fn sleep(&self, d: Duration) -> Result<(), Cancelled> {
        let n = self.polls.fetch_add(1, Ordering::SeqCst) + 1;
        if self.cancel_at.load(Ordering::SeqCst) == n {
            return Err(Cancelled);
        }
        self.clock.advance(i64::try_from(d.as_secs()).expect("small"));
        if let Some(h) = self.hook.lock().expect("lock").as_ref() {
            h(n);
        }
        Ok(())
    }
}

pub struct FixedKeys(pub [u8; 32]);

impl KeySource for FixedKeys {
    fn new_seed(&self) -> Result<[u8; 32], KeyError> {
        Ok(self.0)
    }
}

/// A sequence store in memory.
#[derive(Default)]
pub struct MemSeq(pub Mutex<u64>);

impl forever_friends_core::hub::SeqStore for MemSeq {
    fn reserve(&self) -> Result<u64, forever_friends_core::hub::SeqError> {
        let mut n = self.0.lock().expect("lock");
        *n += 1;
        Ok(*n)
    }
    fn adopt(&self, last: u64) -> Result<(), forever_friends_core::hub::SeqError> {
        *self.0.lock().expect("lock") = last;
        Ok(())
    }
}

impl MemSeq {
    pub fn value(&self) -> u64 {
        *self.0.lock().expect("lock")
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
