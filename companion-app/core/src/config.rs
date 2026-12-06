//! What the companion remembers between runs, in one folder it is given: the link (`config.json`),
//! the moving parts (`state.json`) and the private key (`device.key`). The port of Go's `config`.
//!
//! The folder is a parameter ([`ConfigDir`]): where it lives on each system is the platform
//! module's business, not this one's, and tests pass a temporary folder. Files are written
//! atomically ([`crate::atomic_file`]) with mode 0700 for folders and 0600 for files on Unix, as
//! JSON indented by one space with no trailing newline, exactly as the Go program wrote them.
//! A missing file reads as empty; a truncated or mistyped one is an error, so the caller never
//! carries on from half a link.
//!
//! The one edge towards the network client is the [`SeqStore`] implementation of [`Store`]: the
//! next sequence number is on disk before the request that uses it is sent.
#![deny(missing_docs, clippy::unwrap_used, clippy::expect_used)]

use crate::atomic_file;
use crate::hub::{SeqError, SeqStore};
use crate::jsonio::{self, Entries, Mismatch, Node};
use crate::key::{DeviceKey, KeyError};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

/// Name of the link file inside the folder.
pub const CONFIG_FILE: &str = "config.json";
/// Name of the state file.
pub const STATE_FILE: &str = "state.json";
/// Name of the private key file.
pub const KEY_FILE: &str = "device.key";
/// Name of the log file.
pub const LOG_FILE: &str = "companion.log";
/// Name of the single-instance lock file.
pub const LOCK_FILE: &str = "run.lock";
/// Name of the file whose presence asks a running companion to stop.
pub const STOP_FILE: &str = "stop.request";

/// How often to ask when the hub named no interval.
const DEFAULT_INTERVAL: Duration = Duration::from_secs(5);

/// Why a file could not be read or written.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    /// The file system refused.
    #[error("{0}")]
    Io(#[from] io::Error),
    /// The file is not the JSON the program wrote (truncated, wrong types).
    #[error("{0} is not valid")]
    Invalid(&'static str),
    /// The key file is unusable.
    #[error("{0}")]
    Key(#[from] KeyError),
    /// A value could not be turned into JSON.
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}

/// The config folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigDir(PathBuf);

/// A link the member has not approved yet.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pending {
    /// The code the member types on the site.
    pub code: String,
    /// Unix time the hub forgets the link.
    #[serde(rename = "expires")]
    pub expires_unix: i64,
    /// Seconds between two asks; 0 means the default.
    #[serde(rename = "interval")]
    pub interval_sec: i64,
}

impl Pending {
    /// How often to ask whether the member has approved: the hub's interval, or 5 seconds.
    pub fn interval(&self) -> Duration {
        match u64::try_from(self.interval_sec) {
            Ok(s) if s > 0 => Duration::from_secs(s),
            _ => DEFAULT_INTERVAL,
        }
    }

    fn from_entries(e: &Entries) -> Result<Self, Mismatch> {
        Ok(Self {
            code: jsonio::str_field(e, "code")?.unwrap_or("").to_owned(),
            expires_unix: jsonio::i64_field(e, "expires")?.unwrap_or(0),
            interval_sec: jsonio::i64_field(e, "interval")?.unwrap_or(0),
        })
    }
}

/// The link between this PC and a hub.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// File format version, always 1 when written.
    pub v: i64,
    /// The hub's origin.
    pub hub: String,
    /// The device id the hub made.
    pub device: String,
    /// The PC's name as sent to the hub.
    pub device_name: String,
    /// The member's name once linked.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub member: String,
    /// The game folder the member chose.
    pub game: String,
    /// A link the member has not approved yet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pending: Option<Pending>,
}

impl Config {
    fn from_node(n: &Node) -> Result<Self, Mismatch> {
        let e = jsonio::object(n)?;
        let pending = match jsonio::merged_object(e, "pending", true)? {
            Some(p) => Some(Pending::from_entries(&p)?),
            None => None,
        };
        Ok(Self {
            v: jsonio::i64_field(e, "v")?.unwrap_or(0),
            hub: jsonio::str_field(e, "hub")?.unwrap_or("").to_owned(),
            device: jsonio::str_field(e, "device")?.unwrap_or("").to_owned(),
            device_name: jsonio::str_field(e, "device_name")?.unwrap_or("").to_owned(),
            member: jsonio::str_field(e, "member")?.unwrap_or("").to_owned(),
            game: jsonio::str_field(e, "game")?.unwrap_or("").to_owned(),
            pending,
        })
    }
}

/// What changes while the companion runs.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    /// File format version, always 1 when written.
    pub v: i64,
    /// The last sequence number spent.
    pub seq: u64,
    /// What was uploaded, by character, as a hash; keys are written sorted.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub uploaded: BTreeMap<String, String>,
    /// The version of the member list the companion holds.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub roster_etag: String,
    /// The hash of the `Data.lua` written when `roster_etag` was stored; the etag is sent only
    /// while the file still has it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub roster_hash: String,
    /// Whether the hub revoked this device.
    #[serde(skip_serializing_if = "is_false")]
    pub revoked: bool,
    /// Unix seconds of the last answer from the hub, for `status`; not in the Go program.
    #[serde(skip_serializing_if = "is_zero")]
    pub heard: i64,
}

fn is_zero(n: &i64) -> bool {
    *n == 0
}

fn is_false(b: &bool) -> bool {
    !*b
}

impl State {
    fn from_node(n: &Node) -> Result<Self, Mismatch> {
        let e = jsonio::object(n)?;
        // `uploaded` is a map: objects under the name are merged in order, a null empties it.
        let mut uploaded = BTreeMap::new();
        for v in jsonio::occurrences(e, "uploaded") {
            match v {
                Node::Null => uploaded.clear(),
                Node::Object(entries) => {
                    for (k, val) in entries {
                        let s = match val {
                            Node::String(s) => s.clone(),
                            Node::Null => String::new(),
                            _ => return Err(Mismatch),
                        };
                        uploaded.insert(k.clone(), s);
                    }
                }
                _ => return Err(Mismatch),
            }
        }
        Ok(Self {
            v: jsonio::i64_field(e, "v")?.unwrap_or(0),
            seq: jsonio::u64_field(e, "seq")?.unwrap_or(0),
            uploaded,
            roster_etag: jsonio::str_field(e, "roster_etag")?.unwrap_or("").to_owned(),
            roster_hash: jsonio::str_field(e, "roster_hash")?.unwrap_or("").to_owned(),
            revoked: jsonio::bool_field(e, "revoked")?.unwrap_or(false),
            heard: jsonio::i64_field(e, "heard")?.unwrap_or(0),
        })
    }
}

/// Read a JSON file into `T`; a missing file is `T::default()`.
fn read_json<T: Default>(
    path: &std::path::Path,
    name: &'static str,
    from_node: impl Fn(&Node) -> Result<T, Mismatch>,
) -> Result<T, ConfigError> {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(T::default()),
        Err(e) => return Err(e.into()),
    };
    let node = jsonio::parse(&bytes).map_err(|_| ConfigError::Invalid(name))?;
    from_node(&node).map_err(|_| ConfigError::Invalid(name))
}

fn write_json<T: Serialize>(path: &std::path::Path, v: &T) -> Result<(), ConfigError> {
    let b = jsonio::to_vec_indent(v)?;
    Ok(atomic_file::write(path, &b, 0o700, 0o600)?)
}

/// Where a program keeps its config folder unless told otherwise (`docs/CONTRACT.md` §5), from the
/// environment through `env` so a test passes its own.
pub fn default_dir(env: impl Fn(&str) -> Option<String>) -> PathBuf {
    let var = |k: &str| env(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let home = var("HOME").unwrap_or_default();
    if cfg!(windows) {
        var("LOCALAPPDATA").unwrap_or_default().join("ForeverFriends")
    } else if cfg!(target_os = "macos") {
        home.join("Library/Application Support/forever-friends")
    } else {
        var("XDG_CONFIG_HOME")
            .unwrap_or_else(|| home.join(".config"))
            .join("forever-friends")
    }
}

impl ConfigDir {
    /// The folder at `path`; nothing is created until a file is written.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self(path.into())
    }

    /// The path of a file in the folder.
    pub fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    /// Read `config.json`; a missing file is an empty [`Config`].
    pub fn load(&self) -> Result<Config, ConfigError> {
        read_json(&self.path(CONFIG_FILE), CONFIG_FILE, Config::from_node)
    }

    /// Write `config.json` (with `v` set to 1).
    pub fn save(&self, mut c: Config) -> Result<(), ConfigError> {
        c.v = 1;
        write_json(&self.path(CONFIG_FILE), &c)
    }

    /// Store the private key as PKCS#8 PEM, readable by this user only.
    pub fn save_key(&self, k: &DeviceKey) -> Result<(), ConfigError> {
        Ok(atomic_file::write(
            &self.path(KEY_FILE),
            k.to_pem().as_bytes(),
            0o700,
            0o600,
        )?)
    }

    /// Read the private key.
    pub fn load_key(&self) -> Result<DeviceKey, ConfigError> {
        let text = std::fs::read(self.path(KEY_FILE))?;
        Ok(DeviceKey::from_pem(&String::from_utf8_lossy(&text))?)
    }

    /// Read `state.json`; a missing file is an empty [`State`].
    pub fn open_store(&self) -> Result<Store, ConfigError> {
        let state = read_json(&self.path(STATE_FILE), STATE_FILE, State::from_node)?;
        Ok(Store {
            dir: self.clone(),
            state: Mutex::new(state),
        })
    }
}

/// `state.json` held in memory and written through on every change; the [`SeqStore`] of the
/// client. Long-lived: share it through an `Arc`.
#[derive(Debug)]
pub struct Store {
    dir: ConfigDir,
    state: Mutex<State>,
}

impl Store {
    /// A copy of the state.
    pub fn snapshot(&self) -> State {
        self.lock().clone()
    }

    /// Change the state and write it. The change stays in memory even when the write fails.
    pub fn update(&self, f: impl FnOnce(&mut State)) -> Result<(), ConfigError> {
        let mut s = self.lock();
        f(&mut s);
        s.v = 1;
        write_json(&self.dir.path(STATE_FILE), &*s)
    }

    /// Store and return the next sequence number; it is on disk before it is used.
    pub fn reserve(&self) -> Result<u64, ConfigError> {
        let mut n = 0;
        self.update(|s| {
            s.seq = s.seq.wrapping_add(1);
            n = s.seq;
        })?;
        Ok(n)
    }

    /// Continue from `last`, the number the hub reported as the last it accepted (even when that
    /// is lower than the local one).
    pub fn adopt(&self, last: u64) -> Result<(), ConfigError> {
        self.update(|s| s.seq = last)
    }

    /// Start the state of a new link: a new device has its own sequence and nothing uploaded.
    pub fn reset(&self) -> Result<(), ConfigError> {
        self.update(|s| *s = State::default())
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl SeqStore for Store {
    fn reserve(&self) -> Result<u64, SeqError> {
        Store::reserve(self).map_err(|e| SeqError(e.to_string()))
    }

    fn adopt(&self, last: u64) -> Result<(), SeqError> {
        Store::adopt(self, last).map_err(|e| SeqError(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_dir_follows_the_systems_habit() {
        let env = |k: &str| match k {
            "HOME" => Some("/h".to_owned()),
            "XDG_CONFIG_HOME" => Some(String::new()),
            "LOCALAPPDATA" => Some("L".to_owned()),
            _ => None,
        };
        let got = default_dir(env);
        let want = if cfg!(windows) {
            "L/ForeverFriends"
        } else if cfg!(target_os = "macos") {
            "/h/Library/Application Support/forever-friends"
        } else {
            "/h/.config/forever-friends"
        };
        assert_eq!(got, PathBuf::from(want));
    }

    fn dir() -> (tempfile::TempDir, ConfigDir) {
        let t = tempfile::tempdir().expect("temp dir");
        let d = ConfigDir::new(t.path().join("cfg"));
        (t, d)
    }

    #[test]
    fn key_round_trip_and_mode() {
        let (_t, d) = dir();
        let k = DeviceKey::from_seed(&[7u8; 32]);
        d.save_key(&k).expect("saves");
        assert_eq!(d.load_key().expect("loads").seed(), [7u8; 32]);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let m = std::fs::metadata(d.path(KEY_FILE))
                .expect("metadata")
                .permissions()
                .mode();
            assert_eq!(m & 0o777, 0o600);
        }
    }

    #[test]
    fn config_missing_is_empty_and_round_trips() {
        let (_t, d) = dir();
        assert_eq!(d.load().expect("loads"), Config::default());
        let c = Config {
            hub: "https://h".into(),
            device: "0123456789abcdef".into(),
            pending: Some(Pending {
                code: "HKRT-BCDF".into(),
                expires_unix: 5,
                interval_sec: 0,
            }),
            ..Config::default()
        };
        d.save(c.clone()).expect("saves");
        let got = d.load().expect("loads");
        assert_eq!(got, Config { v: 1, ..c });
    }

    #[test]
    fn seq_monotonic_across_reopen() {
        let (_t, d) = dir();
        let s = d.open_store().expect("opens");
        for want in 1..=3 {
            assert_eq!(s.reserve().expect("reserves"), want);
        }
        let s2 = d.open_store().expect("reopens");
        assert_eq!(s2.reserve().expect("reserves"), 4);
        s2.adopt(40).expect("adopts");
        assert_eq!(s2.reserve().expect("reserves"), 41);
        s2.reset().expect("resets");
        assert_eq!(s2.reserve().expect("reserves"), 1);
    }

    #[test]
    fn truncated_files_are_errors_not_empty() {
        let (_t, d) = dir();
        std::fs::create_dir_all(&d.0).expect("folder");
        std::fs::write(d.path(CONFIG_FILE), br#"{"v":1,"hub":"htt"#).expect("file");
        std::fs::write(d.path(STATE_FILE), b"{\"seq\":").expect("file");
        assert!(matches!(d.load(), Err(ConfigError::Invalid(_))));
        assert!(matches!(d.open_store(), Err(ConfigError::Invalid(_))));
    }

    #[test]
    fn adopt_can_move_backwards() {
        let (_t, d) = dir();
        let s = d.open_store().expect("opens");
        s.update(|st| st.seq = 90).expect("updates");
        s.adopt(3).expect("adopts");
        assert_eq!(s.snapshot().seq, 3);
        assert_eq!(s.reserve().expect("reserves"), 4);
    }

    #[test]
    fn interval_defaults_to_five_seconds() {
        let p = |n| Pending {
            interval_sec: n,
            ..Pending::default()
        };
        assert_eq!(p(0).interval(), Duration::from_secs(5));
        assert_eq!(p(-3).interval(), Duration::from_secs(5));
        assert_eq!(p(7).interval(), Duration::from_secs(7));
    }
}
