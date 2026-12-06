//! The companion's small log: one file, one rotation. It records what happened and why, never
//! keys, signatures, link codes or character names. The port of Go's `applog`.
//!
//! The logger holds an `Arc<dyn Clock>` (long-lived holders share their seams through `Arc`) and
//! the path it is given; it touches nothing else. A line is `2006-01-02T15:04:05Z message`.
#![deny(missing_docs, clippy::unwrap_used, clippy::expect_used)]

use crate::clock::{Clock, format_utc};
use std::ffi::OsString;
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// The log's file and the one it rotates to, for whoever deletes them.
pub fn files(path: &Path) -> [PathBuf; 2] {
    let mut old: OsString = path.as_os_str().to_owned();
    old.push(".1");
    [path.to_path_buf(), PathBuf::from(old)]
}

/// Appends lines to a file and moves it to `path` + `.1` once it is larger than `max` bytes.
pub struct Logger {
    path: PathBuf,
    max: u64,
    clock: Arc<dyn Clock>,
    lock: Mutex<()>,
}

impl fmt::Debug for Logger {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Logger")
            .field("path", &self.path)
            .field("max", &self.max)
            .finish()
    }
}

impl Logger {
    /// A logger writing to `path`; `clock` stamps the lines.
    pub fn new(path: PathBuf, max: u64, clock: Arc<dyn Clock>) -> Self {
        Self {
            path,
            max,
            clock,
            lock: Mutex::new(()),
        }
    }

    /// Write one line. The file is rotated first when it is strictly larger than `max`. A failure
    /// to log is not worth stopping for and is swallowed.
    pub fn log(&self, args: fmt::Arguments<'_>) {
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let parent = self.path.parent().filter(|p| !p.as_os_str().is_empty());
        if parent.is_some_and(|p| make_dirs(p).is_err()) {
            return;
        }
        if fs::metadata(&self.path).is_ok_and(|m| m.len() > self.max) {
            let _ = fs::rename(&self.path, &files(&self.path)[1]);
        }
        let Ok(mut f) = open(&self.path) else { return };
        let line = format!("{} {}\n", format_utc(self.clock.now_unix()), args);
        let _ = f.write_all(line.as_bytes());
    }
}

#[cfg(unix)]
fn make_dirs(dir: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    fs::DirBuilder::new().recursive(true).mode(0o700).create(dir)
}

#[cfg(not(unix))]
fn make_dirs(dir: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dir)
}

#[cfg(unix)]
fn open(path: &Path) -> std::io::Result<fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    OpenOptions::new().append(true).create(true).mode(0o600).open(path)
}

#[cfg(not(unix))]
fn open(path: &Path) -> std::io::Result<fs::File> {
    OpenOptions::new().append(true).create(true).open(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicI64, Ordering};

    struct Fixed(AtomicI64);
    impl Clock for Fixed {
        fn now_unix(&self) -> i64 {
            self.0.load(Ordering::SeqCst)
        }
    }

    fn logger(dir: &Path, max: u64, t: i64) -> Logger {
        Logger::new(dir.join("c.log"), max, Arc::new(Fixed(AtomicI64::new(t))))
    }

    #[test]
    fn log_rotates_once() {
        let dir = tempfile::tempdir().expect("temp dir");
        let l = logger(dir.path(), 100, 0);
        for i in 0..20 {
            l.log(format_args!("line {i} with some padding to fill the file"));
        }
        let cur = fs::read(dir.path().join("c.log")).expect("current");
        let old = fs::read_to_string(dir.path().join("c.log.1")).expect("old");
        assert!(!cur.is_empty() && cur.len() <= 300, "current {}", cur.len());
        assert!(old.starts_with("1970-01-01T00:00:00Z line"), "{old}");
        assert!(!dir.path().join("c.log.2").exists());
    }

    #[test]
    fn rotates_only_when_strictly_larger() {
        let dir = tempfile::tempdir().expect("temp dir");
        let line = "2023-11-14T22:13:20Z x\n".len() as u64;
        let l = logger(dir.path(), line, 1_700_000_000);
        l.log(format_args!("x"));
        l.log(format_args!("x"));
        assert!(!dir.path().join("c.log.1").exists(), "size == max rotated");
        l.log(format_args!("x"));
        assert!(dir.path().join("c.log.1").exists(), "size > max did not rotate");
    }

    #[test]
    fn unwritable_place_is_swallowed() {
        let dir = tempfile::tempdir().expect("temp dir");
        let blocker = dir.path().join("blocker");
        fs::write(&blocker, b"x").expect("file");
        let l = Logger::new(blocker.join("c.log"), 10, Arc::new(Fixed(AtomicI64::new(0))));
        l.log(format_args!("lost"));
    }

    #[test]
    fn files_names_the_rotation() {
        let [a, b] = files(Path::new("/x/companion.log"));
        assert_eq!(a, Path::new("/x/companion.log"));
        assert_eq!(b, Path::new("/x/companion.log.1"));
    }
}
