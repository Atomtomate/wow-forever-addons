//! What differs between Windows, Linux (including the Steam Deck) and macOS: how to list
//! processes, whether paths fold case, and where the game is usually installed. The pure rules
//! that use these live in [`crate::gamefind`]; this module implements its [`ProcessSource`] and
//! never the other way round.

mod proc_linux;
#[cfg(windows)]
mod windows;

use crate::gamefind::{ProcessFacts, ProcessSource, Rules};
use crate::pathx::{self, Style};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

pub use proc_linux::ProcFs;
#[cfg(windows)]
pub use windows::WindowsProcesses;

/// A process source that sees nothing: the game is never reported as running. For systems with
/// no way to list images (macOS).
#[derive(Debug, Clone, Copy, Default)]
pub struct NoProcesses;

impl ProcessSource for NoProcesses {
    fn processes(&self) -> Vec<ProcessFacts> {
        Vec::new()
    }
}

/// The rules of [`gamefind::running`] for the system this build runs on. The one place that says
/// whether this system's paths ignore case: Windows does (macOS volumes usually do too; the
/// value only matters for process images, and `pathx`'s case-insensitive lookups cover game
/// folders there), as in the Go program. `install` takes the same fact as its `fold_case`.
pub fn host_rules() -> Rules {
    Rules {
        style: Style::host(),
        fold_case: cfg!(windows),
    }
}

/// The names the game folder `game` has, for [`gamefind::running`]: as stored, and canonical
/// (links resolved, as the kernel shows a process's working folder). Just the stored one when
/// the folder cannot be resolved.
pub fn game_dir_names(game: &Path) -> Vec<String> {
    let stored = game.to_string_lossy().into_owned();
    let mut names = vec![stored.clone()];
    if let Ok(real) = fs::canonicalize(game) {
        let real = real.to_string_lossy().into_owned();
        // Windows answers `\\?\C:\...`; process images come without the prefix.
        let real = real.strip_prefix(r"\\?\").map(str::to_string).unwrap_or(real);
        if real != stored {
            names.push(real);
        }
    }
    names
}

/// The usual install folders of the game, built from the environment through `env` so that a
/// test passes its own. Empty off Windows: the member names the folder.
pub fn game_candidates(env: impl Fn(&str) -> Option<OsString>) -> Vec<String> {
    if cfg!(windows) {
        windows_game_candidates(env)
    } else {
        Vec::new()
    }
}

/// The Windows rule of [`game_candidates`], compiled everywhere so it can be tested anywhere:
/// `%ProgramFiles(x86)%` then `%ProgramFiles%`, each plus `World of Warcraft\_forever_`;
/// a variable that is unset or empty gives nothing.
pub fn windows_game_candidates(env: impl Fn(&str) -> Option<OsString>) -> Vec<String> {
    ["ProgramFiles(x86)", "ProgramFiles"]
        .iter()
        .filter_map(|name| env(name))
        .filter_map(|v| v.into_string().ok())
        .filter(|v| !v.is_empty())
        .map(|base| pathx::clean(Style::Windows, &format!(r"{base}\World of Warcraft\_forever_")))
        .collect()
}

/// Where a program keeps its config folder unless told otherwise (`docs/CONTRACT.md` §5), from
/// the environment through `env` so a test passes its own. `None` when the variable it needs is
/// unset or empty: the key must never land in the working folder.
pub fn default_dir(env: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let var = |k: &str| env(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    if cfg!(windows) {
        Some(var("LOCALAPPDATA")?.join("ForeverFriends"))
    } else if cfg!(target_os = "macos") {
        Some(var("HOME")?.join("Library/Application Support/forever-friends"))
    } else {
        Some(
            var("XDG_CONFIG_HOME")
                .or_else(|| Some(var("HOME")?.join(".config")))?
                .join("forever-friends"),
        )
    }
}

/// What this PC is called on the site: the computer's name, or "PC".
pub fn host_name() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| fs::read_to_string("/proc/sys/kernel/hostname"))
        .map(|n| n.trim().to_owned())
        .ok()
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "PC".to_owned())
}

/// The process source of the system this build runs on.
#[cfg(windows)]
pub fn host_process_source() -> Box<dyn ProcessSource> {
    Box::new(WindowsProcesses)
}

/// The process source of the system this build runs on.
#[cfg(target_os = "linux")]
pub fn host_process_source() -> Box<dyn ProcessSource> {
    Box::new(ProcFs::system())
}

/// The process source of the system this build runs on.
#[cfg(not(any(windows, target_os = "linux")))]
pub fn host_process_source() -> Box<dyn ProcessSource> {
    Box::new(NoProcesses)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(vars: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<OsString> {
        move |k| vars.iter().find(|(n, _)| *n == k).map(|(_, v)| OsString::from(*v))
    }

    #[test]
    fn default_dir_follows_the_systems_habit_and_never_goes_relative() {
        let vars = |k: &str| match k {
            "HOME" => Some("/h".to_owned()),
            "XDG_CONFIG_HOME" => Some(String::new()),
            "LOCALAPPDATA" => Some("L".to_owned()),
            _ => None,
        };
        let want = if cfg!(windows) {
            "L/ForeverFriends"
        } else if cfg!(target_os = "macos") {
            "/h/Library/Application Support/forever-friends"
        } else {
            "/h/.config/forever-friends"
        };
        assert_eq!(default_dir(vars), Some(PathBuf::from(want)));
        assert_eq!(default_dir(|_| Some(String::new())), None);
    }

    #[test]
    fn windows_candidates_are_the_two_program_folders() {
        let got = windows_game_candidates(env(&[
            ("ProgramFiles(x86)", r"C:\Program Files (x86)"),
            ("ProgramFiles", r"C:\Program Files"),
        ]));
        assert_eq!(
            got,
            [
                r"C:\Program Files (x86)\World of Warcraft\_forever_",
                r"C:\Program Files\World of Warcraft\_forever_"
            ]
        );
    }

    #[test]
    fn unset_or_empty_variables_give_nothing() {
        assert!(windows_game_candidates(env(&[("ProgramFiles", "")])).is_empty());
        assert!(windows_game_candidates(env(&[])).is_empty());
    }

    #[test]
    fn candidates_are_empty_off_windows() {
        if !cfg!(windows) {
            assert!(game_candidates(env(&[("ProgramFiles", r"C:\Program Files")])).is_empty());
        }
    }

    #[cfg(unix)]
    #[test]
    fn game_dir_names_has_the_stored_and_the_canonical_name() {
        let t = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(t.path()).unwrap(); // macOS temp folders sit behind a link
        let real = base.join("real");
        fs::create_dir_all(real.join("game")).unwrap();
        std::os::unix::fs::symlink(&real, base.join("link")).unwrap();
        let stored = base.join("link/game");
        let names = game_dir_names(&stored);
        assert_eq!(names.len(), 2);
        assert_eq!(names[0], stored.to_string_lossy());
        assert_eq!(names[1], fs::canonicalize(real.join("game")).unwrap().to_string_lossy());
        // A plain folder has one name; a missing one too.
        assert_eq!(game_dir_names(&real.join("game")).len(), 1);
        assert_eq!(game_dir_names(&base.join("none")).len(), 1);
    }
}
