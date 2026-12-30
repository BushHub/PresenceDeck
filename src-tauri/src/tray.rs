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
use crate::updates::Updates;
use crate::{commands, panel, report, window};

const TRAY: &str = "main";
const MENU_OPEN: &str = "open";
const MENU_UPDATE: &str = "update";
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
        .icon_templated(marked_icon(app, Look::of(&status))?)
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
    let menu = Menu::with_items(
        app,
        &[
            &open,
            &PredefinedMenuItem::separator(app)?,
            &toggle,
            &profiles,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )?;
    if let Some(version) = new_version(app) {
        let text = locale.format("tray.update", &[("version", &version)]);
        let update = MenuItem::with_id(app, MENU_UPDATE, menu_text(&text), true, None::<&str>)?;
        menu.insert(&update, 1)?;
    }
    Ok(menu)
}

/// The version to remind of, if any.
fn new_version(app: &AppHandle) -> Option<String> {
    app.try_state::<Updates>()?.reminder()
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

/// Rebuilds the menu, the icon and the tooltip, after the language changed.
pub fn refresh(app: &AppHandle) {
    let Some(core) = app.try_state::<Core>() else {
        return;
    };
    let deck = core.deck().state();
    show_deck(app, &deck);
    show_status(app, &core.discord.status());
}

/// Shows or hides the reminder of a new version: a dot on the icon and a
/// line in the menu.
pub fn show_update(app: &AppHandle) {
    refresh(app);
}

/// Updates the icon and tooltip after a Discord status change.
pub fn show_status(app: &AppHandle, status: &Status) {
    let (Some(tray), Some(core)) = (app.tray_by_id(TRAY), app.try_state::<Core>()) else {
        return;
    };
    // Template only on macOS; elsewhere this sets a plain icon.
    report(
        marked_icon(app, Look::of(status)).and_then(|image| tray.set_icon_templated(Some(image))),
    );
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
        MENU_UPDATE => window::open_updates(app),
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

/// The icon with a dot in the top right corner when there is a new version.
fn marked_icon(app: &AppHandle, look: Look) -> tauri::Result<Image<'static>> {
    let image = icon(app, look)?;
    Ok(if new_version(app).is_some() {
        with_dot(&image)
    } else {
        image
    })
}

/// The status light sits at the bottom right, so the dot of a new version
/// goes to the top right, cut out of the icon by a clear ring.
fn with_dot(image: &Image<'_>) -> Image<'static> {
    const SAMPLES: u32 = 4;

    let (width, height) = (image.width(), image.height());
    let mut rgba = image.rgba().to_vec();
    let size = f64::from(width);
    let radius = size * DOT_RADIUS;
    let ring = radius + size * DOT_GAP;
    let (cx, cy) = (size - radius, radius);
    for (index, pixel) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let index = u32::try_from(index).unwrap_or(u32::MAX);
        let (x, y) = (index % width, index / width);
        // The share of the pixel inside the dot and inside the ring.
        let (mut inside, mut cut) = (0u32, 0u32);
        for step in 0..SAMPLES * SAMPLES {
            let at = |cell: u32, part: u32| {
                f64::from(cell) + (f64::from(part) + 0.5) / f64::from(SAMPLES)
            };
            let distance = (at(x, step % SAMPLES) - cx).hypot(at(y, step / SAMPLES) - cy);
            inside += u32::from(distance <= radius);
            cut += u32::from(distance <= ring);
        }
        if cut == 0 {
            continue;
        }
        let all = SAMPLES * SAMPLES;
        let kept = u32::from(pixel[3]) * (all - cut) / all;
        let dot = 255 * inside / all;
        let alpha = kept.max(dot);
        if dot > 0 {
            pixel[..3].copy_from_slice(&DOT_COLOR);
        }
        pixel[3] = u8::try_from(alpha).unwrap_or(u8::MAX);
    }
    Image::new_owned(rgba, width, height)
}

/// The dot of a new version, in shares of the icon size.
const DOT_RADIUS: f64 = 0.17;
const DOT_GAP: f64 = 0.06;
/// The system tints the macOS template icon, so only its shape counts.
const DOT_COLOR: [u8; 3] = [0x4c, 0xa6, 0xff];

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
    fn dot_marks_only_the_top_right_corner() {
        let size = 32usize;
        let plain = Image::new_owned(vec![200; size * size * 4], 32, 32);
        let marked = with_dot(&plain);
        let pixel = |x: usize, y: usize| {
            let at = (y * size + x) * 4;
            marked.rgba().get(at..at + 4).map(<[u8]>::to_vec)
        };
        let [r, g, b] = DOT_COLOR;
        assert_eq!(pixel(26, 5), Some(vec![r, g, b, 255]));
        // The clear ring around the dot.
        assert_eq!(pixel(26, 11).map(|p| p[3]), Some(0));
        for (x, y) in [(0, 0), (0, 31), (31, 31), (16, 16)] {
            assert_eq!(pixel(x, y), Some(vec![200; 4]));
        }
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
