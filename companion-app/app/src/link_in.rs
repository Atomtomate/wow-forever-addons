//! "Connect this PC" from the site, the glue: a link arrives, the member answers, a thread talks
//! to the hub. The decisions are in `desk.rs`.
//!
//! Locks, in order: `config` (every writer of the config holds it: an attempt from before
//! `redeem` until after its own clean-up, That's me, the clean-up, a link set up by hand), then
//! `shown`, then the desk. The desk's lock is never held across anything else, and the main thread
//! (tray, window events, commands, the single-instance callback) takes only `shown` and the desk
//! and starts threads, so it never waits for the hub or the disk.

use std::sync::{Mutex, MutexGuard, TryLockError};
use std::time::{Duration, Instant};

use forever_friends_core::clock::{CancelFlag, Clock, SystemClock, SystemSleeper};
use forever_friends_core::config::{Config, ConfigDir, Store};
use forever_friends_core::connect::{self, Parsed};
use forever_friends_core::key::OsKeys;
use forever_friends_core::link;
use forever_friends_core::platform::host_name;
use forever_friends_core::service;
use forever_friends_core::transport::ureq::UreqTransport;
use tauri::{AppHandle, Emitter, Manager};

use crate::desk::{Desk, Overlay, RESTART};
use crate::sync::{self, config_dir};
use crate::view::View;
use crate::window;

/// Managed state.
#[derive(Default)]
pub struct Linking {
    desk: Mutex<Desk>,
    /// What the page was last told, so it hears about changes only, in order.
    shown: Mutex<Option<Overlay>>,
    pub config: Mutex<()>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn hold(m: &Mutex<()>) -> MutexGuard<'_, ()> {
    lock(m)
}

/// Run `f` on the desk; `f` must be a desk call and nothing else.
pub fn desk<R>(app: &AppHandle, f: impl FnOnce(&mut Desk) -> R) -> R {
    f(&mut lock(&app.state::<Linking>().inner().desk))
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

/// Tell the window about the desk if it changed. Under `shown`, so two threads cannot swap order.
pub fn publish(app: &AppHandle) {
    let mut shown = lock(&app.state::<Linking>().inner().shown);
    let now = desk(app, |d| d.overlay());
    if shown.as_ref() != Some(&now) {
        let _ = app.emit("link", now.clone());
        *shown = Some(now);
    }
}

/// What the window asks for when it starts.
pub fn current(app: &AppHandle) -> Overlay {
    let _shown = lock(&app.state::<Linking>().inner().shown);
    desk(app, |d| d.overlay())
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
    let forward = desk(app, |d| d.intake(parsed, linked, SystemClock.now_unix()));
    publish(app);
    if forward {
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
    publish(app);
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
        "try_again" => {
            if let Some(go) = desk(app, |d| d.try_again(id, now)) {
                attempt(app, go);
            }
        }
        "mine" => {
            if let Some(member) = desk(app, |d| d.mine(id)) {
                confirm(app, member);
            }
        }
        "dismiss" => desk(app, |d| d.dismiss(id)),
        "leave" => return leave(app, Some(id)),
        _ => {}
    }
    publish(app);
}

/// Connect or Try again: send the code on a thread of its own, holding the config's lock from
/// before the first request until the attempt has cleaned up after itself.
fn attempt(app: &AppHandle, go: crate::desk::Go) {
    let app = app.clone();
    std::thread::spawn(move || {
        let linking = app.state::<Linking>();
        let _config = hold(&linking.config);
        let Some(dir) = config_dir() else {
            desk(&app, |d| {
                d.finished(go.id, Err(connect::Failure::Final(sync::NO_DIR.into())))
            });
            return publish(&app);
        };
        let result = with_env(20, &go.stop, |env| {
            connect::redeem(env, &dir, &go.attempt, &host_name())
        });
        // A step the member has left stored what it stored: it is undone whatever the answer was.
        if !desk(&app, |d| d.finished(go.id, result)) {
            say(&app, clean_up(&dir));
        }
        publish(&app);
    });
}

/// The one clean-up, for Undo, a closed window, a quit, the next start and a left attempt: an
/// unfinished link is undone. The caller holds the config's lock. The text when the site could
/// not be asked to forget.
fn clean_up(dir: &ConfigDir) -> Option<&'static str> {
    let unfinished = dir.load().is_ok_and(|cfg| connect::unfinished(&cfg));
    (unfinished && !with_env(5, &CancelFlag::new(), |env| connect::forget(env, dir))).then_some(connect::NOT_FORGOTTEN)
}

fn say(app: &AppHandle, text: Option<&str>) {
    if let Some(text) = text {
        desk(app, |d| d.notice = Some(text.into()));
    }
}

/// Clean up on a thread of its own, behind whatever still holds the config's lock.
fn undo(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        if let Some(dir) = config_dir() {
            let linking = app.state::<Linking>();
            let _config = hold(&linking.config);
            say(&app, clean_up(&dir));
            publish(&app);
        }
    });
}

/// Cancel, Undo, Escape, a closed window.
pub fn leave(app: &AppHandle, id: Option<u64>) {
    if desk(app, |d| d.leave(id)) {
        undo(app);
    }
    publish(app);
}

/// That's me: the name goes into the config, the addon is installed, and the rest follows.
fn confirm(app: &AppHandle, member: String) {
    let app = app.clone();
    std::thread::spawn(move || {
        let Some(dir) = config_dir() else { return };
        let mut notes = Vec::new();
        let installed = {
            let linking = app.state::<Linking>();
            let _config = hold(&linking.config);
            let done = connect::confirm(&dir, &member, &sync::form(&dir).game);
            if done.is_err() {
                notes.extend(clean_up(&dir).map(String::from));
            }
            done
        };
        match &installed {
            Err(text) => notes.insert(0, text.clone()),
            Ok(true) => notes.push(RESTART.into()),
            Ok(false) => {}
        }
        if installed.is_ok() {
            // The owner's choice (D9, decision 6): That's me also starts the app with the computer.
            // Delete this statement alone to drop it; the notice then says only the rest.
            if crate::tray::set_autostart(&app, true) {
                notes.push(format!(
                    "Forever Friends now starts with the computer; “{}” in Settings turns that off.",
                    crate::platform::autostart_label()
                ));
            }
            sync::publish(
                &app,
                match installed {
                    Ok(true) => View::of("starting"),
                    _ => View::form(None, sync::form(&dir)),
                },
            );
        }
        desk(&app, |d| d.notice = (!notes.is_empty()).then(|| notes.join(" ")));
        publish(&app);
    });
}

/// A link set up by hand ended.
pub fn hand_done(app: &AppHandle, ok: bool) {
    desk(app, |d| d.hand_done(ok));
    publish(app);
}

/// The app starts: a link in its arguments is asked about; otherwise the window opens when the PC
/// is not linked or its folder is missing. A link left unfinished by a crash is undone.
pub fn start(app: &AppHandle) {
    // `args_os`, lossy: `args()` panics on an argument that is not Unicode.
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let saved = config_dir().and_then(|d| read(&d));
    if !intake(app, &args)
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

/// Quit: everything that waits is told to stop; what an attempt or a link left is undone if the
/// config's lock comes free within six seconds, and the app exits either way. The next start undoes
/// what is stored; a device whose answer had not come by then is known to the hub alone.
pub fn quit(app: &AppHandle) {
    app.state::<CancelFlag>().cancel();
    let waiting = desk(app, |d| d.quit());
    // A free lock and nothing waiting: exit at once. A held one is a That's me or a link by hand mid-write.
    if !waiting && app.state::<Linking>().config.try_lock().is_ok() {
        return app.exit(0);
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let linking = app.state::<Linking>();
        let end = Instant::now() + Duration::from_secs(6);
        let held = loop {
            match linking.config.try_lock() {
                Ok(guard) => break Some(guard),
                Err(TryLockError::Poisoned(e)) => break Some(e.into_inner()),
                Err(TryLockError::WouldBlock) if Instant::now() < end => std::thread::sleep(Duration::from_millis(50)),
                Err(TryLockError::WouldBlock) => break None,
            }
        };
        if held.is_some()
            && let Some(dir) = config_dir()
        {
            clean_up(&dir);
        }
        app.exit(0);
    });
}
