fn main() {
    // Listing the app's own commands here makes each one need an explicit permission in
    // `capabilities/`, so the page can call only what a capability names.
    let app = tauri_build::AppManifest::new().commands(&[
        "get_view",
        "get_link",
        "answer",
        "connect",
        "pick_folder",
        "get_autostart",
        "set_autostart",
    ]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(app)).expect("failed to run tauri-build");
}
