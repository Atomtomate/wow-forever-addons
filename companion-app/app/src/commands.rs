//! The commands the page may call; `build.rs` and `capabilities/default.json` name it.

use tauri::{AppHandle, Manager, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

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

/// Set this PC up with what the member typed; progress arrives as `view` events.
#[tauri::command]
pub fn connect(app: AppHandle, hub: String, game: String) {
    crate::sync::connect(&app, hub, game);
}

/// Let the member choose the game folder: its path, or `None` when the dialog was cancelled. The
/// dialog blocks a worker thread (this command is async, so not the main thread) until it closes.
#[tauri::command]
pub async fn pick_folder(app: AppHandle, window: WebviewWindow) -> Option<String> {
    let picked = app.dialog().file().set_parent(&window).blocking_pick_folder()?;
    Some(picked.to_string())
}
