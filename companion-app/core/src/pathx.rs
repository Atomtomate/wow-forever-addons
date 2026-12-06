//! Paths as the core handles them: cleaning with a chosen style, containment by whole segments,
//! and case-insensitive resolution on disk.
//!
//! Two things live here because several modules and the app need them identically:
//!
//! * **Style.** [`Style`] names the path rules of an operating system, so the rules for Windows
//!   run (and are tested) on Linux and the other way round. [`Style::host`] is the only place the
//!   core asks which system it is on.
//! * **Case.** The game's folders are `Interface/AddOns` on Windows, but under Wine or Proton on
//!   a Linux disk they may be spelled `interface/addons`. [`resolve_ci`] and [`is_dir_ci`] find
//!   what is on disk regardless of case. Deliberate deviation from the Go program, which used a
//!   case-sensitive glob: the Rust core finds everything Go found and some more.

use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Component, Path, PathBuf};

/// The path rules of an operating system.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    /// `/` separates, one root `/`, names are case-sensitive.
    Unix,
    /// `\` and `/` separate, drive letters and UNC shares, as Go's `filepath` does on Windows.
    Windows,
}

impl Style {
    /// The style of the system this build runs on; the only `cfg` switch for paths.
    pub fn host() -> Style {
        if cfg!(windows) { Style::Windows } else { Style::Unix }
    }

    /// The separator that [`clean`] writes.
    pub fn separator(self) -> char {
        match self {
            Style::Unix => '/',
            Style::Windows => '\\',
        }
    }
}

/// Lexical cleaning with `/` only: a port of Go's `path.Clean`. Collapses repeated slashes,
/// drops `.` elements, resolves `..` against earlier elements, and returns `.` for nothing.
pub fn clean_slash(path: &str) -> String {
    if path.is_empty() {
        return ".".to_string();
    }
    let b = path.as_bytes();
    let n = b.len();
    let rooted = b[0] == b'/';
    let mut out: Vec<u8> = Vec::with_capacity(n);
    let mut r = 0;
    let mut dotdot = 0;
    if rooted {
        out.push(b'/');
        r = 1;
        dotdot = 1;
    }
    while r < n {
        if b[r] == b'/' || (b[r] == b'.' && (r + 1 == n || b[r + 1] == b'/')) {
            r += 1;
        } else if b[r] == b'.' && r + 1 < n && b[r + 1] == b'.' && (r + 2 == n || b[r + 2] == b'/') {
            r += 2;
            if out.len() > dotdot {
                let mut w = out.len() - 1;
                while w > dotdot && out[w] != b'/' {
                    w -= 1;
                }
                out.truncate(w);
            } else if !rooted {
                if !out.is_empty() {
                    out.push(b'/');
                }
                out.extend_from_slice(b"..");
                dotdot = out.len();
            }
        } else {
            if (rooted && out.len() != 1) || (!rooted && !out.is_empty()) {
                out.push(b'/');
            }
            while r < n && b[r] != b'/' {
                out.push(b[r]);
                r += 1;
            }
        }
    }
    if out.is_empty() {
        out.push(b'.');
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Length of the drive letter or UNC share at the start of a Windows path (Go's
/// `volumeNameLen`).
fn volume_len(b: &[u8]) -> usize {
    let l = b.len();
    if l >= 2 && b[1] == b':' && b[0].is_ascii_alphabetic() {
        return 2;
    }
    let slash = |c: u8| c == b'\\' || c == b'/';
    if l >= 5 && slash(b[0]) && slash(b[1]) && !slash(b[2]) && b[2] != b'.' {
        let mut n = 3;
        while n + 1 < l {
            if slash(b[n]) {
                n += 1;
                if !slash(b[n]) {
                    if b[n] == b'.' {
                        break;
                    }
                    while n < l && !slash(b[n]) {
                        n += 1;
                    }
                    return n;
                }
                break;
            }
            n += 1;
        }
    }
    0
}

fn clean_windows(path: &str) -> String {
    let all = path.as_bytes();
    let vol = volume_len(all);
    let b = &all[vol..];
    if b.is_empty() {
        if vol > 1 && (all[0] == b'\\' || all[0] == b'/') && (all[1] == b'\\' || all[1] == b'/') {
            return path.replace('/', "\\");
        }
        return format!("{path}.");
    }
    let sep = |c: u8| c == b'\\' || c == b'/';
    let n = b.len();
    let rooted = sep(b[0]);
    let mut out: Vec<u8> = Vec::with_capacity(n);
    let mut r = 0;
    let mut dotdot = 0;
    if rooted {
        out.push(b'\\');
        r = 1;
        dotdot = 1;
    }
    while r < n {
        if sep(b[r]) || (b[r] == b'.' && (r + 1 == n || sep(b[r + 1]))) {
            r += 1;
        } else if b[r] == b'.' && r + 1 < n && b[r + 1] == b'.' && (r + 2 == n || sep(b[r + 2])) {
            r += 2;
            if out.len() > dotdot {
                let mut w = out.len() - 1;
                while w > dotdot && out[w] != b'\\' {
                    w -= 1;
                }
                out.truncate(w);
            } else if !rooted {
                if !out.is_empty() {
                    out.push(b'\\');
                }
                out.extend_from_slice(b"..");
                dotdot = out.len();
            }
        } else {
            if (rooted && out.len() != 1) || (!rooted && !out.is_empty()) {
                out.push(b'\\');
            }
            while r < n && !sep(b[r]) {
                out.push(b[r]);
                r += 1;
            }
        }
    }
    if out.is_empty() {
        out.push(b'.');
    }
    let mut full: Vec<u8> = all[..vol].iter().map(|&c| if c == b'/' { b'\\' } else { c }).collect();
    full.extend_from_slice(&out);
    String::from_utf8_lossy(&full).into_owned()
}

/// Lexical cleaning in a style: Go's `filepath.Clean` for that system. The Windows form keeps
/// the drive letter or share, accepts both separators and writes `\`.
pub fn clean(style: Style, path: &str) -> String {
    match style {
        Style::Unix => clean_slash(path),
        Style::Windows => clean_windows(path),
    }
}

/// Lower-cases for comparison, one character to one character (Go's `strings.ToLower`).
pub fn fold(s: &str) -> String {
    s.chars()
        .map(|c| {
            let mut it = c.to_lowercase();
            match (it.next(), it.next()) {
                (Some(l), None) => l,
                _ => c,
            }
        })
        .collect()
}

/// Whether `path` lies inside `dir`, by whole segments, after cleaning both in `style`.
/// `".../_forever_x/Wow.exe"` is not inside `".../_forever_"`. `dir` itself is not inside `dir`.
/// `fold_case` is for systems whose paths ignore case.
pub fn is_inside(style: Style, fold_case: bool, path: &str, dir: &str) -> bool {
    let norm = |p: &str| {
        let p = clean(style, p);
        if fold_case { fold(&p) } else { p }
    };
    let mut prefix = norm(dir);
    prefix.push(style.separator());
    norm(path).starts_with(&prefix)
}

/// Finds the entry of `dir` named `name` in any ASCII case: the exact name first, else the first
/// match in sorted order. Names that are not UTF-8 never match. `None` when there is none, or
/// `dir` is not a folder that can be read.
pub fn lookup_ci(dir: &Path, name: &OsStr) -> Option<OsString> {
    if dir.join(name).symlink_metadata().is_ok() {
        return Some(name.to_os_string());
    }
    let want = name.to_str()?;
    let dir = if dir.as_os_str().is_empty() {
        Path::new(".")
    } else {
        dir
    };
    let mut names: Vec<OsString> = fs::read_dir(dir)
        .ok()?
        .filter_map(|e| e.ok())
        .map(|e| e.file_name())
        .collect();
    names.sort();
    names
        .into_iter()
        .find(|n| n.to_str().is_some_and(|s| s.eq_ignore_ascii_case(want)))
}

/// One step of resolution: appends `name` as it is on disk when `dir/name` exists in some
/// casing, else as written, and then every later step is "as written" (`missing`).
fn step(cur: &mut PathBuf, name: &OsStr, missing: &mut bool) {
    if !*missing {
        if let Some(found) = lookup_ci(cur, name) {
            cur.push(found);
            return;
        }
        *missing = true;
    }
    cur.push(name);
}

/// Resolves the relative names `names` below `base` case-insensitively and returns the path.
///
/// The contract, which the app relies on:
///
/// * The existing prefix comes back in the disk's casing; the first name that does not exist,
///   and every name after it, in the casing given (so a folder that is created later is created
///   in the game's canonical spelling, `Interface`, `AddOns`).
/// * It looks for the exact name first, then the first ASCII-case-insensitive match in sorted
///   order. Only ASCII is folded.
/// * It never creates anything and never follows more than the file system does.
pub fn resolve_ci(base: &Path, names: &[&str]) -> PathBuf {
    let mut cur = base.to_path_buf();
    let mut missing = false;
    for name in names {
        step(&mut cur, OsStr::new(name), &mut missing);
    }
    cur
}

/// Like [`resolve_ci`] for a whole path: every normal component is looked up case-insensitively
/// below the part before it. Roots, drive prefixes, `.` and `..` are kept as they are.
pub fn resolve_path_ci(path: &Path) -> PathBuf {
    let mut cur = PathBuf::new();
    let mut missing = false;
    for c in path.components() {
        match c {
            Component::Normal(name) => step(&mut cur, name, &mut missing),
            other => cur.push(other.as_os_str()),
        }
    }
    cur
}

/// Whether `path` is a directory, ignoring the case of its components. This is the `is_dir`
/// the app hands to `gamefind::{valid, normalize, first}`.
pub fn is_dir_ci(path: &Path) -> bool {
    resolve_path_ci(path).is_dir()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slash_clean_matches_go() {
        for (input, want) in [
            ("", "."),
            (".", "."),
            ("..", ".."),
            ("/", "/"),
            ("/..", "/"),
            ("a/b/../c", "a/c"),
            ("a//b/./c/", "a/b/c"),
            ("../a", "../a"),
            ("a/../..", ".."),
            ("/a/../..", "/"),
            ("a/b/..", "a"),
            ("a/..", "."),
            ("../../a", "../../a"),
            ("/a/b/", "/a/b"),
            ("a/.../b", "a/.../b"),
        ] {
            assert_eq!(clean_slash(input), want, "{input:?}");
        }
    }

    #[test]
    fn windows_clean_keeps_the_volume_and_writes_backslashes() {
        let w = Style::Windows;
        for (input, want) in [
            (
                r"C:\Program Files (x86)\World of Warcraft\_forever_\",
                r"C:\Program Files (x86)\World of Warcraft\_forever_",
            ),
            ("C:/a/b/../c", r"C:\a\c"),
            ("C:", "C:."),
            (r"C:\", r"C:\"),
            (r"C:a\..\b", r"C:b"),
            (r"\\host\share\a\..\b", r"\\host\share\b"),
            (r"\\host\share", r"\\host\share"),
            ("", "."),
            (r"a\.\b", r"a\b"),
            (r"..\a", r"..\a"),
            (r"C:\..", r"C:\"),
        ] {
            assert_eq!(clean(w, input), want, "{input:?}");
        }
    }

    #[test]
    fn inside_means_whole_segments() {
        let u = Style::Unix;
        assert!(is_inside(u, false, "/g/_forever_/Wow.exe", "/g/_forever_"));
        assert!(!is_inside(u, false, "/g/_forever_x/Wow.exe", "/g/_forever_"));
        assert!(!is_inside(u, false, "/g/_forever_", "/g/_forever_"));
        assert!(!is_inside(u, false, "/g/_FOREVER_/Wow.exe", "/g/_forever_"));
        assert!(is_inside(u, true, "/g/_FOREVER_/Wow.exe", "/g/_forever_"));
        let w = Style::Windows;
        assert!(is_inside(
            w,
            true,
            r"c:\games\_FOREVER_\Wow.exe",
            r"C:\Games\_forever_\"
        ));
        assert!(is_inside(w, false, "C:/games/_forever_/Wow.exe", r"C:\games\_forever_"));
    }

    #[test]
    fn resolve_finds_disk_casing_and_keeps_the_rest_as_written() {
        let t = tempfile::tempdir().unwrap();
        fs::create_dir_all(t.path().join("interface/AddOns")).unwrap();
        let got = resolve_ci(t.path(), &["Interface", "AddOns", "ForeverFriends", "Sub"]);
        assert_eq!(got, t.path().join("interface/AddOns/ForeverFriends/Sub"));
        // Exact name first, even when another casing sorts earlier.
        fs::create_dir_all(t.path().join("Interface")).unwrap();
        let got = resolve_ci(t.path(), &["Interface"]);
        assert_eq!(got, t.path().join("Interface"));
        // After the first missing name nothing is looked up again.
        let got = resolve_ci(t.path(), &["nothere", "interface"]);
        assert_eq!(got, t.path().join("nothere/interface"));
        // Nothing was created.
        assert!(!t.path().join("nothere").exists());
    }

    #[test]
    fn is_dir_ci_ignores_case_of_every_component() {
        let t = tempfile::tempdir().unwrap();
        fs::create_dir_all(t.path().join("games/World of Warcraft/_forever_/wtf")).unwrap();
        let p = t.path().join("GAMES/world of warcraft/_Forever_/WTF");
        assert!(is_dir_ci(&p));
        assert!(!is_dir_ci(&t.path().join("games/nothere")));
        assert!(is_dir_ci(t.path()));
    }
}
