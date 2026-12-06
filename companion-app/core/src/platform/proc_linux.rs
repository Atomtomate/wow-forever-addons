//! The process list from a `/proc` tree. The root is a parameter so tests use a fake tree; it
//! compiles on every system and is only pointed at the real `/proc` on Linux.

use crate::gamefind::{self, GAME_EXE_NAMES, ProcessFacts, ProcessSource};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

/// The most bytes of `cmdline` that are read: only its first argument is wanted.
const CMDLINE_READ: u64 = 4096;

/// Reads `<root>/<pid>/{exe,comm,cmdline,cwd}`.
///
/// `exe` and `comm` are read for every process. `cmdline` and `cwd` are read only for a process
/// that is a Wine loader or whose name is the game's (see [`gamefind::worth_reading`]), so the
/// arguments of unrelated programs are never read. A process that cannot be read (another user's,
/// or gone) is left out.
#[derive(Debug, Clone)]
pub struct ProcFs {
    root: PathBuf,
    exe_names: Vec<String>,
}

impl ProcFs {
    /// Reads below `root`, looking for the default game names.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        ProcFs {
            root: root.into(),
            exe_names: GAME_EXE_NAMES.iter().map(|s| s.to_string()).collect(),
        }
    }

    /// Reads the real `/proc`.
    pub fn system() -> Self {
        ProcFs::new("/proc")
    }

    /// Replaces the names that make a process worth reading.
    pub fn with_exe_names(mut self, names: &[&str]) -> Self {
        self.exe_names = names.iter().map(|s| s.to_string()).collect();
        self
    }

    fn read_one(&self, dir: &Path) -> Option<ProcessFacts> {
        let exe = fs::read_link(dir.join("exe")).ok()?;
        let exe = exe.to_string_lossy();
        let exe = exe.strip_suffix(" (deleted)").unwrap_or(&exe).to_string();
        let comm = fs::read(dir.join("comm")).unwrap_or_default();
        let comm = String::from_utf8_lossy(&comm);
        let comm = comm.strip_suffix('\n').unwrap_or(&comm).to_string();
        let names: Vec<&str> = self.exe_names.iter().map(String::as_str).collect();
        let mut facts = ProcessFacts {
            exe,
            comm,
            ..Default::default()
        };
        if gamefind::worth_reading(&facts.exe, &facts.comm, &names) {
            facts.argv0 = first_argument(&dir.join("cmdline"));
            facts.cwd = fs::read_link(dir.join("cwd"))
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default();
        }
        Some(facts)
    }
}

/// The text of `cmdline` up to its first NUL, reading no more than [`CMDLINE_READ`] bytes.
fn first_argument(path: &Path) -> String {
    let Ok(f) = fs::File::open(path) else {
        return String::new();
    };
    let mut buf = Vec::new();
    if f.take(CMDLINE_READ).read_to_end(&mut buf).is_err() {
        return String::new();
    }
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    String::from_utf8_lossy(&buf[..end]).into_owned()
}

impl ProcessSource for ProcFs {
    fn processes(&self) -> Vec<ProcessFacts> {
        let Ok(rd) = fs::read_dir(&self.root) else {
            return Vec::new();
        };
        let mut pids: Vec<(u64, PathBuf)> = rd
            .filter_map(|e| e.ok())
            .filter_map(|e| {
                let pid = e.file_name().to_str()?.parse::<u64>().ok()?;
                Some((pid, e.path()))
            })
            .collect();
        pids.sort();
        pids.iter().filter_map(|(_, dir)| self.read_one(dir)).collect()
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    struct Fake(tempfile::TempDir);

    impl Fake {
        fn new() -> Self {
            Fake(tempfile::tempdir().unwrap())
        }

        fn add(&self, pid: &str, exe: Option<&str>, comm: Option<&str>, cmdline: Option<&[u8]>, cwd: Option<&str>) {
            let d = self.0.path().join(pid);
            fs::create_dir_all(&d).unwrap();
            if let Some(e) = exe {
                symlink(e, d.join("exe")).unwrap();
            }
            if let Some(c) = comm {
                fs::write(d.join("comm"), c).unwrap();
            }
            if let Some(c) = cmdline {
                fs::write(d.join("cmdline"), c).unwrap();
            }
            if let Some(c) = cwd {
                symlink(c, d.join("cwd")).unwrap();
            }
        }
    }

    #[test]
    fn reads_a_wine_process_and_skips_the_unreadable() {
        let f = Fake::new();
        f.add(
            "100",
            Some("/steam/Proton 9.0/files/bin/wine64-preloader"),
            Some("Wow.exe\n"),
            Some(b"C:\\Program Files (x86)\\World of Warcraft\\_forever_\\Wow.exe\0-arg\0"),
            Some("/prefix/_forever_"),
        );
        f.add("200", None, Some("gone\n"), None, None); // no readable exe: another user's or exited
        f.add("300", Some("/usr/bin/bash (deleted)"), Some("bash\n"), None, None);
        fs::create_dir_all(f.0.path().join("self")).unwrap(); // not a pid
        fs::write(f.0.path().join("uptime"), "1 1").unwrap();
        let got = ProcFs::new(f.0.path()).processes();
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].exe, "/steam/Proton 9.0/files/bin/wine64-preloader");
        assert_eq!(got[0].comm, "Wow.exe");
        assert_eq!(
            got[0].argv0,
            "C:\\Program Files (x86)\\World of Warcraft\\_forever_\\Wow.exe"
        );
        assert_eq!(got[0].cwd, "/prefix/_forever_");
        assert_eq!(got[1].exe, "/usr/bin/bash");
    }

    #[test]
    fn does_not_read_the_command_line_of_an_unrelated_process() {
        let f = Fake::new();
        // A hostile command line on a process that is neither a loader nor named like the game:
        // reading it would show in argv0.
        f.add(
            "1",
            Some("/usr/bin/curl"),
            Some("curl\n"),
            Some(b"secret-token\0--password=x\0"),
            Some("/home/u"),
        );
        let got = ProcFs::new(f.0.path()).processes();
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].argv0, "");
        assert_eq!(got[0].cwd, "");
    }

    #[test]
    fn bounds_the_command_line_and_takes_one_argument() {
        let f = Fake::new();
        let mut long = vec![b'a'; 100_000];
        long.push(0);
        f.add("1", Some("/x/wine64"), Some("wine64\n"), Some(&long), None);
        let got = ProcFs::new(f.0.path()).processes();
        assert_eq!(got[0].argv0.len(), CMDLINE_READ as usize);
    }

    #[test]
    fn a_name_match_makes_a_process_worth_reading() {
        let f = Fake::new();
        f.add("1", Some("/opt/odd"), Some("Wow.exe\n"), Some(b"Wow.exe\0"), Some("/g"));
        let got = ProcFs::new(f.0.path()).processes();
        assert_eq!((got[0].argv0.as_str(), got[0].cwd.as_str()), ("Wow.exe", "/g"));
    }

    #[test]
    fn a_missing_root_is_an_empty_list() {
        assert!(ProcFs::new("/nonexistent-proc-root").processes().is_empty());
    }
}
