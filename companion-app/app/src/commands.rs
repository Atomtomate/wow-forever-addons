//! The one command the page may call; `build.rs` and `capabilities/default.json` name it.

use tauri::{AppHandle, Manager};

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
