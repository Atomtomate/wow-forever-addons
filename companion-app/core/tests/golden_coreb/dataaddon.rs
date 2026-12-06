//! `dataaddon` against the Go vectors.

use super::{read, show, sorted, vectors};
use forever_friends_core::dataaddon;
use forever_friends_core::pending_wire::{Roster, RosterChar, RosterMember};
use std::fs;
use std::path::PathBuf;

fn roster_from(json: &[u8]) -> (Roster, i64) {
    let v: serde_json::Value = serde_json::from_slice(json).unwrap();
    let written = v["written"].as_i64().unwrap();
    let members = v["members"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| RosterMember {
            name: m["name"].as_str().unwrap().to_string(),
            characters: m["characters"]
                .as_array()
                .unwrap()
                .iter()
                .map(|c| RosterChar {
                    name: c["name"].as_str().unwrap().to_string(),
                    class: c["class"].as_str().unwrap().to_string(),
                    level: c["level"].as_i64().unwrap(),
                    main: c["main"].as_bool().unwrap(),
                })
                .collect(),
        })
        .collect();
    (Roster { members }, written)
}

#[test]
fn quote_and_toc_match_go() {
    let mut all = Vec::new();
    for i in 0..=255u8 {
        all.push(i);
        all.push(b'1');
    }
    assert_eq!(
        dataaddon::quote_bytes(&all),
        read(&vectors().join("dataaddon/quote.want"))
    );
    assert_eq!(dataaddon::toc("16001"), read(&vectors().join("dataaddon/toc.want")));
    assert_eq!(
        dataaddon::toc("11508,11507"),
        read(&vectors().join("dataaddon/toc-list.want"))
    );
}

#[test]
fn render_matches_go() {
    let mut cases = 0;
    for p in sorted(&vectors().join("dataaddon/render")) {
        if p.to_string_lossy().ends_with(".roster.json") {
            let (roster, written) = roster_from(&read(&p));
            let want = read(&PathBuf::from(p.to_string_lossy().replace(".roster.json", ".Data.lua")));
            let got = dataaddon::render(&roster, written);
            assert_eq!(show(&got), show(&want), "{}", p.display());
            assert_eq!(got, want, "{}", p.display());
            cases += 1;
        }
    }
    assert!(cases >= 6, "only {cases} render cases found");
}

#[test]
fn write_matches_go() {
    let mut cases = 0;
    for dir in sorted(&vectors().join("dataaddon/write")) {
        let t = tempfile::tempdir().unwrap();
        let old = dir.join("old.Data.lua");
        if old.exists() {
            fs::write(t.path().join("Data.lua"), read(&old)).unwrap();
        }
        let before = fs::read(t.path().join("Data.lua")).ok();
        let (roster, _) = roster_from(&read(&dir.join("roster.json")));
        let now: i64 = String::from_utf8(read(&dir.join("now")))
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        dataaddon::write(t.path(), &roster, "16001", now).unwrap();
        let data = read(&t.path().join("Data.lua"));
        assert_eq!(
            show(&data),
            show(&read(&dir.join("want.Data.lua"))),
            "{}",
            dir.display()
        );
        assert_eq!(data, read(&dir.join("want.Data.lua")), "{}", dir.display());
        assert_eq!(
            read(&t.path().join("ForeverFriendsData.toc")),
            read(&dir.join("want.toc")),
            "{}",
            dir.display()
        );
        let changed = before.as_deref() != Some(data.as_slice());
        assert_eq!(
            format!("{changed}\n").into_bytes(),
            read(&dir.join("want.changed")),
            "{}",
            dir.display()
        );
        cases += 1;
    }
    assert!(cases >= 12, "only {cases} write cases found");
}
