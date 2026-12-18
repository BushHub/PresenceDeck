//! The main window is created on demand and destroyed when it is closed, so
//! no webview stays in memory while the app sits in the tray.
//!
//! The window draws its own title bar. On Windows and Linux the system frame
//! is gone and the page has its own buttons; on macOS the system buttons stay
//! over the page. Windows 11 puts Mica under the title bar and the sidebar.

use serde::Serialize;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

pub const MAIN: &str = "main";

/// How the window frame looks, for the page to draw its title bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Frame {
    /// The page draws minimize, maximize and close itself. False on macOS,
    /// where the system buttons sit over the left end of the title bar.
    pub controls: bool,
    /// Mica shows through the parts of the page without a background.
    pub mica: bool,
}

impl Frame {
    pub fn current() -> Self {
        Self {
            controls: !cfg!(target_os = "macos"),
            mica: mica_available(),
        }
    }
}

/// Shows the main window, creating it if it does not exist.
pub fn show(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(MAIN) {
        window.unminimize()?;
        window.show()?;
        return window.set_focus();
    }

    #[cfg(target_os = "macos")]
    app.set_activation_policy(tauri::ActivationPolicy::Regular)?;

    // The window starts hidden and the page shows it after the first paint,
    // so there is no blank flash in either theme.
    let builder = WebviewWindowBuilder::new(app, MAIN, WebviewUrl::default())
        .title("PresenceDeck")
        .inner_size(1200.0, 760.0)
        .min_inner_size(960.0, 640.0)
        .center()
        .visible(false);
    let probe = std::env::var("PD_PROBE").unwrap_or_else(|_| "mx".into());
    let mut builder = builder.decorations(false);
    if probe.contains('m') || probe.contains('t') {
        builder = builder.transparent(true);
    }
    if probe.contains('m') {
        builder = builder.effects(mica());
    }
    let window = builder.build()?;
    #[cfg(windows)]
    {
        if probe.contains('x') {
            extend_frame(&window)?;
        }
        if probe.contains('b') {
            use windows_sys::Win32::Graphics::Dwm::{
                DWM_BB_ENABLE, DWM_BLURBEHIND, DwmEnableBlurBehindWindow,
            };
            let hwnd = window.hwnd()?.0 as isize;
            window.run_on_main_thread(move || {
                let bb = DWM_BLURBEHIND {
                    dwFlags: DWM_BB_ENABLE,
                    fEnable: 0,
                    hRgnBlur: std::ptr::null_mut(),
                    fTransitionOnMaximized: 0,
                };
                let r = unsafe { DwmEnableBlurBehindWindow(hwnd as _, &bb) };
                eprintln!("probe blur off {r:#x}");
            })?;
        }
        if probe.contains('w') {
            window.set_background_color(Some(tauri::window::Color(0, 0, 0, 0)))?;
        }
    }
    let _ = window;
    Ok(())
}

/// Windows draws Mica only where the window frame reaches. The window has
/// no frame of its own, so the frame is stretched over the whole page, and
/// Mica shows wherever the page is transparent.
#[cfg(windows)]
fn extend_frame(window: &tauri::WebviewWindow) -> tauri::Result<()> {
    use windows_sys::Win32::Graphics::Dwm::DwmExtendFrameIntoClientArea;
    use windows_sys::Win32::UI::Controls::MARGINS;

    let hwnd = window.hwnd()?.0 as isize;
    window.run_on_main_thread(move || {
        let margins = MARGINS {
            cxLeftWidth: -1,
            cxRightWidth: -1,
            cyTopHeight: -1,
            cyBottomHeight: -1,
        };
        // SAFETY: the handle is of a window that the main thread owns, and
        // the margins outlive the call.
        let result = unsafe { DwmExtendFrameIntoClientArea(hwnd as _, &margins) };
        if result < 0 {
            eprintln!("PresenceDeck: no Mica frame, error {result:#x}");
        }
    })
}

/// The system buttons stay on macOS, over a page that reaches the top edge.
/// They are centered in the 32 px title bar of the page.
#[cfg(target_os = "macos")]
fn with_frame<'a, R: tauri::Runtime, M: Manager<R>>(
    builder: WebviewWindowBuilder<'a, R, M>,
    _frame: Frame,
) -> WebviewWindowBuilder<'a, R, M> {
    builder
        .title_bar_style(tauri::TitleBarStyle::Overlay)
        .hidden_title(true)
        .traffic_light_position(tauri::LogicalPosition::new(13.0, 9.0))
}

/// Windows and Linux lose the system frame; the system still resizes the
/// window from its edges. Mica needs a transparent window and webview.
#[cfg(not(target_os = "macos"))]
fn with_frame<'a, R: tauri::Runtime, M: Manager<R>>(
    builder: WebviewWindowBuilder<'a, R, M>,
    frame: Frame,
) -> WebviewWindowBuilder<'a, R, M> {
    let builder = builder.decorations(false);
    if !frame.mica {
        return builder;
    }
    builder.transparent(true).effects(mica())
}

/// Mica in the app theme of the system. Mica left to follow the window
/// theme stays light on frameless windows, under a dark page.
#[cfg(not(target_os = "macos"))]
fn mica() -> tauri::utils::config::WindowEffectsConfig {
    use tauri::window::Effect;

    #[cfg(windows)]
    let light = crate::tray::windows_theme::apps_are_light();
    #[cfg(not(windows))]
    let light = false;
    tauri::utils::config::WindowEffectsConfig {
        effects: vec![if light {
            Effect::MicaLight
        } else {
            Effect::MicaDark
        }],
        ..Default::default()
    }
}

/// Called when the system theme changes: Mica follows it.
#[cfg_attr(target_os = "macos", allow(unused_variables))]
pub fn on_theme_changed(app: &AppHandle) {
    #[cfg(not(target_os = "macos"))]
    if let Some(window) = app
        .get_webview_window(MAIN)
        .filter(|_| Frame::current().mica)
    {
        crate::report(window.set_effects(mica()));
    }
}

/// Called once the main window is gone. On macOS the Dock icon is hidden
/// while only the tray icon is left.
#[cfg_attr(not(target_os = "macos"), allow(unused_variables))]
pub fn on_closed(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    crate::report(app.set_activation_policy(tauri::ActivationPolicy::Accessory));
}

/// First Windows build with Mica: Windows 11 21H2.
#[cfg(any(windows, test))]
const MICA_BUILD: u32 = 22000;

/// Whether a Windows build number has Mica.
#[cfg(any(windows, test))]
fn has_mica(build: &str) -> bool {
    build
        .trim()
        .parse::<u32>()
        .is_ok_and(|build| build >= MICA_BUILD)
}

/// Mica needs Windows 11 and the "Transparency effects" switch on: with
/// the switch off the page parts over Mica would stay blank.
#[cfg(windows)]
fn mica_available() -> bool {
    if std::env::var("PD_PROBE").is_ok() {
        return true;
    }
    crate::tray::windows_theme::transparency_is_on()
        && windows_build::read().is_some_and(|build| has_mica(&build))
}

#[cfg(not(windows))]
fn mica_available() -> bool {
    false
}

#[cfg(windows)]
mod windows_build {
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};

    /// Reads the Windows build number, such as "26100". The version
    /// functions of the system report Windows 10 builds to apps without a
    /// matching manifest entry, the registry does not.
    pub fn read() -> Option<String> {
        let key = wide("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion");
        let value = wide("CurrentBuildNumber");
        let mut data = [0u16; 32];
        let mut size = u32::try_from(size_of_val(&data)).ok()?;
        // SAFETY: both names are NUL-terminated UTF-16 strings that outlive
        // the call, and data and size describe a buffer of size bytes.
        let status = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                key.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                data.as_mut_ptr().cast(),
                &raw mut size,
            )
        };
        if status != ERROR_SUCCESS {
            return None;
        }
        let end = data
            .iter()
            .position(|unit| *unit == 0)
            .unwrap_or(data.len());
        String::from_utf16(data.get(..end)?).ok()
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mica_starts_with_windows_11() {
        assert!(!has_mica("19045"));
        assert!(!has_mica("21996"));
        assert!(has_mica("22000"));
        assert!(has_mica("26100"));
        assert!(has_mica(" 22631 "));
    }

    #[test]
    fn unreadable_build_means_no_mica() {
        assert!(!has_mica(""));
        assert!(!has_mica("abc"));
        assert!(!has_mica("-1"));
    }

    #[test]
    fn page_draws_its_buttons_except_on_macos() {
        assert_eq!(Frame::current().controls, !cfg!(target_os = "macos"));
    }
}
