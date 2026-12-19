//! Commands the window can call.

use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::discord::{FieldError, SHARED_CLIENT_ID, Status};
use crate::i18n::Locale;
use crate::profiles::{Created, DeckState, Profile, Saved};
use crate::state::{Core, now_ms};
use crate::window;

/// Snapshot of the core state for the window.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppState {
    version: String,
    locale: Locale,
    discord: Status,
    shared_client_id: &'static str,
    deck: DeckState,
    frame: window::Frame,
}

#[tauri::command]
pub fn app_state(app: AppHandle, core: State<'_, Core>) -> AppState {
    AppState {
        version: app.package_info().version.to_string(),
        locale: core.locale,
        discord: core.discord.status(),
        shared_client_id: SHARED_CLIENT_ID,
        deck: core.deck().state(),
        frame: window::Frame::current(),
    }
}

/// A new empty profile at the end of the list.
#[tauri::command]
pub fn create_profile(core: State<'_, Core>) -> Result<Created, String> {
    let template = Profile {
        title: core.locale.text("profile.newTitle"),
        ..Profile::default()
    };
    let mut deck = core.deck();
    let id = deck.create(template).map_err(|err| err.to_string())?;
    Ok(Created {
        state: deck.state(),
        id,
    })
}

/// A copy of a profile right below it.
#[tauri::command]
pub fn duplicate_profile(core: State<'_, Core>, id: String) -> Result<Created, String> {
    let mut deck = core.deck();
    let title = deck
        .state()
        .profiles
        .iter()
        .find(|p| p.id == id)
        .map(|p| copy_title(core.locale, &p.title))
        .unwrap_or_default();
    match deck.duplicate(&id, title).map_err(|err| err.to_string())? {
        Some(id) => Ok(Created {
            state: deck.state(),
            id,
        }),
        None => Err(format!("no profile {id}")),
    }
}

/// "Work" becomes "Work (copy)", cut to fit the 40 character limit.
fn copy_title(locale: Locale, title: &str) -> String {
    let suffix = locale.format("profile.copyTitle", &[("title", "")]);
    let room = 40usize.saturating_sub(suffix.chars().count());
    let base: String = title.trim().chars().take(room).collect();
    locale.format("profile.copyTitle", &[("title", &base)])
}

#[tauri::command]
pub fn delete_profile(core: State<'_, Core>, id: String) -> Result<DeckState, String> {
    let mut deck = core.deck();
    let action = deck.remove(&id).map_err(|err| err.to_string())?;
    core.send(action);
    Ok(deck.state())
}

#[tauri::command]
pub fn move_profile(core: State<'_, Core>, id: String, index: usize) -> Result<DeckState, String> {
    let mut deck = core.deck();
    deck.reorder(&id, index).map_err(|err| err.to_string())?;
    Ok(deck.state())
}

/// Saves an edited profile and returns its problems. An edit of the profile
/// on air goes to Discord within the rate limit.
#[tauri::command]
pub fn save_profile(core: State<'_, Core>, profile: Profile) -> Result<Saved, String> {
    let pending = core.pending();
    let mut deck = core.deck();
    let (errors, action) = deck
        .save(profile, pending, now_ms())
        .map_err(|err| err.to_string())?;
    core.send(action);
    Ok(Saved {
        state: deck.state(),
        errors,
    })
}

/// Puts a profile on air, or returns the fields that keep it back.
#[tauri::command]
pub fn go_live(core: State<'_, Core>, id: String) -> Result<DeckState, Vec<FieldError>> {
    let mut deck = core.deck();
    let action = deck.go_live(&id, now_ms())?;
    core.send(action);
    Ok(deck.state())
}

/// Takes the activity off Discord.
#[tauri::command]
pub fn stop_live(core: State<'_, Core>) -> DeckState {
    let mut deck = core.deck();
    let action = deck.stop();
    core.send(action);
    deck.state()
}

/// Sends waiting edits without waiting for the 15 second limit.
#[tauri::command]
pub fn send_now(core: State<'_, Core>) {
    let action = core.deck().send_now();
    core.send(action);
}

/// Drops waiting edits and brings back what Discord shows.
#[tauri::command]
pub fn revert_live(core: State<'_, Core>) -> Result<DeckState, String> {
    let mut deck = core.deck();
    let action = deck.revert().map_err(|err| err.to_string())?;
    core.send(action);
    Ok(deck.state())
}

/// Destroys the main window. The app keeps running in the tray.
#[tauri::command]
pub fn hide_to_tray(app: AppHandle) -> Result<(), String> {
    match app.get_webview_window(window::MAIN) {
        Some(main) => main.destroy().map_err(|err| err.to_string()),
        None => Ok(()),
    }
}
