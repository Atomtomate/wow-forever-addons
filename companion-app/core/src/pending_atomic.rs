//! Temporary: replaced by piece 2's `atomic_file`, whose `write` this one matches in name and
//! signature, so that the swap is a change of one `use` line in each caller.
//!
//! Writes a file so that a reader never sees half of it: beside the file, then renamed over it.
//! It copies the Go package `companion/internal/atomicfile` and keeps its `.tmp` naming exactly,
//! because `install` recognises the leftover of an interrupted first install by it. The modes
//! are Unix permission bits, ignored elsewhere. Used by `dataaddon` and `install`.

use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

/// Creates the parent folders with `dir_mode` and replaces `path` with `data`. The data goes to
/// `path` + `.tmp` (created with `file_mode`) first; that file is removed again if writing fails.
pub fn write(path: &Path, data: &[u8], dir_mode: u32, file_mode: u32) -> io::Result<()> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        create_dirs(parent, dir_mode)?;
    }
    let mut tmp_name: OsString = path.as_os_str().to_owned();
    tmp_name.push(".tmp");
    let tmp = Path::new(&tmp_name);
    let result = write_synced(tmp, data, file_mode).and_then(|()| fs::rename(tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

fn write_synced(tmp: &Path, data: &[u8], mode: u32) -> io::Result<()> {
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut opts, mode);
    #[cfg(not(unix))]
    let _ = mode;
    let mut f = opts.open(tmp)?;
    f.write_all(data)?;
    f.sync_all()
}

fn create_dirs(dir: &Path, mode: u32) -> io::Result<()> {
    let mut b = fs::DirBuilder::new();
    b.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut b, mode);
    #[cfg(not(unix))]
    let _ = mode;
    b.create(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_through_a_temp_file_and_leaves_none_behind() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("a/b/Data.lua");
        write(&p, b"one", 0o755, 0o644).unwrap();
        write(&p, b"two", 0o755, 0o644).unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"two");
        let names: Vec<_> = fs::read_dir(p.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, vec![OsString::from("Data.lua")]);
    }

    #[test]
    fn a_failed_write_keeps_the_old_file() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("Data.lua");
        fs::write(&p, "old").unwrap();
        // A folder where the temp file must go makes opening it fail on every system.
        fs::create_dir(t.path().join("Data.lua.tmp")).unwrap();
        assert!(write(&p, b"new", 0o755, 0o644).is_err());
        assert_eq!(fs::read(&p).unwrap(), b"old");
    }
}
