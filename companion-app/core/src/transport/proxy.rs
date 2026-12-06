//! Which proxy a request goes through: Go's `http.ProxyFromEnvironment`, which the Go companion
//! used, rule for rule. `HTTPS_PROXY` serves `https` URLs and `HTTP_PROXY` (ignored in a CGI
//! environment) `http` URLs, each with its lower-case spelling as the fallback; `NO_PROXY` keeps
//! hosts off the proxy; `localhost` and loopback addresses never use one; `ALL_PROXY` is not read.
//! (`ureq`'s own environment lookup reads `ALL_PROXY` and ignores `NO_PROXY`, so it is not used.)
#![deny(missing_docs, clippy::unwrap_used, clippy::expect_used)]

use std::net::IpAddr;

/// One `NO_PROXY` entry.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Rule {
    /// `*`: nothing uses the proxy.
    All,
    Ip(IpAddr, Option<String>),
    Cidr(IpAddr, u8),
    /// A domain with its leading dot; `bare` also matches the name without the dot.
    Domain {
        dotted: String,
        port: Option<String>,
        bare: bool,
    },
}

/// The proxy settings of the environment, read once.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct ProxyEnv {
    /// For `https` URLs.
    pub(super) https: Option<String>,
    /// For `http` URLs.
    pub(super) http: Option<String>,
    rules: Vec<Rule>,
}

fn pick(get: &impl Fn(&str) -> Option<String>, upper: &str) -> Option<String> {
    get(upper)
        .filter(|v| !v.is_empty())
        .or_else(|| get(&upper.to_ascii_lowercase()))
        .filter(|v| !v.is_empty())
}

impl ProxyEnv {
    /// Read the process environment.
    pub(super) fn from_env() -> Self {
        Self::from_lookup(|k| std::env::var(k).ok())
    }

    /// Read settings through `get`, the way [`from_env`](Self::from_env) reads the environment.
    pub(super) fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Self {
        let cgi = get("REQUEST_METHOD").is_some_and(|v| !v.is_empty());
        Self {
            https: pick(&get, "HTTPS_PROXY"),
            http: if cgi { None } else { pick(&get, "HTTP_PROXY") },
            rules: parse_rules(&pick(&get, "NO_PROXY").unwrap_or_default()),
        }
    }

    /// The proxy for `url`, if it should use one.
    pub(super) fn for_url(&self, url: &str) -> Option<&str> {
        let (scheme, rest) = url.split_once("://")?;
        let proxy = match scheme.to_ascii_lowercase().as_str() {
            "https" => self.https.as_deref()?,
            "http" => self.http.as_deref()?,
            _ => return None,
        };
        let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
        let authority = authority.rsplit('@').next().unwrap_or("");
        let (host, port) = split_host_port(authority);
        let port = port.map_or_else(
            || {
                (if scheme.eq_ignore_ascii_case("https") {
                    "443"
                } else {
                    "80"
                })
                .to_owned()
            },
            str::to_owned,
        );
        self.uses_proxy(&host.to_ascii_lowercase(), &port).then_some(proxy)
    }

    fn uses_proxy(&self, host: &str, port: &str) -> bool {
        if host == "localhost" {
            return false;
        }
        let ip = host.split('%').next().and_then(|h| h.parse::<IpAddr>().ok());
        if ip.is_some_and(|i| i.is_loopback()) {
            return false;
        }
        for r in &self.rules {
            let hit = match r {
                Rule::All => true,
                Rule::Ip(want, p) => ip == Some(*want) && p.as_deref().is_none_or(|p| p == port),
                Rule::Cidr(net, bits) => ip.is_some_and(|i| in_cidr(i, *net, *bits)),
                Rule::Domain { dotted, port: p, bare } => {
                    (host.ends_with(dotted.as_str()) || (*bare && host == &dotted[1..]))
                        && p.as_deref().is_none_or(|p| p == port)
                }
            };
            if hit {
                return false;
            }
        }
        true
    }
}

/// `host`, `host:port`, `[v6]`, `[v6]:port`; the brackets are dropped.
fn split_host_port(a: &str) -> (&str, Option<&str>) {
    if let Some(r) = a.strip_prefix('[') {
        return match r.split_once(']') {
            Some((h, rest)) => (h, rest.strip_prefix(':').filter(|p| !p.is_empty())),
            None => (r, None),
        };
    }
    match a.rsplit_once(':') {
        Some((h, p)) if !h.contains(':') => (h, Some(p).filter(|p| !p.is_empty())),
        _ => (a, None),
    }
}

fn in_cidr(ip: IpAddr, net: IpAddr, bits: u8) -> bool {
    match (ip, net) {
        (IpAddr::V4(a), IpAddr::V4(n)) if bits <= 32 => {
            let m = u32::MAX.checked_shl(32 - u32::from(bits)).unwrap_or(0);
            u32::from(a) & m == u32::from(n) & m
        }
        (IpAddr::V6(a), IpAddr::V6(n)) if bits <= 128 => {
            let m = u128::MAX.checked_shl(128 - u32::from(bits)).unwrap_or(0);
            u128::from(a) & m == u128::from(n) & m
        }
        _ => false,
    }
}

fn parse_rules(list: &str) -> Vec<Rule> {
    let mut out = Vec::new();
    for raw in list.split(',') {
        let mut p = raw.trim().to_ascii_lowercase();
        if p.is_empty() {
            continue;
        }
        if p == "*" {
            return vec![Rule::All];
        }
        if let Some((net, bits)) = p.split_once('/')
            && let (Ok(n), Ok(b)) = (net.parse::<IpAddr>(), bits.parse::<u8>())
        {
            out.push(Rule::Cidr(n, b));
            continue;
        }
        let (h, port) = split_host_port(&p);
        let port = port.map(str::to_owned);
        let h = h.to_owned();
        if h.is_empty() {
            continue;
        }
        if let Ok(ip) = h.parse::<IpAddr>() {
            out.push(Rule::Ip(ip, port));
            continue;
        }
        p = h;
        if p.starts_with('*') {
            p.remove(0);
        }
        let bare = !p.starts_with('.');
        if bare {
            p.insert(0, '.');
        }
        out.push(Rule::Domain { dotted: p, port, bare });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn env(pairs: &[(&str, &str)]) -> ProxyEnv {
        let m: HashMap<String, String> = pairs.iter().map(|(k, v)| ((*k).into(), (*v).into())).collect();
        ProxyEnv::from_lookup(|k| m.get(k).cloned())
    }

    #[test]
    fn scheme_picks_the_variable_and_all_proxy_is_not_read() {
        let e = env(&[
            ("HTTPS_PROXY", "http://s:1"),
            ("http_proxy", "http://p:2"),
            ("ALL_PROXY", "http://a:3"),
        ]);
        assert_eq!(e.for_url("https://hub.example/x"), Some("http://s:1"));
        assert_eq!(e.for_url("http://hub.example/x"), Some("http://p:2"));
        assert_eq!(env(&[("ALL_PROXY", "http://a:3")]).for_url("https://hub.example"), None);
        assert_eq!(
            env(&[("HTTP_PROXY", "http://p:2")]).for_url("https://hub.example"),
            None
        );
    }

    #[test]
    fn upper_case_wins_and_cgi_ignores_http_proxy() {
        let e = env(&[("HTTPS_PROXY", "http://up:1"), ("https_proxy", "http://low:1")]);
        assert_eq!(e.for_url("https://h.example"), Some("http://up:1"));
        let cgi = env(&[("HTTP_PROXY", "http://p:2"), ("REQUEST_METHOD", "GET")]);
        assert_eq!(cgi.for_url("http://h.example"), None);
    }

    #[test]
    fn loopback_never_uses_a_proxy() {
        let e = env(&[("HTTPS_PROXY", "http://s:1"), ("HTTP_PROXY", "http://s:1")]);
        for u in [
            "http://localhost:80",
            "http://127.0.0.1:9",
            "https://[::1]/x",
            "http://LOCALHOST",
        ] {
            assert_eq!(e.for_url(u), None, "{u}");
        }
    }

    #[test]
    fn no_proxy_rules() {
        let e = env(&[
            ("HTTPS_PROXY", "http://s:1"),
            (
                "NO_PROXY",
                "example.org, .internal ,*.corp,10.0.0.0/8,192.168.1.5:8443,other.test:8080",
            ),
        ]);
        let direct = |u: &str| e.for_url(u).is_none();
        assert!(direct("https://example.org"));
        assert!(direct("https://www.example.org"));
        assert!(!direct("https://notexample.org"));
        assert!(direct("https://a.internal"));
        assert!(!direct("https://internal.example"));
        assert!(direct("https://x.corp"));
        assert!(direct("https://10.1.2.3"));
        assert!(!direct("https://11.1.2.3"));
        assert!(direct("https://192.168.1.5:8443"));
        assert!(!direct("https://192.168.1.5"));
        assert!(direct("https://other.test:8080"));
        assert!(!direct("https://other.test"));
        assert!(
            env(&[("HTTPS_PROXY", "http://s:1"), ("NO_PROXY", "*")])
                .for_url("https://h.example")
                .is_none()
        );
    }
}
