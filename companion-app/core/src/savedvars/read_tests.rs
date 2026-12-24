//! Unit tests of `read`. The comparison with the golden vectors is `tests/golden_coreb.rs`.

use super::*;
use std::time::{Duration, SystemTime};

fn put(root: &Path, rel: &str, content: &str) -> PathBuf {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(&p, content).unwrap();
    p
}

fn account(name: &str) -> String {
    format!("WTF/Account/{name}/SavedVariables/ForeverFriends.lua")
}

fn db(body: &str) -> String {
    format!("ForeverFriendsDB = {{ version = 1, characters = {{ {body} }} }}")
}

fn ch(name: &str, realm: &str, seen: u64, extra: &str) -> String {
    format!(
        r#"["{name}-{realm}"] = {{ name = "{name}", realm = "{realm}", class = "SHAMAN", level = 20, seen = {seen}, {extra} }},"#
    )
}

fn set_mtime(p: &Path, secs: u64) {
    let f = fs::OpenOptions::new().write(true).open(p).unwrap();
    f.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(secs))
        .unwrap();
}

#[test]
fn merge_newer_seen_wins() {
    let t = tempfile::tempdir().unwrap();
    put(
        t.path(),
        &account("A"),
        &db(&(ch("Thrall", "R", 100, r#"race = "Orc""#) + &ch("OnlyA", "R", 50, ""))),
    );
    put(
        t.path(),
        &account("B"),
        &db(&ch("Thrall", "R", 200, r#"race = "Troll""#)),
    );
    let s = read(t.path());
    assert_eq!(s.files.len(), 2);
    assert!(s.files.iter().all(File::ok));
    assert_eq!(s.characters.len(), 2);
    assert_eq!(s.characters[0].race, "Troll");
    assert_eq!(s.characters[1].name, "OnlyA");
}

#[test]
fn upload_caps() {
    let t = tempfile::tempdir().unwrap();
    let mut body = String::new();
    for i in 0..51 {
        body += &ch(&format!("C{i:02}"), "R", 1000 + i, "");
    }
    body += &ch("TooLong", &"r".repeat(65), 9999, "");
    let skills: String = (0..41)
        .map(|i| format!(r#"{{ id = {}, name = "n", rank = 1, max = 75 }},"#, 100 + i))
        .collect();
    body += &ch("Skilled", "R", 5000, &format!("skills = {{ {skills} }}"));
    put(t.path(), &account("A"), &db(&body));
    let s = read(t.path());
    assert_eq!(s.characters.len(), MAX_CHARACTERS);
    assert_eq!(s.characters[0].name, "Skilled");
    assert_eq!(s.characters[0].skills.len(), MAX_SKILLS);
    assert!(s.characters.iter().all(|c| c.name != "TooLong"), "65-byte realm sent");
}

#[test]
fn partial_and_foreign_files() {
    let t = tempfile::tempdir().unwrap();
    put(
        t.path(),
        &account("A"),
        "ForeverFriendsDB = { version = 1, characters = { [\"X-R\"] = { name = ",
    );
    put(
        t.path(),
        &account("B"),
        "ForeverFriendsDB = { version = 2, characters = {} }",
    );
    put(t.path(), &account("C"), &db(&ch("Good", "R", 5, "")));
    put(
        t.path(),
        &account("D"),
        &db(r#"["noclass"] = { name = "N", realm = "R" }, ["notable"] = 3,"#),
    );
    let s = read(t.path());
    let ok: Vec<(&str, bool)> = s.files.iter().map(|f| (f.path.as_str(), f.ok())).collect();
    assert_eq!(
        ok,
        vec![
            (account("A").as_str(), false),
            (account("B").as_str(), false),
            (account("C").as_str(), true),
            (account("D").as_str(), true),
        ]
    );
    assert!(matches!(s.files[0].problem, Some(Problem::Syntax(_))));
    assert_eq!(s.files[1].problem, Some(Problem::UnknownVersion));
    assert_eq!(s.characters.len(), 1);
    assert_eq!(s.characters[0].name, "Good");
}

#[test]
fn no_files_is_empty() {
    let t = tempfile::tempdir().unwrap();
    assert_eq!(read(t.path()), Snapshot::default());
    assert_eq!(read(&t.path().join("does-not-exist")), Snapshot::default());
}

#[test]
fn fingerprint_changes_with_the_file() {
    let t = tempfile::tempdir().unwrap();
    let p = put(t.path(), &account("A"), &db(""));
    set_mtime(&p, 1);
    let a = read(t.path()).files[0].fingerprint.clone();
    set_mtime(&p, 2);
    let b = read(t.path()).files[0].fingerprint.clone();
    assert_ne!(a, b);
    assert_eq!(a, format!("{}-1000000000", fs::metadata(&p).unwrap().len()));
}

#[test]
fn a_tree_in_other_casing_is_found() {
    let t = tempfile::tempdir().unwrap();
    put(
        t.path(),
        "wtf/account/X/savedvariables/foreverfriends.lua",
        &db(&ch("Lower", "R", 5, "")),
    );
    let s = read(t.path());
    assert_eq!(s.files.len(), 1);
    assert_eq!(s.files[0].path, "wtf/account/X/savedvariables/foreverfriends.lua");
    assert_eq!(s.characters[0].name, "Lower");
}

#[test]
fn exact_casing_wins_over_another_casing() {
    let t = tempfile::tempdir().unwrap();
    if !crate::pathx::is_case_sensitive(t.path()) {
        eprintln!("note: case-insensitive volume, two spellings cannot sit side by side; skipped");
        return;
    }
    put(
        t.path(),
        "wtf/account/X/SavedVariables/ForeverFriends.lua",
        &db(&ch("Lower", "R", 5, "")),
    );
    put(
        t.path(),
        "WTF/Account/Y/SavedVariables/ForeverFriends.lua",
        &db(&ch("Upper", "R", 6, "")),
    );
    let s = read(t.path());
    assert_eq!(s.files.len(), 1);
    assert_eq!(s.characters[0].name, "Upper");
}

#[test]
fn a_file_replaced_while_it_is_read_gives_the_old_content_and_the_old_fingerprint() {
    let t = tempfile::tempdir().unwrap();
    let p = put(t.path(), &account("A"), &db(&ch("Old", "R", 1, "")));
    let old_len = fs::metadata(&p).unwrap().len();
    let (result, fp) = read_one(&p, &|| {
        let tmp = p.with_extension("new");
        fs::write(&tmp, db(&(ch("New", "R", 2, "") + &ch("Newer", "R", 3, "")))).unwrap();
        // Unix lets a rename replace a file that is open; that is how the client rewrites it.
        #[cfg(unix)]
        fs::rename(&tmp, &p).unwrap();
        #[cfg(not(unix))]
        fs::remove_file(&tmp).unwrap();
    });
    let (entries, _) = result.unwrap();
    assert!(fp.starts_with(&format!("{old_len}-")), "{fp}");
    #[cfg(unix)]
    {
        assert_eq!(entries.len(), 1);
        assert!(entries.contains_key(b"Old-R".as_slice()));
    }
    #[cfg(not(unix))]
    assert_eq!(entries.len(), 1);
}

#[cfg(unix)]
#[test]
fn an_unreadable_file_is_a_problem_not_a_panic() {
    use std::os::unix::fs::PermissionsExt;
    let t = tempfile::tempdir().unwrap();
    let p = put(t.path(), &account("A"), &db(""));
    put(t.path(), &account("B"), &db(&ch("Fine", "R", 1, "")));
    fs::set_permissions(&p, fs::Permissions::from_mode(0o000)).unwrap();
    if fs::File::open(&p).is_ok() {
        return; // running as root: permissions do not apply
    }
    let s = read(t.path());
    assert_eq!(s.files[0].problem, Some(Problem::Io(io::ErrorKind::PermissionDenied)));
    assert!(s.files[1].ok());
    assert_eq!(s.characters.len(), 1);
}

#[test]
fn a_file_over_the_cap_is_refused_without_being_parsed() {
    let t = tempfile::tempdir().unwrap();
    let p = put(t.path(), &account("A"), "");
    let f = fs::OpenOptions::new().write(true).open(&p).unwrap();
    f.set_len(MAX_FILE_BYTES + 1).unwrap();
    drop(f);
    let s = read(t.path());
    assert_eq!(s.files[0].problem, Some(Problem::TooLarge));
    assert!(s.files[0].fingerprint.starts_with(&format!("{}-", MAX_FILE_BYTES + 1)));
    // Exactly at the cap is read (and is not a SavedVariables file).
    let f = fs::OpenOptions::new().write(true).open(&p).unwrap();
    f.set_len(MAX_FILE_BYTES).unwrap();
    drop(f);
    assert!(matches!(
        read(t.path()).files[0].problem,
        Some(Problem::Syntax(_)) | None
    ));
}

#[test]
fn go_lossy_replaces_each_bad_byte() {
    assert_eq!(go_lossy(b"ok"), "ok");
    assert_eq!(go_lossy("é名".as_bytes()), "é名");
    assert_eq!(go_lossy(b"\xff"), "\u{FFFD}");
    // A truncated three-byte sequence: from_utf8_lossy gives one U+FFFD, Go's encoder two.
    assert_eq!(go_lossy(b"\xe2\x82"), "\u{FFFD}\u{FFFD}");
    assert_eq!(String::from_utf8_lossy(b"\xe2\x82"), "\u{FFFD}");
    assert_eq!(go_lossy(b"a\xc3"), "a\u{FFFD}");
    assert_eq!(go_lossy(b"\xed\xa0\x80"), "\u{FFFD}\u{FFFD}\u{FFFD}");
    assert_eq!(go_lossy(b"\xf0\x9f\x98x"), "\u{FFFD}\u{FFFD}\u{FFFD}x");
}

fn with_addons(seen: u64, list: &str) -> String {
    let characters = ch("C", "R", seen, "");
    format!("ForeverFriendsDB = {{ version = 1, characters = {{ {characters} }}, addons = {{ list = {{ {list} }} }} }}")
}

fn addon(name: &str, version: &str, off: bool) -> Addon {
    let (name, version) = (name.into(), version.into());
    Addon { name, version, off }
}

#[test]
fn reads_the_addon_list_in_its_order() {
    let t = tempfile::tempdir().unwrap();
    let list = r#"{ folder = "Questie", title = "|cff00ff00Questie|r", version = "11.2.1", off = true },
        7, { folder = "Bare" }, { folder = "On", title = "On", off = false },"#;
    put(t.path(), &account("A"), &with_addons(1, list));
    let want = vec![
        addon("Questie", "11.2.1", true),
        addon("Bare", "", false),
        addon("On", "", false),
    ];
    assert_eq!(read(t.path()).addons, Some(want));
}

#[test]
fn a_file_without_a_list_gives_none_and_an_empty_list_is_one() {
    let t = tempfile::tempdir().unwrap();
    for without in ["", "addons = 5,", "addons = {},", "addons = { list = \"x\" },"] {
        let body = format!("ForeverFriendsDB = {{ version = 1, characters = {{}}, {without} }}");
        put(t.path(), &account("A"), &body);
        assert_eq!(read(t.path()).addons, None, "{without}");
    }
    put(t.path(), &account("A"), &with_addons(1, ""));
    assert_eq!(read(t.path()).addons, Some(Vec::new()));
}

#[test]
fn the_list_of_the_account_seen_last_is_taken_whole() {
    let t = tempfile::tempdir().unwrap();
    let names = |t: &Path| {
        let list = read(t).addons.unwrap_or_default();
        list.into_iter().map(|a| a.name).collect::<Vec<_>>()
    };
    put(
        t.path(),
        &account("A"),
        &with_addons(200, r#"{ folder = "FromA" }, { folder = "Both" }"#),
    );
    put(t.path(), &account("B"), &with_addons(100, r#"{ folder = "FromB" }"#));
    assert_eq!(names(t.path()), ["FromA", "Both"]);
    put(t.path(), &account("B"), &with_addons(300, r#"{ folder = "FromB" }"#));
    assert_eq!(names(t.path()), ["FromB"]);
    put(t.path(), &account("B"), &with_addons(200, r#"{ folder = "FromB" }"#));
    assert_eq!(names(t.path()), ["FromA", "Both"], "a tie goes to the earlier path");
    // The newest file of all has no list: the newest of those with one is sent.
    put(t.path(), &account("C"), &db(&ch("C", "R", 900, "")));
    assert_eq!(names(t.path()), ["FromA", "Both"]);
}

#[test]
fn at_most_200_addons_are_sent() {
    let t = tempfile::tempdir().unwrap();
    let list: String = (0..201).map(|i| format!(r#"{{ folder = "A{i}" }},"#)).collect();
    put(t.path(), &account("A"), &with_addons(1, &list));
    let addons = read(t.path()).addons.unwrap_or_default();
    assert_eq!(addons.len(), 200);
    assert_eq!(addons[199].name, "A199");
}
