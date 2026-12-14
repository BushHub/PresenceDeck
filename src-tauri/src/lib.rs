//! PresenceDeck core: owns the app state, the tray icon and the main window.
//!
//! The window is only a view. Closing it destroys the webview, and the core
//! keeps running in the tray until the user quits from the tray menu.

mod commands;
mod i18n;
mod state;
mod tray;
mod window;

use tauri::{Manager, RunEvent, WindowEvent};

/// Starts the app with the window closed, in the tray only.
const MINIMIZED_FLAG: &str = "--minimized";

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
            commands::hide_to_tray
        ])
        .setup(move |app| {
            app.manage(state::Core::new(i18n::Locale::detect()));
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
        _ => {}
    });
    Ok(())
}

/// Logs an error that has no caller to return it to.
pub(crate) fn report(result: tauri::Result<()>) {
    if let Err(err) = result {
        eprintln!("PresenceDeck: {err}");
    }
}
