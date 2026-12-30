//! Commands the window can call.

use serde::Serialize;
use tauri::{AppHandle, Manager, State, WebviewWindow};

use crate::discord::{self, Account, FieldError, Probe, SHARED_CLIENT_ID, Status};
use crate::i18n::Locale;
use crate::profiles::{Created, DeckState, Preferences, Profile, Saved, Theme};
use crate::state::{Core, now_ms};
use crate::updates::{self, Updates};
use crate::{autostart, opener, panel, window};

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
    /// The settings section the window should open with, if the tray asked
    /// for one.
    section: Option<&'static str>,
    updates: updates::View,
    frame: window::Frame,
    theme: Theme,
    settings: Settings,
    /// The first-run wizard should show instead of the editor.
    first_run: bool,
}

/// What the settings screen shows.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    preferences: Preferences,
    /// Start with the system, as the system has it now.
    autostart: bool,
    /// The language the interface shows, `system` resolved.
    locale: Locale,
    /// Folder of the profiles and settings.
    data_dir: String,
}

impl Settings {
    fn of(core: &Core, preferences: Preferences) -> Self {
        Self {
            preferences,
            autostart: autostart::enabled(),
            locale: core.locale(),
            data_dir: core.data_dir.display().to_string(),
        }
    }
}

#[tauri::command]
pub fn app_state(
    app: AppHandle,
    window: WebviewWindow,
    core: State<'_, Core>,
    updates: State<'_, Updates>,
) -> AppState {
    // Only the main window selects profiles and shows the settings.
    let (select, section) = if window.label() == window::MAIN {
        (core.take_selection(), core.take_section())
    } else {
        (None, None)
    };
    // One lock: a second `core.deck()` in the same expression would wait
    // for the first one forever.
    let (deck, theme, account, preferences, first_run) = {
        let deck = core.deck();
        (
            deck.state(),
            deck.theme(),
            deck.account().cloned(),
            deck.preferences(),
            !deck.setup_done(),
        )
    };
    AppState {
        version: app.package_info().version.to_string(),
        locale: core.locale(),
        discord: core.discord.status(),
        account,
        shared_client_id: SHARED_CLIENT_ID,
        deck,
        select,
        section,
        updates: updates.view(core.locale()),
        frame: window::Frame::current(),
        theme,
        settings: Settings::of(&core, preferences),
        first_run,
    }
}

/// A new empty profile at the end of the list.
#[tauri::command]
pub fn create_profile(app: AppHandle, core: State<'_, Core>) -> Result<Created, String> {
    let mut deck = core.deck();
    let template = Profile {
        title: core.locale().text("profile.newTitle"),
        client_id: deck.preferences().default_client_id,
        ..Profile::default()
    };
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
        .map(|p| copy_title(core.locale(), &p.title))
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

/// Saves the settings screen and applies what changed: theme, language and
/// start with the system.
#[tauri::command]
pub fn set_preferences(
    app: AppHandle,
    core: State<'_, Core>,
    mut preferences: Preferences,
    autostart: bool,
) -> Result<Settings, String> {
    preferences.default_client_id = client_id(&core, &preferences.default_client_id)?;
    if autostart != autostart::enabled() {
        autostart::set(autostart).map_err(|err| err.to_string())?;
    }
    let old = {
        let mut deck = core.deck();
        let old = deck.preferences();
        deck.set_preferences(preferences.clone())
            .map_err(|err| err.to_string())?;
        old
    };
    if preferences.theme != old.theme {
        crate::apply_theme(&app, preferences.theme);
    }
    if preferences.language != old.language {
        core.set_locale(Locale::of(preferences.language));
        crate::tray::refresh(&app);
    }
    if preferences.prefetch_updates && !old.prefetch_updates {
        updates::prefetch(&app);
    } else if !preferences.prefetch_updates && old.prefetch_updates {
        updates::stop_prefetch(&app);
    }
    let settings = Settings::of(&core, preferences);
    crate::settings_changed(&app, &settings);
    Ok(settings)
}

/// A Client ID as typed, trimmed: empty for the shared app, or 17–20 digits.
fn client_id(core: &Core, typed: &str) -> Result<String, String> {
    let id = typed.trim();
    let valid = (17..=20).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit());
    if id.is_empty() || valid {
        Ok(id.to_owned())
    } else {
        Err(core.locale().text("error.clientId"))
    }
}

/// Ends the first-run wizard: the app for new profiles, start with the
/// system and, if asked, the first profile on air at once.
#[tauri::command]
pub fn finish_setup(
    app: AppHandle,
    core: State<'_, Core>,
    client_id: String,
    autostart: bool,
    show_now: bool,
) -> Result<DeckState, String> {
    let client_id = self::client_id(&core, &client_id)?;
    if autostart != autostart::enabled() {
        autostart::set(autostart).map_err(|err| err.to_string())?;
    }
    let (state, preferences) = {
        let mut deck = core.deck();
        let mut preferences = deck.preferences();
        preferences.default_client_id = client_id;
        deck.set_preferences(preferences.clone())
            .map_err(|err| err.to_string())?;
        deck.set_setup_done(true).map_err(|err| err.to_string())?;
        let first = deck.state().profiles.first().map(|p| p.id.clone());
        if let (true, Some(id)) = (show_now, first) {
            // A first profile that Discord would refuse stays off air; the
            // editor shows why.
            if let Ok(action) = deck.go_live(&id, now_ms()) {
                core.send(action);
            }
        }
        (changed(&app, deck.state()), preferences)
    };
    crate::settings_changed(&app, &Settings::of(&core, preferences));
    Ok(state)
}

/// Shows the first-run wizard again the next time the window loads.
#[tauri::command]
pub fn restart_setup(core: State<'_, Core>) -> Result<(), String> {
    core.deck()
        .set_setup_done(false)
        .map_err(|err| err.to_string())
}

/// Whether Discord runs and whose it is. Uses the live connection when there
/// is one, otherwise connects for a moment without showing anything.
#[tauri::command]
pub async fn check_discord(app: AppHandle) -> Probe {
    if let Status::Connected { user, .. } = app.state::<Core>().discord.status() {
        return Probe::Found { account: user };
    }
    let probe = tauri::async_runtime::spawn_blocking(discord::probe)
        .await
        .unwrap_or(Probe::NoAnswer);
    if let Probe::Found {
        account: Some(account),
    } = &probe
    {
        crate::remember_account(&app, account);
    }
    probe
}

/// Looks for a new version. The result comes as an event.
#[tauri::command]
pub fn check_updates(app: AppHandle) {
    updates::check(&app);
}

/// Downloads the new version if needed, installs it and restarts the app.
#[tauri::command]
pub fn install_update(app: AppHandle) {
    updates::install(&app);
}

#[tauri::command]
pub fn cancel_update(app: AppHandle) {
    updates::cancel(&app);
}

/// No reminders of the new version until the next start.
#[tauri::command]
pub fn snooze_update(app: AppHandle) {
    updates::snooze(&app);
}

/// Opens the main window on the update settings, from the tray panel.
#[tauri::command]
pub fn open_updates(app: AppHandle) -> Result<(), String> {
    panel::close(&app).map_err(|err| err.to_string())?;
    window::open_updates(&app).map_err(|err| err.to_string())
}

/// Opens the folder of the profiles and settings.
#[tauri::command]
pub fn open_data_folder(core: State<'_, Core>) -> Result<(), String> {
    opener::open(core.data_dir.as_os_str()).map_err(|err| err.to_string())
}

/// Opens a web page in the browser.
#[tauri::command]
pub fn open_link(url: String) -> Result<(), String> {
    if !url.starts_with("https://") || url.chars().any(char::is_whitespace) {
        return Err("only https links open".into());
    }
    opener::open(url.as_ref()).map_err(|err| err.to_string())
}

/// Deletes every profile and setting, stops the activity and starts over
/// with the first profile, as after installation.
#[tauri::command]
pub fn reset_all(app: AppHandle, core: State<'_, Core>) -> Result<Settings, String> {
    autostart::set(false).map_err(|err| err.to_string())?;
    updates::stop_prefetch(&app);
    let locale = Locale::detect();
    core.set_locale(locale);
    let preferences = {
        let mut deck = core.deck();
        let stop = deck
            .reset(crate::first_profile(locale))
            .map_err(|err| err.to_string())?;
        core.send(stop);
        changed(&app, deck.state());
        deck.preferences()
    };
    crate::apply_theme(&app, preferences.theme);
    crate::tray::refresh(&app);
    let settings = Settings::of(&core, preferences);
    crate::settings_changed(&app, &settings);
    Ok(settings)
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
