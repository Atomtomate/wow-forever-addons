//! Temporary: replaced by piece 2's `atomicfile`.
//!
//! Writes a file so that a reader never sees half of it: beside the file, then renamed over it.
//! It copies the Go package `companion/internal/atomicfile` with the modes the addon folders
//! use (folders 0755, files 0644, which only matter on Unix), and keeps its `.tmp` naming
//! exactly, because `install` recognises the leftover of an interrupted first install by it.
//! Used by both `dataaddon` and `install`.

use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

/// Temporary: replaced by piece 2's `atomicfile`. Creates the parent folders and replaces `path`
/// with `data`. The data goes to `path` + `.tmp` first; that file is removed again if writing it
/// fails.
pub(crate) fn atomic_write(path: &Path, data: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        create_dirs(parent)?;
    }
    let mut tmp_name: OsString = path.as_os_str().to_owned();
    tmp_name.push(".tmp");
    let tmp = Path::new(&tmp_name);
    let written = write_synced(tmp, data);
    if let Err(e) = written {
        let _ = fs::remove_file(tmp);
        return Err(e);
    }
    fs::rename(tmp, path)
}

fn write_synced(tmp: &Path, data: &[u8]) -> io::Result<()> {
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut opts, 0o644);
    let mut f = opts.open(tmp)?;
    f.write_all(data)?;
    f.sync_all()
}

fn create_dirs(dir: &Path) -> io::Result<()> {
    let mut b = fs::DirBuilder::new();
    b.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o755);
    b.create(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_through_a_temp_file_and_leaves_none_behind() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("a/b/Data.lua");
        atomic_write(&p, b"one").unwrap();
        atomic_write(&p, b"two").unwrap();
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
        assert!(atomic_write(&p, b"new").is_err());
        assert_eq!(fs::read(&p).unwrap(), b"old");
    }
}
