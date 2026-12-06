//! Which folder is the game, and is the game running. Nothing here looks at the disk or the
//! process list: the caller passes in what exists (`is_dir`) and what runs ([`ProcessFacts`]).
//!
//! [`valid`], [`normalize`], [`first`] and the native rule of [`running`] are ports of the Go
//! program's `gamefind`, proven by vectors. The other rules of [`running`] recognise the game
//! under Wine and Proton (the Steam Deck). **Expected, not yet observed on a device**: they are
//! written from how Wine is documented to behave, so [`GAME_EXE_NAMES`], [`WINE_LOADERS`], the
//! rules and the Proton fixtures below are all the places to correct after the owner has run
//! "Verify on a Steam Deck" in `companion-app/README.md`.

use crate::pathx::{self, Style};

/// The folder the game keeps inside "World of Warcraft".
pub const FLAVOUR_DIR: &str = "_forever_";

/// The executable names the game may have under Wine: the one place the name is held. The
/// Forever client's name under Proton is unknown. Matched ignoring case, against the base name
/// of the process's own first argument or its `comm`.
pub const GAME_EXE_NAMES: &[&str] = &["Wow.exe"];

/// The programs that run a Windows executable under Wine, by `/proc/<pid>/exe` base name. A
/// process is only looked at more closely (its command line and working folder are read) when it
/// is one of these or its name matches [`GAME_EXE_NAMES`].
pub const WINE_LOADERS: &[&str] = &["wine64-preloader", "wine-preloader", "wine64", "wine"];

/// What is known about one process. Every field is lossy text; an empty one is unknown. It is
/// read to decide whether the game runs and is never logged, stored or sent.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProcessFacts {
    /// The executable image: `/proc/<pid>/exe` on Linux, the full image path on Windows.
    pub exe: String,
    /// The first element of the command line. Under Wine this is the Windows path or name of
    /// the program, which `exe` (the loader) does not say.
    pub argv0: String,
    /// The kernel's short name for the process (`/proc/<pid>/comm`, at most 15 bytes).
    pub comm: String,
    /// The working folder, as the kernel resolves it (no symlinks).
    pub cwd: String,
}

/// Something that can list the processes of the user. Implemented by `platform`; tests use
/// fakes. `Send + Sync` like every seam of the core, so the app can use it from a worker thread.
pub trait ProcessSource: Send + Sync {
    /// The processes that can be seen. A process that cannot be read is left out.
    fn processes(&self) -> Vec<ProcessFacts>;
}

/// The settings of [`running`]; `platform::host_rules` builds them for this system.
#[derive(Debug, Clone, Copy)]
pub struct Rules {
    /// The path rules of the system the game folder is named in.
    pub style: Style,
    /// Whether the native rule folds case (Windows).
    pub fold_case: bool,
}

fn join(style: Style, dir: &str, name: &str) -> String {
    pathx::clean(style, &format!("{dir}{}{name}", style.separator()))
}

/// Whether `dir` looks like a game folder: it holds `Interface` or `WTF`.
pub fn valid(style: Style, dir: &str, is_dir: &dyn Fn(&str) -> bool) -> bool {
    is_dir(&join(style, dir, "Interface")) || is_dir(&join(style, dir, "WTF"))
}

/// Turns what a member typed or dragged in (maybe quoted, maybe the parent "World of Warcraft"
/// folder) into the game folder, or `None` when it is none.
pub fn normalize(style: Style, input: &str, is_dir: &dyn Fn(&str) -> bool) -> Option<String> {
    let quotes = ['"', '\''];
    let inp = input.trim().trim_matches(quotes).trim();
    if inp.is_empty() {
        return None;
    }
    let inp = pathx::clean(style, inp);
    if valid(style, &inp, is_dir) {
        return Some(inp);
    }
    let sub = join(style, &inp, FLAVOUR_DIR);
    if valid(style, &sub, is_dir) {
        return Some(sub);
    }
    None
}

/// The first candidate that is a game folder.
pub fn first(style: Style, candidates: &[String], is_dir: &dyn Fn(&str) -> bool) -> Option<String> {
    candidates.iter().find(|c| valid(style, c, is_dir)).cloned()
}

fn norm(style: Style, fold: bool, p: &str) -> String {
    let p = pathx::clean(style, p);
    if fold { pathx::fold(&p) } else { p }
}

/// `path` is `dir` itself or lies inside it, by whole segments, ignoring case.
fn within_ci(path: &str, dir: &str) -> bool {
    norm(Style::Unix, true, path) == norm(Style::Unix, true, dir) || pathx::is_inside(Style::Unix, true, path, dir)
}

/// `X:\rest` or `X:/rest` as (drive letter, rest); `None` for anything else.
fn windows_path(arg: &str) -> Option<(char, &str)> {
    let b = arg.as_bytes();
    if b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/') {
        Some((b[0].to_ascii_lowercase() as char, &arg[3..]))
    } else {
        None
    }
}

/// Rule 2: the program's own path, mapped the way Wine maps it. `C:` is the prefix's `drive_c`,
/// which is found in the game folder's own path; `Z:` is the root.
fn wine_path_inside(argv0: &str, game_dir: &str) -> bool {
    let Some((drive, rest)) = windows_path(argv0) else {
        return false;
    };
    let rest = rest.replace('\\', "/");
    let mapped = match drive {
        'z' => format!("/{rest}"),
        'c' => {
            let game = pathx::clean_slash(game_dir);
            let segs: Vec<&str> = game.split('/').collect();
            let Some(at) = segs.iter().position(|s| s.eq_ignore_ascii_case("drive_c")) else {
                return false;
            };
            format!("{}/{rest}", segs[..=at].join("/"))
        }
        _ => return false,
    };
    pathx::is_inside(Style::Unix, true, &mapped, game_dir)
}

fn base_name(arg: &str) -> &str {
    arg.rsplit(['\\', '/']).next().unwrap_or(arg)
}

/// The process's own name is one of `names`: its first argument's base name, or its `comm`
/// compared with the first 15 bytes of a name (the kernel cuts it there).
fn name_matches(argv0: &str, comm: &str, names: &[&str]) -> bool {
    let base = base_name(argv0);
    names.iter().any(|n| {
        let short = &n.as_bytes()[..n.len().min(15)];
        (!base.is_empty() && base.eq_ignore_ascii_case(n))
            || (!comm.is_empty() && comm.as_bytes().eq_ignore_ascii_case(short))
    })
}

/// Whether the process might be the game under Wine, judged from what is cheap to read: its
/// name or its loader. `platform` reads the command line and working folder of those only.
pub fn worth_reading(exe: &str, comm: &str) -> bool {
    let base = base_name(exe);
    WINE_LOADERS.iter().any(|l| base.eq_ignore_ascii_case(l)) || name_matches("", comm, GAME_EXE_NAMES)
}

fn is_game(p: &ProcessFacts, game_dir: &str, rules: &Rules) -> Option<&'static str> {
    let prefix = format!(
        "{}{}",
        norm(rules.style, rules.fold_case, game_dir),
        rules.style.separator()
    );
    if !p.exe.is_empty() && norm(rules.style, rules.fold_case, &p.exe).starts_with(&prefix) {
        return Some("native");
    }
    if rules.style != Style::Unix {
        return None;
    }
    if wine_path_inside(&p.argv0, game_dir) {
        return Some("Wine, by path");
    }
    (!p.cwd.is_empty() && within_ci(&p.cwd, game_dir) && name_matches(&p.argv0, &p.comm, GAME_EXE_NAMES))
        .then_some("Wine, fallback")
}

/// Whether any process is the game running from one of `game_dirs`.
///
/// `game_dirs` are the names the game folder has: the stored one **and its canonical form**
/// (`platform::game_dir_names` makes both). The kernel reports a process's working folder
/// resolved, so on a Steam Deck, where `~/.steam/steam` is a link to `~/.local/share/Steam`, a
/// folder stored through the link is only found by its canonical name; a Wine `Z:\...` path may
/// keep the link. The rules stay pure and never touch the disk.
///
/// 1. **Native** (Go's rule): the executable lies inside the game folder, by whole path
///    segments, so `.../_forever_x/Wow.exe` is not inside `.../_forever_`.
/// 2. **Wine, by path** (Unix style only): the first argument is an absolute Windows path that,
///    mapped as Wine maps it (`C:` to the prefix's `drive_c`, `Z:` to `/`), lies inside the game
///    folder, ignoring case.
/// 3. **Wine, fallback** (Unix style only): the working folder is the game folder or inside it
///    **and** the first argument's base name, or the kernel name, is [`GAME_EXE_NAMES`]. The
///    name check keeps launcher helpers that sit in the game folder while patching from counting.
pub fn running(procs: &[ProcessFacts], game_dirs: &[&str], rules: &Rules) -> bool {
    running_by(procs, game_dirs, rules).is_some()
}

/// [`running`], naming the rule that matched: `native`, `Wine, by path` or `Wine, fallback`.
pub fn running_by(procs: &[ProcessFacts], game_dirs: &[&str], rules: &Rules) -> Option<&'static str> {
    procs
        .iter()
        .find_map(|p| game_dirs.iter().find_map(|g| is_game(p, g, rules)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn dirs(paths: &[&str]) -> impl Fn(&str) -> bool {
        let set: BTreeSet<String> = paths.iter().map(|p| pathx::clean_slash(p)).collect();
        move |p: &str| set.contains(&pathx::clean_slash(p))
    }

    #[test]
    fn normalise_typed_folder() {
        let is_dir = dirs(&["games/World of Warcraft/_forever_/Interface"]);
        let game = "games/World of Warcraft/_forever_";
        for input in [
            game.to_string(),
            format!("\"{game}\""),
            "  games/World of Warcraft ".to_string(),
            "'games/World of Warcraft/'".to_string(),
        ] {
            assert_eq!(
                normalize(Style::Unix, &input, &is_dir).as_deref(),
                Some(game),
                "{input:?}"
            );
        }
        for input in ["", "nowhere", "games", "\"\"", "  '  '  "] {
            assert_eq!(normalize(Style::Unix, input, &is_dir), None, "{input:?}");
        }
    }

    #[test]
    fn normalise_in_the_windows_style() {
        let is_dir = |p: &str| p == r"C:\Games\World of Warcraft\_forever_\WTF";
        assert_eq!(
            normalize(Style::Windows, r#""C:\Games\World of Warcraft\""#, &is_dir).as_deref(),
            Some(r"C:\Games\World of Warcraft\_forever_")
        );
        assert_eq!(
            normalize(Style::Windows, "C:/Games/World of Warcraft/_forever_", &is_dir).as_deref(),
            Some(r"C:\Games\World of Warcraft\_forever_")
        );
    }

    #[test]
    fn first_candidate() {
        let is_dir = dirs(&["b/WTF"]);
        let c: Vec<String> = ["a", "b", "c"].map(String::from).to_vec();
        assert_eq!(first(Style::Unix, &c, &is_dir).as_deref(), Some("b"));
        assert_eq!(first(Style::Unix, &c[..1], &is_dir), None);
    }

    fn exe(p: &str) -> ProcessFacts {
        ProcessFacts {
            exe: p.to_string(),
            ..Default::default()
        }
    }

    fn unix_rules() -> Rules {
        Rules {
            style: Style::Unix,
            fold_case: false,
        }
    }

    fn win_rules() -> Rules {
        Rules {
            style: Style::Windows,
            fold_case: true,
        }
    }

    #[test]
    fn linux_native_matches_whole_segments_like_go() {
        let game = "games/_forever_";
        let r = unix_rules();
        assert!(running(&[exe("other/x"), exe("games/_forever_/Wow.exe")], &[game], &r));
        assert!(!running(&[exe("games/_forever_x/Wow.exe"), exe(game)], &[game], &r));
        assert!(!running(&[exe("games/_FOREVER_/Wow.exe")], &[game], &r));
        assert!(!running(&[], &[game], &r));
    }

    #[test]
    fn windows_native() {
        let game = r"C:\Program Files (x86)\World of Warcraft\_forever_";
        let r = win_rules();
        assert!(running(&[exe(&format!(r"{game}\Wow.exe"))], &[game], &r));
        assert!(running(&[exe(&format!(r"{game}\Wow.exe").to_uppercase())], &[game], &r));
        assert!(!running(
            &[exe(r"C:\Program Files (x86)\World of Warcraft\_forever_x\Wow.exe")],
            &[game],
            &r
        ));
        assert!(!running(
            &[exe(r"C:\Program Files (x86)\Battle.net\Battle.net.exe")],
            &[game],
            &r
        ));
        assert!(!running(
            &[exe(r"C:\ProgramData\Battle.net\Agent\Agent.9000\Agent.exe")],
            &[game],
            &r
        ));
        assert!(!running(&[], &[game], &r));
    }

    // Expected, not yet observed on a device (module doc): the fixtures below are how Wine and Proton
    // are documented to behave. A Deck run may change them.

    const DECK_GAME: &str = "/home/deck/.local/share/Steam/steamapps/compatdata/2/pfx/drive_c/Program Files \
                             (x86)/World of Warcraft/_forever_";
    const PRELOADER: &str = "/home/deck/.local/share/Steam/steamapps/common/Proton 9.0/files/bin/wine64-preloader";

    fn wine(argv0: &str, comm: &str, cwd: &str) -> ProcessFacts {
        ProcessFacts {
            exe: PRELOADER.to_string(),
            argv0: argv0.to_string(),
            comm: comm.to_string(),
            cwd: cwd.to_string(),
        }
    }

    #[test]
    fn proton_game_by_path() {
        let p = wine(
            r"C:\Program Files (x86)\World of Warcraft\_forever_\Wow.exe",
            "Wow.exe",
            DECK_GAME,
        );
        assert_eq!(running_by(&[p], &[DECK_GAME], &unix_rules()), Some("Wine, by path"));
        let z = wine(&format!("Z:{}/Wow.exe", DECK_GAME.replace('/', "\\")), "Wow.exe", "/");
        assert!(running(&[z], &[DECK_GAME], &unix_rules()));
    }

    #[test]
    fn proton_game_by_name() {
        let p = wine("Wow.exe", "Wow.exe", DECK_GAME);
        assert_eq!(running_by(&[p], &[DECK_GAME], &unix_rules()), Some("Wine, fallback"));
        let by_comm = wine("", "wow.exe", &format!("{DECK_GAME}/Cache"));
        assert!(running(&[by_comm], &[DECK_GAME], &unix_rules()));
    }

    #[test]
    fn proton_look_alikes_do_not_match() {
        let battle_dir =
            "/home/deck/.local/share/Steam/steamapps/compatdata/2/pfx/drive_c/Program Files (x86)/Battle.net";
        let agent_dir =
            "/home/deck/.local/share/Steam/steamapps/compatdata/2/pfx/drive_c/ProgramData/Battle.net/Agent/Agent.9000";
        let system32 = "/home/deck/.local/share/Steam/steamapps/compatdata/2/pfx/drive_c/windows/system32";
        let retail = "/home/deck/.local/share/Steam/steamapps/compatdata/2/pfx/drive_c/Program Files (x86)/World \
                      of Warcraft/_retail_";
        let cases = [
            wine(
                r"C:\Program Files (x86)\Battle.net\Battle.net.exe",
                "Battle.net.exe",
                battle_dir,
            ),
            wine(
                r"C:\ProgramData\Battle.net\Agent\Agent.9000\Agent.exe",
                "Agent.exe",
                agent_dir,
            ),
            // The patching agent with its working folder inside the game folder: the name rules it out.
            wine(
                r"C:\ProgramData\Battle.net\Agent\Agent.9000\Agent.exe",
                "Agent.exe",
                DECK_GAME,
            ),
            wine(
                r"C:\Program Files (x86)\Battle.net\Battle.net Helper.exe",
                "Battle.net Help",
                battle_dir,
            ),
            wine("wineserver", "wineserver", system32),
            wine(r"C:\windows\system32\services.exe", "services.exe", system32),
            wine(r"C:\windows\system32\explorer.exe", "explorer.exe", system32),
            wine(
                r"C:\Program Files (x86)\World of Warcraft\_retail_\Wow.exe",
                "Wow.exe",
                retail,
            ),
            wine("Wow.exe", "Wow.exe", "/home/deck/backup/_forever_"),
            wine(
                "/home/deck/_forever_notes/Wow.exe",
                "Wow.exe",
                "/home/deck/_forever_notes",
            ),
            wine("Wow.exe", "Wow.exe", "/home/deck/_forever_notes"),
        ];
        for (i, p) in cases.iter().enumerate() {
            assert!(
                !running(std::slice::from_ref(p), &[DECK_GAME], &unix_rules()),
                "case {i}: {p:?}"
            );
        }
    }

    #[test]
    fn the_wine_rules_do_not_apply_to_the_windows_style() {
        let game = r"C:\Games\_forever_";
        let p = ProcessFacts {
            argv0: "Wow.exe".into(),
            comm: "Wow.exe".into(),
            cwd: game.into(),
            ..Default::default()
        };
        assert!(!running(&[p], &[game], &win_rules()));
    }

    #[test]
    fn a_stored_folder_behind_a_link_is_found_by_its_canonical_name() {
        // `~/.steam/steam` is a link to `~/.local/share/Steam`; the kernel shows the resolved cwd.
        let linked = DECK_GAME.replace(".local/share/Steam", ".steam/steam");
        let p = wine("Wow.exe", "Wow.exe", DECK_GAME);
        assert!(!running(std::slice::from_ref(&p), &[&linked], &unix_rules()));
        assert!(running(std::slice::from_ref(&p), &[&linked, DECK_GAME], &unix_rules()));
    }

    #[test]
    fn a_z_drive_path_through_the_link_is_found_by_the_stored_name() {
        let linked = DECK_GAME.replace(".local/share/Steam", ".steam/steam");
        let z = wine(
            &format!("Z:{}\\Wow.exe", linked.replace('/', "\\")),
            "Wow.exe",
            DECK_GAME,
        );
        assert!(running(&[z], &[&linked, DECK_GAME], &unix_rules()));
        // `Z:` maps to `/`, whatever the case of the drive letter.
        let lower = wine(&format!("z:{}\\Wow.exe", DECK_GAME.replace('/', "\\")), "", "/");
        assert!(running(&[lower], &[DECK_GAME], &unix_rules()));
    }

    #[test]
    fn worth_reading_looks_at_loaders_and_names_only() {
        assert!(worth_reading(PRELOADER, "wine64-preloa"));
        assert!(worth_reading("/usr/bin/firefox", "Wow.exe"));
        assert!(!worth_reading("/usr/bin/firefox", "firefox"));
        assert!(!worth_reading("/usr/bin/bash", "bash"));
    }

    #[test]
    fn a_comm_is_compared_by_its_first_fifteen_bytes() {
        assert!(name_matches("", "A_very_long_nam", &["A_very_long_name.exe"]));
        assert!(!name_matches("", "A_very_long_nam", &["Other.exe"]));
    }
}
