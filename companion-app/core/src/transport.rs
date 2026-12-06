//! The one seam to the network: [`Transport`] sends a POST and brings back the status and body.
//!
//! Three parties meet here and none owns the seam: the client in [`crate::hub`] calls it, the real
//! implementation ([`ureq`], behind the default `http` feature) and the in-process fake hub
//! ([`crate::fake_hub`], behind `fake-hub`) implement it. Callers of the real one in a headless
//! program and in the Tauri app use the same type.
//!
//! The contract for an implementation, which the client relies on:
//! - it never follows a redirect: a 3xx is returned as a [`Response`], because the path a request
//!   is signed with must be the path the hub saw;
//! - a 4xx or 5xx status is a [`Response`], not an error; an error is for "no answer": a refused
//!   connection, a timeout, a body over [`MAX_ANSWER_BYTES`];
//! - it sends exactly the headers it is given, and none of its own that identify the program
//!   (the contract fixes the `User-Agent`, `docs/CONTRACT.md` §3);
//! - it is bounded by a timeout set when it is made. There is no way to stop a request in flight:
//!   a stop request (piece 9's `systemctl stop`, a Quit in the app) waits at most that timeout.
//!
//! Every method takes `&self` and the trait is `Send + Sync`: one transport is shared by every
//! holder, through an `Arc` when it must be `'static` (see the ownership rule in the crate docs).
#![deny(missing_docs, clippy::unwrap_used, clippy::expect_used)]

pub use crate::wire::MAX_ANSWER_BYTES;

#[cfg(feature = "http")]
mod proxy;
#[cfg(feature = "http")]
pub mod ureq;

/// One POST to send.
#[derive(Debug, Clone, Copy)]
pub struct Request<'a> {
    /// The full URL: the hub's origin and the route.
    pub url: &'a str,
    /// Header names and values, sent as given.
    pub headers: &'a [(&'a str, &'a str)],
    /// The body, sent as given.
    pub body: &'a [u8],
}

impl Request<'_> {
    /// The value of the header called `name` (compared without regard to case), if present.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| *v)
    }

    /// The path part of the URL, from the first `/` after the host.
    pub fn path(&self) -> &str {
        let after_scheme = self.url.split_once("://").map_or(self.url, |(_, rest)| rest);
        after_scheme.find('/').map_or("/", |i| &after_scheme[i..])
    }
}

/// What the server answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    /// The HTTP status code.
    pub status: u16,
    /// The body, at most [`MAX_ANSWER_BYTES`].
    pub body: Vec<u8>,
}

/// No answer was obtained.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TransportError {
    /// The body is longer than [`MAX_ANSWER_BYTES`].
    #[error("answer unreadable or too large")]
    TooLarge,
    /// The request failed before an answer was complete (connection, TLS, timeout, reading).
    #[error("{0}")]
    Failed(String),
}

/// Sends requests to the hub.
pub trait Transport: Send + Sync {
    /// Send one POST and return what came back, under the rules in the module documentation.
    fn post(&self, req: &Request<'_>) -> Result<Response, TransportError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_is_taken_after_the_host() {
        let req = |url| Request {
            url,
            headers: &[("Content-Type", "x")],
            body: b"",
        };
        assert_eq!(req("https://hub.test/api/companion/sync").path(), "/api/companion/sync");
        assert_eq!(req("http://127.0.0.1:3000/a").path(), "/a");
        assert_eq!(req("https://hub.test").path(), "/");
        assert_eq!(req("https://hub.test/").header("content-type"), Some("x"));
    }
}
