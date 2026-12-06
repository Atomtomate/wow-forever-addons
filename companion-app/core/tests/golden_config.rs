//! `config`, the key file and `app_log` against the files the Go program wrote.
mod common;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use common::{StepClock, cases, contract_key, contract_seed, golden, s};
use forever_friends_core::app_log::{self, Logger};
use forever_friends_core::clock::format_utc;
use forever_friends_core::config::{self, Config, ConfigDir, State};
use forever_friends_core::key::DeviceKey;
use serde_json::Value;
use std::sync::Arc;

fn dir() -> (tempfile::TempDir, ConfigDir) {
    let t = tempfile::tempdir().expect("temp dir");
    let d = ConfigDir::new(t.path().join("cfg"));
    (t, d)
}

#[test]
fn saved_files_match_go_byte_for_byte() {
    let all = cases("config/cases.json");
    assert!(all.len() >= 9);
    for c in all {
        let name = s(&c, "name");
        let (_t, d) = dir();
        let file = match s(&c, "kind") {
            "config" => {
                let v: Config = serde_json::from_value(c["input"].clone()).expect("input");
                d.save(v).expect("saves");
                config::CONFIG_FILE
            }
            _ => {
                let v: State = serde_json::from_value(c["input"].clone()).expect("input");
                d.open_store().expect("opens").update(|st| *st = v).expect("updates");
                config::STATE_FILE
            }
        };
        let got = std::fs::read(d.path(file)).expect("written");
        assert_eq!(
            String::from_utf8_lossy(&got),
            String::from_utf8_lossy(&golden(&format!("config/{name}.json"))),
            "case {name}"
        );
        assert_eq!(got, golden(&format!("config/{name}.json")), "case {name}");
    }
}

#[test]
fn loading_odd_files_matches_go() {
    let all = cases("config/load.json");
    assert!(all.len() >= 70);
    for c in all {
        let (_t, d) = dir();
        std::fs::create_dir_all(d.path("")).expect("folder");
        let kind = s(&c, "kind");
        let name = s(&c, "name");
        let file = if kind == "config" {
            config::CONFIG_FILE
        } else {
            config::STATE_FILE
        };
        if let Some(b64) = c.get("file_b64").and_then(Value::as_str) {
            std::fs::write(d.path(file), STANDARD.decode(b64).expect("b64")).expect("writes");
        }
        let got: Result<Value, String> = if kind == "config" {
            d.load()
                .map(|x| serde_json::to_value(x).expect("value"))
                .map_err(|e| e.to_string())
        } else {
            d.open_store()
                .map(|x| serde_json::to_value(x.snapshot()).expect("value"))
                .map_err(|e| e.to_string())
        };
        if c["ok"].as_bool().expect("ok") {
            assert_eq!(got.as_ref().expect(name), &c["value"], "{kind} {name}");
        } else {
            assert!(got.is_err(), "{kind} {name} accepted: {got:?}");
        }
    }
}

#[test]
fn key_file_is_what_go_writes_and_what_go_reads() {
    // docs: the Go generator checks that Go loads the committed `device.key` with this seed; this
    // test checks that Rust writes exactly those bytes, so Go reads what Rust writes.
    let (_t, d) = dir();
    d.save_key(&contract_key()).expect("saves");
    assert_eq!(
        std::fs::read(d.path(config::KEY_FILE)).expect("file"),
        golden("config/device.key")
    );
    assert_eq!(d.load_key().expect("loads").seed(), contract_seed());
}

#[test]
fn key_loading_matches_go() {
    let all = cases("config/key_load.json");
    assert!(all.len() >= 15);
    for c in all {
        let name = s(&c, "name");
        let got = DeviceKey::from_pem(s(&c, "pem"));
        if c["ok"].as_bool().expect("ok") {
            let key = got.unwrap_or_else(|e| panic!("{name}: {e}"));
            let seed: String = key.seed().iter().map(|b| format!("{b:02x}")).collect();
            assert_eq!(seed, s(&c, "seed_hex"), "{name}");
        } else {
            assert!(got.is_err(), "{name} accepted");
        }
    }
}

#[test]
fn log_files_match_go() {
    let all = cases("log/cases.json");
    assert!(all.len() >= 7);
    for c in all {
        let name = s(&c, "name");
        let t = tempfile::tempdir().expect("temp dir");
        let path = t.path().join("companion.log");
        if let Some(p) = c.get("preseed").and_then(Value::as_str) {
            std::fs::write(&path, p).expect("preseed");
        }
        let clock = Arc::new(StepClock::new(
            c["clock_start"].as_i64().expect("start"),
            c["clock_step"].as_i64().expect("step"),
        ));
        let l = Logger::new(path.clone(), c["max"].as_u64().expect("max"), clock);
        for line in c["lines"].as_array().expect("lines") {
            l.log(format_args!("{}", line.as_str().expect("line")));
        }
        assert_eq!(
            std::fs::read(&path).expect("current"),
            golden(&format!("log/{name}.log")),
            "{name}"
        );
        let old = &app_log::files(&path)[1];
        if c["has_old"].as_bool().expect("has_old") {
            assert_eq!(
                std::fs::read(old).expect("old"),
                golden(&format!("log/{name}.log.1")),
                "{name}"
            );
        } else {
            assert!(!old.exists(), "{name}: unexpected rotation");
        }
    }
}

#[test]
fn log_stamps_match_go() {
    for c in cases("log/format.json") {
        assert_eq!(format_utc(c["unix"].as_i64().expect("unix")), s(&c, "text"));
    }
}
