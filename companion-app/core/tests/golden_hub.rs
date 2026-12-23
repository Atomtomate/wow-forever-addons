//! `hub`: signing, origin rules, answer reduction and recorded exchanges against the vectors
//! from the Go program.
mod common;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use common::{DEVICE, MemSeq, ORIGIN, OneShot, Scripted, USER_AGENT, cases, contract_key, golden, s, table};
use forever_friends_core::hub::{self, Client, Outcome, parse_origin};
use forever_friends_core::transport::Transport;
use forever_friends_core::wire::{self, Character, SyncRequest};
use serde_json::Value;

#[test]
fn signing_vectors() {
    let t = table("hub/signing.json");
    let key = contract_key();
    assert_eq!(key.public_b64(), s(&t, "public_b64"));
    let vectors = t["vectors"].as_array().expect("vectors");
    assert!(vectors.len() >= 10);
    for v in vectors {
        let body = STANDARD.decode(s(v, "body_b64")).expect("body");
        let seq = v["seq"].as_u64().expect("seq");
        let string = hub::signing_string(s(v, "method"), s(v, "path"), s(v, "device"), seq, &body);
        assert_eq!(String::from_utf8(string).expect("utf8"), s(v, "signing_string"));
        assert_eq!(
            hub::sign(&key, s(v, "method"), s(v, "path"), s(v, "device"), seq, &body),
            s(v, "signature")
        );
    }
}

#[test]
fn origin_rules() {
    let all = cases("hub/origin.json");
    assert!(all.len() >= 80);
    for c in all {
        let input = s(&c, "input");
        let got = parse_origin(input);
        if c.get("stricter").and_then(Value::as_bool) == Some(true) {
            assert!(got.is_err(), "{input:?} must be refused (stricter than Go)");
        } else if let Some(origin) = c.get("origin").and_then(Value::as_str) {
            assert_eq!(got.as_deref(), Ok(origin), "{input:?}");
        } else {
            let err = got.expect_err(input);
            assert_eq!(err.to_string(), s(&c, "err"), "{input:?}");
        }
    }
}

fn outcome_name(o: Outcome) -> &'static str {
    match o {
        Outcome::Ok => "ok",
        Outcome::Rejected => "rejected",
        Outcome::Unlinked => "unlinked",
        Outcome::Throttled => "throttled",
        Outcome::Unreachable => "unreachable",
    }
}

#[test]
fn answers_reduce_as_go_does() {
    let key = contract_key();
    let all = cases("hub/answers.json");
    assert!(all.len() >= 300);
    for c in all {
        let status = u16::try_from(c["status"].as_u64().expect("status")).expect("status");
        let body = s(&c, "body");
        let transport = OneShot::answer(status, body);
        let seq = MemSeq::default();
        let client = Client {
            origin: ORIGIN,
            device: DEVICE,
            key: &key,
            seq: &seq,
            transport: &transport,
            user_agent: USER_AGENT,
        };
        let want = &c["expect"];
        let what = format!("{} {status} {body:?}", s(&c, "call"));
        let answer = match s(&c, "call") {
            "unlink" => client.unlink(),
            "status" => {
                let (st, a) = client.link_status();
                if a.outcome == Outcome::Ok {
                    assert_eq!(st.linked, want["linked"].as_bool().unwrap_or(false), "{what}");
                    assert_eq!(st.member, want["member"].as_str().unwrap_or(""), "{what}");
                }
                a
            }
            "sync" => {
                let (r, a) = client.sync(&SyncRequest {
                    v: 1,
                    ..SyncRequest::default()
                });
                if a.outcome == Outcome::Ok {
                    assert_eq!(r.roster_etag, want["etag"].as_str().unwrap_or(""), "{what}");
                    assert_eq!(
                        r.roster.as_ref().map(|x| x.members.len() as u64),
                        want["roster_members"].as_u64(),
                        "{what}"
                    );
                }
                a
            }
            "start_link" => {
                let (r, a) = hub::start_link(&transport, ORIGIN, USER_AGENT, "pc", &key.public_b64(), "");
                if a.outcome == Outcome::Ok {
                    assert_eq!(r.device, s(want, "device"), "{what}");
                    assert_eq!(r.user_code, s(want, "user_code"), "{what}");
                    assert_eq!(r.expires_in, want["expires_in"].as_i64().unwrap_or(0), "{what}");
                    assert_eq!(r.interval, want["interval"].as_i64().unwrap_or(0), "{what}");
                }
                a
            }
            other => panic!("call {other}"),
        };
        assert_eq!(outcome_name(answer.outcome), s(want, "outcome"), "{what}");
        assert_eq!(
            u64::from(answer.status),
            want["status"].as_u64().expect("status"),
            "{what}"
        );
        assert_eq!(answer.error, s(want, "error"), "{what}");
    }
}

fn steps(name: &str) -> Vec<Value> {
    let v: Value = serde_json::from_slice(&golden(&format!("hub/exchange_{name}.json"))).expect("json");
    v["cases"].as_array().expect("steps").clone()
}

struct Parts {
    transport: Scripted,
    seq: MemSeq,
    key: forever_friends_core::key::DeviceKey,
}

impl Parts {
    fn new(name: &str) -> Self {
        Self {
            transport: Scripted::new(steps(name)),
            seq: MemSeq::default(),
            key: contract_key(),
        }
    }
    fn client<'a>(&'a self, device: &'a str, ua: &'a str) -> Client<'a> {
        Client {
            origin: ORIGIN,
            device,
            key: &self.key,
            seq: &self.seq,
            transport: &self.transport,
            user_agent: ua,
        }
    }
    fn start(&self, ua: &str, name: &str) -> String {
        let (r, a) = hub::start_link(&self.transport, ORIGIN, ua, name, &self.key.public_b64(), "");
        assert_eq!(a.outcome, Outcome::Ok, "{a:?}");
        r.device
    }
}

#[test]
fn exchange_link_and_sync() {
    let p = Parts::new("link_and_sync");
    let device = p.start(USER_AGENT, "JULIAN-PC");
    let c = p.client(&device, USER_AGENT);
    let (st, a) = c.link_status();
    assert!(a.outcome == Outcome::Ok && !st.linked);
    let (st, a) = c.link_status();
    assert!(a.outcome == Outcome::Ok && st.linked && st.member == "Anna");
    let (r, a) = c.sync(&SyncRequest {
        v: 1,
        game_running: true,
        characters: vec![Character {
            name: "T".into(),
            realm: "Forever".into(),
            class: "SHAMAN".into(),
            level: 23,
            seen: 1_763_000_000,
            ..Character::default()
        }],
        ..SyncRequest::default()
    });
    assert_eq!(a.outcome, Outcome::Ok);
    let roster = r.roster.expect("roster");
    assert_eq!(roster.members[0].characters[0].level, 23);
    let (r, a) = c.sync(&SyncRequest {
        v: 1,
        roster_etag: r.roster_etag,
        ..SyncRequest::default()
    });
    assert!(a.outcome == Outcome::Ok && r.roster.is_none());
    assert_eq!(c.unlink().outcome, Outcome::Ok);
    let (_, a) = c.sync(&SyncRequest {
        v: 1,
        ..SyncRequest::default()
    });
    assert_eq!(a.outcome, Outcome::Unlinked);
    assert!(p.transport.finished());
}

#[test]
fn exchange_conflict_recovery() {
    let p = Parts::new("conflict_recovery");
    let device = p.start(USER_AGENT, "pc");
    let (_, a) = p.client(&device, USER_AGENT).sync(&SyncRequest {
        v: 1,
        ..SyncRequest::default()
    });
    assert_eq!(a.outcome, Outcome::Ok);
    assert_eq!(p.seq.value(), 41);
    assert!(p.transport.finished());
}

#[test]
fn exchange_conflict_twice_and_unreadable() {
    for (name, spent) in [("conflict_twice", 3), ("conflict_unreadable", 1)] {
        let p = Parts::new(name);
        let device = p.start(USER_AGENT, "pc");
        let (_, a) = p.client(&device, USER_AGENT).sync(&SyncRequest {
            v: 1,
            ..SyncRequest::default()
        });
        assert_eq!(
            (a.outcome, a.status, a.error.as_str()),
            (Outcome::Unreachable, 409, "stale sequence")
        );
        assert_eq!(p.seq.value(), spent, "{name}");
        assert!(p.transport.finished(), "{name}");
    }
}

#[test]
fn exchange_without_user_agent_sends_none() {
    let p = Parts::new("no_user_agent");
    let device = p.start("", "pc");
    let (_, a) = p.client(&device, "").link_status();
    assert_eq!(a.outcome, Outcome::Ok);
    assert!(p.transport.finished());
}

#[test]
fn a_size_limit_applies_to_any_transport() {
    struct Big;
    impl Transport for Big {
        fn post(
            &self,
            _: &forever_friends_core::transport::Request<'_>,
        ) -> Result<forever_friends_core::transport::Response, forever_friends_core::transport::TransportError>
        {
            Ok(forever_friends_core::transport::Response {
                status: 200,
                body: vec![b' '; wire::MAX_ANSWER_BYTES + 1],
            })
        }
    }
    let key = contract_key();
    let seq = MemSeq::default();
    let c = Client {
        origin: ORIGIN,
        device: DEVICE,
        key: &key,
        seq: &seq,
        transport: &Big,
        user_agent: USER_AGENT,
    };
    let a = c.unlink();
    assert_eq!(
        (a.outcome, a.error.as_str()),
        (Outcome::Unreachable, "answer unreadable or too large")
    );
}
