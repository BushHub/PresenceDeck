//! The main window is created on demand and destroyed when it is closed, so
//! no webview stays in memory while the app sits in the tray.

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

pub const MAIN: &str = "main";

/// Shows the main window, creating it if it does not exist.
pub fn show(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(MAIN) {
        window.unminimize()?;
        window.show()?;
        return window.set_focus();
    }

    #[cfg(target_os = "macos")]
    app.set_activation_policy(tauri::ActivationPolicy::Regular)?;

    // The window starts hidden and the page shows it after the first paint,
    // so there is no blank flash in either theme.
    WebviewWindowBuilder::new(app, MAIN, WebviewUrl::default())
        .title("PresenceDeck")
        .inner_size(1200.0, 760.0)
        .min_inner_size(960.0, 640.0)
        .center()
        .visible(false)
        .build()?;
    Ok(())
}

/// Called once the main window is gone. On macOS the Dock icon is hidden
/// while only the tray icon is left.
#[cfg_attr(not(target_os = "macos"), allow(unused_variables))]
pub fn on_closed(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    crate::report(app.set_activation_policy(tauri::ActivationPolicy::Accessory));
}
