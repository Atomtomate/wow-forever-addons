//! JSON the way Go's `encoding/json` writes and reads it, so that what this crate sends and
//! stores is byte for byte what the Go program produced (the golden vectors prove it).
//!
//! Writing: `<`, `>`, `&`, U+2028 and U+2029 are written as `<` and so on, as Go does by
//! default (serde_json does not); the hub hashes the bytes it receives, so both are valid on the
//! wire, but the vectors and the stored files must not differ. The characters can only occur
//! inside JSON strings, so replacing them in the finished text is safe.
//!
//! Reading: Go matches object keys without regard to case, lets the last duplicate win, ignores
//! unknown keys, treats `null` as "leave the value alone" and reports a wrong type anywhere in the
//! text as an error. serde's derive does none of that, so reading goes through [`Node`], an
//! ordered tree, and the typed accessors below.
//!
//! Known residual differences (listed in the pull request): invalid UTF-8 inside a string is
//! replaced by serde's rule (one U+FFFD per maximal invalid prefix) instead of Go's (one per
//! byte); keys fold ASCII case plus the two non-ASCII letters Go folds into ASCII (U+212A, U+017F);
//! a number too large for `f64` fails to parse where Go keeps it as text; the nesting limit is
//! 128 where Go's is 10 000.
#![deny(missing_docs, clippy::unwrap_used, clippy::expect_used)]

use serde::Serialize;
use serde::de::{self, Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::Number;
use std::fmt;

/// Write `v` as compact JSON with Go's escaping.
pub(crate) fn to_vec_compact<T: Serialize>(v: &T) -> Result<Vec<u8>, serde_json::Error> {
    Ok(escape(serde_json::to_string(v)?).into_bytes())
}

/// Write `v` as JSON indented by one space per level, no trailing newline, with Go's escaping
/// (`json.MarshalIndent(v, "", " ")`).
pub(crate) fn to_vec_indent<T: Serialize>(v: &T) -> Result<Vec<u8>, serde_json::Error> {
    let mut out = Vec::new();
    let fmt = serde_json::ser::PrettyFormatter::with_indent(b" ");
    let mut ser = serde_json::Serializer::with_formatter(&mut out, fmt);
    v.serialize(&mut ser)?;
    // serde_json writes UTF-8 only.
    Ok(escape(String::from_utf8_lossy(&out).into_owned()).into_bytes())
}

/// Write a string as a JSON string with Go's escaping.
#[cfg(any(test, feature = "fake-hub"))]
pub(crate) fn quote(s: &str) -> String {
    escape(serde_json::Value::from(s).to_string())
}

fn escape(s: String) -> String {
    if !s.contains(['<', '>', '&', '\u{2028}', '\u{2029}']) {
        return s;
    }
    let mut out = String::with_capacity(s.len() + 16);
    for c in s.chars() {
        match c {
            '<' => out.push_str("\\u003c"),
            '>' => out.push_str("\\u003e"),
            '&' => out.push_str("\\u0026"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            c => out.push(c),
        }
    }
    out
}

/// A parsed JSON value that keeps object entries in document order, duplicates included.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Node {
    Null,
    Bool(bool),
    Number(Number),
    String(String),
    Array(Vec<Node>),
    Object(Vec<(String, Node)>),
}

/// A document that is not JSON (or has text after the value).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("invalid JSON: {0}")]
pub(crate) struct ParseError(String);

/// A field that has the wrong type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a value has the wrong type")]
pub(crate) struct Mismatch;

/// Parse a whole document.
pub(crate) fn parse(bytes: &[u8]) -> Result<Node, ParseError> {
    let text = String::from_utf8_lossy(bytes);
    let text = replace_lone_surrogates(&text);
    serde_json::from_str::<Node>(&text).map_err(|e| ParseError(e.to_string()))
}

fn hex4(b: &[u8]) -> Option<u32> {
    if b.len() < 4 || !b[..4].iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    u32::from_str_radix(std::str::from_utf8(&b[..4]).ok()?, 16).ok()
}

/// Go turns a `\uD83D` escape that is not half of a surrogate pair into U+FFFD; `serde_json`
/// refuses the document. Rewrite such escapes in the text before parsing. A pair stays as it is.
/// Everything else (including malformed escapes) is left for the parser to judge.
fn replace_lone_surrogates(text: &str) -> std::borrow::Cow<'_, str> {
    if !text.contains("\\u") {
        return text.into();
    }
    let b = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let (mut i, mut copied, mut in_str) = (0, 0, false);
    while i < b.len() {
        match b[i] {
            b'"' => in_str = !in_str,
            b'\\' if in_str => {
                if b.get(i + 1) == Some(&b'u')
                    && let Some(u) = hex4(&b[i + 2..])
                    && (0xD800..0xE000).contains(&u)
                {
                    let pair = u < 0xDC00
                        && b.get(i + 6..i + 8) == Some(b"\\u")
                        && hex4(&b[i + 8..]).is_some_and(|l| (0xDC00..0xE000).contains(&l));
                    if pair {
                        i += 12;
                    } else {
                        out.push_str(&text[copied..i]);
                        out.push_str("\\ufffd");
                        i += 6;
                        copied = i;
                    }
                    continue;
                }
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }
    out.push_str(&text[copied..]);
    out.into()
}

struct NodeVisitor;

impl<'de> Visitor<'de> for NodeVisitor {
    type Value = Node;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("any JSON value")
    }
    fn visit_bool<E>(self, v: bool) -> Result<Node, E> {
        Ok(Node::Bool(v))
    }
    fn visit_i64<E>(self, v: i64) -> Result<Node, E> {
        Ok(Node::Number(v.into()))
    }
    fn visit_u64<E>(self, v: u64) -> Result<Node, E> {
        Ok(Node::Number(v.into()))
    }
    fn visit_f64<E: de::Error>(self, v: f64) -> Result<Node, E> {
        Number::from_f64(v)
            .map(Node::Number)
            .ok_or_else(|| E::custom("number out of range"))
    }
    fn visit_str<E>(self, v: &str) -> Result<Node, E> {
        Ok(Node::String(v.to_owned()))
    }
    fn visit_string<E>(self, v: String) -> Result<Node, E> {
        Ok(Node::String(v))
    }
    fn visit_unit<E>(self) -> Result<Node, E> {
        Ok(Node::Null)
    }
    fn visit_none<E>(self) -> Result<Node, E> {
        Ok(Node::Null)
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Node, A::Error> {
        let mut v = Vec::new();
        while let Some(n) = seq.next_element::<Node>()? {
            v.push(n);
        }
        Ok(Node::Array(v))
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Node, A::Error> {
        let mut v = Vec::new();
        while let Some((k, n)) = map.next_entry::<String, Node>()? {
            v.push((k, n));
        }
        Ok(Node::Object(v))
    }
}

impl<'de> Deserialize<'de> for Node {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Node, D::Error> {
        d.deserialize_any(NodeVisitor)
    }
}

/// The key as Go compares it: ASCII case folded, plus the two non-ASCII letters whose Unicode
/// case orbit contains an ASCII letter (KELVIN SIGN and LATIN SMALL LETTER LONG S).
fn fold(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '\u{212a}' => 'k',
            '\u{17f}' => 's',
            c => c.to_ascii_lowercase(),
        })
        .collect()
}

/// Object entries.
pub(crate) type Entries = [(String, Node)];

/// The entries of an object; `null` reads as an empty object (Go leaves a struct alone); any
/// other kind of value is a type error.
pub(crate) fn object(n: &Node) -> Result<&Entries, Mismatch> {
    match n {
        Node::Object(e) => Ok(e),
        Node::Null => Ok(&[]),
        _ => Err(Mismatch),
    }
}

/// Every value stored under `name` (compared as Go does), in document order.
pub(crate) fn occurrences<'a>(e: &'a Entries, name: &'a str) -> impl Iterator<Item = &'a Node> {
    e.iter().filter(move |(k, _)| fold(k) == name).map(|(_, n)| n)
}

/// The last non-null value under `name`, with `f` converting it; a non-null value `f` refuses is
/// a type error even when a later one is fine (Go reports the first error it meets).
fn pick<'a, T>(e: &'a Entries, name: &str, f: impl Fn(&'a Node) -> Option<T>) -> Result<Option<T>, Mismatch> {
    let mut last = None;
    for (k, n) in e {
        if fold(k) != name || matches!(n, Node::Null) {
            continue;
        }
        last = Some(f(n).ok_or(Mismatch)?);
    }
    Ok(last)
}

/// A string field.
pub(crate) fn str_field<'a>(e: &'a Entries, name: &str) -> Result<Option<&'a str>, Mismatch> {
    pick(e, name, |n| match n {
        Node::String(s) => Some(s.as_str()),
        _ => None,
    })
}

/// A bool field.
pub(crate) fn bool_field(e: &Entries, name: &str) -> Result<Option<bool>, Mismatch> {
    pick(e, name, |n| match n {
        Node::Bool(b) => Some(*b),
        _ => None,
    })
}

/// An integer field (Go's `int`): a JSON number written without fraction or exponent.
pub(crate) fn i64_field(e: &Entries, name: &str) -> Result<Option<i64>, Mismatch> {
    pick(e, name, |n| match n {
        Node::Number(x) => x.as_i64(),
        _ => None,
    })
}

/// An unsigned integer field (Go's `uint64`).
pub(crate) fn u64_field(e: &Entries, name: &str) -> Result<Option<u64>, Mismatch> {
    pick(e, name, |n| match n {
        Node::Number(x) => x.as_u64(),
        _ => None,
    })
}

/// The last value under `name`, `null` included: for pointer, slice and `RawMessage` fields,
/// where Go's `null` resets the value instead of leaving it alone.
pub(crate) fn last_field<'a>(e: &'a Entries, name: &str) -> Option<&'a Node> {
    e.iter().rev().find(|(k, _)| fold(k) == name).map(|(_, n)| n)
}

/// A `json.Number` field as the companion reads it: a number, a string holding a valid JSON
/// number, or null. `Ok(None)` is absent or null; the value is the literal's integer reading when
/// it has one (`23` and `"23"`, not `23.0`, `1e2` or `"23.0"`).
pub(crate) fn number_field(e: &Entries, name: &str) -> Result<Option<Option<i64>>, Mismatch> {
    pick(e, name, |n| match n {
        Node::Number(x) => Some(x.as_i64()),
        Node::String(s) if is_json_number(s) => Some(s.parse::<i64>().ok()),
        _ => None,
    })
}

/// Whether `s` is a number as JSON's grammar spells it.
pub(crate) fn is_json_number(s: &str) -> bool {
    let b = s.as_bytes();
    let mut i = 0;
    if b.get(i) == Some(&b'-') {
        i += 1;
    }
    match b.get(i) {
        Some(b'0') => i += 1,
        Some(b'1'..=b'9') => {
            while b.get(i).is_some_and(u8::is_ascii_digit) {
                i += 1;
            }
        }
        _ => return false,
    }
    if b.get(i) == Some(&b'.') {
        i += 1;
        let start = i;
        while b.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        if i == start {
            return false;
        }
    }
    if matches!(b.get(i), Some(b'e' | b'E')) {
        i += 1;
        if matches!(b.get(i), Some(b'+' | b'-')) {
            i += 1;
        }
        let start = i;
        while b.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        if i == start {
            return false;
        }
    }
    i == b.len()
}

/// The entries a struct-valued field ends up with, the way Go decodes into a pointer or struct:
/// objects under the same name are merged in order, a `null` resets (pointer fields only, with
/// `reset_on_null`), anything else is a type error. `Ok(None)` means absent or reset.
pub(crate) fn merged_object(
    e: &Entries,
    name: &str,
    reset_on_null: bool,
) -> Result<Option<Vec<(String, Node)>>, Mismatch> {
    let mut acc: Option<Vec<(String, Node)>> = None;
    for n in occurrences(e, name) {
        match n {
            Node::Null if reset_on_null => acc = None,
            Node::Null => {}
            Node::Object(o) => acc.get_or_insert_with(Vec::new).extend(o.iter().cloned()),
            _ => return Err(Mismatch),
        }
    }
    Ok(acc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_like_go() {
        let b = to_vec_compact(&"a<b>&c\u{2028}\u{2029}d\"é").expect("serialises");
        assert_eq!(
            String::from_utf8(b).expect("utf8"),
            "\"a\\u003cb\\u003e\\u0026c\\u2028\\u2029d\\\"é\""
        );
    }

    #[test]
    fn indents_with_one_space_and_no_final_newline() {
        #[derive(Serialize)]
        struct S {
            a: u8,
            b: Vec<u8>,
            c: Vec<u8>,
        }
        let b = to_vec_indent(&S {
            a: 1,
            b: vec![],
            c: vec![2],
        })
        .expect("serialises");
        assert_eq!(
            String::from_utf8(b).expect("utf8"),
            "{\n \"a\": 1,\n \"b\": [],\n \"c\": [\n  2\n ]\n}"
        );
    }

    #[test]
    fn keys_fold_like_go() {
        let n = parse("{\"OK\":true,\"o\\u212a\":false,\"X\":1}".as_bytes()).expect("parses");
        let e = object(&n).expect("object");
        assert_eq!(bool_field(e, "ok"), Ok(Some(false)));
        assert_eq!(i64_field(e, "x"), Ok(Some(1)));
    }

    #[test]
    fn null_leaves_value_alone_and_wrong_type_is_an_error() {
        let n = parse(br#"{"a":"x","a":null,"b":1,"b":"s"}"#).expect("parses");
        let e = object(&n).expect("object");
        assert_eq!(str_field(e, "a"), Ok(Some("x")));
        assert_eq!(i64_field(e, "b"), Err(Mismatch));
    }

    #[test]
    fn json_number_grammar() {
        for ok in ["0", "-0", "23", "1.5", "1e2", "1E+2", "-1.5e-3"] {
            assert!(is_json_number(ok), "{ok}");
        }
        for bad in ["", " 5", "023", "+5", "1.", ".5", "1e", "abc", "5 "] {
            assert!(!is_json_number(bad), "{bad:?}");
        }
    }

    #[test]
    fn trailing_text_and_truncation_fail() {
        assert!(parse(b"{} x").is_err());
        assert!(parse(b"{\"a\":").is_err());
        assert!(parse(b"").is_err());
    }
}
