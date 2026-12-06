//! The canonical form of the golden vectors, written by hand (the Go generator has the other
//! half in `companion/cmd/golden-coreb/main.go`) so that neither side depends on a JSON
//! library's string or float formatting.
//!
//! Strings: bytes 0x20-0x7e literal, except `"` and `\` (escaped); every other byte `\u00XX`.
//! Values: `["nil"]`, `["b",true]`, `["s","..."]`, `["t",[[K,V],...]]` in source order,
//! numbers `["i",N]` when integral, below 2^53 and not -0, else `["f","<16 hex of the bits>"]`.

use forever_friends_core::savedvars::{Value, parse};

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
