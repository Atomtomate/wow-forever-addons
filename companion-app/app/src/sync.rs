//! The background loop of the app: the core's `service::run` on its own thread, its answers
//! published to the tray and the window. One loop per PC (`run.lock`): when the headless program
//! holds it, this one shows `elsewhere` and tries again every minute.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use forever_friends_core::clock::{CancelFlag, Sleeper, SystemClock, SystemSleeper};
use forever_friends_core::config::{ConfigDir, default_dir};
use forever_friends_core::platform;
use forever_friends_core::service::{self, Event, Stopped};
use forever_friends_core::transport::ureq::UreqTransport;
use tauri::{AppHandle, Emitter, Manager};

use crate::{
    tray,
    view::{self, View},
};

/// What the window was last told; managed state.
pub struct Current(pub Mutex<View>);

fn publish(app: &AppHandle, v: View) {
    tray::set_line(app, &v.line());
    *app.state::<Current>().0.lock().unwrap_or_else(|e| e.into_inner()) = v.clone();
    let _ = app.emit("view", v);
}

/// Start the loop on a thread of its own; Quit sets the [`CancelFlag`] and the thread ends.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    let flag = app.state::<CancelFlag>().inner().clone();
    std::thread::spawn(move || {
        let env = |k: &str| std::env::var(k).ok();
        let dir = ConfigDir::new(
            env("FF_CONFIG_DIR")
                .filter(|v| !v.is_empty())
                .map_or_else(|| default_dir(env), Into::into),
        );
        let transport = UreqTransport::new(Duration::from_secs(20));
        let procs = platform::host_process_source();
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
            publish(
                &app,
                View::of(match stopped {
                    Stopped::Cancelled => return,
                    Stopped::AlreadyRunning => "elsewhere",
                    Stopped::Unlinked => "unlinked",
                    Stopped::NotLinked | Stopped::Unusable(_) => "not_set_up",
                }),
            );
            if sleeper.sleep(Duration::from_secs(60)).is_err() {
                return;
            }
        }
    });
}
