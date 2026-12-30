//! PresenceDeck core: owns the app state, the tray icon and the main window.
//!
//! The window is only a view. Closing it destroys the webview, and the core
//! keeps running in the tray until the user quits from the tray menu.

mod autostart;
mod commands;
mod discord;
mod i18n;
mod opener;
mod panel;
mod profiles;
mod state;
mod tray;
mod updates;
mod window;

use tauri::{AppHandle, Emitter, Manager, RunEvent, WindowEvent};

use crate::discord::Image;
use crate::profiles::{Deck, DeckState, Profile, Theme};

/// Starts the app with the window closed, in the tray only.
const MINIMIZED_FLAG: &str = autostart::ARG;

/// Opens the tray panel at the tray corner of the screen, or closes it.
/// Works for a running app too, so a shortcut can open the panel. The idle
/// measurements use it to open the panel without a mouse.
const PANEL_FLAG: &str = "--panel";

/// Folder of the settings and profiles inside the system config folder:
/// `%APPDATA%` on Windows, `~/Library/Application Support` on macOS and
/// `~/.config` on Linux.
const DATA_DIR: &str = "PresenceDeck";

/// Event the windows listen to for Discord status changes.
const DISCORD_STATUS_EVENT: &str = "discord-status";

/// Event the windows listen to for a new Discord account: the last one a
/// connection reported, kept while Discord is away.
const ACCOUNT_EVENT: &str = "discord-account";

/// Event the windows listen to for changes on the settings screen.
const SETTINGS_EVENT: &str = "settings";

/// Event the windows listen to for a new interface theme.
const THEME_EVENT: &str = "theme";

/// Event the windows listen to for changes of the profiles and of the
/// profile on air, made in any window or in the tray menu.
const DECK_EVENT: &str = "deck-state";

/// Runs the app until the user quits.
pub fn run() -> tauri::Result<()> {
    let has_flag = |flag: &str| std::env::args().skip(1).any(|arg| arg == flag);
    let start_minimized = has_flag(MINIMIZED_FLAG);
    let start_panel = has_flag(PANEL_FLAG);

    let app = tauri::Builder::default()
        // A second launch opens the window of the running instance instead of
        // starting another tray icon and another Discord connection.
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if args.iter().skip(1).any(|arg| arg == PANEL_FLAG) {
                report(panel::toggle(app, None));
            } else {
                report(window::show(app));
            }
        }))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            commands::app_state,
            commands::create_profile,
            commands::duplicate_profile,
            commands::delete_profile,
            commands::move_profile,
            commands::save_profile,
            commands::go_live,
            commands::stop_live,
            commands::send_now,
            commands::revert_live,
            commands::toggle_live,
            commands::set_quick_details,
            commands::set_preferences,
            commands::finish_setup,
            commands::restart_setup,
            commands::check_discord,
            commands::check_updates,
            commands::install_update,
            commands::cancel_update,
            commands::snooze_update,
            commands::open_updates,
            commands::open_data_folder,
            commands::open_link,
            commands::reset_all,
            commands::hide_to_tray,
            commands::panel_ready,
            commands::close_panel,
            commands::open_window,
            commands::quit
        ])
        .setup(move |app| {
            let launched = state::now_ms();
            let dir = app.path().config_dir()?.join(DATA_DIR);
            let mut deck =
                Deck::open(dir.clone(), first_profile(i18n::Locale::detect()), launched)?;
            let locale = i18n::Locale::of(deck.preferences().language);
            let handle = app.handle().clone();
            let discord =
                discord::Discord::start(move |status| on_discord_status(&handle, status))?;
            let theme = deck.theme();
            let updated = deck.take_after_update();
            app.manage(updates::Updates::new(&dir));
            app.manage(state::Core::new(locale, discord, dir, deck));
            app.set_theme(native_theme(theme));
            app.manage(panel::PanelState::default());
            let live = updated.as_ref().is_some_and(|update| update.live);
            // Without a tray icon the window is the only way in, so it opens
            // even with --minimized. A later launch also brings it back.
            let tray_ready = tray::create(app.handle())
                .inspect_err(|err| eprintln!("PresenceDeck: no tray icon: {err}"))
                .is_ok();
            let window = !start_minimized || !tray_ready || updated.is_some_and(|u| u.window);
            if !window {
                window::on_closed(app.handle());
            }
            match updates::at_start(app.handle()) {
                // The new version opens the window and goes on air.
                Some(update) => {
                    updates::install_at_start(app.handle(), update, window, move |app| {
                        report(open_up(app, live, window));
                    });
                }
                None => open_up(app.handle(), live, window)?,
            }
            updates::schedule(app.handle().clone())?;
            if start_panel {
                panel::toggle(app.handle(), None)?;
            }
            Ok(())
        })
        .build(tauri::generate_context!())?;

    app.run(|app, event| match event {
        // Closing the last window must not quit: the core stays in the tray.
        // Quit from the tray menu passes an exit code and is let through.
        RunEvent::ExitRequested {
            code: None, api, ..
        } => api.prevent_exit(),
        RunEvent::WindowEvent {
            label,
            event: WindowEvent::Destroyed,
            ..
        } if label == window::MAIN => window::on_closed(app),
        // A click anywhere outside the tray panel closes it.
        RunEvent::WindowEvent {
            label,
            event: WindowEvent::Focused(false),
            ..
        } if label == panel::PANEL => panel::on_blur(app),
        RunEvent::WindowEvent {
            label,
            event: WindowEvent::ThemeChanged(_),
            ..
        } if label == window::MAIN => window::on_theme_changed(app),
        _ => {}
    });
    Ok(())
}

/// The visible part of a start: the profile that was on air and the window.
/// `live` puts the profile back on air after an update, whatever the
/// setting says.
fn open_up(app: &AppHandle, live: bool, window: bool) -> tauri::Result<()> {
    let core = app.state::<state::Core>();
    {
        let mut deck = core.deck();
        let restore = deck.restore(state::now_ms(), live);
        core.send(restore);
        deck_changed(app, &deck.state());
    }
    if window {
        window::show(app)?;
    }
    Ok(())
}

/// The profile a new user starts with: a short example to change.
pub(crate) fn first_profile(locale: i18n::Locale) -> Profile {
    let mut profile = Profile {
        title: locale.text("profile.firstTitle"),
        ..Profile::default()
    };
    profile.activity.details = locale.text("profile.firstDetails");
    profile.activity.large = Image {
        image: "k_launch".into(),
        ..Image::default()
    };
    profile
}

/// Shows a new Discord status in the tray and in the window, if it is open.
fn on_discord_status(app: &AppHandle, status: &discord::Status) {
    tray::show_status(app, status);
    if let Err(err) = app.emit(DISCORD_STATUS_EVENT, status) {
        eprintln!("PresenceDeck: {err}");
    }
    if let discord::Status::Connected {
        user: Some(account),
        ..
    } = status
    {
        remember_account(app, account);
    }
}

/// Keeps the account of the connection for the preview, and shows it in the
/// windows if it is new.
pub(crate) fn remember_account(app: &AppHandle, account: &discord::Account) {
    // The first status can come before the core is managed.
    let Some(core) = app.try_state::<state::Core>() else {
        return;
    };
    let changed = core.deck().set_account(account.clone());
    match changed {
        Ok(false) => {}
        Ok(true) => {
            if let Err(err) = app.emit(ACCOUNT_EVENT, account) {
                eprintln!("PresenceDeck: {err}");
            }
        }
        Err(err) => eprintln!("PresenceDeck: account not saved: {err}"),
    }
}

/// The window theme for a theme setting. `None` follows the system.
fn native_theme(theme: Theme) -> Option<tauri::Theme> {
    match theme {
        Theme::System => None,
        Theme::Dark => Some(tauri::Theme::Dark),
        Theme::Light => Some(tauri::Theme::Light),
    }
}

/// Shows a new theme setting: the system parts of the windows (Mica, the
/// macOS buttons) follow the app theme, the pages follow the event.
pub(crate) fn apply_theme(app: &AppHandle, theme: Theme) {
    app.set_theme(native_theme(theme));
    window::on_theme_changed(app);
    if let Err(err) = app.emit(THEME_EVENT, theme) {
        eprintln!("PresenceDeck: {err}");
    }
}

/// Shows a change of the settings in every window.
pub(crate) fn settings_changed(app: &AppHandle, settings: &commands::Settings) {
    if let Err(err) = app.emit(SETTINGS_EVENT, settings) {
        eprintln!("PresenceDeck: {err}");
    }
}

/// Shows a change of the profiles in every window and in the tray menu.
pub(crate) fn deck_changed(app: &AppHandle, state: &DeckState) {
    tray::show_deck(app, state);
    if let Err(err) = app.emit(DECK_EVENT, state) {
        eprintln!("PresenceDeck: {err}");
    }
}

/// Logs an error that has no caller to return it to.
pub(crate) fn report(result: tauri::Result<()>) {
    if let Err(err) = result {
        eprintln!("PresenceDeck: {err}");
    }
}
