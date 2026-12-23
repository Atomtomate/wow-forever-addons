//! The canonical form of the golden vectors, written by hand (the Go generator has the other
//! half in `companion/cmd/golden-coreb/main.go`) so that neither side depends on a JSON
//! library's string or float formatting.
//!
//! Strings: bytes 0x20-0x7e literal, except `"` and `\` (escaped); every other byte `\u00XX`.
//! Values: `["nil"]`, `["b",true]`, `["s","..."]`, `["t",[[K,V],...]]` in source order,
//! numbers `["i",N]` when integral, below 2^53 and not -0, else `["f","<16 hex of the bits>"]`.

use forever_friends_core::savedvars::{Snapshot, Value, parse};

/// A canonical string, lossless for bytes.
pub fn qs(s: &[u8]) -> String {
    let mut out = String::from("\"");
    for &c in s {
        match c {
            b'"' | b'\\' => {
                out.push('\\');
                out.push(c as char);
            }
            0x20..=0x7e => out.push(c as char),
            _ => out.push_str(&format!("\\u{c:04x}")),
        }
    }
    out.push('"');
    out
}

/// A canonical number.
pub fn num(f: f64) -> String {
    if f == f.trunc() && f.abs() < 9_007_199_254_740_992.0 && !(f == 0.0 && f.is_sign_negative()) {
        format!("[\"i\",{}]", f as i64)
    } else {
        format!("[\"f\",\"{:016x}\"]", f.to_bits())
    }
}

/// A canonical value.
pub fn value(v: &Value) -> String {
    match v {
        Value::Nil => "[\"nil\"]".to_string(),
        Value::Bool(b) => format!("[\"b\",{b}]"),
        Value::Num(f) => num(*f),
        Value::Str(s) => format!("[\"s\",{}]", qs(s)),
        Value::Table(t) => {
            let items: Vec<String> = t
                .keys
                .iter()
                .zip(&t.vals)
                .map(|(k, v)| format!("[{},{}]", value(k), value(v)))
                .collect();
            format!("[\"t\",[{}]]", items.join(","))
        }
    }
}

/// What `read` found, without fingerprints:
/// `{"files":[[path,ok,kind],...],"characters":[[name,realm,class,race,race_id,level,seen,[[id,rank,max],...]],...]}`.
pub fn snapshot(s: &Snapshot) -> String {
    let files: Vec<String> = s
        .files
        .iter()
        .map(|f| {
            let kind = f.problem.as_ref().map_or("", |p| p.kind());
            format!("[{},{},{}]", qs(f.path.as_bytes()), f.ok(), qs(kind.as_bytes()))
        })
        .collect();
    let chars: Vec<String> = s
        .characters
        .iter()
        .map(|c| {
            let skills: Vec<String> = c
                .skills
                .iter()
                .map(|k| format!("[{},{},{}]", k.id, k.rank, k.max))
                .collect();
            format!(
                "[{},{},{},{},{},{},{},[{}]]",
                qs(c.name.as_bytes()),
                qs(c.realm.as_bytes()),
                qs(c.class.as_bytes()),
                qs(c.race.as_bytes()),
                c.race_id,
                c.level,
                c.seen,
                skills.join(",")
            )
        })
        .collect();
    format!(
        "{{\"files\":[{}],\"characters\":[{}]}}\n",
        files.join(","),
        chars.join(",")
    )
}

/// The top-level assignments sorted by name, or the syntax error; ends in LF.
pub fn top(src: &[u8]) -> String {
    match parse(src) {
        Err(_) => "{\"error\":\"syntax\"}\n".to_string(),
        Ok(map) => {
            let items: Vec<String> = map
                .iter()
                .map(|(n, v)| format!("[{},{}]", qs(n.as_bytes()), value(v)))
                .collect();
            format!("[{}]\n", items.join(","))
        }
    }
}
