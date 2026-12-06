//! What differs between Windows, Linux (including the Steam Deck) and macOS: how to list
//! processes, whether paths fold case, and where the game is usually installed. The pure rules
//! that use these live in [`crate::gamefind`]; this module implements its [`ProcessSource`] and
//! never the other way round.

mod proc_linux;
#[cfg(windows)]
mod windows;

use crate::gamefind::{ProcessFacts, ProcessSource};
use crate::pathx::{self, Style};
use std::ffi::OsString;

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

/// Whether file paths ignore case: true on Windows only, as in the Go program. (macOS volumes
/// usually fold case too; the value only matters for the program's own link and running checks,
/// and `pathx`'s case-insensitive lookups cover game folders there.)
pub fn case_fold_paths() -> bool {
    cfg!(windows)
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

    #[test]
    fn no_processes_sees_nothing_and_case_folds_only_on_windows() {
        assert!(NoProcesses.processes().is_empty());
        assert_eq!(case_fold_paths(), cfg!(windows));
    }

    #[test]
    fn the_host_source_can_be_asked() {
        // Only that it answers; the list itself is the real machine's and no test depends on it.
        let _ = host_process_source().processes();
    }
}
