//! "Connect this PC" from the site, the glue: a link arrives, the member answers, a thread talks
//! to the hub. The decisions are in `desk.rs`.
//!
//! Locks, in order: `config` (every writer of the config holds it: an attempt from before
//! `redeem` until after its own clean-up, That's me, the clean-up, a link set up by hand), then the
//! desk. The main thread (tray, window events, commands, the single-instance callback) takes only the
//! desk and starts threads, so it never waits for the hub or the disk. Nothing is done under the
//! desk's lock but the desk's own call and the one event that tells the window (see [`desk`]).

use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use forever_friends_core::clock::{CancelFlag, Clock, SystemClock, SystemSleeper};
use forever_friends_core::config::{Config, ConfigDir, Store};
use forever_friends_core::connect::{self, Failure, NOT_FORGOTTEN, Parsed};
use forever_friends_core::key::OsKeys;
use forever_friends_core::link;
use forever_friends_core::platform::host_name;
use forever_friends_core::service;
use forever_friends_core::transport::ureq::UreqTransport;
use tauri::{AppHandle, Emitter, Manager};

use crate::desk::{Desk, Go, RESTART};
use crate::sync::{self, config_dir};
use crate::update::UPDATED;
use crate::view::View;
use crate::window;

/// Managed state.
#[derive(Default)]
pub struct Linking {
    desk: Mutex<Desk>,
    pub config: Mutex<()>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn hold(m: &Mutex<()>) -> MutexGuard<'_, ()> {
    lock(m)
}

/// Run `f` on the desk, then tell the window what the desk says. The emit is the one thing allowed
/// under the desk's lock: it only posts to the main thread and does not wait for it, and nothing in
/// this app listens for the event, so it cannot wait for the lock this thread holds. Under the lock,
/// two threads cannot swap the order of what the window hears. Never open a window, call the tray or
/// the autostart in here. The page draws once per id, so a repeated overlay changes nothing.
pub fn desk<R>(app: &AppHandle, f: impl FnOnce(&mut Desk) -> R) -> R {
    let mut desk = lock(&app.state::<Linking>().inner().desk);
    let result = f(&mut desk);
    let _ = app.emit("link", desk.overlay());
    result
}

/// A link `Env` on the real clock and keys that `stop` cancels, for one call.
pub fn with_env<R>(secs: u64, stop: &CancelFlag, f: impl FnOnce(&link::Env<'_>) -> R) -> R {
    let (ua, transport) = (service::user_agent(), UreqTransport::new(Duration::from_secs(secs)));
    let sleeper = SystemSleeper::new(stop.clone());
    f(&link::Env {
        transport: &transport,
        user_agent: &ua,
        clock: &SystemClock,
        sleeper: &sleeper,
        keys: &OsKeys,
    })
}

/// The single instance's message or this launch's arguments. False when none of them is a link.
/// Runs on the caller's thread so two links keep their order; it reads the config without its lock
/// (files are replaced whole) and sends nothing.
pub fn intake(app: &AppHandle, args: &[String]) -> bool {
    let parsed = connect::parse(args);
    if matches!(parsed, Parsed::NotALink) {
        return false;
    }
    let linked = match (&parsed, config_dir().and_then(|d| read(&d))) {
        (Parsed::Link(l), Some((cfg, store))) => connect::already_linked(&cfg, &store, &l.origin),
        _ => None,
    };
    if linked.is_some() {
        app.state::<CancelFlag>().cancel(); // the loop asks the site whether that is still so
    }
    if desk(app, |d| d.intake(parsed, linked, SystemClock.now_unix())) {
        window::open_main(app);
    }
    true
}

fn read(dir: &ConfigDir) -> Option<(Config, Store)> {
    Some((dir.load().ok()?, dir.open_store().ok()?))
}

/// The loop's five-second beat: a question nobody answered runs out.
pub fn tick(app: &AppHandle) {
    desk(app, |d| d.expire(SystemClock.now_unix()));
}

/// The page's answer to the step `id`.
pub fn answer(app: &AppHandle, id: u64, kind: &str) {
    let now = SystemClock.now_unix();
    match kind {
        "connect" => {
            if let Some(go) = desk(app, |d| d.connect(id, now, &OsKeys)) {
                attempt(app, go);
            }
        }
        "mine" => {
            if let Some(member) = desk(app, |d| d.mine(id)) {
                confirm(app, member);
            }
        }
        "dismiss" => desk(app, |d| d.dismiss(id)),
        "leave" => leave(app, Some(id)),
        _ => {}
    }
}

/// A thread of its own that holds the config's lock, with the folder found, for whatever writes
/// the config. Without a folder nothing can be written: the step ends with that said.
fn work(app: &AppHandle, f: impl FnOnce(&AppHandle, &ConfigDir) + Send + 'static) {
    let app = app.clone();
    std::thread::spawn(move || {
        let linking = app.state::<Linking>();
        let _config = hold(&linking.config);
        match config_dir() {
            Some(dir) => f(&app, &dir),
            None => desk(&app, |d| {
                d.leave(None);
                d.notice = Some(sync::NO_DIR.into());
            }),
        }
    });
}

/// Connect: send the code, holding the config's lock from before the first request until the
/// attempt has cleaned up after itself.
fn attempt(app: &AppHandle, go: Go) {
    work(app, move |app, dir| {
        let result = with_env(20, &go.stop, |env| connect::redeem(env, dir, &go.attempt, &host_name()));
        let remains = matches!(&result, Err(Failure::Final(text)) if text.ends_with(NOT_FORGOTTEN));
        // A step the member has left stored what it stored: it is undone whatever the answer was.
        if !desk(app, |d| d.finished(go.id, result)) {
            say(app, clean_up(dir));
            if remains {
                window::open_main(app); // the desk says it; the window may have been closed
            }
        }
    });
}

/// The one clean-up, for Undo, a closed window, the next start and a left attempt: an unfinished
/// link is undone. The caller holds the config's lock. The text when the site could not be asked
/// to forget.
fn clean_up(dir: &ConfigDir) -> Option<&'static str> {
    let unfinished = dir.load().is_ok_and(|cfg| connect::unfinished(&cfg));
    (unfinished && !with_env(5, &CancelFlag::new(), |env| connect::forget(env, dir))).then_some(NOT_FORGOTTEN)
}

/// Say it, in a window that may have been closed: the member has something to do about it.
fn say(app: &AppHandle, text: Option<&str>) {
    if let Some(text) = text {
        desk(app, |d| d.notice = Some(text.into()));
        window::open_main(app);
    }
}

/// Clean up on a thread of its own, behind whatever still holds the config's lock.
fn undo(app: &AppHandle) {
    work(app, |app, dir| say(app, clean_up(dir)));
}

/// Cancel, Undo, Escape, a closed window.
pub fn leave(app: &AppHandle, id: Option<u64>) {
    if desk(app, |d| d.leave(id)) {
        undo(app);
    }
}

/// That's me: the name goes into the config, the addon is installed, and the rest follows.
fn confirm(app: &AppHandle, member: String) {
    work(app, move |app, dir| {
        let installed = match connect::confirm(dir, &member, &sync::form(dir).game) {
            Ok(installed) => installed,
            Err(text) => {
                let remains = clean_up(dir).map(|t| format!("{text} {t}"));
                return say(app, Some(&remains.unwrap_or(text)));
            }
        };
        let mut notes = Vec::new();
        if installed {
            notes.push(RESTART.to_owned());
        }
        // The owner's choice (D9, decision 6): That's me also starts the app with the computer.
        // Delete this statement alone to drop it; the notice then says only the rest.
        if crate::tray::set_autostart(app, true) {
            notes.push(format!(
                "Forever Friends now starts with the computer; “{}” in Settings turns that off.",
                crate::platform::autostart_label()
            ));
        }
        let view = if installed {
            View::of("starting")
        } else {
            View::form(None, sync::form(dir))
        };
        sync::publish(app, view);
        desk(app, |d| {
            // A linked PC asks nothing: a link that came while this was saving goes.
            d.leave(None);
            d.notice = (!notes.is_empty()).then(|| notes.join(" "));
        });
    });
}

/// A link set up by hand ended.
pub fn hand_done(app: &AppHandle, ok: bool) {
    desk(app, |d| d.hand_done(ok));
}

/// The app starts: a link in its arguments is asked about; otherwise the window opens when the PC
/// is not linked or its folder is missing, unless an update started the app. A link left unfinished
/// by a crash, or by a quit, is undone. The question is up before the undo starts; a Connect
/// pressed meanwhile waits for the undo on the config's lock, and a device the site could not be
/// asked to forget stays said.
pub fn start(app: &AppHandle) {
    // `args_os`, lossy: `args()` panics on an argument that is not Unicode.
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let saved = config_dir().and_then(|d| read(&d));
    if !intake(app, &args)
        && !args.iter().any(|a| a == UPDATED)
        && saved
            .as_ref()
            .is_none_or(|(cfg, store)| !service::is_linked(cfg, store) || cfg.game.is_empty())
    {
        window::open_main(app);
    }
    if saved.is_some_and(|(cfg, _)| connect::unfinished(&cfg)) {
        undo(app);
    }
}

/// Quit is like switching the PC off: the app exits at once. A link or an attempt left half done
/// stays on disk, and the next start undoes it (`start`).
pub fn quit(app: &AppHandle) {
    app.exit(0);
}
