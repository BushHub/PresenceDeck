//! Commands the window can call.

use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::i18n::Locale;
use crate::state::{Core, DiscordStatus};
use crate::window;

/// Snapshot of the core state for the window.
#[derive(Serialize)]
pub struct AppState {
    version: String,
    locale: Locale,
    discord: DiscordStatus,
}

#[tauri::command]
pub fn app_state(app: AppHandle, core: State<'_, Core>) -> AppState {
    AppState {
        version: app.package_info().version.to_string(),
        locale: core.locale,
        discord: core.discord,
    }
}

/// Destroys the main window. The app keeps running in the tray.
#[tauri::command]
pub fn hide_to_tray(app: AppHandle) -> Result<(), String> {
    match app.get_webview_window(window::MAIN) {
        Some(main) => main.destroy().map_err(|err| err.to_string()),
        None => Ok(()),
    }
}
