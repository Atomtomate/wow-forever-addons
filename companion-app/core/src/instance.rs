//! One background companion per user, and a way for a setup run to ask it to stop. Only calls
//! that return at once: waiting is the caller's, on its own clock.
//!
//! The lock is held for the life of the process and the operating system releases it if the
//! process dies, so there is never a stale lock to clean up.

use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::Path;

/// Why the lock could not be taken.
#[derive(Debug)]
pub enum LockError {
    /// Another process holds the lock: the companion is already running.
    Held,
    /// The lock file could not be opened or locked for another reason.
    Io(io::Error),
}

impl fmt::Display for LockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LockError::Held => f.write_str("the companion is already running"),
            LockError::Io(e) => write!(f, "the lock file cannot be used: {e}"),
        }
    }
}

impl std::error::Error for LockError {}

/// The held lock. Dropping it, or [`Lock::release`], gives the lock up.
#[derive(Debug)]
pub struct Lock {
    _file: File,
}

impl Lock {
    /// Gives the lock up.
    pub fn release(self) {}
}

/// Takes the lock on `path` without waiting, creating the file when needed.
///
/// Unix: `flock` with `LOCK_NB`, through std's `File::try_lock`. Windows: the file is opened with
/// a share mode of zero, so a second open fails with a sharing violation (error 32) for as long
/// as this process lives.
pub fn try_acquire(path: &Path) -> Result<Lock, LockError> {
    let mut opts = OpenOptions::new();
    opts.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        opts.share_mode(0);
    }
    let file = match opts.open(path) {
        Ok(f) => f,
        #[cfg(windows)]
        Err(e) if e.raw_os_error() == Some(32) => return Err(LockError::Held),
        Err(e) => return Err(LockError::Io(e)),
    };
    #[cfg(unix)]
    match file.try_lock() {
        Ok(()) => {}
        Err(fs::TryLockError::WouldBlock) => return Err(LockError::Held),
        Err(fs::TryLockError::Error(e)) => return Err(LockError::Io(e)),
    }
    Ok(Lock { _file: file })
}

/// Asks a running companion to exit at its next tick.
pub fn request_stop(stop_file: &Path) -> io::Result<()> {
    let mut opts = OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    use std::io::Write;
    opts.open(stop_file)?.write_all(b"stop\n")
}

/// Whether a stop request is waiting.
pub fn stop_requested(stop_file: &Path) -> bool {
    fs::metadata(stop_file).is_ok()
}

/// Removes the request. Nothing to remove is fine.
pub fn clear_stop(stop_file: &Path) {
    let _ = fs::remove_file(stop_file);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_acquire_fails_until_release() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("run.lock");
        let l = try_acquire(&p).unwrap();
        assert!(matches!(try_acquire(&p), Err(LockError::Held)));
        l.release();
        try_acquire(&p).unwrap().release();
    }

    #[test]
    fn a_lock_file_in_a_missing_folder_is_an_io_error() {
        let dir = tempfile::tempdir().unwrap();
        let err = try_acquire(&dir.path().join("no/such/run.lock")).unwrap_err();
        assert!(matches!(err, LockError::Io(_)), "{err}");
    }

    #[test]
    fn stop_request_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("stop.request");
        assert!(!stop_requested(&p));
        request_stop(&p).unwrap();
        assert!(stop_requested(&p));
        assert_eq!(fs::read(&p).unwrap(), b"stop\n");
        request_stop(&p).unwrap(); // asking twice is fine
        assert_eq!(fs::read(&p).unwrap(), b"stop\n");
        clear_stop(&p);
        assert!(!stop_requested(&p));
        clear_stop(&p); // nothing to clear is fine
    }

    #[cfg(unix)]
    #[test]
    fn the_stop_file_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("stop.request");
        request_stop(&p).unwrap();
        assert_eq!(fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
    }
}
