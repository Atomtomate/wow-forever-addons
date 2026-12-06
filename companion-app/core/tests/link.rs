//! `link` beyond the vectors: resume, refusals and cancelling.
mod common;

use common::{Fixture, ORIGIN, USER_AGENT};
use forever_friends_core::config::Pending;
use forever_friends_core::hub::Client;
use forever_friends_core::link::{self, LinkError};

#[test]
fn resume_only_for_the_same_hub_and_before_expiry() {
    let f = Fixture::new();
    let p = link::start(&f.env(), &f.dir, &f.store, ORIGIN, "pc").expect("starts");
    let cfg = f.dir.load().expect("config");
    assert_eq!(link::resume(&cfg, ORIGIN, p.expires_unix - 1), Some(p.clone()));
    assert_eq!(link::resume(&cfg, ORIGIN, p.expires_unix), None);
    assert_eq!(link::resume(&cfg, "https://other.test", 0), None);
    assert_eq!(link::resume(&Default::default(), ORIGIN, 0), None);
}

#[test]
fn start_writes_nothing_when_the_hub_refuses() {
    let f = Fixture::new();
    f.hub
        .set_override(Some(Box::new(|_| Some((429, r#"{"ok":false}"#.to_owned())))));
    let e = link::start(&f.env(), &f.dir, &f.store, ORIGIN, "pc").expect_err("busy");
    assert!(matches!(e, LinkError::Busy));
    assert!(!f.dir.path(forever_friends_core::config::KEY_FILE).exists());
    assert!(f.dir.load().expect("config").device.is_empty());
}

#[test]
fn a_cancelled_sleeper_stops_the_wait() {
    let f = Fixture::new();
    let p: Pending = link::start(&f.env(), &f.dir, &f.store, ORIGIN, "pc").expect("starts");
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
    f.sleeper.cancel_at(2);
    let e = link::wait(&f.env(), &client, &f.dir, &p).expect_err("cancelled");
    assert!(matches!(e, LinkError::Cancelled));
    assert_eq!(f.sleeper.count(), 2);
    // the pending link survives, so that the next run resumes it
    assert!(f.dir.load().expect("config").pending.is_some());
}

fn started(
    f: &Fixture,
) -> (
    Pending,
    forever_friends_core::config::Config,
    forever_friends_core::key::DeviceKey,
) {
    let p = link::start(&f.env(), &f.dir, &f.store, ORIGIN, "pc").expect("starts");
    (p, f.dir.load().expect("config"), f.dir.load_key().expect("key"))
}

#[test]
fn start_answered_400_is_rejected_with_the_hubs_words() {
    let f = Fixture::new();
    f.hub.set_override(Some(Box::new(|_| {
        Some((400, r#"{"ok":false,"error":"bad name"}"#.to_owned()))
    })));
    match link::start(&f.env(), &f.dir, &f.store, ORIGIN, "pc") {
        Err(LinkError::Rejected(why)) => assert_eq!(why, "bad name"),
        other => panic!("{other:?}"),
    }
    assert!(!f.dir.path(forever_friends_core::config::KEY_FILE).exists());
}

#[test]
fn start_answered_500_is_unreachable_with_the_status() {
    let f = Fixture::new();
    f.hub.set_override(Some(Box::new(|_| Some((500, "oops".to_owned())))));
    match link::start(&f.env(), &f.dir, &f.store, ORIGIN, "pc") {
        Err(LinkError::Unreachable(why)) => assert_eq!(why, "status 500"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn wait_stops_on_413_and_keeps_the_pending_link() {
    let f = Fixture::new();
    let (p, cfg, key) = started(&f);
    f.hub.set_override(Some(Box::new(|_| {
        Some((413, r#"{"ok":false,"error":"too big"}"#.to_owned()))
    })));
    let client = Client {
        origin: &cfg.hub,
        device: &cfg.device,
        key: &key,
        seq: &f.store,
        transport: &*f.hub,
        user_agent: USER_AGENT,
    };
    match link::wait(&f.env(), &client, &f.dir, &p) {
        Err(LinkError::Rejected(why)) => assert_eq!(why, "too big"),
        other => panic!("{other:?}"),
    }
    assert_eq!(f.sleeper.count(), 0);
    assert!(f.dir.load().expect("config").pending.is_some());
}

#[test]
fn a_failed_sequence_reservation_sends_nothing() {
    use forever_friends_core::fake_hub::MemSeq;
    use forever_friends_core::hub::Outcome;
    use forever_friends_core::wire::SyncRequest;
    let f = Fixture::new();
    let (_, cfg, key) = started(&f);
    let seq = MemSeq::default();
    seq.fail_reserve(true);
    let client = Client {
        origin: &cfg.hub,
        device: &cfg.device,
        key: &key,
        seq: &seq,
        transport: &*f.hub,
        user_agent: USER_AGENT,
    };
    let (_, a) = client.sync(&SyncRequest {
        v: 1,
        ..SyncRequest::default()
    });
    assert_eq!((a.outcome, a.status), (Outcome::Unreachable, 0));
    assert_eq!(f.hub.count("/api/companion/sync"), 0);
    assert_eq!(client.unlink().outcome, Outcome::Unreachable);
    assert_eq!(f.hub.count("/api/companion/unlink"), 0);
}
