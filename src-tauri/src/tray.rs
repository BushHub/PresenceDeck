//! Tray icon. Left click opens the window, right click shows a short menu.
//! The compact tray panel replaces the left click action in a later stage.

use tauri::image::Image;
use tauri::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

use crate::state::Core;
use crate::{report, window};

const MENU_OPEN: &str = "open";
const MENU_QUIT: &str = "quit";

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let locale = app.state::<Core>().locale;

    let open = MenuItem::with_id(app, MENU_OPEN, locale.text("tray.open"), true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, MENU_QUIT, locale.text("tray.quit"), true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &separator, &quit])?;

    TrayIconBuilder::with_id("main")
        // Template only on macOS; elsewhere this sets a plain icon.
        .icon_templated(icon(app)?)
        .tooltip(locale.text("tray.tooltip"))
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(on_menu_event)
        .on_tray_icon_event(on_tray_event)
        .build(app)?;
    Ok(())
}

fn on_menu_event(app: &AppHandle, event: MenuEvent) {
    match event.id().as_ref() {
        MENU_OPEN => report(window::show(app)),
        MENU_QUIT => app.exit(0),
        _ => {}
    }
}

fn on_tray_event(tray: &TrayIcon, event: TrayIconEvent) {
    if let TrayIconEvent::Click {
        button: MouseButton::Left,
        button_state: MouseButtonState::Up,
        ..
    } = event
    {
        report(window::show(tray.app_handle()));
    }
}

/// The macOS menu bar uses a template image that the system tints.
#[cfg(target_os = "macos")]
fn icon(_app: &AppHandle) -> tauri::Result<Image<'static>> {
    Image::from_bytes(include_bytes!(
        "../../branding/icons/png/tray-macos/tray-template-off@2x.png"
    ))
}

/// Linux panels are dark in most desktop themes.
#[cfg(target_os = "linux")]
fn icon(_app: &AppHandle) -> tauri::Result<Image<'static>> {
    Image::from_bytes(include_bytes!(
        "../../branding/icons/png/tray/tray-dark-off-32.png"
    ))
}

/// Windows gets the icon drawn for the taskbar theme and the display scale,
/// because the 16 to 24 px icons are simplified versions, not downscaled ones.
#[cfg(windows)]
fn icon(app: &AppHandle) -> tauri::Result<Image<'static>> {
    let scale = app
        .primary_monitor()?
        .map_or(1.0, |monitor| monitor.scale_factor());
    let bytes: &'static [u8] = match (windows_theme::taskbar_is_light(), tray_icon_size(scale)) {
        (false, 16) => include_bytes!("../../branding/icons/png/tray/tray-dark-off-16.png"),
        (false, 20) => include_bytes!("../../branding/icons/png/tray/tray-dark-off-20.png"),
        (false, 24) => include_bytes!("../../branding/icons/png/tray/tray-dark-off-24.png"),
        (false, _) => include_bytes!("../../branding/icons/png/tray/tray-dark-off-32.png"),
        (true, 16) => include_bytes!("../../branding/icons/png/tray/tray-light-off-16.png"),
        (true, 20) => include_bytes!("../../branding/icons/png/tray/tray-light-off-20.png"),
        (true, 24) => include_bytes!("../../branding/icons/png/tray/tray-light-off-24.png"),
        (true, _) => include_bytes!("../../branding/icons/png/tray/tray-light-off-32.png"),
    };
    Image::from_bytes(bytes)
}

/// Picks the smallest drawn tray icon that is at least 16 px times the
/// display scale, so Windows only ever shrinks it.
#[cfg(any(windows, test))]
fn tray_icon_size(scale: f64) -> u32 {
    let wanted = 16.0 * scale;
    [16, 20, 24]
        .into_iter()
        .find(|size| f64::from(*size) >= wanted - 0.01)
        .unwrap_or(32)
}

#[cfg(windows)]
mod windows_theme {
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};

    /// Reads whether the taskbar uses the light theme. Any read error means
    /// dark, the Windows default for the taskbar.
    pub fn taskbar_is_light() -> bool {
        let key = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
        let value = wide("SystemUsesLightTheme");
        let mut data: u32 = 0;
        let mut size = u32::try_from(size_of::<u32>()).unwrap_or(4);
        // SAFETY: both names are NUL-terminated UTF-16 strings that outlive
        // the call, and data and size point to a u32 buffer of the given size.
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_DWORD,
                std::ptr::null_mut(),
                (&raw mut data).cast(),
                &raw mut size,
            )
        };
        status == ERROR_SUCCESS && data == 1
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::tray_icon_size;

    #[test]
    fn tray_icon_size_follows_display_scale() {
        assert_eq!(tray_icon_size(1.0), 16);
        assert_eq!(tray_icon_size(1.25), 20);
        assert_eq!(tray_icon_size(1.5), 24);
        assert_eq!(tray_icon_size(1.75), 32);
        assert_eq!(tray_icon_size(2.0), 32);
        assert_eq!(tray_icon_size(3.0), 32);
    }
}
