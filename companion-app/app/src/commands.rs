//! The commands the page may call; `build.rs` and `capabilities/default.json` name it.

use serde::Serialize;
use tauri::{AppHandle, Manager, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

use crate::desk::Overlay;
use crate::sync::Current;
use crate::view::View;

/// What the window shows now; later changes arrive as the `view` event.
#[tauri::command]
pub fn get_view(app: AppHandle) -> View {
    app.state::<Current>()
        .0
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

/// Which step of a link from the site covers the window; changes arrive as the `link` event.
#[tauri::command]
pub fn get_link(app: AppHandle) -> Overlay {
    crate::link_in::desk(&app, |d| d.overlay())
}

/// The member's answer to the step with this `id`: `connect`, `leave`, `mine` or `dismiss`. Runs on
/// the main thread, so it only starts threads.
#[tauri::command]
pub fn answer(app: AppHandle, id: u64, kind: String) {
    crate::link_in::answer(&app, id, &kind);
}

/// Set this PC up with what the member typed; progress arrives as `view` events.
#[tauri::command]
pub fn connect(app: AppHandle, hub: String, game: String) {
    crate::sync::connect(&app, hub, game);
}

/// Whether the app starts with the computer, and what this system calls that.
#[derive(Serialize)]
pub struct Autostart {
    on: bool,
    label: &'static str,
}

#[tauri::command]
pub fn get_autostart(app: AppHandle) -> Autostart {
    Autostart {
        on: crate::tray::autostart(&app),
        label: crate::platform::autostart_label(),
    }
}

/// Switch starting with the computer on or off; returns what the system ended up with.
#[tauri::command]
pub fn set_autostart(app: AppHandle, on: bool) -> bool {
    crate::tray::set_autostart(&app, on)
}

/// Let the member choose the game folder: its path, or `None` when the dialog was cancelled. The
/// dialog blocks a worker thread (this command is async, so not the main thread) until it closes.
#[tauri::command]
pub async fn pick_folder(app: AppHandle, window: WebviewWindow) -> Option<String> {
    let picked = app.dialog().file().set_parent(&window).blocking_pick_folder()?;
    Some(picked.to_string())
}
