//! Every operating-system difference, one small function each. Callers (`main`, `tray`) carry
//! no `cfg`; the next OS-specific need goes here too.

use tauri::App;

/// macOS: tray only, no dock icon. Elsewhere there is nothing to do.
#[cfg(target_os = "macos")]
pub fn apply_activation_policy(app: &mut App) {
    app.set_activation_policy(tauri::ActivationPolicy::Accessory);
}

#[cfg(not(target_os = "macos"))]
pub fn apply_activation_policy(_app: &mut App) {}

/// Whether the app updates itself on this system (D11): only Windows has an installer that does it.
pub fn updates_itself() -> bool {
    cfg!(target_os = "windows")
}

/// What the autostart toggle in the tray menu is called on this system.
pub fn autostart_label() -> &'static str {
    if cfg!(target_os = "windows") {
        "Start with Windows"
    } else if cfg!(target_os = "macos") {
        "Open at login"
    } else {
        "Start at login"
    }
}
