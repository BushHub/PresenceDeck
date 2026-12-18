//! PresenceDeck core: owns the app state, the tray icon and the main window.
//!
//! The window is only a view. Closing it destroys the webview, and the core
//! keeps running in the tray until the user quits from the tray menu.

mod commands;
mod discord;
mod i18n;
mod profiles;
mod state;
mod tray;
mod window;

use tauri::{AppHandle, Emitter, Manager, RunEvent, WindowEvent};

use crate::discord::Image;
use crate::profiles::{Deck, Profile};

/// Starts the app with the window closed, in the tray only.
const MINIMIZED_FLAG: &str = "--minimized";

/// Folder of the settings and profiles inside the system config folder:
/// `%APPDATA%` on Windows, `~/Library/Application Support` on macOS and
/// `~/.config` on Linux.
const DATA_DIR: &str = "PresenceDeck";

/// Event the window listens to for Discord status changes.
const DISCORD_STATUS_EVENT: &str = "discord-status";

/// Runs the app until the user quits.
pub fn run() -> tauri::Result<()> {
    let start_minimized = std::env::args().skip(1).any(|arg| arg == MINIMIZED_FLAG);

    let app = tauri::Builder::default()
        // A second launch opens the window of the running instance instead of
        // starting another tray icon and another Discord connection.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            report(window::show(app));
        }))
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
            commands::hide_to_tray
        ])
        .setup(move |app| {
            let launched = state::now_ms();
            let locale = i18n::Locale::detect();
            let dir = app.path().config_dir()?.join(DATA_DIR);
            let deck = Deck::open(dir, first_profile(locale), launched)?;
            let handle = app.handle().clone();
            let discord =
                discord::Discord::start(move |status| on_discord_status(&handle, status))?;
            app.manage(state::Core::new(locale, discord, deck));
            // Without a tray icon the window is the only way in, so it opens
            // even with --minimized. A later launch also brings it back.
            let tray_ready = tray::create(app.handle())
                .inspect_err(|err| eprintln!("PresenceDeck: no tray icon: {err}"))
                .is_ok();
            if start_minimized && tray_ready {
                window::on_closed(app.handle());
            } else {
                window::show(app.handle())?;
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
        RunEvent::WindowEvent {
            label,
            event: WindowEvent::ThemeChanged(_),
            ..
        } if label == window::MAIN => window::on_theme_changed(app),
        _ => {}
    });
    Ok(())
}

/// The profile a new user starts with: a short example to change.
fn first_profile(locale: i18n::Locale) -> Profile {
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
}

/// Logs an error that has no caller to return it to.
pub(crate) fn report(result: tauri::Result<()>) {
    if let Err(err) = result {
        eprintln!("PresenceDeck: {err}");
    }
}
