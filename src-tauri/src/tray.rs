//! Tray icon. Left click opens the window, right click shows a short menu.
//! The compact tray panel replaces the left click action in a later stage.
//!
//! The icon and its tooltip follow the Discord status: off, waiting for
//! Discord, or activity shown.

use tauri::image::Image;
use tauri::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

use crate::discord::Status;
use crate::i18n::Locale;
use crate::state::Core;
use crate::{report, window};

const TRAY: &str = "main";
const MENU_OPEN: &str = "open";
const MENU_QUIT: &str = "quit";

/// The three drawn states of the tray icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Look {
    Off,
    Wait,
    On,
}

impl Look {
    fn of(status: &Status) -> Self {
        match status {
            Status::Off | Status::InvalidClientId => Self::Off,
            Status::Connected { rejected: None, .. } => Self::On,
            Status::Waiting { .. } | Status::Connected { .. } => Self::Wait,
        }
    }
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let core = app.state::<Core>();
    let locale = core.locale;
    let status = core.discord.status();

    let open = MenuItem::with_id(app, MENU_OPEN, locale.text("tray.open"), true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, MENU_QUIT, locale.text("tray.quit"), true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &separator, &quit])?;

    TrayIconBuilder::with_id(TRAY)
        // Template only on macOS; elsewhere this sets a plain icon.
        .icon_templated(icon(app, Look::of(&status))?)
        .tooltip(tooltip(locale, &status))
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(on_menu_event)
        .on_tray_icon_event(on_tray_event)
        .build(app)?;
    Ok(())
}

/// Updates the icon and tooltip after a Discord status change.
pub fn show_status(app: &AppHandle, status: &Status) {
    let (Some(tray), Some(core)) = (app.tray_by_id(TRAY), app.try_state::<Core>()) else {
        return;
    };
    // Template only on macOS; elsewhere this sets a plain icon.
    report(icon(app, Look::of(status)).and_then(|image| tray.set_icon_templated(Some(image))));
    report(tray.set_tooltip(Some(tooltip(core.locale, status))));
}

fn tooltip(locale: Locale, status: &Status) -> String {
    let key = match status {
        Status::Off => "tray.status.off",
        Status::Waiting { .. } => "tray.status.waiting",
        Status::Connected { rejected: None, .. } => "tray.status.connected",
        Status::Connected { .. } => "tray.status.rejected",
        Status::InvalidClientId => "tray.status.invalidClientId",
    };
    locale.format("tray.tooltip", &[("status", &locale.text(key))])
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

/// The macOS menu bar uses a template image that the system tints. The
/// status shows in the shape of the light: filled, ring with a dot, ring.
#[cfg(target_os = "macos")]
fn icon(_app: &AppHandle, look: Look) -> tauri::Result<Image<'static>> {
    Image::from_bytes(match look {
        Look::Off => include_bytes!("../../branding/icons/png/tray-macos/tray-template-off@2x.png"),
        Look::Wait => {
            include_bytes!("../../branding/icons/png/tray-macos/tray-template-wait@2x.png")
        }
        Look::On => include_bytes!("../../branding/icons/png/tray-macos/tray-template-on@2x.png"),
    })
}

/// Linux panels are dark in most desktop themes.
#[cfg(target_os = "linux")]
fn icon(_app: &AppHandle, look: Look) -> tauri::Result<Image<'static>> {
    Image::from_bytes(match look {
        Look::Off => include_bytes!("../../branding/icons/png/tray/tray-dark-off-32.png"),
        Look::Wait => include_bytes!("../../branding/icons/png/tray/tray-dark-wait-32.png"),
        Look::On => include_bytes!("../../branding/icons/png/tray/tray-dark-on-32.png"),
    })
}

/// The four drawn sizes of one Windows tray icon, smallest first.
#[cfg(windows)]
macro_rules! tray_sizes {
    ($theme:literal, $look:literal) => {
        [
            include_bytes!(concat!(
                "../../branding/icons/png/tray/tray-",
                $theme,
                "-",
                $look,
                "-16.png"
            ))
            .as_slice(),
            include_bytes!(concat!(
                "../../branding/icons/png/tray/tray-",
                $theme,
                "-",
                $look,
                "-20.png"
            ))
            .as_slice(),
            include_bytes!(concat!(
                "../../branding/icons/png/tray/tray-",
                $theme,
                "-",
                $look,
                "-24.png"
            ))
            .as_slice(),
            include_bytes!(concat!(
                "../../branding/icons/png/tray/tray-",
                $theme,
                "-",
                $look,
                "-32.png"
            ))
            .as_slice(),
        ]
    };
}

/// Windows gets the icon drawn for the taskbar theme and the display scale,
/// because the 16 to 24 px icons are simplified versions, not downscaled ones.
#[cfg(windows)]
fn icon(app: &AppHandle, look: Look) -> tauri::Result<Image<'static>> {
    let scale = app
        .primary_monitor()?
        .map_or(1.0, |monitor| monitor.scale_factor());
    let sizes: [&'static [u8]; 4] = match (windows_theme::taskbar_is_light(), look) {
        (false, Look::Off) => tray_sizes!("dark", "off"),
        (false, Look::Wait) => tray_sizes!("dark", "wait"),
        (false, Look::On) => tray_sizes!("dark", "on"),
        (true, Look::Off) => tray_sizes!("light", "off"),
        (true, Look::Wait) => tray_sizes!("light", "wait"),
        (true, Look::On) => tray_sizes!("light", "on"),
    };
    let index = match tray_icon_size(scale) {
        16 => 0,
        20 => 1,
        24 => 2,
        _ => 3,
    };
    Image::from_bytes(sizes[index])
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
pub(crate) mod windows_theme {
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};

    /// Reads whether the taskbar uses the light theme. Any read error means
    /// dark, the Windows default for the taskbar.
    pub fn taskbar_is_light() -> bool {
        read("SystemUsesLightTheme").is_some_and(|light| light == 1)
    }

    /// Reads whether apps use the light theme, the "app mode" of the
    /// Windows color settings. Any read error means light, the Windows
    /// default for apps.
    pub fn apps_are_light() -> bool {
        read("AppsUseLightTheme").is_none_or(|light| light == 1)
    }

    /// Reads whether the "Transparency effects" switch of the Windows color
    /// settings is on. Without it Windows draws no Mica. Any read error
    /// means on, the Windows default.
    pub fn transparency_is_on() -> bool {
        read("EnableTransparency").is_none_or(|on| on == 1)
    }

    fn read(name: &str) -> Option<u32> {
        let key = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
        let value = wide(name);
        let mut data: u32 = 0;
        let mut size = u32::try_from(size_of::<u32>()).ok()?;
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
        (status == ERROR_SUCCESS).then_some(data)
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_follows_discord_status() {
        assert_eq!(Look::of(&Status::Off), Look::Off);
        assert_eq!(Look::of(&Status::InvalidClientId), Look::Off);
        let waiting = Status::Waiting {
            retry_in: 2,
            access_denied: false,
        };
        assert_eq!(Look::of(&waiting), Look::Wait);
        let shown = Status::Connected {
            user: None,
            pending_in: Some(3),
            rejected: None,
        };
        assert_eq!(Look::of(&shown), Look::On);
        let rejected = Status::Connected {
            user: None,
            pending_in: None,
            rejected: Some("bad".into()),
        };
        assert_eq!(Look::of(&rejected), Look::Wait);
    }

    #[test]
    fn tooltip_names_the_status() {
        assert_eq!(
            tooltip(Locale::En, &Status::Off),
            "PresenceDeck: activity is off"
        );
        assert_eq!(
            tooltip(Locale::Ru, &Status::InvalidClientId),
            "PresenceDeck: неверный Client ID"
        );
    }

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
