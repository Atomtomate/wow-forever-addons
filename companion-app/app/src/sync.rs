//! The background loop of the app: the core's `service::run` on its own thread, its answers
//! published to the tray and the window. One loop per PC (`run.lock`): when the headless program
//! holds it, this one shows `elsewhere` and tries again every minute.

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use forever_friends_core::clock::{CancelFlag, Sleeper, SystemClock, SystemSleeper};
use forever_friends_core::config::ConfigDir;
use forever_friends_core::gamefind;
use forever_friends_core::link::LinkError;
use forever_friends_core::pathx::{self, Style};
use forever_friends_core::platform::{default_dir, game_candidates, host_name, host_process_source};
use forever_friends_core::service::{self, Event, SetUpError, Stopped};
use forever_friends_core::transport::ureq::UreqTransport;
use tauri::{AppHandle, Emitter, Manager};

use crate::link_in;
use crate::tray;
use crate::view::{self, Form, View};

/// What the window was last told; managed state.
pub struct Current(pub Mutex<View>);

fn state(app: &AppHandle) -> &'static str {
    app.state::<Current>().0.lock().unwrap_or_else(|e| e.into_inner()).state
}

pub fn publish(app: &AppHandle, v: View) {
    tray::set_line(app, &v.line());
    *app.state::<Current>().0.lock().unwrap_or_else(|e| e.into_inner()) = v.clone();
    let _ = app.emit("view", v);
}

pub const NO_DIR: &str = "Cannot find a place on this PC to keep the settings, so setup cannot start.";

pub fn config_dir() -> Option<ConfigDir> {
    let env = |k: &str| std::env::var(k).ok();
    let given = env("FF_CONFIG_DIR").filter(|v| !v.is_empty()).map(Into::into);
    given.or_else(|| default_dir(env)).map(ConfigDir::new)
}

/// The setup form as the saved settings leave it, with the game folder found if it is not saved.
/// `linked`: the site linked this PC and only the folder is missing (a PC the site removed has a
/// revoked state and gets the landing page instead).
pub fn form(dir: &ConfigDir) -> Form {
    let cfg = dir.load().unwrap_or_default();
    let linked = cfg.game.is_empty() && dir.open_store().is_ok_and(|s| service::is_linked(&cfg, &s));
    let is_dir = |p: &str| pathx::is_dir_ci(Path::new(p));
    let found = || {
        let candidates = game_candidates(|k| std::env::var_os(k));
        gamefind::first(Style::host(), &candidates, &is_dir)
    };
    let game = if cfg.game.is_empty() {
        found().unwrap_or_default()
    } else {
        cfg.game
    };
    Form {
        hub: cfg.hub,
        game,
        linked,
    }
}

/// Start the loop on a thread of its own, for as long as the app runs. A link that arrives on a linked
/// PC sets the [`CancelFlag`]: the run ends and the next one asks this PC's own site at once.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    let flag = app.state::<CancelFlag>().inner().clone();
    std::thread::spawn(move || {
        let Some(dir) = config_dir() else {
            return publish(&app, View::form(Some(NO_DIR.into()), Form::default()));
        };
        let transport = UreqTransport::new(Duration::from_secs(20));
        let procs = host_process_source();
        let sleeper = SystemSleeper::new(flag.clone());
        let run_env = service::Env {
            dir: &dir,
            transport: &transport,
            clock: Arc::new(SystemClock),
            sleeper: &sleeper,
            procs: &*procs,
        };
        loop {
            flag.reset();
            let stopped = service::run(&run_env, &mut |e| {
                if let Event::Synced { roster, in_game } = e {
                    publish(&app, view::rows(roster, in_game));
                }
            });
            let Some((next, note, wait)) = view::after(&stopped) else {
                continue;
            };
            // The PC was removed on the site: this run heard it, or the companion that held the lock did.
            if stopped == Stopped::Removed || (stopped == Stopped::Unlinked && state(&app) == "elsewhere") {
                link_in::desk(&app, |d| d.notice = None);
                tray::set_autostart(&app, false);
            }
            link_in::tick(&app);
            // The form and a link in progress are the member's to finish; this never replaces them.
            let shown = state(&app);
            if shown != next && shown != "linking" {
                publish(
                    &app,
                    if next == "elsewhere" {
                        View::of(next)
                    } else {
                        View::form(note, form(&dir))
                    },
                );
            }
            let _ = sleeper.sleep(Duration::from_secs(wait));
        }
    });
}

/// Set this PC up on a thread of its own: the code appears in the window while it waits for the
/// member to approve it on the site, then the loop above takes over. The one writer of the config
/// besides `link_in`: they take turns on its lock, and Connect from the site ends this one.
pub fn connect(app: &AppHandle, hub: String, game: String) {
    if state(app) == "linking" {
        return;
    }
    let app = app.clone();
    let stop = CancelFlag::new();
    link_in::desk(&app, |d| d.hand = Some(stop.clone()));
    std::thread::spawn(move || {
        publish(&app, View::of("linking"));
        let Some(dir) = config_dir() else {
            link_in::hand_done(&app, false);
            let blank = Form {
                hub,
                game,
                ..Form::default()
            };
            return publish(&app, View::form(Some(NO_DIR.into()), blank));
        };
        let done = {
            let linking = app.state::<link_in::Linking>();
            let _config = link_in::hold(&linking.config);
            link_in::with_env(20, &stop, |env| {
                service::set_up(env, &dir, &hub, &game, &host_name(), &mut |c| {
                    let view = View {
                        code: Some(c.code.clone()),
                        url: Some(c.url.clone()),
                        ..View::of("linking")
                    };
                    publish(&app, view);
                })
            })
        };
        link_in::hand_done(&app, done.is_ok());
        match done {
            // A sync may have answered already: the list stays.
            Ok(_) if state(&app) == "list" => {}
            Ok(_) => publish(&app, View::of("starting")),
            // Connect from the site took over: back to the form, no word about it.
            Err(SetUpError::Link(LinkError::Cancelled)) => publish(&app, View::form(None, form(&dir))),
            Err(e) => publish(
                &app,
                View::form(
                    Some(view::plain(&e)),
                    Form {
                        hub,
                        game,
                        ..form(&dir)
                    },
                ),
            ),
        }
    });
}
