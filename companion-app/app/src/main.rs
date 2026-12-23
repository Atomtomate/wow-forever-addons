//! Forever Friends companion app: a tray-first Tauri 2 shell, see `README.md`.
//!
//! This crate is thin glue. Logic that needs no GUI lives in `forever-friends-core`; every
//! operating-system difference is one function in `platform.rs`.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod desk;
mod first_start;
mod link_in;
mod platform;
mod sync;
mod tray;
mod update;
mod view;
mod window;

use std::sync::Mutex;

use forever_friends_core::clock::CancelFlag;
use tauri::{Manager, RunEvent, WindowEvent};

/// Debug builds print to stderr; release builds are silent (no log file, nothing leaves the app).
pub(crate) fn debug_log(message: &str) {
    if cfg!(debug_assertions) {
        eprintln!("[forever-friends] {message}");
    }
}

fn main() {
    let app = tauri::Builder::default()
        // Single-instance first, so a second start is caught before anything else; it brings the
        // first instance's window forward, or hands it the link it was started with (§3.4 check 1).
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            if !link_in::intake(app, argv.get(1..).unwrap_or_default()) {
                window::open_main(app)
            }
        }))
        // Never enabled at start; the tray toggle is the member's choice. macOS defaults to a
        // launch agent. The name must equal `productName` in tauri.conf.json: the NSIS
        // uninstaller removes the Run entry by that name.
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .app_name("Forever Friends")
                .build(),
        )
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(CancelFlag::new())
        .manage(link_in::Linking::default())
        .manage(sync::Current(Mutex::new(view::View::of("starting"))))
        .invoke_handler(tauri::generate_handler![
            commands::get_view,
            commands::get_link,
            commands::answer,
            commands::connect,
            commands::pick_folder,
            commands::get_autostart,
            commands::set_autostart
        ])
        .setup(|app| {
            platform::apply_activation_policy(app);
            let handle = app.handle();
            tray::build(handle)?;
            first_start::run(handle);
            sync::start(handle);
            link_in::start(handle);
            update::start(handle);
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::Destroyed = event {
                link_in::leave(window.app_handle(), None);
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building the Forever Friends app");

    app.run(|_app, event| {
        // Closing the window must not end the program. Quit in the tray calls `exit(0)`, which
        // carries a code and so is not prevented here.
        if let RunEvent::ExitRequested { code: None, api, .. } = event {
            api.prevent_exit();
        }
    });
}
