//! Tests of `install` that the Go package had, plus the ones it did not (a junction, a folder
//! that cannot be written, a tree in other casing). The comparison with Go's decisions is
//! `tests/golden_coreb.rs`.

use super::*;
use std::cmp::Ordering;
use std::collections::BTreeMap;

struct MapSource(BTreeMap<String, Vec<u8>>);

impl AddonSource for MapSource {
    fn read(&self, name: &str) -> Option<Vec<u8>> {
        self.0.get(name).cloned()
    }
}

fn addon(version: &str, files: &[(&str, &str)]) -> MapSource {
    let mut toc =
        format!("## Interface: 16001\n## Version: {version}\n## OptionalDeps: ForeverFriendsData\n# comment\n");
    let mut m = BTreeMap::new();
    for (n, c) in files {
        toc += &format!("{n}\n");
        m.insert((*n).to_string(), c.as_bytes().to_vec());
    }
    m.insert("ForeverFriends.toc".to_string(), toc.into_bytes());
    MapSource(m)
}

fn text(p: &Path) -> String {
    fs::read_to_string(p).unwrap()
}

fn put(root: &Path, rel: &str, content: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, content).unwrap();
}

fn go(src: &MapSource, dir: &Path) -> Result<Report, InstallError> {
    install(src, dir, false, None)
}

#[test]
fn toc_parse_and_refusals() {
    let toc = parse_toc(b"## Interface: 16001\r\n## Version: 0.1.0\r\n\r\nCore.lua\r\nsub\\Pack.lua\r\n").unwrap();
    assert_eq!((toc.version.as_str(), toc.interface.as_str()), ("0.1.0", "16001"));
    assert_eq!(toc.files, vec!["Core.lua", "sub/Pack.lua"]);
    for bad in ["../x.lua", "/abs.lua", "C:\\x.lua", "a/../../x.lua", ".", "a/.."] {
        let src = format!("## Interface: 1\n## Version: 1\n{bad}\n");
        assert!(
            matches!(parse_toc(src.as_bytes()), Err(TocError::FileName(_))),
            "{bad:?} accepted"
        );
    }
    assert_eq!(parse_toc(b"Core.lua\n"), Err(TocError::NoVersionOrInterface));
}

#[test]
fn version_compare() {
    for (a, b, want) in [
        ("0.1.0", "0.1.0", Ordering::Equal),
        ("0.1.0", "0.2", Ordering::Less),
        ("0.10.0", "0.9.9", Ordering::Greater),
        ("1.0", "1.0.0", Ordering::Equal),
        ("0.1.0-dev", "0.1.0", Ordering::Equal),
        ("2", "10", Ordering::Less),
        ("", "0", Ordering::Equal),
        ("x", "1", Ordering::Less),
        // Go's Atoi clamps what does not fit in 64 bits; both of these read as the largest.
        ("99999999999999999999", "99999999999999999998", Ordering::Equal),
        ("99999999999999999999", "9223372036854775807", Ordering::Equal),
        ("9223372036854775806", "99999999999999999999", Ordering::Less),
    ] {
        assert_eq!(compare_versions(a, b), want, "{a} {b}");
    }
}

#[test]
fn fresh_install() {
    let t = tempfile::tempdir().unwrap();
    let rep = go(&addon("0.1.0", &[("Core.lua", "a"), ("Pack.lua", "b")]), t.path()).unwrap();
    assert_eq!((rep.action, rep.version.as_str()), (Action::Installed, "0.1.0"));
    assert_eq!(text(&t.path().join("ForeverFriends/Core.lua")), "a");
    assert!(text(&t.path().join("ForeverFriends/ForeverFriends.toc")).contains("Core.lua"));
    for e in fs::read_dir(t.path().join("ForeverFriends")).unwrap() {
        assert!(!e.unwrap().file_name().to_string_lossy().ends_with(".tmp"), "temp left");
    }
}

/// The .toc is written last: an update that fails part way still shows the old version, so the
/// next run repairs it instead of believing it is current.
#[test]
fn toc_written_last_so_a_failed_update_keeps_the_old_version() {
    let t = tempfile::tempdir().unwrap();
    go(&addon("0.1.0", &[("Core.lua", "old")]), t.path()).unwrap();
    let mut next = addon("0.2.0", &[("Core.lua", "new")]);
    next.0
        .get_mut("ForeverFriends.toc")
        .unwrap()
        .extend_from_slice(b"Missing.lua\n");
    let err = go(&next, t.path()).unwrap_err();
    assert!(
        matches!(err, InstallError::MissingFile(ref n) if n == "Missing.lua"),
        "{err}"
    );
    assert!(text(&t.path().join("ForeverFriends/ForeverFriends.toc")).contains("Version: 0.1.0"));
}

#[test]
fn an_interrupted_first_install_is_finished_not_treated_as_foreign() {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "ForeverFriends/Core.lua", "half");
    put(t.path(), "ForeverFriends/Pack.lua.tmp", "x");
    let rep = go(&addon("0.1.0", &[("Core.lua", "a"), ("Pack.lua", "b")]), t.path()).unwrap();
    assert_eq!(rep.action, Action::Installed);
    assert_eq!(text(&t.path().join("ForeverFriends/Core.lua")), "a");
}

#[test]
fn older_replaced_stale_removed_others_kept() {
    let t = tempfile::tempdir().unwrap();
    go(&addon("0.1.0", &[("Core.lua", "a"), ("Old.lua", "x")]), t.path()).unwrap();
    put(t.path(), "ForeverFriends/notes.txt", "mine");
    let rep = go(&addon("0.2.0", &[("Core.lua", "a2")]), t.path()).unwrap();
    assert_eq!(rep.action, Action::Updated);
    assert_eq!(text(&t.path().join("ForeverFriends/Core.lua")), "a2");
    assert!(!t.path().join("ForeverFriends/Old.lua").exists(), "stale file kept");
    assert_eq!(text(&t.path().join("ForeverFriends/notes.txt")), "mine");
}

#[test]
fn same_repaired_then_current() {
    let t = tempfile::tempdir().unwrap();
    let src = addon("0.1.0", &[("Core.lua", "a")]);
    go(&src, t.path()).unwrap();
    assert_eq!(go(&src, t.path()).unwrap().action, Action::Current);
    put(t.path(), "ForeverFriends/Core.lua", "edited");
    assert_eq!(go(&src, t.path()).unwrap().action, Action::Repaired);
    assert_eq!(text(&t.path().join("ForeverFriends/Core.lua")), "a");
}

#[test]
fn newer_left_alone() {
    let t = tempfile::tempdir().unwrap();
    go(&addon("0.3.0", &[("Core.lua", "new")]), t.path()).unwrap();
    let rep = go(&addon("0.1.0", &[("Core.lua", "old")]), t.path()).unwrap();
    assert_eq!((rep.action, rep.version.as_str()), (Action::LeftNewer, "0.3.0"));
    assert_eq!(text(&t.path().join("ForeverFriends/Core.lua")), "new");
}

#[cfg(unix)]
#[test]
fn link_left_alone() {
    let (dir, checkout) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    put(checkout.path(), "Core.lua", "dev");
    std::os::unix::fs::symlink(checkout.path(), dir.path().join("ForeverFriends")).unwrap();
    let rep = go(&addon("0.1.0", &[("Core.lua", "a")]), dir.path()).unwrap();
    assert_eq!(rep.action, Action::LeftLinked);
    assert_eq!(text(&checkout.path().join("Core.lua")), "dev");
    assert!(
        !checkout.path().join("ForeverFriends.toc").exists(),
        "wrote through the link"
    );
    let out = remove(dir.path(), false, &["ForeverFriends"]);
    assert_eq!(out.len(), 1);
    assert!(out[0].contains("link"), "{out:?}");
    assert!(checkout.path().exists(), "checkout gone");
}

/// New: Go skipped this one. `mklink /J` needs no privilege, so it runs on the Windows runner;
/// the same check on a member's PC is in `companion-app/README.md`.
#[cfg(windows)]
#[test]
fn junction_left_alone() {
    let (dir, checkout) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    put(checkout.path(), "Core.lua", "dev");
    let link = dir.path().join("ForeverFriends");
    let made = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(&link)
        .arg(checkout.path())
        .output()
        .unwrap();
    assert!(made.status.success(), "{made:?}");
    assert!(is_link(&link, true));
    let rep = install(&addon("0.1.0", &[("Core.lua", "a")]), dir.path(), true, None).unwrap();
    assert_eq!(rep.action, Action::LeftLinked);
    assert_eq!(text(&checkout.path().join("Core.lua")), "dev");
    assert!(
        !checkout.path().join("ForeverFriends.toc").exists(),
        "wrote through the junction"
    );
    let out = remove(dir.path(), true, &["ForeverFriends"]);
    assert!(out[0].contains("link"), "{out:?}");
    assert!(checkout.path().join("Core.lua").exists(), "checkout gone");
}

#[test]
fn a_plain_folder_is_not_a_link() {
    let t = tempfile::tempdir().unwrap();
    fs::create_dir(t.path().join("ForeverFriends")).unwrap();
    assert!(!is_link(&t.path().join("ForeverFriends"), false));
    assert!(!is_link(&t.path().join("ForeverFriends"), true));
    assert!(!is_link(&t.path().join("missing"), false));
}

#[test]
fn foreign_folder() {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "ForeverFriends/other.lua", "x");
    let src = addon("0.1.0", &[("Core.lua", "a")]);
    assert!(matches!(go(&src, t.path()), Err(InstallError::Foreign)));
    let mut asked = Vec::new();
    let mut no = |q: &str| {
        asked.push(q.to_string());
        false
    };
    let rep = install(&src, t.path(), false, Some(&mut no)).unwrap();
    assert_eq!(rep.action, Action::LeftForeign);
    assert!(asked[0].contains("holds something that is not this addon"), "{asked:?}");
    let mut yes = |_: &str| true;
    assert_eq!(
        install(&src, t.path(), false, Some(&mut yes)).unwrap().action,
        Action::Updated
    );
}

#[test]
fn listed_file_missing_from_build() {
    let mut m = BTreeMap::new();
    m.insert(
        "ForeverFriends.toc".to_string(),
        b"## Interface: 1\n## Version: 1\nGone.lua\n".to_vec(),
    );
    let t = tempfile::tempdir().unwrap();
    assert!(matches!(go(&MapSource(m), t.path()), Err(InstallError::MissingFile(_))));
}

#[test]
fn no_toc_at_all_is_an_error() {
    let t = tempfile::tempdir().unwrap();
    assert!(matches!(
        go(&MapSource(BTreeMap::new()), t.path()),
        Err(InstallError::NoToc)
    ));
}

#[test]
fn remove_only_named_folders() {
    let t = tempfile::tempdir().unwrap();
    fs::create_dir_all(t.path().join("ForeverFriends")).unwrap();
    fs::create_dir_all(t.path().join("Other")).unwrap();
    let out = remove(
        t.path(),
        false,
        &["ForeverFriends", "ForeverFriendsData", "../x", "", ".", "..", "a/b"],
    );
    assert_eq!(out, vec!["ForeverFriends: removed".to_string()]);
    assert!(t.path().join("Other").exists(), "removed another addon");
    assert!(!t.path().join("ForeverFriends").exists());
}

#[test]
fn subfolders_are_kept_by_the_stale_sweep() {
    // Faithful to Go: only the folder's own entries are swept, so a stale file in a subfolder
    // stays, and an entry at the top is compared by name with the listed paths.
    let t = tempfile::tempdir().unwrap();
    go(&addon("0.1.0", &[("sub/Pack.lua", "p"), ("Core.lua", "c")]), t.path()).unwrap();
    put(t.path(), "ForeverFriends/sub/Gone.lua", "x");
    put(t.path(), "ForeverFriends/Pack.lua", "stray");
    let rep = go(&addon("0.2.0", &[("sub/Pack.lua", "p"), ("Core.lua", "c")]), t.path()).unwrap();
    assert_eq!(rep.action, Action::Updated);
    assert!(t.path().join("ForeverFriends/sub/Gone.lua").exists());
    assert!(!t.path().join("ForeverFriends/Pack.lua").exists());
}

#[test]
fn a_folder_in_other_casing_is_the_addon_folder() {
    let t = tempfile::tempdir().unwrap();
    let addons = t.path().join("interface/addons");
    put(&addons, "foreverfriends/Core.lua", "old");
    put(
        &addons,
        "foreverfriends/ForeverFriends.toc",
        "## Interface: 16001\n## Version: 0.0.1\nCore.lua\n",
    );
    let rep = go(&addon("0.1.0", &[("Core.lua", "new")]), &addons).unwrap();
    assert_eq!(rep.action, Action::Updated);
    assert_eq!(text(&addons.join("foreverfriends/Core.lua")), "new");
    let entries: Vec<_> = fs::read_dir(&addons).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(
        entries,
        vec![std::ffi::OsString::from("foreverfriends")],
        "a second folder was made"
    );
}

#[test]
fn addons_dir_follows_the_games_casing_and_ensure_creates_the_rest() {
    let t = tempfile::tempdir().unwrap();
    fs::create_dir_all(t.path().join("interface")).unwrap();
    assert_eq!(addons_dir(t.path()), t.path().join("interface/AddOns"));
    assert!(
        !t.path().join("interface/AddOns").exists(),
        "addons_dir creates nothing"
    );
    assert_eq!(ensure_addons_dir(t.path()).unwrap(), t.path().join("interface/AddOns"));
    assert!(t.path().join("interface/AddOns").is_dir());
    let u = tempfile::tempdir().unwrap();
    assert_eq!(ensure_addons_dir(u.path()).unwrap(), u.path().join("Interface/AddOns"));
    assert_eq!(addons_dir(u.path()), u.path().join("Interface/AddOns"));
}

#[cfg(unix)]
#[test]
fn an_addons_folder_that_cannot_be_written_is_an_error() {
    use std::os::unix::fs::PermissionsExt;
    let t = tempfile::tempdir().unwrap();
    fs::set_permissions(t.path(), fs::Permissions::from_mode(0o555)).unwrap();
    let writable = fs::File::create(t.path().join("probe")).is_ok();
    let result = go(&addon("0.1.0", &[("Core.lua", "a")]), t.path());
    fs::set_permissions(t.path(), fs::Permissions::from_mode(0o755)).unwrap();
    if !writable {
        assert!(matches!(result, Err(InstallError::Io(_))), "{result:?}");
        assert!(!t.path().join("ForeverFriends").exists());
    }
}
