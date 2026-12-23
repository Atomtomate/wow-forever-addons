//! How the app updates itself (D11, `docs/CONTRACT.md` §5.3): on a thread of its own, Windows only,
//! and only while nobody would notice. What it did last stands in `update.json`.

use std::path::Path;
use std::time::Duration;

use forever_friends_core::atomic_file;
use forever_friends_core::clock::{Clock, SystemClock, format_utc};
use forever_friends_core::config::ConfigDir;
use forever_friends_core::platform::{game_dir_names, host_process_source};
use forever_friends_core::service::running_by;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::{link_in, platform, sync, tray};

/// The argument the installer starts the new version with: no window opens by itself.
pub const UPDATED: &str = "--updated";

const FILE: &str = "update.json";
const MINUTE: Duration = Duration::from_secs(60);
const SIX_HOURS: Duration = Duration::from_secs(6 * 60 * 60);
const DAY_SECS: i64 = 24 * 60 * 60;

/// `update.json`. The times are UTC as `format_utc` writes them, which sort as text.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Record {
    asked: String,
    result: String,
    tried_version: String,
    tried_at: String,
}

impl Record {
    fn load(dir: &ConfigDir) -> Self {
        let read = std::fs::read(dir.path(FILE)).ok();
        read.and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    fn save(&self, dir: &ConfigDir) -> Result<(), String> {
        let json = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        atomic_file::write(&dir.path(FILE), &json, 0o700, 0o600).map_err(|e| e.to_string())
    }

    /// One version is started at most once a day: an install that fails cannot restart the app in
    /// a loop. A try from the future is a clock that was wrong and holds nothing up.
    fn may_try(&self, version: &str, now: i64) -> bool {
        let today = format_utc(now - DAY_SECS)..=format_utc(now);
        self.tried_version != version || !today.contains(&self.tried_at)
    }
}

fn free(window: bool, link: bool, game: bool) -> bool {
    !window && !link && !game
}

/// The wait before the first look: a minute, or fewer seconds when the CI job says so.
fn first_wait(given: Option<String>) -> Duration {
    let secs = given.and_then(|s| s.parse().ok()).map(Duration::from_secs);
    secs.map_or(MINUTE, |s| s.min(MINUTE))
}

pub fn start(app: &AppHandle) {
    let updater = app.config().plugins.0.get("updater");
    let pubkey = updater.and_then(|u| u["pubkey"].as_str()).unwrap_or_default();
    let (true, false, Some(dir)) = (platform::updates_itself(), pubkey.is_empty(), sync::config_dir()) else {
        return;
    };
    let app = app.clone();
    std::thread::spawn(move || {
        // `FF_UPDATE_FIRST_WAIT`, in seconds, is for the CI job in `companion-app.yml` alone.
        let mut wait = first_wait(std::env::var("FF_UPDATE_FIRST_WAIT").ok());
        loop {
            std::thread::sleep(wait);
            let done = is_free(&app, &dir) && look(&app, &dir);
            wait = if done { SIX_HOURS } else { MINUTE };
        }
    });
}

fn is_free(app: &AppHandle, dir: &ConfigDir) -> bool {
    let game = sync::form(dir).game;
    let names = game_dir_names(Path::new(&game));
    free(
        !app.webview_windows().is_empty(),
        link_in::desk(app, |d| d.in_progress()),
        !game.is_empty() && running_by(&*host_process_source(), &names).0.is_some(),
    )
}

/// Ask, and install what is newer. False when something came in between: look again soon.
fn look(app: &AppHandle, dir: &ConfigDir) -> bool {
    let now = SystemClock.now_unix();
    let mut record = Record::load(dir);
    record.asked = format_utc(now);
    let mut done = true;
    record.result = match tauri::async_runtime::block_on(fetch(app, &record, now)) {
        Err(why) => why,
        Ok((update, bytes)) => {
            // Installing ends the app, so no writer of the config may be at work.
            let linking = app.state::<link_in::Linking>();
            let _config = link_in::hold(&linking.config);
            done = is_free(app, dir);
            if done {
                install(app, dir, &mut record, &update, &bytes)
            } else {
                format!("{} waits until the app is not in use.", update.version)
            }
        }
    };
    if let Err(error) = record.save(dir) {
        crate::debug_log(&format!("could not write {FILE}: {error}"));
    }
    done
}

/// The newer version and its verified installer, or in words why there is none.
async fn fetch(app: &AppHandle, record: &Record, now: i64) -> Result<(Update, Vec<u8>), String> {
    let icon = app.clone();
    let updater = app
        .updater_builder()
        .timeout(Duration::from_secs(30))
        // The plugin's own restart repeats this start's arguments, an old link among them.
        .restart_after_install(false)
        .installer_args(["/R", "/ARGS", UPDATED])
        // The plugin's own hook removes the icon for good, also when the installer is then refused.
        .on_before_exit(move || tray::set_visible(&icon, false))
        .build();
    let asked = match updater {
        Ok(updater) => updater.check().await,
        Err(error) => Err(error),
    };
    let mut update = asked
        .map_err(|e| format!("Could not ask for a newer version: {e}"))?
        .ok_or("There is no newer version.")?;
    if !record.may_try(&update.version, now) {
        return Err(format!("{} was tried less than a day ago.", update.version));
    }
    update.timeout = Some(10 * MINUTE); // the builder's limit is not handed on to the download
    let bytes = update.download(|_, _| {}, || {}).await;
    let bytes = bytes.map_err(|e| format!("{} was not installed: {e}", update.version))?;
    Ok((update, bytes))
}

/// Start the installer, which ends this program: it returns only in words why it did not.
fn install(app: &AppHandle, dir: &ConfigDir, record: &mut Record, update: &Update, bytes: &[u8]) -> String {
    record.tried_version = update.version.clone();
    record.tried_at = format_utc(SystemClock.now_unix());
    record.result = format!("Started to install {}.", update.version);
    // Not written down, it could be tried again and again: then rather not at all.
    let started = record
        .save(dir)
        .and_then(|()| update.install(bytes).map_err(|e| e.to_string()));
    tray::set_visible(app, true);
    format!(
        "{} was not installed: {}",
        update.version,
        started.err().unwrap_or_default()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use tauri_plugin_updater::Config;

    #[test]
    fn it_looks_only_while_nothing_is_going_on() {
        assert!(free(false, false, false));
        for (window, link, game) in [(true, false, false), (false, true, false), (false, false, true)] {
            assert!(!free(window, link, game));
        }
    }

    #[test]
    fn a_version_is_tried_once_a_day() {
        let at = 1_700_000_000;
        let record = Record {
            tried_version: "0.0.2".into(),
            tried_at: format_utc(at),
            ..Record::default()
        };
        assert!(!record.may_try("0.0.2", at) && !record.may_try("0.0.2", at + DAY_SECS));
        assert!(record.may_try("0.0.2", at + DAY_SECS + 1), "a day later");
        assert!(record.may_try("0.0.3", at), "another version");
        assert!(record.may_try("0.0.2", at - 1), "the clock was wrong");
        assert!(Record::default().may_try("0.0.2", at));
    }

    #[test]
    fn the_first_wait_can_only_be_shortened() {
        for (given, secs) in [(None, 60), (Some("5"), 5), (Some("600"), 60), (Some("x"), 60)] {
            assert_eq!(
                first_wait(given.map(Into::into)),
                Duration::from_secs(secs),
                "{given:?}"
            );
        }
    }

    #[test]
    fn the_record_survives_a_restart_and_a_broken_file() {
        let tmp = tempfile::tempdir().expect("temp dir");
        let dir = ConfigDir::new(tmp.path().join("new"));
        assert_eq!(Record::load(&dir), Record::default());
        let record = Record {
            result: "x".into(),
            tried_version: "0.0.2".into(),
            ..Record::default()
        };
        record.save(&dir).expect("writes");
        assert_eq!(Record::load(&dir), record);
        std::fs::write(dir.path(FILE), b"{").expect("writes");
        assert_eq!(Record::load(&dir), Record::default());
    }

    /// The settings D11 stands on; the plugin's defaults for the last two are the opposite.
    #[test]
    fn the_configuration_is_the_decided_one() {
        let conf: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).expect("JSON");
        let conf: Config = serde_json::from_value(conf["plugins"]["updater"].clone()).expect("the plugin takes it");
        assert!(conf.endpoints.iter().all(|e| e.scheme() == "https"));
        assert!(!conf.dangerous_insecure_transport_protocol && !conf.allow_downgrades);
        assert!(conf.require_signed_version);
        assert_eq!(conf.windows.expect("windows").install_mode.to_string(), "quiet");
    }
}
