//! The whole path against the in-process hub: link, signed sync, conflict, removal. (Nothing in
//! the core writes to the log: the callers do, so there is nothing of the core's to assert on it.)
mod common;

use common::{Fixture, ORIGIN, USER_AGENT};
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
}
