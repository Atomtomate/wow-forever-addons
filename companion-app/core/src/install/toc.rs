//! The one `.toc` file the companion reads: the addon's own.

use std::cmp::Ordering;
use std::fmt;

use crate::pathx::clean_slash;

/// What the companion needs of a `.toc` file.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Toc {
    /// The `## Version:` value.
    pub version: String,
    /// The `## Interface:` value, copied into the member-list addon's toc.
    pub interface: String,
    /// Listed files: forward slashes, relative, cleaned, in the `.toc`'s order.
    pub files: Vec<String>,
}

/// Why a `.toc` was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TocError {
    /// A listed file name is empty, absolute, has a drive letter or climbs out with `..`.
    FileName(String),
    /// No `Version` or no `Interface` line.
    NoVersionOrInterface,
}

impl fmt::Display for TocError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TocError::FileName(line) => {
                write!(f, "the addon's .toc lists a file name that is not allowed: {line:?}")
            }
            TocError::NoVersionOrInterface => write!(f, "the addon's .toc has no Version or Interface line"),
        }
    }
}

impl std::error::Error for TocError {}

/// Reads a `.toc`: `## Key: value` lines and one file per other non-blank line. A `#` line is a
/// comment. A file name that is empty, absolute, has a drive letter (any `:`) or climbs out with
/// `..` is refused; `\` is read as `/`. Bytes that are not UTF-8 are read as U+FFFD.
pub fn parse_toc(b: &[u8]) -> Result<Toc, TocError> {
    let mut t = Toc::default();
    for line in String::from_utf8_lossy(b).split('\n') {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("##") {
            if let Some((k, v)) = rest.trim().split_once(':') {
                match k.trim() {
                    "Version" => t.version = v.trim().to_string(),
                    "Interface" => t.interface = v.trim().to_string(),
                    _ => {}
                }
            }
        } else if line.starts_with('#') {
            continue;
        } else {
            let name = clean_slash(&line.replace('\\', "/"));
            if name == "." || name.starts_with('/') || name.starts_with("../") || name == ".." || name.contains(':') {
                return Err(TocError::FileName(line.to_string()));
            }
            t.files.push(name);
        }
    }
    if t.version.is_empty() || t.interface.is_empty() {
        return Err(TocError::NoVersionOrInterface);
    }
    Ok(t)
}

/// The leading decimal digits of a version segment, as Go's `strconv.Atoi` reads them: no digits
/// is 0 and a number too big for 64 bits clamps to the largest, where Rust's `parse` would fail.
fn leading_int(s: &str) -> i64 {
    let digits = &s[..s.bytes().take_while(u8::is_ascii_digit).count()];
    match digits.parse::<i64>() {
        Ok(n) => n,
        Err(_) if digits.is_empty() => 0,
        Err(_) => i64::MAX,
    }
}

/// Compares dotted numbers (`0.1.0` against `0.2`); text after the first non-numeric part of a
/// segment is ignored, and a missing segment is 0.
pub fn compare_versions(a: &str, b: &str) -> Ordering {
    let (pa, pb): (Vec<&str>, Vec<&str>) = (a.split('.').collect(), b.split('.').collect());
    for i in 0..pa.len().max(pb.len()) {
        let x = pa.get(i).map_or(0, |s| leading_int(s));
        let y = pb.get(i).map_or(0, |s| leading_int(s));
        if x != y {
            return x.cmp(&y);
        }
    }
    Ordering::Equal
}
