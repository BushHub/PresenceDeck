//! Commands the window can call.

use serde::Serialize;
use tauri::{AppHandle, Manager, State, WebviewWindow};

use crate::discord::{Account, FieldError, SHARED_CLIENT_ID, Status};
use crate::i18n::Locale;
use crate::profiles::{Created, DeckState, Profile, Saved, Theme};
use crate::state::{Core, now_ms};
use crate::{panel, window};

/// Snapshot of the core state for the window.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppState {
    version: String,
    locale: Locale,
    discord: Status,
    /// The Discord account of the last connection.
    account: Option<Account>,
    shared_client_id: &'static str,
    deck: DeckState,
    /// The profile the window should open with, if the tray asked for one.
    select: Option<String>,
    frame: window::Frame,
    theme: Theme,
}

#[tauri::command]
pub fn app_state(app: AppHandle, window: WebviewWindow, core: State<'_, Core>) -> AppState {
    // Only the main window selects profiles.
    let select = if window.label() == window::MAIN {
        core.take_selection()
    } else {
        None
    };
    // One lock: a second `core.deck()` in the same expression would wait
    // for the first one forever.
    let (deck, theme, account) = {
        let deck = core.deck();
        (deck.state(), deck.theme(), deck.account().cloned())
    };
    AppState {
        version: app.package_info().version.to_string(),
        locale: core.locale,
        discord: core.discord.status(),
        account,
        shared_client_id: SHARED_CLIENT_ID,
        deck,
        select,
        frame: window::Frame::current(),
        theme,
    }
}

/// A new empty profile at the end of the list.
#[tauri::command]
pub fn create_profile(app: AppHandle, core: State<'_, Core>) -> Result<Created, String> {
    let template = Profile {
        title: core.locale.text("profile.newTitle"),
        ..Profile::default()
    };
    let mut deck = core.deck();
    let id = deck.create(template).map_err(|err| err.to_string())?;
    let state = changed(&app, deck.state());
    Ok(Created { state, id })
}

/// A copy of a profile right below it.
#[tauri::command]
pub fn duplicate_profile(
    app: AppHandle,
    core: State<'_, Core>,
    id: String,
) -> Result<Created, String> {
    let mut deck = core.deck();
    let title = deck
        .state()
        .profiles
        .iter()
        .find(|p| p.id == id)
        .map(|p| copy_title(core.locale, &p.title))
        .unwrap_or_default();
    let Some(id) = deck.duplicate(&id, title).map_err(|err| err.to_string())? else {
        return Err(format!("no profile {id}"));
    };
    let state = changed(&app, deck.state());
    Ok(Created { state, id })
}

/// "Work" becomes "Work (copy)", cut to fit the 40 character limit.
fn copy_title(locale: Locale, title: &str) -> String {
    let suffix = locale.format("profile.copyTitle", &[("title", "")]);
    let room = 40usize.saturating_sub(suffix.chars().count());
    let base: String = title.trim().chars().take(room).collect();
    locale.format("profile.copyTitle", &[("title", &base)])
}

#[tauri::command]
pub fn delete_profile(
    app: AppHandle,
    core: State<'_, Core>,
    id: String,
) -> Result<DeckState, String> {
    let mut deck = core.deck();
    let action = deck.remove(&id).map_err(|err| err.to_string())?;
    core.send(action);
    Ok(changed(&app, deck.state()))
}

#[tauri::command]
pub fn move_profile(
    app: AppHandle,
    core: State<'_, Core>,
    id: String,
    index: usize,
) -> Result<DeckState, String> {
    let mut deck = core.deck();
    deck.reorder(&id, index).map_err(|err| err.to_string())?;
    Ok(changed(&app, deck.state()))
}

/// Saves an edited profile and returns its problems. An edit of the profile
/// on air goes to Discord within the rate limit.
#[tauri::command]
pub fn save_profile(
    app: AppHandle,
    core: State<'_, Core>,
    profile: Profile,
) -> Result<Saved, String> {
    let pending = core.pending();
    let mut deck = core.deck();
    let (errors, action) = deck
        .save(profile, pending, now_ms())
        .map_err(|err| err.to_string())?;
    core.send(action);
    let state = changed(&app, deck.state());
    Ok(Saved { state, errors })
}

/// Puts a profile on air, or returns the fields that keep it back.
#[tauri::command]
pub fn go_live(
    app: AppHandle,
    core: State<'_, Core>,
    id: String,
) -> Result<DeckState, Vec<FieldError>> {
    let mut deck = core.deck();
    let action = deck.go_live(&id, now_ms())?;
    core.send(action);
    Ok(changed(&app, deck.state()))
}

/// Takes the activity off Discord.
#[tauri::command]
pub fn stop_live(app: AppHandle, core: State<'_, Core>) -> DeckState {
    let mut deck = core.deck();
    let action = deck.stop();
    core.send(action);
    changed(&app, deck.state())
}

/// The on/off switch: takes the activity off Discord, or puts the last
/// profile back on air. Returns the fields that keep it back, if any.
#[tauri::command]
pub fn toggle_live(app: AppHandle, core: State<'_, Core>) -> Result<DeckState, Vec<FieldError>> {
    let mut deck = core.deck();
    let action = deck.toggle(now_ms())?;
    core.send(action);
    Ok(changed(&app, deck.state()))
}

/// Shows other details in Discord without changing the profile on air.
/// `None` brings back the profile's own details.
#[tauri::command]
pub fn set_quick_details(
    app: AppHandle,
    core: State<'_, Core>,
    text: Option<String>,
) -> Result<DeckState, Vec<FieldError>> {
    let mut deck = core.deck();
    let action = deck.quick_details(text, now_ms())?;
    core.send(action);
    Ok(changed(&app, deck.state()))
}

/// Sends waiting edits without waiting for the 15 second limit.
#[tauri::command]
pub fn send_now(core: State<'_, Core>) {
    let action = core.deck().send_now();
    core.send(action);
}

/// Drops waiting edits and brings back what Discord shows.
#[tauri::command]
pub fn revert_live(app: AppHandle, core: State<'_, Core>) -> Result<DeckState, String> {
    let mut deck = core.deck();
    let action = deck.revert().map_err(|err| err.to_string())?;
    core.send(action);
    Ok(changed(&app, deck.state()))
}

/// Tells every window and the tray menu about a change. The deck lock is
/// still held by the caller, which keeps the events in order.
fn changed(app: &AppHandle, state: DeckState) -> DeckState {
    crate::deck_changed(app, &state);
    state
}

/// Saves the interface theme and shows it in every window at once.
#[tauri::command]
pub fn set_theme(app: AppHandle, core: State<'_, Core>, theme: Theme) -> Result<(), String> {
    core.deck()
        .set_theme(theme)
        .map_err(|err| err.to_string())?;
    crate::apply_theme(&app, theme);
    Ok(())
}

/// Destroys the main window. The app keeps running in the tray.
#[tauri::command]
pub fn hide_to_tray(app: AppHandle) -> Result<(), String> {
    match app.get_webview_window(window::MAIN) {
        Some(main) => main.destroy().map_err(|err| err.to_string()),
        None => Ok(()),
    }
}

/// The tray panel has painted and is `height` logical pixels tall: place it
/// next to the tray icon and show it. Called again when its height changes.
#[tauri::command]
pub fn panel_ready(app: AppHandle, height: f64) -> Result<(), String> {
    panel::show(&app, height).map_err(|err| err.to_string())
}

#[tauri::command]
pub fn close_panel(app: AppHandle) -> Result<(), String> {
    panel::close(&app).map_err(|err| err.to_string())
}

/// Opens the main window from the tray panel, with `profile` selected.
#[tauri::command]
pub fn open_window(app: AppHandle, profile: Option<String>) -> Result<(), String> {
    panel::close(&app).map_err(|err| err.to_string())?;
    window::open_profile(&app, profile).map_err(|err| err.to_string())
}

#[tauri::command]
pub fn quit(app: AppHandle) {
    app.exit(0);
}
