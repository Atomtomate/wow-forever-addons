//! The whole path against the in-process hub: link, signed sync, conflict, removal, and what the
//! log may hold.
mod common;

use common::{Fixture, ORIGIN, USER_AGENT};
use forever_friends_core::app_log::Logger;
use forever_friends_core::hub::{Client, Outcome};
use forever_friends_core::link;
use forever_friends_core::wire::{Character, SyncRequest};

#[test]
fn link_sync_conflict_remove() {
    let f = Fixture::new();
    let p = link::start(&f.env(), &f.dir, &f.store, ORIGIN, "pc").expect("starts");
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
    let log_path = f.tmp.path().join("companion.log");
    let log = Logger::new(log_path.clone(), 10_000, f.clock.clone());
    log.log(format_args!("linking with a code of {} characters", p.code.len()));
    f.hub.approve(&p.code, "Anna");
    assert_eq!(link::wait(&f.env(), &client, &f.dir, &p).expect("approved"), "Anna");

    let req = SyncRequest {
        v: 1,
        characters: vec![Character {
            name: "T".into(),
            realm: "Forever".into(),
            class: "SHAMAN".into(),
            level: 5,
            seen: 1,
            ..Character::default()
        }],
        ..SyncRequest::default()
    };
    let (_, a) = client.sync(&req);
    assert_eq!(a.outcome, Outcome::Ok);
    assert_eq!(f.hub.sync_bodies().len(), 1);

    // the hub is ahead of us: the client adopts its number and retries once
    f.hub.set_last_seq(&cfg.device, 50);
    let (_, a) = client.sync(&req);
    assert_eq!(a.outcome, Outcome::Ok);
    assert_eq!(f.store.snapshot().seq, 51);

    f.hub.remove(&cfg.device);
    let (_, a) = client.sync(&req);
    assert_eq!(a.outcome, Outcome::Unlinked);

    let log_text = std::fs::read_to_string(&log_path).expect("log");
    assert!(!log_text.contains(&p.code));
    assert!(!log_text.contains(&key.public_b64()));
}
