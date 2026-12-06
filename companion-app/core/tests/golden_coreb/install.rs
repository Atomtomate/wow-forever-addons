//! `install`'s parsing, version order and decisions against the Go vectors.

use super::canon::qs;
use super::{read, show, sorted, vectors};
use forever_friends_core::install::{self, AddonSource, InstallError, TocError};
use forever_friends_core::pathx::clean_slash;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

struct MapSource(BTreeMap<String, Vec<u8>>);

impl AddonSource for MapSource {
    fn read(&self, name: &str) -> Option<Vec<u8>> {
        self.0.get(name).cloned()
    }
}

fn lines(p: &Path) -> Vec<String> {
    String::from_utf8(read(p))
        .unwrap()
        .lines()
        .map(str::to_string)
        .collect()
}

#[test]
fn toc_matches_go() {
    let mut cases = 0;
    for p in sorted(&vectors().join("install/toc")) {
        if p.extension().is_some_and(|e| e == "toc") {
            let got = match install::parse_toc(&read(&p)) {
                Ok(t) => {
                    let files: Vec<String> = t.files.iter().map(|f| qs(f.as_bytes())).collect();
                    format!(
                        "{{\"version\":{},\"interface\":{},\"files\":[{}]}}\n",
                        qs(t.version.as_bytes()),
                        qs(t.interface.as_bytes()),
                        files.join(",")
                    )
                }
                Err(TocError::FileName(_)) => "{\"error\":\"name\"}\n".to_string(),
                Err(TocError::NoVersionOrInterface) => "{\"error\":\"fields\"}\n".to_string(),
            };
            let want = read(&p.with_extension("want"));
            assert_eq!(show(got.as_bytes()), show(&want), "{}", p.display());
            assert_eq!(got.as_bytes(), want.as_slice(), "{}", p.display());
            cases += 1;
        }
    }
    assert!(cases >= 20, "only {cases} toc cases found");
}

#[test]
fn versions_match_go() {
    let rows = lines(&vectors().join("install/versions.want"));
    assert!(rows.len() >= 20);
    for row in rows {
        let f: Vec<&str> = row.split('\t').collect();
        let got = install::compare_versions(f[0], f[1]) as i32;
        assert_eq!(got.to_string(), f[2], "{row:?}");
    }
}

#[test]
fn path_clean_matches_go() {
    let rows = String::from_utf8(read(&vectors().join("install/clean.want"))).unwrap();
    let mut n = 0;
    for row in rows.split('\n').filter(|r| !r.is_empty()) {
        let (input, want) = row.split_once('\t').unwrap();
        assert_eq!(clean_slash(input), want, "{row:?}");
        n += 1;
    }
    assert!(n >= 30);
}

/// The list of files and links below `root` as `[path,content]`, sorted, a link as `@link`.
fn dump(root: &Path) -> String {
    fn walk(root: &Path, dir: &Path, items: &mut Vec<String>) {
        for e in fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            let rel = p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
            let md = fs::symlink_metadata(&p).unwrap();
            if md.file_type().is_symlink() {
                items.push(format!("[{},{}]", qs(rel.as_bytes()), qs(b"@link")));
            } else if md.is_dir() {
                walk(root, &p, items);
            } else {
                items.push(format!("[{},{}]", qs(rel.as_bytes()), qs(&fs::read(&p).unwrap())));
            }
        }
    }
    let mut items = Vec::new();
    walk(root, root, &mut items);
    items.sort();
    format!("[{}]", items.join(","))
}

#[test]
fn install_states_match_go() {
    let mut cases = 0;
    for dir in sorted(&vectors().join("install/state")) {
        let spec: serde_json::Value = serde_json::from_slice(&read(&dir.join("spec.json"))).unwrap();
        let before = spec["before"].as_array().cloned().unwrap_or_default();
        if !cfg!(unix) && before.iter().any(|e| e["link"].as_bool() == Some(true)) {
            continue; // a symlink needs a privilege on Windows; the junction test covers it there
        }
        let root = tempfile::tempdir().unwrap();
        let addons = root.path().join("addons");
        let checkout = root.path().join("checkout");
        fs::create_dir_all(&addons).unwrap();
        fs::create_dir_all(&checkout).unwrap();
        fs::write(checkout.join("Core.lua"), "dev").unwrap();
        for en in &before {
            let p = addons.join(en["path"].as_str().unwrap());
            if en["link"].as_bool() == Some(true) {
                #[cfg(unix)]
                std::os::unix::fs::symlink(&checkout, &p).unwrap();
            } else if en["dir"].as_bool() == Some(true) {
                fs::create_dir_all(&p).unwrap();
            } else {
                fs::create_dir_all(p.parent().unwrap()).unwrap();
                fs::write(&p, en["content"].as_str().unwrap_or("")).unwrap();
            }
        }
        let mut files: BTreeMap<String, Vec<u8>> = spec["files"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.as_str().unwrap().as_bytes().to_vec()))
            .collect();
        files.insert(
            "ForeverFriends.toc".to_string(),
            spec["toc"].as_str().unwrap().as_bytes().to_vec(),
        );
        let src = MapSource(files);
        let answer = spec["confirm"].as_bool();
        let mut ask = |_: &str| answer.unwrap_or(false);
        let confirm: Option<&mut dyn FnMut(&str) -> bool> = if answer.is_some() { Some(&mut ask) } else { None };
        let (action, version, kind) = match install::install(&src, &addons, false, confirm) {
            Ok(r) => (r.action.as_str().to_string(), r.version, ""),
            Err(e) => (String::new(), String::new(), e.kind()),
        };
        let got = format!(
            "{{\"action\":{},\"version\":{},\"error\":{},\"after\":{}}}\n",
            qs(action.as_bytes()),
            qs(version.as_bytes()),
            qs(kind.as_bytes()),
            dump(root.path())
        );
        let want = read(&dir.join("want.json"));
        assert_eq!(show(got.as_bytes()), show(&want), "{}", dir.display());
        assert_eq!(got.as_bytes(), want.as_slice(), "{}", dir.display());
        cases += 1;
    }
    assert!(cases >= 20, "only {cases} install cases found");
}

#[test]
fn error_kinds_are_the_ones_the_vectors_name() {
    assert_eq!(InstallError::Foreign.kind(), "foreign");
}
