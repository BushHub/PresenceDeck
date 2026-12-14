//! Commands the window can call.

use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::discord::{FieldError, Request, SHARED_CLIENT_ID, Status};
use crate::i18n::Locale;
use crate::state::Core;
use crate::window;

/// Snapshot of the core state for the window.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppState {
    version: String,
    locale: Locale,
    discord: Status,
    shared_client_id: &'static str,
}

#[tauri::command]
pub fn app_state(app: AppHandle, core: State<'_, Core>) -> AppState {
    AppState {
        version: app.package_info().version.to_string(),
        locale: core.locale,
        discord: core.discord.status(),
        shared_client_id: SHARED_CLIENT_ID,
    }
}

/// Shows the activity in Discord, or returns the fields that keep it back.
#[tauri::command]
pub fn apply_activity(core: State<'_, Core>, request: Request) -> Result<(), Vec<FieldError>> {
    core.discord.apply(&request)
}

/// Removes the activity from Discord.
#[tauri::command]
pub fn stop_activity(core: State<'_, Core>) {
    core.discord.stop();
}

/// Destroys the main window. The app keeps running in the tray.
#[tauri::command]
pub fn hide_to_tray(app: AppHandle) -> Result<(), String> {
    match app.get_webview_window(window::MAIN) {
        Some(main) => main.destroy().map_err(|err| err.to_string()),
        None => Ok(()),
    }
}
