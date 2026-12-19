//! Tray icon. Left click opens the tray panel, right click shows a short
//! menu with the same switches for when the panel is not wanted. Linux
//! panels report no clicks, so there the menu is the only way.
//!
//! The icon and its tooltip follow the Discord status: off, waiting for
//! Discord, or activity shown.

use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

use crate::discord::Status;
use crate::i18n::Locale;
use crate::profiles::DeckState;
use crate::state::Core;
use crate::{commands, panel, report, window};

const TRAY: &str = "main";
const MENU_OPEN: &str = "open";
const MENU_TOGGLE: &str = "toggle";
const MENU_PROFILES: &str = "profiles";
const MENU_QUIT: &str = "quit";
/// Menu items of profiles are `profile:<id>`.
const MENU_PROFILE: &str = "profile:";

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
    let locale = core.locale();
    let status = core.discord.status();
    let menu = menu(app, locale, &core.deck().state())?;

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

/// The right click menu: open, the on/off switch, profiles, quit.
fn menu(app: &AppHandle, locale: Locale, deck: &DeckState) -> tauri::Result<Menu<tauri::Wry>> {
    let live = deck.live.as_ref().map(|live| live.id.as_str());
    let open = MenuItem::with_id(app, MENU_OPEN, locale.text("tray.open"), true, None::<&str>)?;
    let toggle = CheckMenuItem::with_id(
        app,
        MENU_TOGGLE,
        locale.text("tray.show"),
        !deck.profiles.is_empty(),
        live.is_some(),
        None::<&str>,
    )?;
    let profiles = Submenu::with_id(
        app,
        MENU_PROFILES,
        locale.text("tray.profiles"),
        !deck.profiles.is_empty(),
    )?;
    for profile in &deck.profiles {
        let title = match profile.title.trim() {
            "" => locale.text("profile.untitled"),
            title => title.to_owned(),
        };
        profiles.append(&CheckMenuItem::with_id(
            app,
            format!("{MENU_PROFILE}{}", profile.id),
            menu_text(&title),
            true,
            live == Some(profile.id.as_str()),
            None::<&str>,
        )?)?;
    }
    let quit = MenuItem::with_id(app, MENU_QUIT, locale.text("tray.quit"), true, None::<&str>)?;
    Menu::with_items(
        app,
        &[
            &open,
            &PredefinedMenuItem::separator(app)?,
            &toggle,
            &profiles,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )
}

/// A single `&` in a menu item marks a keyboard shortcut; `&&` shows one.
fn menu_text(title: &str) -> String {
    title.replace('&', "&&")
}

/// Rebuilds the menu after the profiles or the profile on air changed.
pub fn show_deck(app: &AppHandle, deck: &DeckState) {
    let (Some(tray), Some(core)) = (app.tray_by_id(TRAY), app.try_state::<Core>()) else {
        return;
    };
    report(menu(app, core.locale(), deck).and_then(|menu| tray.set_menu(Some(menu))));
}

/// Rebuilds the menu and the tooltip, after the language changed.
pub fn refresh(app: &AppHandle) {
    let Some(core) = app.try_state::<Core>() else {
        return;
    };
    let deck = core.deck().state();
    show_deck(app, &deck);
    show_status(app, &core.discord.status());
}

/// Updates the icon and tooltip after a Discord status change.
pub fn show_status(app: &AppHandle, status: &Status) {
    let (Some(tray), Some(core)) = (app.tray_by_id(TRAY), app.try_state::<Core>()) else {
        return;
    };
    // Template only on macOS; elsewhere this sets a plain icon.
    report(icon(app, Look::of(status)).and_then(|image| tray.set_icon_templated(Some(image))));
    report(tray.set_tooltip(Some(tooltip(core.locale(), status))));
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
    let id = event.id().as_ref();
    let result = match id {
        MENU_OPEN => window::show(app),
        MENU_QUIT => {
            app.exit(0);
            Ok(())
        }
        MENU_TOGGLE => match commands::toggle_live(app.clone(), app.state()) {
            Ok(_) => Ok(()),
            // The profile has errors: the window shows them.
            Err(_) => {
                let resume = app.state::<Core>().deck().resume_id().map(str::to_owned);
                window::open_profile(app, resume)
            }
        },
        _ => match id.strip_prefix(MENU_PROFILE) {
            Some(profile) => {
                match commands::go_live(app.clone(), app.state(), profile.to_owned()) {
                    Ok(_) => Ok(()),
                    Err(_) => window::open_profile(app, Some(profile.to_owned())),
                }
            }
            None => Ok(()),
        },
    };
    report(result);
    // A check item ticks itself when clicked; the menu always shows the deck.
    if let Some(core) = app.try_state::<Core>() {
        let deck = core.deck().state();
        show_deck(app, &deck);
    }
}

fn on_tray_event(tray: &TrayIcon, event: TrayIconEvent) {
    if let TrayIconEvent::Click {
        button: MouseButton::Left,
        button_state: MouseButtonState::Up,
        rect,
        ..
    } = event
    {
        report(panel::toggle(tray.app_handle(), Some(rect)));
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
    fn menu_shows_ampersands_as_typed() {
        assert_eq!(menu_text("Rock & Roll"), "Rock && Roll");
        assert_eq!(menu_text("Work"), "Work");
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
