//! The real transport over a loopback socket: the rules of `transport` hold for `ureq`.
#![cfg(feature = "http")]

use forever_friends_core::transport::ureq::UreqTransport;
use forever_friends_core::transport::{MAX_ANSWER_BYTES, Request, Transport, TransportError};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::Duration;

/// How long the test server waits on a client before it gives up: well past the 5 s the client
/// allows itself, so the server never closes first while the client still reads.
const SERVER_BACKSTOP: Duration = Duration::from_secs(60);

/// Serve one raw answer to one connection; returns the address and the request head it saw.
fn serve(answer: Vec<u8>) -> (String, std::thread::JoinHandle<String>) {
    serve_with(answer, true)
}

/// As [`serve`]; with `read_request` false the answer is sent at once, for a client that speaks
/// something other than HTTP first (a TLS hello has no blank line to wait for).
fn serve_with(answer: Vec<u8>, read_request: bool) -> (String, std::thread::JoinHandle<String>) {
    let l = TcpListener::bind("127.0.0.1:0").expect("bind");
    let addr = format!("127.0.0.1:{}", l.local_addr().expect("addr").port());
    let h = std::thread::spawn(move || {
        let (mut c, _) = l.accept().expect("accept");
        // Only a backstop for a client that hangs, longer than the client's own timeout. A short
        // one broke the 4 MiB answers on Windows: there a receive that times out leaves the
        // socket unusable, and closing it then can reset a connection the client is still
        // reading, which drops the answer it has not read yet ("Peer disconnected").
        c.set_read_timeout(Some(SERVER_BACKSTOP)).expect("timeout");
        // Read the whole request, body included: closing a socket that still holds unread data
        // sends a reset, which the client would see as "Peer disconnected" instead of the answer.
        let mut seen = Vec::new();
        let mut buf = [0u8; 4096];
        let head_end = if !read_request {
            0
        } else {
            loop {
                if let Some(i) = seen.windows(4).position(|w| w == b"\r\n\r\n") {
                    break i + 4;
                }
                let n = c.read(&mut buf).unwrap_or(0);
                if n == 0 {
                    break seen.len();
                }
                seen.extend_from_slice(&buf[..n]);
            }
        };
        let head = String::from_utf8_lossy(&seen[..head_end]).to_lowercase();
        let want: usize = head
            .lines()
            .find_map(|l| l.strip_prefix("content-length:").and_then(|v| v.trim().parse().ok()))
            .unwrap_or(0);
        while seen.len() < head_end + want {
            let n = c.read(&mut buf).unwrap_or(0);
            if n == 0 {
                break;
            }
            seen.extend_from_slice(&buf[..n]);
        }
        let _ = c.write_all(&answer);
        let _ = c.flush();
        // Half-close, then wait for the client to finish reading and hang up, so no reset can
        // overtake the answer.
        let _ = c.shutdown(std::net::Shutdown::Write);
        while c.read(&mut buf).map(|n| n > 0).unwrap_or(false) {}
        String::from_utf8_lossy(&seen).into_owned()
    });
    (addr, h)
}

fn http(status: &str, extra: &str, body: &[u8]) -> Vec<u8> {
    let mut v = format!(
        "HTTP/1.1 {status}\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )
    .into_bytes();
    v.extend_from_slice(body);
    v
}

fn post(url: &str) -> Result<forever_friends_core::transport::Response, TransportError> {
    let t = UreqTransport::direct(Duration::from_secs(5));
    t.post(&Request {
        url,
        headers: &[("Content-Type", "application/json"), ("X-Ff-Seq", "1")],
        body: b"{}",
    })
}

#[test]
fn a_redirect_is_an_answer_not_followed() {
    for code in ["302 Found", "307 Temporary Redirect"] {
        let (addr, h) = serve(http(code, "Location: http://127.0.0.1:1/elsewhere\r\n", b""));
        let r = post(&format!("http://{addr}/api")).expect("answer");
        assert_eq!(r.status, code[..3].parse::<u16>().expect("code"));
        h.join().expect("server");
    }
}

#[test]
fn error_statuses_are_answers_with_their_body() {
    let (addr, h) = serve(http("409 Conflict", "", br#"{"ok":false,"seq":3}"#));
    let r = post(&format!("http://{addr}/api")).expect("answer");
    assert_eq!(
        (r.status, r.body.as_slice()),
        (409, br#"{"ok":false,"seq":3}"#.as_slice())
    );
    let seen = h.join().expect("server").to_lowercase();
    assert!(seen.contains("x-ff-seq: 1"));
    assert!(
        !seen.contains("user-agent"),
        "no User-Agent unless the caller sets one: {seen}"
    );
    assert!(!seen.contains("accept-encoding"));
}

#[test]
fn a_long_body_is_refused() {
    let (addr, h) = serve(http("200 OK", "", &vec![b' '; MAX_ANSWER_BYTES + 1]));
    let got = post(&format!("http://{addr}/api"));
    assert!(matches!(got, Err(TransportError::TooLarge)), "{got:?}");
    let _ = h.join();
}

#[test]
fn a_body_at_the_limit_is_read() {
    let (addr, h) = serve(http("200 OK", "", &vec![b' '; MAX_ANSWER_BYTES]));
    let got = post(&format!("http://{addr}/api")).map(|r| r.body.len());
    assert!(matches!(got, Ok(MAX_ANSWER_BYTES)), "{got:?}");
    let _ = h.join();
}

#[test]
fn a_tls_handshake_fails_cleanly_without_a_provider_panic() {
    // a plain-text server cannot complete a handshake: an error, not a panic
    let (addr, h) = serve_with(b"not tls".to_vec(), false);
    assert!(matches!(
        post(&format!("https://{addr}/api")),
        Err(TransportError::Failed(_))
    ));
    let _ = h.join();
}

#[test]
fn nothing_listening_is_a_failure() {
    let l = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = l.local_addr().expect("addr").port();
    drop(l);
    assert!(matches!(
        post(&format!("http://127.0.0.1:{port}/api")),
        Err(TransportError::Failed(_))
    ));
}
