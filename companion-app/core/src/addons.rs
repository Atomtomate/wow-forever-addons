//! The addon list of `docs/CONTRACT.md` §3.5: what is sent for an entry the addon wrote. A title is
//! the author's text with the client's codes in it; only a clean name and version leave the PC.
#![deny(missing_docs, clippy::unwrap_used, clippy::expect_used)]

use crate::wire::{Addon, MAX_ADDON_NAME, MAX_ADDON_VERSION};

/// The entry to send, or `None` when neither the title nor the folder leaves a name. A missing
/// title or version is the empty string.
pub fn entry(folder: &str, title: &str, version: &str, off: bool) -> Option<Addon> {
    let mut name = plain(title);
    if name.is_empty() {
        name = plain(folder);
    }
    let mut cut = name.len().min(MAX_ADDON_NAME);
    while !name.is_char_boundary(cut) {
        cut -= 1;
    }
    name.truncate(cut);
    let mut version = plain(version);
    // Two `@` are a packager's token that was never filled in, such as `@project-version@`.
    if version.len() > MAX_ADDON_VERSION || version.matches('@').count() >= 2 {
        version.clear();
    }
    (!name.is_empty()).then_some(Addon { name, version, off })
}

/// `s` without the client's codes, read once from left to right; control characters and runs of
/// blanks are one blank, and the ends are trimmed.
fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(c) = rest.chars().next() {
        let (text, len) = match code(rest) {
            Some(found) => found,
            None => (&rest[..c.len_utf8()], c.len_utf8()),
        };
        out.push_str(text);
        rest = &rest[len..];
    }
    out.split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The code `s` begins with: what stands for it, and how many bytes it takes. A code that is not
/// closed is not one, and stays as text.
fn code(s: &str) -> Option<(&'static str, usize)> {
    let b = s.as_bytes();
    if b.first() != Some(&b'|') {
        return None;
    }
    let until = |end: &str| s[2..].find(end).map(|at| ("", 2 + at + end.len()));
    match *b.get(1)? {
        b'|' => Some(("|", 2)),
        b'n' => Some((" ", 2)),
        b'r' | b'h' => Some(("", 2)),
        b'c' if b.get(2) == Some(&b'n') => until(":"),
        b'c' => b
            .get(2..10)
            .filter(|colour| colour.iter().all(u8::is_ascii_hexdigit))
            .map(|_| ("", 10)),
        b'T' => until("|t"),
        b'A' => until("|a"),
        b'K' => until("|k"),
        b'H' => until("|h"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(title: &str) -> String {
        entry("Folder", title, "", false).map(|a| a.name).unwrap_or_default()
    }

    #[test]
    fn the_clients_codes_leave_the_name() {
        for (title, want) in [
            ("|cff00ff00Auctionator|r", "Auctionator"),
            ("|cnGREEN_FONT_COLOR:Details|r!", "Details!"),
            ("|TInterface\\Icons\\x:16|t Bags", "Bags"),
            ("|A:atlas:16:16|a Map", "Map"),
            ("Who |Kq1|k", "Who"),
            ("|Hitem:19019|h[Sword]|h", "[Sword]"),
            ("A||r", "A|r"),
            ("One|nTwo", "One Two"),
            ("  Tabs \t\u{1} and   blanks \n", "Tabs and blanks"),
            // Nothing that is not a whole code is taken for one.
            ("A|B |cff00 |Topen |cnOpen |", "A|B |cff00 |Topen |cnOpen |"),
        ] {
            assert_eq!(name(title), want, "{title:?}");
        }
    }

    #[test]
    fn an_empty_name_is_the_folder_and_without_either_there_is_no_entry() {
        assert_eq!(name(""), "Folder");
        assert_eq!(name("|cffffffff |r"), "Folder");
        assert_eq!(entry("", "|r", "1", false), None);
    }

    #[test]
    fn a_name_is_cut_at_the_end_of_a_character() {
        assert_eq!(name(&"a".repeat(65)), "a".repeat(64));
        assert_eq!(name(&format!("{}é", "a".repeat(63))), "a".repeat(63));
    }

    #[test]
    fn a_version_is_cleaned_and_left_out_when_long_or_never_filled_in() {
        let version = |v: &str| entry("F", "T", v, false).map(|a| a.version).unwrap_or_default();
        assert_eq!(version("|cff00ff00 1.2 |r"), "1.2");
        assert_eq!(version(&"1".repeat(32)), "1".repeat(32));
        assert_eq!(version(&"1".repeat(33)), "");
        assert_eq!(version("@project-version@"), "");
        assert_eq!(version("v@project-version@"), "");
        assert_eq!(version("r5@home"), "r5@home");
    }
}
