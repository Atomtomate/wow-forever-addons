//! The background loop of the app: the core's `service::run` on its own thread, its answers
//! published to the tray and the window. One loop per PC (`run.lock`): when the headless program
//! holds it, this one shows `elsewhere` and tries again every minute.

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use forever_friends_core::clock::{CancelFlag, Sleeper, SystemClock, SystemSleeper};
use forever_friends_core::config::{ConfigDir, default_dir};
use forever_friends_core::gamefind;
use forever_friends_core::key::OsKeys;
use forever_friends_core::link;
use forever_friends_core::pathx::{self, Style};
use forever_friends_core::platform::{game_candidates, host_process_source};
use forever_friends_core::service::{self, Event, Stopped};
use forever_friends_core::transport::ureq::UreqTransport;
use tauri::{AppHandle, Emitter, Manager};

use crate::tray;
use crate::view::{self, Form, View};

/// What the window was last told; managed state.
pub struct Current(pub Mutex<View>);

const UNLINKED: &str = "This PC is no longer linked to the site. Connect it again.";

fn state(app: &AppHandle) -> &'static str {
    app.state::<Current>().0.lock().unwrap_or_else(|e| e.into_inner()).state
}

fn publish(app: &AppHandle, v: View) {
    tray::set_line(app, &v.line());
    *app.state::<Current>().0.lock().unwrap_or_else(|e| e.into_inner()) = v.clone();
    let _ = app.emit("view", v);
}

fn config_dir() -> ConfigDir {
    let env = |k: &str| std::env::var(k).ok();
    ConfigDir::new(
        env("FF_CONFIG_DIR")
            .filter(|v| !v.is_empty())
            .map_or_else(|| default_dir(env), Into::into),
    )
}

/// The setup form as the saved settings leave it, with the game folder found if it is not saved.
fn form(dir: &ConfigDir) -> Form {
    let cfg = dir.load().unwrap_or_default();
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
    Form { hub: cfg.hub, game }
}

/// Start the loop on a thread of its own; Quit sets the [`CancelFlag`] and the thread ends.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    let flag = app.state::<CancelFlag>().inner().clone();
    std::thread::spawn(move || {
        let dir = config_dir();
        let transport = UreqTransport::new(Duration::from_secs(20));
        let procs = host_process_source();
        let sleeper = SystemSleeper::new(flag);
        let run_env = service::Env {
            dir: &dir,
            transport: &transport,
            clock: Arc::new(SystemClock),
            sleeper: &sleeper,
            procs: &*procs,
        };
        loop {
            let stopped = service::run(&run_env, &mut |e| {
                if let Event::Synced { roster, in_game } = e {
                    publish(&app, view::rows(roster, in_game));
                }
            });
            let shown = state(&app);
            let (view, wait) = match stopped {
                Stopped::Cancelled => return,
                Stopped::AlreadyRunning => (View::of("elsewhere"), 60),
                Stopped::Unlinked => (View::form(Some(UNLINKED.into()), form(&dir)), 5),
                Stopped::NotLinked | Stopped::Unusable(_) => (View::form(None, form(&dir)), 5),
            };
            // The form and a link in progress are the member's to finish; this never replaces them.
            if shown != view.state && shown != "linking" {
                publish(&app, view);
            }
            if sleeper.sleep(Duration::from_secs(wait)).is_err() {
                return;
            }
        }
    });
}

/// Set this PC up on a thread of its own: the code appears in the window while it waits for the
/// member to approve it on the site, then the loop above takes over.
pub fn connect(app: &AppHandle, hub: String, game: String) {
    if state(app) == "linking" {
        return;
    }
    let app = app.clone();
    let flag = app.state::<CancelFlag>().inner().clone();
    std::thread::spawn(move || {
        publish(&app, View::of("linking"));
        let (dir, ua) = (config_dir(), service::user_agent());
        let transport = UreqTransport::new(Duration::from_secs(20));
        let sleeper = SystemSleeper::new(flag);
        let env = link::Env {
            transport: &transport,
            user_agent: &ua,
            clock: &SystemClock,
            sleeper: &sleeper,
            keys: &OsKeys,
        };
        let name = crate::platform::host_name();
        let req = service::SetUp {
            hub: &hub,
            game: &game,
            name: &name,
        };
        let done = service::set_up(&env, &dir, &req, &mut |c| {
            let view = View {
                code: Some(c.code.clone()),
                url: Some(c.url.clone()),
                ..View::of("linking")
            };
            publish(&app, view);
        });
        publish(
            &app,
            match done {
                Ok(_) => View::of("starting"),
                Err(e) => View::form(Some(e.to_string()), Form { hub, game }),
            },
        );
    });
}
