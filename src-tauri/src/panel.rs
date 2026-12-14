//! The tray panel: a small window right next to the tray icon.
//!
//! Like the main window it only exists while it is shown. It is created on a
//! left click on the tray icon and destroyed as soon as it loses focus, so
//! the app in the tray keeps no webview in memory.

use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use tauri::{
    AppHandle, Manager, Monitor, PhysicalPosition, PhysicalSize, Rect, WebviewUrl,
    WebviewWindowBuilder,
};

pub const PANEL: &str = "panel";

/// Width of the panel in logical pixels, as in the mockup.
const WIDTH: f64 = 360.0;
/// Height before the page reports its own.
const FIRST_HEIGHT: f64 = 480.0;
/// Space between the panel and the taskbar or the screen edge.
const GAP: f64 = 12.0;
/// A click on the tray icon right after the panel closed is the click that
/// closed it, not a new one.
const REOPEN_GUARD: Duration = Duration::from_millis(300);

/// A rectangle in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Area {
    fn right(self) -> f64 {
        self.x + self.width
    }

    fn bottom(self) -> f64 {
        self.y + self.height
    }

    fn center(self) -> (f64, f64) {
        (self.x + self.width / 2.0, self.y + self.height / 2.0)
    }
}

/// Where the panel opens from.
#[derive(Clone, Copy, Debug)]
struct Anchor {
    /// The tray icon, or a point at the screen corner.
    icon: Area,
    /// The part of the screen not covered by the taskbar or the menu bar.
    work: Area,
    scale: f64,
}

#[derive(Default)]
pub struct PanelState {
    anchor: Mutex<Option<Anchor>>,
    closed: Mutex<Option<Instant>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    match mutex.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

/// Opens the panel next to the tray icon, or closes it if it is open.
/// Without an icon rectangle the panel opens at the corner of the screen
/// where the tray usually is.
pub fn toggle(app: &AppHandle, icon: Option<Rect>) -> tauri::Result<()> {
    if let Some(panel) = app.get_webview_window(PANEL) {
        return panel.destroy();
    }
    let state = app.state::<PanelState>();
    if lock(&state.closed).is_some_and(|at| at.elapsed() < REOPEN_GUARD) {
        return Ok(());
    }
    *lock(&state.anchor) = Some(anchor(app, icon)?);

    // The panel starts hidden; the page reports its height after the first
    // paint and only then is the panel placed and shown.
    WebviewWindowBuilder::new(app, PANEL, WebviewUrl::App("panel.html".into()))
        .title("PresenceDeck")
        .inner_size(WIDTH, FIRST_HEIGHT)
        .decorations(false)
        // Undecorated windows get rounded corners and a thin border on
        // Windows 11 only with the shadow on.
        .shadow(true)
        // GTK lays out a hidden window at another width and then does not
        // let a fixed-size window shrink to the real height.
        .resizable(cfg!(target_os = "linux"))
        .maximizable(false)
        .minimizable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .visible(false)
        .build()?;
    Ok(())
}

/// Closes the panel if it is open.
pub fn close(app: &AppHandle) -> tauri::Result<()> {
    match app.get_webview_window(PANEL) {
        Some(panel) => panel.destroy(),
        None => Ok(()),
    }
}

/// Called when the panel loses focus: a click anywhere else closes it.
pub fn on_blur(app: &AppHandle) {
    // A hidden panel is still waiting for its first paint.
    let shown = app
        .get_webview_window(PANEL)
        .is_some_and(|panel| panel.is_visible().unwrap_or(false));
    if shown {
        *lock(&app.state::<PanelState>().closed) = Some(Instant::now());
        crate::report(close(app));
    }
}

/// Sizes the panel to the page height in logical pixels, places it next to
/// the tray icon and shows it.
pub fn show(app: &AppHandle, height: f64) -> tauri::Result<()> {
    let Some(panel) = app.get_webview_window(PANEL) else {
        return Ok(());
    };
    let Some(anchor) = *lock(&app.state::<PanelState>().anchor) else {
        return Ok(());
    };
    let gap = GAP * anchor.scale;
    let size = (
        (WIDTH * anchor.scale).round(),
        (height * anchor.scale)
            .round()
            .min(anchor.work.height - 2.0 * gap)
            .max(1.0),
    );
    let (x, y) = place(anchor.icon, anchor.work, size, gap);
    panel.set_position(PhysicalPosition::new(x.round(), y.round()))?;
    panel.set_size(PhysicalSize::new(size.0, size.1))?;
    if !panel.is_visible()? {
        panel.show()?;
        panel.set_focus()?;
    }
    Ok(())
}

fn anchor(app: &AppHandle, icon: Option<Rect>) -> tauri::Result<Anchor> {
    let monitor = match icon {
        Some(rect) => {
            let position = rect.position.to_physical::<f64>(1.0);
            app.monitor_from_point(position.x, position.y)?
        }
        None => None,
    };
    let monitor = match monitor {
        Some(monitor) => Some(monitor),
        None => app.primary_monitor()?,
    };
    let Some(monitor) = monitor else {
        // No monitor information: open somewhere sensible.
        let work = Area {
            x: 0.0,
            y: 0.0,
            width: 1280.0,
            height: 720.0,
        };
        return Ok(Anchor {
            icon: corner(work),
            work,
            scale: 1.0,
        });
    };
    let scale = monitor.scale_factor();
    let work = work_area(&monitor);
    let icon = match icon {
        Some(rect) => {
            let position = rect.position.to_physical::<f64>(scale);
            let size = rect.size.to_physical::<f64>(scale);
            Area {
                x: position.x,
                y: position.y,
                width: size.width,
                height: size.height,
            }
        }
        None => corner(work),
    };
    Ok(Anchor { icon, work, scale })
}

fn work_area(monitor: &Monitor) -> Area {
    let work = monitor.work_area();
    Area {
        x: f64::from(work.position.x),
        y: f64::from(work.position.y),
        width: f64::from(work.size.width),
        height: f64::from(work.size.height),
    }
}

/// The corner where the tray usually is: top right under the macOS menu
/// bar, bottom right above the Windows taskbar.
fn corner(work: Area) -> Area {
    let y = if cfg!(target_os = "macos") {
        work.y - 1.0
    } else {
        work.bottom()
    };
    Area {
        x: work.right() - 1.0,
        y,
        width: 1.0,
        height: 1.0,
    }
}

/// Top left corner of a panel of `size` that opens from the tray `icon`.
///
/// The panel sits against the edge of the work area the taskbar or menu bar
/// is on, lined up with the icon and kept `gap` away from the screen edges.
fn place(icon: Area, work: Area, size: (f64, f64), gap: f64) -> (f64, f64) {
    let (width, height) = size;
    let (cx, cy) = icon.center();
    let along_x = clamp(cx - width / 2.0, work.x + gap, work.right() - width - gap);
    let along_y = clamp(
        cy - height / 2.0,
        work.y + gap,
        work.bottom() - height - gap,
    );
    let above = (along_x, work.bottom() - height - gap);
    let below = (along_x, work.y + gap);
    if cy >= work.bottom() {
        above
    } else if cy < work.y {
        below
    } else if cx < work.x {
        (work.x + gap, along_y)
    } else if cx >= work.right() {
        (work.right() - width - gap, along_y)
    } else if cy >= work.y + work.height / 2.0 {
        // The icon is on the screen itself, such as in the overflow area
        // of the Windows taskbar or with a taskbar that hides itself.
        above
    } else {
        below
    }
}

/// Like `f64::clamp`, but a range that is too small gives its start.
fn clamp(value: f64, min: f64, max: f64) -> f64 {
    value.min(max).max(min)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: f64 = 360.0;
    const HEIGHT: f64 = 500.0;

    fn area(x: f64, y: f64, width: f64, height: f64) -> Area {
        Area {
            x,
            y,
            width,
            height,
        }
    }

    fn at(icon: Area, work: Area) -> (f64, f64) {
        place(icon, work, (WIDTH, HEIGHT), 12.0)
    }

    #[test]
    fn opens_above_a_bottom_taskbar_lined_up_with_the_icon() {
        let work = area(0.0, 0.0, 1920.0, 1032.0);
        let icon = area(1700.0, 1040.0, 32.0, 32.0);
        assert_eq!(at(icon, work), (1716.0 - 180.0, 1032.0 - 500.0 - 12.0));
    }

    #[test]
    fn stays_inside_the_screen_near_the_corner() {
        let work = area(0.0, 0.0, 1920.0, 1032.0);
        let icon = area(1880.0, 1040.0, 32.0, 32.0);
        assert_eq!(at(icon, work).0, 1920.0 - 360.0 - 12.0);
    }

    #[test]
    fn opens_below_a_top_bar() {
        // The macOS menu bar, or a Windows taskbar at the top.
        let work = area(0.0, 25.0, 1440.0, 875.0);
        let icon = area(1200.0, 0.0, 24.0, 24.0);
        assert_eq!(at(icon, work), (1212.0 - 180.0, 25.0 + 12.0));
    }

    #[test]
    fn opens_beside_a_side_taskbar() {
        let left = area(48.0, 0.0, 1872.0, 1080.0);
        let icon = area(8.0, 400.0, 32.0, 32.0);
        assert_eq!(at(icon, left), (60.0, 416.0 - 250.0));

        let right = area(0.0, 0.0, 1872.0, 1080.0);
        let icon = area(1880.0, 1040.0, 32.0, 32.0);
        assert_eq!(
            at(icon, right),
            (1872.0 - 360.0 - 12.0, 1080.0 - 500.0 - 12.0)
        );
    }

    #[test]
    fn icon_on_the_screen_uses_the_nearest_edge() {
        let work = area(0.0, 0.0, 1920.0, 1080.0);
        let low = area(1500.0, 950.0, 32.0, 32.0);
        assert_eq!(at(low, work).1, 1080.0 - 500.0 - 12.0);
        let high = area(1500.0, 10.0, 32.0, 32.0);
        assert_eq!(at(high, work).1, 12.0);
    }

    #[test]
    fn second_monitor_keeps_its_offset() {
        let work = area(-1920.0, 0.0, 1920.0, 1040.0);
        let icon = area(-60.0, 1045.0, 32.0, 32.0);
        assert_eq!(at(icon, work).0, -360.0 - 12.0);
    }

    #[test]
    fn corner_is_where_the_tray_usually_is() {
        let work = area(0.0, 0.0, 1920.0, 1032.0);
        let (x, y) = at(corner(work), work);
        assert_eq!(x, 1920.0 - 360.0 - 12.0);
        if cfg!(target_os = "macos") {
            assert_eq!(y, 12.0);
        } else {
            assert_eq!(y, 1032.0 - 500.0 - 12.0);
        }
    }
}
