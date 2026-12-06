//! Write a file so that a reader never sees half of it: beside the file, then renamed over it.
//! The modes are the caller's, because the config folder is private and the addon folders the
//! game reads are not. The port of Go's `atomicfile`.
//!
//! Modes are Unix permission bits and are applied on Unix only; elsewhere they are ignored and
//! the folder's own access rules apply.
#![deny(missing_docs, clippy::unwrap_used, clippy::expect_used)]

use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

/// Create the parent folders with `dir_mode`, then replace `path` with `data`: the bytes go to
/// `path` + `.tmp` first, are flushed to disk, and the temporary file is renamed over `path`. A
/// failure removes the temporary file.
pub fn write(path: &Path, data: &[u8], dir_mode: u32, file_mode: u32) -> io::Result<()> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        make_dirs(parent, dir_mode)?;
    }
    let mut tmp_name: OsString = path.as_os_str().to_owned();
    tmp_name.push(".tmp");
    let tmp = Path::new(&tmp_name);
    let result = open(tmp, file_mode).and_then(|mut f| {
        f.write_all(data)?;
        f.sync_all()
    });
    match result.and_then(|()| fs::rename(tmp, path)) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = fs::remove_file(tmp);
            Err(e)
        }
    }
}

/// Create `dir` and its parents; on Unix with `mode`.
#[cfg(unix)]
pub(crate) fn make_dirs(dir: &Path, mode: u32) -> io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    fs::DirBuilder::new().recursive(true).mode(mode).create(dir)
}

#[cfg(not(unix))]
pub(crate) fn make_dirs(dir: &Path, _mode: u32) -> io::Result<()> {
    fs::create_dir_all(dir)
}

#[cfg(unix)]
fn open(path: &Path, mode: u32) -> io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt;
    OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(mode)
        .open(path)
}

#[cfg(not(unix))]
fn open(path: &Path, _mode: u32) -> io::Result<File> {
    OpenOptions::new().write(true).create(true).truncate(true).open(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_replaces_and_leaves_no_temp() {
        let dir = tempfile::tempdir().expect("temp dir");
        let p = dir.path().join("sub").join("f");
        for want in ["a", "b"] {
            write(&p, want.as_bytes(), 0o755, 0o644).expect("writes");
            assert_eq!(fs::read_to_string(&p).expect("reads"), want);
        }
        assert!(!dir.path().join("sub").join("f.tmp").exists());
    }

    #[cfg(unix)]
    #[test]
    fn modes_are_applied_on_unix() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().expect("temp dir");
        let p = dir.path().join("private").join("f");
        write(&p, b"x", 0o700, 0o600).expect("writes");
        let mode = |q: &Path| fs::metadata(q).expect("metadata").permissions().mode() & 0o777;
        assert_eq!(mode(&p), 0o600);
        assert_eq!(mode(p.parent().expect("parent")), 0o700);
    }

    #[test]
    fn failure_removes_the_temp_file() {
        let dir = tempfile::tempdir().expect("temp dir");
        // The target is a folder, so the rename fails after the temp file was written.
        let target = dir.path().join("target");
        fs::create_dir(&target).expect("folder");
        assert!(write(&target, b"x", 0o700, 0o600).is_err());
        assert!(!dir.path().join("target.tmp").exists());
        assert!(target.is_dir());
    }

    #[test]
    fn parent_that_is_a_file_is_an_error() {
        let dir = tempfile::tempdir().expect("temp dir");
        let blocker = dir.path().join("blocker");
        fs::write(&blocker, b"x").expect("file");
        assert!(write(&blocker.join("f"), b"x", 0o700, 0o600).is_err());
    }
}
