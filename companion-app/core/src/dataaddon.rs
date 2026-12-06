//! Writes `ForeverFriendsData`, the folder through which the game learns the hub's member list
//! (`docs/CONTRACT.md` §2). Everything in it comes from people typing on the hub and is executed
//! by the game, so no string is written except through [`quote`].

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::pathx::resolve_ci;
use crate::pending_atomic as atomic_file;
use crate::pending_wire::Roster;

/// The addon folder this module owns inside `AddOns`.
pub const FOLDER_NAME: &str = "ForeverFriendsData";

const DATA_FILE: &str = "Data.lua";

/// The `ForeverFriendsData` folder inside the AddOns folder `addons` (the caller gets it from
/// `install::addons_dir`, which owns the game-to-AddOns step), found case-insensitively (see
/// [`crate::pathx::resolve_ci`]); a folder that does not exist yet comes back in its own
/// spelling. Nothing is created.
pub fn data_dir(addons: &Path) -> PathBuf {
    resolve_ci(addons, &[FOLDER_NAME])
}

/// Returns `s` as a double-quoted Lua literal. A backslash and a double quote are escaped and
/// every byte below 32, and byte 127, becomes `\ddd` with exactly three digits (Lua reads up to
/// three, so `\1` followed by a digit would be another byte); bytes from 128 up pass through.
pub fn quote_bytes(s: &[u8]) -> Vec<u8> {
    let mut b = Vec::with_capacity(s.len() + 2);
    b.push(b'"');
    for &c in s {
        match c {
            b'\\' | b'"' => {
                b.push(b'\\');
                b.push(c);
            }
            0..32 | 127 => {
                b.push(b'\\');
                b.extend_from_slice(&[b'0' + c / 100, b'0' + c / 10 % 10, b'0' + c % 10]);
            }
            _ => b.push(c),
        }
    }
    b.push(b'"');
    b
}

/// [`quote_bytes`] for text.
pub fn quote(s: &str) -> String {
    // Escaping only inserts ASCII, so UTF-8 in is UTF-8 out.
    String::from_utf8_lossy(&quote_bytes(s.as_bytes())).into_owned()
}

/// Returns `Data.lua` for a member list. Numbers come from the formatter, never from text.
/// `written` is a Unix time in seconds.
pub fn render(r: &Roster, written: i64) -> Vec<u8> {
    let mut b = format!("ForeverFriendsData = {{\n    version = 1,\n    written = {written},\n");
    if r.members.is_empty() {
        b.push_str("    members = {},\n}\n");
        return b.into_bytes();
    }
    b.push_str("    members = {\n");
    for m in &r.members {
        b.push_str(&format!("        {{ name = {}, characters = {{\n", quote(&m.name)));
        for c in &m.characters {
            b.push_str(&format!(
                "            {{ name = {}, class = {}",
                quote(&c.name),
                quote(&c.class)
            ));
            if c.level > 0 {
                b.push_str(&format!(", level = {}", c.level));
            }
            if c.main {
                b.push_str(", main = true");
            }
            b.push_str(" },\n");
        }
        b.push_str("        } },\n");
    }
    b.push_str("    },\n}\n");
    b.into_bytes()
}

/// Returns `ForeverFriendsData.toc` with the `Interface` value of the `ForeverFriends.toc` the
/// companion carries, so a client patch never marks one of the two addons out of date alone. The
/// value comes from the build's own `.toc`, which a test checks.
pub fn toc(iface: &str) -> Vec<u8> {
    format!(
        "## Interface: {iface}\n## Title: Forever Friends (member list)\n\
         ## Notes: Written by the Forever Friends companion. Changes here are overwritten.\nData.lua\n"
    )
    .into_bytes()
}

fn put_if_different(path: &Path, data: &[u8]) -> io::Result<bool> {
    if fs::read(path).is_ok_and(|old| old == data) {
        return Ok(false);
    }
    atomic_file::write(path, data, 0o755, 0o644)?;
    Ok(true)
}

/// Names the member list now in `dir` by the SHA-256 of its bytes in lower-case hex, or `""`
/// when there is none. The sync sends the hub's etag only while the file still holds what the
/// companion wrote.
pub fn hash(dir: &Path) -> String {
    let Ok(b) = fs::read(dir.join(DATA_FILE)) else {
        return String::new();
    };
    Sha256::digest(&b).iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The number of the first line of `old` that is exactly `    written = <digits>,`, when it fits an
/// `i64`. Lines end at LF only, so a CRLF file has no such line: its lines end `,\r`.
fn written_in(old: &[u8]) -> Option<i64> {
    let digits = old.split(|&c| c == b'\n').find_map(|line| {
        let d = line.strip_prefix(b"    written = ")?.strip_suffix(b",")?;
        (!d.is_empty() && d.iter().all(u8::is_ascii_digit)).then_some(d)
    })?;
    std::str::from_utf8(digits).ok()?.parse().ok()
}

/// Replaces the member list in `dir` (the `ForeverFriendsData` folder) with `r`, stamped with
/// `now_unix` (seconds). A file that differs only in `written` is left as it is, so the game's
/// folder is quiet while the list is. The data file is written before the toc: a folder without
/// a toc is not loaded, so the game never sees a toc pointing at a half-finished list.
///
/// # Errors
/// The first file system error; `Data.lua` is then still the old one, because each file is
/// written beside itself and renamed.
pub fn write(dir: &Path, r: &Roster, iface: &str, now_unix: i64) -> io::Result<()> {
    let path = dir.join(DATA_FILE);
    let changed = match fs::read(&path).ok().and_then(|old| written_in(&old).map(|n| (old, n))) {
        Some((old, n)) => old != render(r, n),
        None => true,
    };
    if changed {
        atomic_file::write(&path, &render(r, now_unix), 0o755, 0o644)?;
    }
    put_if_different(&dir.join(format!("{FOLDER_NAME}.toc")), &toc(iface))?;
    Ok(())
}

/// Creates the folder at install with `members = {}` and `written = 0`, so that one restart of
/// the game is enough for both addon folders, and reports whether it made the list. An existing
/// `Data.lua` is kept: running setup again must not wipe a list the hub already sent.
pub fn ensure_empty(dir: &Path, iface: &str) -> io::Result<bool> {
    put_if_different(&dir.join(format!("{FOLDER_NAME}.toc")), &toc(iface))?;
    let data = dir.join(DATA_FILE);
    if data.exists() {
        return Ok(false);
    }
    atomic_file::write(&data, &render(&Roster::default(), 0), 0o755, 0o644)?;
    Ok(true)
}

#[cfg(test)]
#[path = "dataaddon_tests.rs"]
mod tests;
