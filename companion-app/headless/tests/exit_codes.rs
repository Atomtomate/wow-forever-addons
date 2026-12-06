//! The built program, started as a member starts it: the exit code the shell sees is the one the
//! command returned. Runs on every system in CI; the owner saw `status` exit 255 on Windows.
use std::path::Path;
use std::process::{Command, Output};

fn headless(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_forever-friends-headless"))
        .args(args)
        .arg("--config-dir")
        .arg(dir)
        .env_remove("FF_CONFIG_DIR")
        .output()
        .expect("start the program")
}

fn text(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

#[test]
fn status_exits_0_with_and_without_a_game_folder() {
    let t = tempfile::tempdir().expect("temp");
    let cfg = t.path().join("cfg");
    let o = headless(&cfg, &["status"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    assert!(text(&o).contains("Link: not linked; run setup"), "{}", text(&o));

    // With a game folder status also lists the processes, the part that differs per system.
    let game = t.path().join("World of Warcraft").join("_forever_");
    std::fs::create_dir_all(game.join("Interface").join("AddOns")).expect("mkdir");
    std::fs::create_dir_all(game.join("WTF").join("Account")).expect("mkdir");
    std::fs::create_dir_all(&cfg).expect("mkdir");
    let path = game.to_string_lossy().replace('\\', r"\\").replace('"', "\\\"");
    std::fs::write(cfg.join("config.json"), format!(r#"{{"v":1,"game":"{path}"}}"#)).expect("write");
    let o = headless(&cfg, &["status"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    assert!(text(&o).contains("Game running: no"), "{}", text(&o));
}

#[test]
fn run_without_settings_exits_1_and_names_the_folder() {
    let t = tempfile::tempdir().expect("temp");
    let cfg = t.path().join("cfg");
    let o = headless(&cfg, &["run"]);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o));
    assert!(text(&o).contains(&cfg.display().to_string()), "{}", text(&o));
}
