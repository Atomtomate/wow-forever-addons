//! Logic for the Forever Friends companion app that needs no window.
//!
//! No Tauri or GUI dependency, so `cargo test -p forever-friends-core` runs on a machine that has
//! only a Rust toolchain, and the same code runs headless (the Steam Deck user service) and inside
//! the tray app. It reaches the network, the clock, randomness and the file system only through
//! seams the caller passes in: [`transport::Transport`], [`clock::Clock`] and [`clock::Sleeper`],
//! [`key::KeySource`], and a folder path ([`config::ConfigDir`]). The real transport
//! ([`transport::ureq`], blocking, rustls) is in this crate behind the default `http` feature, so
//! both callers share it; the `fake-hub` feature adds an in-process hub for tests. The API is
//! blocking: the app calls it from `spawn_blocking`, a headless program from a thread.
//!
//! # Ownership of the seams
//!
//! Every seam trait is `Send + Sync`. Values made per call borrow them: [`hub::Client`] and
//! [`link::Env`] hold `&dyn` references and live for one operation. Long-lived holders
//! ([`app_log::Logger`], [`config::Store`], whatever the app keeps in managed state) are shared
//! through `Arc`. Build the per-call values inside the closure that runs on the blocking thread.

pub mod addons;
pub mod app_log;
pub mod atomic_file;
pub mod clock;
pub mod config;
pub mod connect;
#[cfg(any(test, feature = "fake-hub"))]
pub mod fake_hub;
pub mod hub;
mod jsonio;
pub mod key;
pub mod link;
pub mod transport;
pub mod wire;

pub mod dataaddon;
pub mod gamefind;
pub mod install;
pub mod instance;
pub mod pathx;
pub mod platform;
pub mod savedvars;
pub mod service;
pub mod syncer;

/// The app's version, from the workspace's `Cargo.toml`.
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_not_empty() {
        assert!(!version().is_empty());
    }
}
