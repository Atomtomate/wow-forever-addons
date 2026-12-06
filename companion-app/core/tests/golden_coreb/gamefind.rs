//! `gamefind`'s folder normalisation and native running rule against the Go vectors.

use super::{read, vectors};
use forever_friends_core::gamefind::{self, ProcessFacts, Rules};
use forever_friends_core::pathx::{self, Style};

fn rows(name: &str) -> Vec<Vec<String>> {
    let text = String::from_utf8(read(&vectors().join(name))).unwrap();
    text.split('\n')
        .filter(|l| !l.is_empty())
        .map(|l| l.split('\t').map(str::to_string).collect())
        .collect()
}

#[test]
fn normalize_matches_go() {
    let rows = rows("gamefind/normalize.want");
    assert!(rows.len() >= 25);
    for r in rows {
        let dirs: Vec<String> = r[0].split('|').map(pathx::clean_slash).collect();
        let is_dir = |p: &str| dirs.contains(&pathx::clean_slash(p));
        let got = gamefind::normalize(Style::Unix, &r[1], &is_dir).unwrap_or_else(|| "-".to_string());
        assert_eq!(got, r[2], "{r:?}");
    }
}

#[test]
fn native_running_matches_go() {
    let rows = rows("gamefind/running.want");
    assert!(rows.len() >= 20);
    for r in rows {
        let procs: Vec<ProcessFacts> = r[2]
            .split('|')
            .filter(|s| !s.is_empty())
            .map(|exe| ProcessFacts {
                exe: exe.to_string(),
                ..Default::default()
            })
            .collect();
        let rules = Rules {
            style: Style::Unix,
            fold_case: r[1] == "1",
            exe_names: gamefind::GAME_EXE_NAMES,
        };
        let got = gamefind::running(&procs, &r[0], &rules);
        assert_eq!(if got { "1" } else { "0" }, r[3], "{r:?}");
    }
}
