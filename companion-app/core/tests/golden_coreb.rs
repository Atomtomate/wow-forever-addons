//! Byte-for-byte comparison with the Go program, on the vectors under `tests/golden/coreb`
//! (written by `companion/cmd/golden-coreb`, see `make golden-coreb`). Every test reproduces
//! the output of the Go package with the Rust code and compares bytes.

#[path = "golden_coreb/canon.rs"]
mod canon;
#[path = "golden_coreb/dataaddon.rs"]
mod dataaddon;
#[path = "golden_coreb/gamefind.rs"]
mod gamefind;
#[path = "golden_coreb/install.rs"]
mod install;

use std::fs;
use std::path::{Path, PathBuf};

fn vectors() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/coreb")
}

/// The entries of a folder, sorted by name.
fn sorted(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    v.sort();
    v
}

fn read(p: &Path) -> Vec<u8> {
    fs::read(p).unwrap()
}

fn show(b: &[u8]) -> String {
    String::from_utf8_lossy(b).chars().take(300).collect()
}

#[test]
fn savedvars_read_matches_go() {
    let mut cases = 0;
    for dir in sorted(&vectors().join("savedvars/read")) {
        let got = canon::snapshot(&forever_friends_core::savedvars::read(&dir.join("tree")));
        let want = read(&dir.join("want"));
        assert_eq!(show(got.as_bytes()), show(&want), "{}", dir.display());
        assert_eq!(got.as_bytes(), want.as_slice(), "{}", dir.display());
        cases += 1;
    }
    assert!(cases >= 25, "only {cases} read cases found");
}

#[test]
fn savedvars_parse_matches_go() {
    let mut cases = 0;
    for p in sorted(&vectors().join("savedvars/parse")) {
        if p.extension().is_some_and(|e| e == "lua") {
            let got = canon::top(&read(&p));
            let want = read(&p.with_extension("want"));
            assert_eq!(show(got.as_bytes()), show(&want), "{}", p.display());
            assert_eq!(got.as_bytes(), want.as_slice(), "{}", p.display());
            cases += 1;
        }
    }
    assert!(cases >= 80, "only {cases} parse cases found");
}
