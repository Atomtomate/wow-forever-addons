//! `wire`: bodies, the worst case and roster parsing against the vectors from the Go program.
mod common;

use common::{cases, s, strip_nulls, table};
use forever_friends_core::wire::{self, LinkRequest, SyncRequest, VersionOnly};
use serde_json::{Value, json};

fn roster_value(r: &wire::Roster) -> Value {
    Value::Array(
        r.members
            .iter()
            .map(|m| {
                json!({"name": m.name, "characters": m.characters.iter().map(|c| json!({
                    "name": c.name, "class": c.class, "level": c.level, "main": c.main
                })).collect::<Vec<_>>()})
            })
            .collect(),
    )
}

#[test]
fn bodies_match_go_byte_for_byte() {
    let all = cases("wire/bodies.json");
    assert!(all.len() >= 7);
    for c in all {
        let mut input = c["input"].clone();
        strip_nulls(&mut input);
        let got = match s(&c, "kind") {
            "sync" => wire::to_body(&serde_json::from_value::<SyncRequest>(input).expect("input")),
            "version_only" => wire::to_body(&serde_json::from_value::<VersionOnly>(input).expect("input")),
            "link_request" => wire::to_body(&serde_json::from_value::<LinkRequest>(input).expect("input")),
            k => panic!("kind {k}"),
        }
        .expect("serialises");
        assert_eq!(
            String::from_utf8(got).expect("utf8"),
            s(&c, "body"),
            "case {}",
            s(&c, "name")
        );
    }
}

#[test]
fn worst_case_has_the_length_go_measured() {
    let t = table("wire/worst_case.json");
    let skills = vec![
        wire::Skill {
            id: 999_999,
            rank: 300,
            max: 300
        };
        wire::MAX_SKILLS
    ];
    let x = "x".repeat(wire::MAX_FIELD_BYTES);
    let ch = wire::Character {
        name: x.clone(),
        realm: x.clone(),
        class: x.clone(),
        race: x,
        race_id: 1 << 31,
        level: 60,
        skills,
        seen: 1_763_000_000,
    };
    let req = SyncRequest {
        v: 1,
        characters: vec![ch; wire::MAX_CHARACTERS],
        ..SyncRequest::default()
    };
    let len = wire::to_body(&req).expect("serialises").len();
    assert_eq!(len as u64, t["len"].as_u64().expect("len"));
    assert_eq!(wire::MAX_BODY_BYTES as u64, t["limit"].as_u64().expect("limit"));
    assert!(len < wire::MAX_BODY_BYTES);
}

#[test]
fn roster_parsing_matches_go() {
    let all = cases("wire/roster.json");
    assert!(all.len() >= 20);
    for c in all {
        let name = s(&c, "name");
        let got = wire::parse_roster(s(&c, "input").as_bytes());
        if c["err"].as_bool().expect("err") {
            assert!(matches!(got, Err(wire::WireError::RosterShape)), "case {name}");
        } else {
            assert_eq!(roster_value(&got.expect(name)), c["roster"], "case {name}");
        }
    }
}
