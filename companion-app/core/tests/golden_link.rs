//! `link`: the files a link run leaves behind match what the Go program left, and the device name
//! is kept the way Go keeps it.
mod common;

use common::{Fixture, ORIGIN, USER_AGENT, cases, golden, s};
use forever_friends_core::config::{self, Pending};
use forever_friends_core::hub::Client;
use forever_friends_core::link::{self, LinkError};
use std::sync::Arc;

fn snap(name: &str, f: &Fixture) {
    for file in [config::CONFIG_FILE, config::STATE_FILE] {
        let got = std::fs::read(f.dir.path(file)).expect("written");
        assert_eq!(
            String::from_utf8_lossy(&got),
            String::from_utf8_lossy(&golden(&format!("link/{name}_{file}"))),
            "{name} {file}"
        );
        assert_eq!(got, golden(&format!("link/{name}_{file}")), "{name} {file}");
    }
}

fn wait(f: &Fixture, p: &Pending) -> Result<String, LinkError> {
    let cfg = f.dir.load().expect("config");
    let key = f.dir.load_key().expect("key");
    let client = Client {
        origin: &cfg.hub,
        device: &cfg.device,
        key: &key,
        seq: &f.store,
        transport: &*f.hub,
        user_agent: USER_AGENT,
    };
    link::wait(&f.env(), &client, &f.dir, p)
}

fn start(f: &Fixture, name: &str) -> Pending {
    link::start(&f.env(), &f.dir, &f.store, ORIGIN, name).expect("starts")
}

#[test]
fn start_leaves_what_go_leaves() {
    let f = Fixture::new();
    start(&f, "JULIAN-PC");
    snap("start", &f);
}

#[test]
fn wait_ok() {
    let f = Fixture::new();
    let p = start(&f, "JULIAN-PC");
    let hub = Arc::clone(&f.hub);
    f.sleeper.on_poll(move |n| {
        if n == 2 {
            hub.approve("BCDF-HBCD", "Anna");
        }
    });
    assert_eq!(wait(&f, &p).expect("approved"), "Anna");
    snap("wait_ok", &f);
}

#[test]
fn wait_unauthorized_expires_the_link() {
    let f = Fixture::new();
    let p = start(&f, "pc");
    let hub = Arc::clone(&f.hub);
    f.sleeper.on_poll(move |_| {
        let id = hub.first_device().expect("device").id;
        hub.remove(&id);
    });
    assert!(matches!(wait(&f, &p), Err(LinkError::Expired)));
    snap("wait_unauthorized", &f);
}

#[test]
fn wait_timeout() {
    let f = Fixture::new();
    let p = start(&f, "pc");
    assert!(matches!(wait(&f, &p), Err(LinkError::Expired)));
    snap("wait_timeout", &f);
}

#[test]
fn wait_retries_after_500_and_429() {
    let f = Fixture::new();
    let p = start(&f, "pc");
    f.hub.approve(&p.code, "Anna");
    let bad = std::sync::atomic::AtomicUsize::new(2);
    f.hub.set_override(Some(Box::new(move |path| {
        use std::sync::atomic::Ordering::SeqCst;
        if path == "/api/companion/link/status" && bad.load(SeqCst) > 0 {
            let n = bad.fetch_sub(1, SeqCst) - 1;
            return Some(([500, 429][n], r#"{"ok":false}"#.to_owned()));
        }
        None
    })));
    assert_eq!(wait(&f, &p).expect("approved"), "Anna");
    snap("wait_retries", &f);
}

#[test]
fn device_names_are_kept_as_go_keeps_them() {
    let all = cases("link/device_names.json");
    assert!(all.len() >= 10);
    for c in all {
        let f = Fixture::new();
        start(&f, s(&c, "input"));
        assert_eq!(
            f.dir.load().expect("config").device_name,
            s(&c, "kept"),
            "{:?}",
            s(&c, "input")
        );
    }
}
