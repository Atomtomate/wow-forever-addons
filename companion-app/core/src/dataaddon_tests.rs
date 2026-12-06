//! Tests of `dataaddon` that the Go package had, plus failure and edge cases it did not have.
//! The byte-for-byte comparison with Go's output is `tests/golden_coreb.rs`.

use super::*;
use crate::pending_wire::{RosterChar, RosterMember};
use std::process::Command;

/// The Lua 5.1 interpreter, or `None` (the Lua tests are then skipped, as in the Go package).
fn lua() -> Option<&'static str> {
    Command::new("lua5.1").arg("-v").output().ok().map(|_| "lua5.1")
}

fn roster_of(name: &str) -> Roster {
    Roster {
        members: vec![RosterMember {
            name: name.to_string(),
            characters: vec![],
        }],
    }
}

/// Loads a Data.lua under an empty environment and prints what it holds; globals other than
/// `ForeverFriendsData` must not appear.
const LOAD_CHECK: &str = r#"
local env = {}
local f = assert(loadfile(arg[1]))
setfenv(f, env)
f()
local n = 0
for k in pairs(env) do n = n + 1 end
assert(n == 1 and type(env.ForeverFriendsData) == "table", "unexpected globals")
local m = env.ForeverFriendsData.members
local m1 = m[1]
io.write(m1.name, "\n", m1.characters[1].name, "\n", #m)
"#;

#[test]
fn every_byte_0_to_255_survives_lua() {
    let Some(lua) = lua() else { return };
    let mut all = Vec::new();
    for i in 0..=255u8 {
        all.push(i);
        all.push(b'1'); // a digit after each byte: \1 then "1" must stay two bytes
    }
    let dir = tempfile::tempdir().unwrap();
    let mut src = b"ForeverFriendsData = { members = { { name = ".to_vec();
    src.extend(quote_bytes(&all));
    src.extend_from_slice(b" } } }\n");
    let p = dir.path().join("Data.lua");
    fs::write(&p, src).unwrap();
    let script = dir.path().join("check.lua");
    fs::write(
        &script,
        r#"
local env = {}
local f = assert(loadfile(arg[1])); setfenv(f, env); f()
local s = env.ForeverFriendsData.members[1].name
assert(#s == 512, #s)
for i = 0, 255 do assert(s:byte(2*i+1) == i and s:byte(2*i+2) == 49, i) end
io.write("ok")"#,
    )
    .unwrap();
    let out = Command::new(lua).arg(&script).arg(&p).output().unwrap();
    assert!(out.status.success() && out.stdout == b"ok", "{out:?}");
}

#[test]
fn hostile_strings_stay_literals() {
    let Some(lua) = lua() else { return };
    let hostile = [
        "\"]]..os.execute(\"x\")..[[",
        "\\",
        "\\12",
        "line\nbreak",
        "nul\0byte",
        "del\x7f",
        "\"}, os.exit(1), {\"",
        "a]]b",
        "--[[",
        "Zoë ü 名前",
    ];
    for h in hostile {
        let dir = tempfile::tempdir().unwrap();
        let r = Roster {
            members: vec![RosterMember {
                name: h.to_string(),
                characters: vec![RosterChar {
                    name: h.to_string(),
                    class: h.to_string(),
                    level: 3,
                    main: true,
                }],
            }],
        };
        write(dir.path(), &r, "16001", 5).unwrap();
        let script = dir.path().join("check.lua");
        fs::write(&script, LOAD_CHECK).unwrap();
        let out = Command::new(lua)
            .arg(&script)
            .arg(dir.path().join("Data.lua"))
            .output()
            .unwrap();
        let want = format!("{h}\n{h}\n1");
        assert!(out.status.success() && out.stdout == want.as_bytes(), "{h:?}: {out:?}");
    }
}

#[test]
fn quote_form() {
    assert_eq!(quote("a\\b\"c\x01\x7fé"), r#""a\\b\"c\001\127é""#);
    assert_eq!(quote(""), "\"\"");
    assert_eq!(quote_bytes(b"\x00\x1f\x20\x80\xff"), b"\"\\000\\031 \x80\xff\"");
}

#[test]
fn render_numbers_only_from_formatter() {
    let r = Roster {
        members: vec![RosterMember {
            name: "Anna".into(),
            characters: vec![
                RosterChar {
                    name: "T".into(),
                    class: "Shaman".into(),
                    level: 23,
                    main: true,
                },
                RosterChar {
                    name: "B".into(),
                    class: "Mage".into(),
                    level: 0,
                    main: false,
                },
            ],
        }],
    };
    let got = String::from_utf8(render(&r, 1_763_064_000)).unwrap();
    for want in [
        "written = 1763064000,",
        r#"{ name = "T", class = "Shaman", level = 23, main = true },"#,
        r#"{ name = "B", class = "Mage" },"#,
    ] {
        assert!(got.contains(want), "missing {want:?} in\n{got}");
    }
    assert!(
        String::from_utf8(render(&Roster::default(), 0))
            .unwrap()
            .contains("members = {},")
    );
}

fn read_data(dir: &Path) -> String {
    String::from_utf8(fs::read(dir.join("Data.lua")).unwrap()).unwrap()
}

#[test]
fn write_only_when_different_ignoring_written() {
    let t = tempfile::tempdir().unwrap();
    let mut r = roster_of("Anna");
    write(t.path(), &r, "16001", 100).unwrap();
    write(t.path(), &r, "16001", 999).unwrap();
    assert!(
        read_data(t.path()).contains("written = 100,"),
        "rewritten for a new clock only"
    );
    r.members[0].name = "Berta".into();
    write(t.path(), &r, "16001", 200).unwrap();
    let now = read_data(t.path());
    assert!(now.contains("written = 200,") && now.contains("Berta"));
}

#[test]
fn a_crlf_file_is_rewritten() {
    let t = tempfile::tempdir().unwrap();
    let r = roster_of("Anna");
    let crlf = String::from_utf8(render(&r, 100)).unwrap().replace('\n', "\r\n");
    fs::write(t.path().join("Data.lua"), crlf).unwrap();
    write(t.path(), &r, "16001", 300).unwrap();
    let now = read_data(t.path());
    assert!(now.contains("written = 300,") && !now.contains('\r'));
}

#[test]
fn written_line_forms() {
    assert_eq!(written_in(b"x\n    written = 12,\ny"), Some(12));
    assert_eq!(written_in(b"    written = 12,"), Some(12));
    assert_eq!(written_in(b"    written = 9223372036854775807,\n"), Some(i64::MAX));
    assert_eq!(
        written_in(b"    written = 9223372036854775808,\n"),
        None,
        "does not fit i64"
    );
    assert_eq!(written_in(b"    written = 12,\r\n"), None, "CRLF: the line ends in CR");
    assert_eq!(written_in(b"    written = 12, \n"), None);
    assert_eq!(written_in(b"  written = 12,\n"), None);
    assert_eq!(written_in(b"    written = ,\n"), None);
    assert_eq!(
        written_in(b"    written = x,\n    written = 5,\n"),
        Some(5),
        "a later line matches when an earlier one does not"
    );
    assert_eq!(
        written_in(b"    written = 9223372036854775808,\n    written = 5,\n"),
        None,
        "only the first match counts"
    );
}

#[test]
fn toc_copies_interface() {
    let b = String::from_utf8(toc("16001")).unwrap();
    assert!(
        b.starts_with("## Interface: 16001\n") && b.ends_with("Data.lua\n"),
        "{b}"
    );
}

#[test]
fn ensure_empty_keeps_the_existing_list() {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join(FOLDER_NAME);
    assert!(ensure_empty(&dir, "16001").unwrap());
    assert_eq!(fs::read(dir.join("Data.lua")).unwrap(), render(&Roster::default(), 0));
    write(&dir, &roster_of("Anna"), "16001", 9).unwrap();
    assert!(!ensure_empty(&dir, "16001").unwrap());
    assert!(read_data(&dir).contains("Anna"), "list wiped");
}

#[test]
fn hash_is_sha256_of_the_file_or_empty() {
    let t = tempfile::tempdir().unwrap();
    assert_eq!(hash(t.path()), "");
    fs::write(t.path().join("Data.lua"), "abc").unwrap();
    assert_eq!(
        hash(t.path()),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn a_write_that_fails_leaves_data_lua_untouched() {
    let t = tempfile::tempdir().unwrap();
    write(t.path(), &roster_of("Anna"), "16001", 1).unwrap();
    let before = fs::read(t.path().join("Data.lua")).unwrap();
    // A folder where the temp file must go makes the write fail even for a user who may write
    // anywhere.
    fs::create_dir(t.path().join("Data.lua.tmp")).unwrap();
    assert!(write(t.path(), &roster_of("Berta"), "16001", 2).is_err());
    assert_eq!(fs::read(t.path().join("Data.lua")).unwrap(), before);
}

#[cfg(unix)]
#[test]
fn a_folder_that_cannot_be_written_is_an_error() {
    use std::os::unix::fs::PermissionsExt;
    let t = tempfile::tempdir().unwrap();
    write(t.path(), &roster_of("Anna"), "16001", 1).unwrap();
    let before = fs::read(t.path().join("Data.lua")).unwrap();
    fs::set_permissions(t.path(), fs::Permissions::from_mode(0o555)).unwrap();
    let probe = fs::File::create(t.path().join("probe"));
    if probe.is_err() {
        assert!(write(t.path(), &roster_of("Berta"), "16001", 2).is_err());
    }
    fs::set_permissions(t.path(), fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(fs::read(t.path().join("Data.lua")).unwrap(), before);
}

#[test]
fn data_dir_resolves_in_the_games_casing() {
    let t = tempfile::tempdir().unwrap();
    fs::create_dir_all(t.path().join("interface/addons")).unwrap();
    assert_eq!(data_dir(t.path()), t.path().join("interface/addons/ForeverFriendsData"));
    let empty = tempfile::tempdir().unwrap();
    assert_eq!(
        data_dir(empty.path()),
        empty.path().join("Interface/AddOns/ForeverFriendsData")
    );
}
