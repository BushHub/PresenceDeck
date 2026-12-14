// Release builds on Windows run without a console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if let Err(err) = presencedeck_lib::run() {
        eprintln!("PresenceDeck failed to start: {err}");
        std::process::exit(1);
    }
}
