//! The hub's address: checked and normalised the way Go's `url.Parse` plus the companion's rules
//! did, because the golden table `hub/origin.json` is the specification and it was written from
//! Go's answers. The address is `https://host[:port]`, or `http` for this computer, with no user,
//! path, query or fragment. The `url` crate is not used: it lowercases the host and drops default
//! ports, which Go's parser does not.
//!
//! Where this parser differs from Go it is stricter, never looser; the one known case is a host
//! that percent-decodes to bytes that are not UTF-8.
#![deny(missing_docs, clippy::unwrap_used, clippy::expect_used)]

use std::net::IpAddr;

/// Why an address is refused. The messages are shown to the member as they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum OriginError {
    /// The text is not a URL with a host.
    #[error("that is not an address like https://example.org")]
    NotAnAddress,
    /// It has a user, path, query or fragment.
    #[error("the address must be only the site's origin, like https://example.org")]
    NotOnlyOrigin,
    /// `http` on a host that is not this computer.
    #[error("http is only accepted for this computer; use https")]
    HttpNotLocal,
    /// A scheme other than `https` or `http`.
    #[error("the address must start with https://")]
    WrongScheme,
}

use OriginError::{HttpNotLocal, NotAnAddress, NotOnlyOrigin, WrongScheme};

/// Check and normalise the hub's address: `https`, or `http` on a loopback host, with no user,
/// path, query or fragment. Returns `scheme://host[:port]`.
pub fn parse_origin(input: &str) -> Result<String, OriginError> {
    let s = input.trim();
    if s.bytes().any(|b| b < 0x20 || b == 0x7f) {
        return Err(NotAnAddress);
    }
    let (rest, fragment) = s.split_once('#').unwrap_or((s, ""));
    let (scheme, rest) = split_scheme(rest)?;
    let has_query = rest.contains('?');
    let rest = rest.split('?').next().unwrap_or("");
    if !rest.starts_with('/') {
        // Opaque ("https:host") or no host at all.
        return Err(NotAnAddress);
    }
    if !rest.starts_with("//") || (scheme.is_empty() && rest.starts_with("///")) {
        return Err(NotAnAddress);
    }
    let after = &rest[2..];
    let (authority, path) = after.split_at(after.find('/').unwrap_or(after.len()));
    let (has_user, host_part) = match authority.rfind('@') {
        Some(i) => {
            if !valid_userinfo(&authority[..i]) {
                return Err(NotAnAddress);
            }
            (true, &authority[i + 1..])
        }
        None => (false, authority),
    };
    let host = parse_host(host_part)?;
    if host.is_empty() {
        return Err(NotAnAddress);
    }
    if !escapes_valid(path) || !escapes_valid(fragment) {
        return Err(NotAnAddress);
    }
    if has_user || has_query || !(path.is_empty() || path == "/") || !fragment.is_empty() {
        return Err(NotOnlyOrigin);
    }
    match scheme.as_str() {
        "https" => {}
        "http" => {
            let h = hostname(&host);
            let loopback = h.parse::<IpAddr>().is_ok_and(|ip| ip.to_canonical().is_loopback());
            if h != "localhost" && !loopback {
                return Err(HttpNotLocal);
            }
        }
        _ => return Err(WrongScheme),
    }
    Ok(format!("{scheme}://{host}"))
}

/// Go's `getScheme`: a leading `letter (letter | digit | + - .)*` followed by `:`.
fn split_scheme(s: &str) -> Result<(String, &str), OriginError> {
    for (i, c) in s.char_indices() {
        match c {
            'a'..='z' | 'A'..='Z' => {}
            '0'..='9' | '+' | '-' | '.' if i > 0 => {}
            ':' if i > 0 => return Ok((s[..i].to_ascii_lowercase(), &s[i + 1..])),
            ':' => return Err(NotAnAddress),
            _ => return Ok((String::new(), s)),
        }
    }
    Ok((String::new(), s))
}

fn hex(b: u8) -> Option<u8> {
    char::from(b).to_digit(16).and_then(|d| u8::try_from(d).ok())
}

/// Every `%` is followed by two hex digits.
fn escapes_valid(s: &str) -> bool {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            match (b.get(i + 1).and_then(|&x| hex(x)), b.get(i + 2).and_then(|&x| hex(x))) {
                (Some(_), Some(_)) => {}
                _ => return false,
            }
            i += 3;
        } else {
            i += 1;
        }
    }
    true
}

/// Go's `validUserinfo`.
fn valid_userinfo(s: &str) -> bool {
    s.chars()
        .all(|c| c.is_ascii_alphanumeric() || "-._:~!$&'()*+,;=%@".contains(c))
        && escapes_valid(s)
}

/// An ASCII byte that Go's host rules let through unescaped.
fn host_char_ok(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b"-_.~!$&'()*+,;=:[]<>\"".contains(&b)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Host,
    Zone,
}

/// Go's `unescape` in host or zone mode; `None` is an error. `%25` decodes to `%`; in a host any
/// other escape of an ASCII byte is refused, in a zone only bytes a host may hold are accepted.
fn unescape(s: &str, mode: Mode) -> Option<Vec<u8>> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let (h1, h2) = (hex(*b.get(i + 1)?)?, hex(*b.get(i + 2)?)?);
            let v = h1 << 4 | h2;
            let is_percent = &b[i..i + 3] == b"%25";
            match mode {
                Mode::Host if h1 < 8 && !is_percent => return None,
                Mode::Zone if !is_percent && v != b' ' && !(v < 0x80 && host_char_ok(v)) => return None,
                _ => {}
            }
            out.push(v);
            i += 3;
        } else {
            if b[i] < 0x80 && !host_char_ok(b[i]) {
                return None;
            }
            out.push(b[i]);
            i += 1;
        }
    }
    Some(out)
}

fn valid_optional_port(p: &str) -> bool {
    match p.strip_prefix(':') {
        None => p.is_empty(),
        Some(d) => d.bytes().all(|b| b.is_ascii_digit()),
    }
}

/// Go's `parseHost`: the host as it is stored (escapes decoded).
fn parse_host(host: &str) -> Result<String, OriginError> {
    let decoded = if host.starts_with('[') {
        let close = host.rfind(']').ok_or(NotAnAddress)?;
        if !valid_optional_port(&host[close + 1..]) {
            return Err(NotAnAddress);
        }
        match host[..close].find("%25") {
            Some(zone) => {
                let mut v = unescape(&host[..zone], Mode::Host).ok_or(NotAnAddress)?;
                v.extend(unescape(&host[zone..close], Mode::Zone).ok_or(NotAnAddress)?);
                v.extend(unescape(&host[close..], Mode::Host).ok_or(NotAnAddress)?);
                v
            }
            None => unescape(host, Mode::Host).ok_or(NotAnAddress)?,
        }
    } else {
        if let Some(i) = host.rfind(':')
            && !valid_optional_port(&host[i..])
        {
            return Err(NotAnAddress);
        }
        unescape(host, Mode::Host).ok_or(NotAnAddress)?
    };
    // Go keeps the raw bytes; a host that is not UTF-8 is refused here (stricter).
    let decoded = String::from_utf8(decoded).map_err(|_| NotAnAddress)?;
    if decoded.starts_with('[') {
        let close = decoded.rfind(']').ok_or(NotAnAddress)?;
        if !is_ipv6_literal(&decoded[1..close]) {
            return Err(NotAnAddress);
        }
    }
    Ok(decoded)
}

/// Since Go 1.24.8 (RFC 3986): only an IPv6 address, optionally with a non-empty zone, may be
/// enclosed in brackets (`netip.ParseAddr` and not `Is4`). IPv4-mapped addresses are fine.
fn is_ipv6_literal(s: &str) -> bool {
    let (addr, zone) = match s.split_once('%') {
        Some((a, z)) => (a, Some(z)),
        None => (s, None),
    };
    zone.is_none_or(|z| !z.is_empty()) && addr.parse::<std::net::Ipv6Addr>().is_ok()
}

/// Go's `URL.Hostname`: the host without its port and without brackets.
fn hostname(host: &str) -> &str {
    let h = match host.rfind(':') {
        Some(i) if valid_optional_port(&host[i..]) => &host[..i],
        _ => host,
    };
    h.strip_prefix('[').and_then(|x| x.strip_suffix(']')).unwrap_or(h)
}
