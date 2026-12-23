//! The tray icon and its menu. No operating-system branches here: labels come from `platform`.

use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};
use tauri_plugin_autostart::ManagerExt;

use crate::{link_in, platform, window};

const ID_OPEN: &str = "open";
const ID_AUTOSTART: &str = "autostart";
const ID_QUIT: &str = "quit";

/// The disabled first line of the menu; managed state, so [`set_line`] can reach it.
struct Line(MenuItem<tauri::Wry>);

/// The autostart check item; managed state, so the window's switch and the menu stay one setting.
struct Autostart(CheckMenuItem<tauri::Wry>);

/// The tray's own picture: the mark drawn heavier for 16 to 32 px (`icons/tray.svg`).
const TRAY_ICON: tauri::image::Image<'_> = tauri::include_image!("icons/32x32.png");

/// Say it in the menu's first line and in the icon's tooltip.
pub fn set_line(app: &AppHandle, text: &str) {
    let _ = app.state::<Line>().0.set_text(text);
    if let Some(tray) = app.tray_by_id("main") {
        let _ = tray.set_tooltip(Some(text));
    }
}

/// Take the icon away while an update is installed, or put it back.
pub fn set_visible(app: &AppHandle, visible: bool) {
    if let Some(tray) = app.tray_by_id("main") {
        let _ = tray.set_visible(visible);
    }
}

pub fn build(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, ID_OPEN, "Open Forever Friends", true, None::<&str>)?;
    let status = MenuItem::with_id(app, "status", "Forever Friends", false, None::<&str>)?;
    app.manage(Line(status.clone()));
    let separator = PredefinedMenuItem::separator(app)?;
    let enabled = autostart(app);
    let autostart = CheckMenuItem::with_id(
        app,
        ID_AUTOSTART,
        platform::autostart_label(),
        true,
        enabled,
        None::<&str>,
    )?;
    app.manage(Autostart(autostart.clone()));
    let quit = MenuItem::with_id(app, ID_QUIT, "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &status, &separator, &autostart, &quit])?;

    TrayIconBuilder::with_id("main")
        .icon(TRAY_ICON)
        .tooltip("Forever Friends")
        .menu(&menu)
        // Left click opens the window (not on Linux, which sends no click events: the menu's
        // "Open" is the way in there); right click shows the menu.
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| match event.id().as_ref() {
            ID_OPEN => window::open_main(app),
            ID_AUTOSTART => {
                let want = autostart.is_checked().unwrap_or(false);
                set_autostart(app, want);
            }
            ID_QUIT => link_in::quit(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                window::open_main(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

/// Whether the app starts with the computer, as the system says.
pub fn autostart(app: &AppHandle) -> bool {
    app.autolaunch().is_enabled().unwrap_or(false)
}

/// Ask the system to start the app with the computer or not; the menu's check item and the
/// window then show what the system ended up with. Returns that.
pub fn set_autostart(app: &AppHandle, want: bool) -> bool {
    let manager = app.autolaunch();
    let result = if want { manager.enable() } else { manager.disable() };
    if let Err(error) = result {
        crate::debug_log(&format!("could not change autostart: {error}"));
    }
    let now = autostart(app);
    let _ = app.state::<Autostart>().0.set_checked(now);
    now
}
