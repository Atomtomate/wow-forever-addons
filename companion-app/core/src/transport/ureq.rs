//! The real transport: blocking HTTPS with `ureq` and `rustls` (crypto provider `ring`, bundled
//! root certificates), so the program needs no system TLS library and no async runtime. Enabled by
//! the default `http` feature; the app calls it from `spawn_blocking`, a headless program from a
//! thread.
//!
//! Not unit-tested against the real hub (the PC does that); `tests/http_loopback.rs` proves the
//! rules of [`super`] over a loopback socket: redirects are not followed, error statuses are
//! answers, a long body is refused, and a TLS handshake fails cleanly instead of panicking for
//! lack of a crypto provider.
#![deny(missing_docs, clippy::unwrap_used, clippy::expect_used)]

use super::proxy::ProxyEnv;
use super::{MAX_ANSWER_BYTES, Request, Response, Transport, TransportError};
use ::ureq::config::AutoHeaderValue;
use ::ureq::tls::{TlsConfig, TlsProvider};
use ::ureq::{Agent, Error, Proxy};
use std::sync::Arc;
use std::time::Duration;

/// A [`Transport`] over `ureq`.
#[derive(Debug, Clone)]
pub struct UreqTransport {
    direct: Agent,
    /// One agent per proxy URL in use, made when the transport is.
    proxied: Vec<(String, Agent)>,
    env: ProxyEnv,
}

impl UreqTransport {
    /// A transport that gives up on a request after `timeout` in all, and uses the proxy the
    /// environment names exactly as Go's `http.ProxyFromEnvironment` does: see the `proxy` module.
    pub fn new(timeout: Duration) -> Self {
        Self::build(timeout, ProxyEnv::from_env())
    }

    /// As [`new`](Self::new) but never through a proxy: for tests on a loopback address.
    pub fn direct(timeout: Duration) -> Self {
        Self::build(timeout, ProxyEnv::default())
    }

    fn build(timeout: Duration, env: ProxyEnv) -> Self {
        let direct = agent(timeout, None);
        let mut proxied: Vec<(String, Agent)> = Vec::new();
        for url in [&env.https, &env.http].into_iter().flatten() {
            if proxied.iter().all(|(u, _)| u != url)
                && let Ok(p) = Proxy::new(url)
            {
                proxied.push((url.clone(), agent(timeout, Some(p))));
            }
        }
        Self { direct, proxied, env }
    }

    /// The agent for `url`: the proxy's, or the direct one when none applies. A proxy setting
    /// that is not a usable address fails the request, as in Go, and never goes direct.
    fn agent_for(&self, url: &str) -> Result<&Agent, TransportError> {
        match self.env.for_url(url) {
            None => Ok(&self.direct),
            Some(p) => self
                .proxied
                .iter()
                .find(|(u, _)| u == p)
                .map(|(_, a)| a)
                .ok_or_else(|| TransportError::Failed("the proxy address in the environment is not usable".into())),
        }
    }
}

fn agent(timeout: Duration, proxy: Option<Proxy>) -> Agent {
    // rustls 0.23.48 deprecates its `ring` provider because it has no post-quantum key exchange;
    // the hub's TLS terminator falls back to X25519. Chosen over `aws-lc-rs` because crates need
    // no C toolchain beyond what the Tauri build already needs (`.claude/agents.local.md`, Rust
    // rules); `aws-lc-rs` wants cmake and NASM on Windows.
    #[allow(deprecated)]
    let provider = Arc::new(::rustls::crypto::ring::default_provider());
    let tls = TlsConfig::builder()
        .provider(TlsProvider::Rustls)
        .unversioned_rustls_crypto_provider(provider)
        .build();
    let b = Agent::config_builder()
        .tls_config(tls)
        .proxy(proxy)
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_global(Some(timeout))
        .user_agent(AutoHeaderValue::None)
        .accept(AutoHeaderValue::None)
        .accept_encoding(AutoHeaderValue::None);
    Agent::new_with_config(b.build())
}

impl Transport for UreqTransport {
    fn post(&self, req: &Request<'_>) -> Result<Response, TransportError> {
        let mut r = self.agent_for(req.url)?.post(req.url);
        for (k, v) in req.headers {
            r = r.header(*k, *v);
        }
        let resp = r.send(req.body).map_err(failed)?;
        let status = resp.status().as_u16();
        let mut body = resp.into_body();
        let bytes = body
            .with_config()
            .limit(MAX_ANSWER_BYTES as u64 + 1)
            .read_to_vec()
            .map_err(failed)?;
        if bytes.len() > MAX_ANSWER_BYTES {
            return Err(TransportError::TooLarge);
        }
        Ok(Response { status, body: bytes })
    }
}

fn failed(e: Error) -> TransportError {
    match e {
        Error::BodyExceedsLimit(_) => TransportError::TooLarge,
        e => TransportError::Failed(e.to_string()),
    }
}
