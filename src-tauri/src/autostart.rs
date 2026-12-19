//! Start with the system, straight into the tray. The setting lives in the
//! system's own list of programs started at login, so the switch in the
//! window always shows what the system will do.

use std::io;
use std::path::{Path, PathBuf};

/// The flag that keeps the window closed at start.
pub const ARG: &str = "--minimized";

/// Whether the system starts PresenceDeck at login.
pub fn enabled() -> bool {
    platform::enabled()
}

pub fn set(on: bool) -> io::Result<()> {
    if on {
        platform::enable(&program()?)
    } else {
        platform::disable()
    }
}

/// The file to start. An AppImage runs from a mount that changes every
/// time, so the image itself is started.
fn program() -> io::Result<PathBuf> {
    match std::env::var_os("APPIMAGE") {
        Some(image) if cfg!(target_os = "linux") => Ok(image.into()),
        _ => std::env::current_exe(),
    }
}

/// The `.desktop` file of the freedesktop autostart folder.
#[cfg(any(target_os = "linux", test))]
fn desktop_entry(program: &Path) -> String {
    // Exec quoting: inside double quotes `"`, `` ` ``, `$` and `\` are escaped.
    let mut quoted = String::new();
    for ch in program.to_string_lossy().chars() {
        if matches!(ch, '"' | '`' | '$' | '\\') {
            quoted.push('\\');
        }
        quoted.push(ch);
    }
    format!(
        "[Desktop Entry]\nType=Application\nName=PresenceDeck\nExec=\"{quoted}\" {ARG}\n\
         Icon=presencedeck\nTerminal=false\nX-GNOME-Autostart-enabled=true\n"
    )
}

/// The launchd agent of macOS.
#[cfg(any(target_os = "macos", test))]
fn launch_agent(program: &Path) -> String {
    let path = program
        .to_string_lossy()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
         \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n<dict>\n\
         \t<key>Label</key>\n\t<string>com.bushhub.presencedeck</string>\n\
         \t<key>ProgramArguments</key>\n\t<array>\n\
         \t\t<string>{path}</string>\n\t\t<string>{ARG}</string>\n\t</array>\n\
         \t<key>RunAtLoad</key>\n\t<true/>\n</dict>\n</plist>\n"
    )
}

/// Writes a file in a folder that may not exist yet.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn write_file(path: &Path, text: &str) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, text)
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn remove_file(path: &Path) -> io::Result<()> {
    match std::fs::remove_file(path) {
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn home() -> io::Result<PathBuf> {
    std::env::var_os("HOME")
        .filter(|home| !home.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "HOME is not set"))
}

#[cfg(target_os = "linux")]
mod platform {
    use super::*;

    fn file() -> io::Result<PathBuf> {
        let config = match std::env::var_os("XDG_CONFIG_HOME").filter(|dir| !dir.is_empty()) {
            Some(dir) => PathBuf::from(dir),
            None => home()?.join(".config"),
        };
        Ok(config.join("autostart").join("presencedeck.desktop"))
    }

    pub fn enabled() -> bool {
        file().is_ok_and(|path| path.is_file())
    }

    pub fn enable(program: &Path) -> io::Result<()> {
        write_file(&file()?, &desktop_entry(program))
    }

    pub fn disable() -> io::Result<()> {
        remove_file(&file()?)
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::*;

    fn file() -> io::Result<PathBuf> {
        Ok(home()?.join("Library/LaunchAgents/com.bushhub.presencedeck.plist"))
    }

    pub fn enabled() -> bool {
        file().is_ok_and(|path| path.is_file())
    }

    pub fn enable(program: &Path) -> io::Result<()> {
        write_file(&file()?, &launch_agent(program))
    }

    pub fn disable() -> io::Result<()> {
        remove_file(&file()?)
    }
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::ptr;

    use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows_sys::Win32::System::Registry::{
        HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_BINARY, RRF_RT_REG_SZ, RegDeleteKeyValueW,
        RegGetValueW, RegSetKeyValueW,
    };

    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    /// Where the Startup apps page of Windows Settings turns entries off.
    const APPROVED: &str =
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
    const NAME: &str = "PresenceDeck";

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(Some(0)).collect()
    }

    pub fn enabled() -> bool {
        let (run, name) = (wide(RUN), wide(NAME));
        // SAFETY: both strings end with a zero; no buffer is passed, so the
        // call only reports whether the value exists.
        let exists = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                run.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_SZ,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
            )
        } == ERROR_SUCCESS;
        exists && !turned_off()
    }

    /// Whether the user turned the entry off in Windows Settings. The first
    /// byte of the value is 2 for on and 3 for off.
    fn turned_off() -> bool {
        let (key, name) = (wide(APPROVED), wide(NAME));
        let mut data = [0u8; 12];
        let mut size = data.len() as u32;
        // SAFETY: both strings end with a zero; `size` holds the buffer size.
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_BINARY,
                ptr::null_mut(),
                data.as_mut_ptr().cast(),
                &mut size,
            )
        };
        status == ERROR_SUCCESS && data[0] & 1 == 1
    }

    pub fn enable(program: &Path) -> io::Result<()> {
        let command = format!("\"{}\" {ARG}", program.display());
        let (run, name, value) = (wide(RUN), wide(NAME), wide(&command));
        let bytes = u32::try_from(value.len() * 2)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "path too long"))?;
        // SAFETY: the strings end with a zero and `bytes` is the size of
        // `value` with its zero.
        let status = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                run.as_ptr(),
                name.as_ptr(),
                REG_SZ,
                value.as_ptr().cast(),
                bytes,
            )
        };
        check(status)?;
        // Turned off in Windows Settings earlier: the switch turns it on again.
        delete(APPROVED)
    }

    pub fn disable() -> io::Result<()> {
        delete(RUN)?;
        delete(APPROVED)
    }

    fn delete(key: &str) -> io::Result<()> {
        let (key, name) = (wide(key), wide(NAME));
        // SAFETY: both strings end with a zero.
        let status = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(());
        }
        check(status)
    }

    fn check(status: u32) -> io::Result<()> {
        if status == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(io::Error::from_raw_os_error(status as i32))
        }
    }
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
mod platform {
    use super::*;

    pub fn enabled() -> bool {
        false
    }

    pub fn enable(_program: &Path) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }

    pub fn disable() -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_entry_quotes_the_path() {
        let entry = desktop_entry(Path::new("/opt/My $App/presencedeck"));
        assert!(entry.contains("Exec=\"/opt/My \\$App/presencedeck\" --minimized\n"));
        assert!(entry.starts_with("[Desktop Entry]\n"));
    }

    #[test]
    fn launch_agent_escapes_the_path() {
        let agent = launch_agent(Path::new(
            "/Applications/A&B.app/Contents/MacOS/presencedeck",
        ));
        assert!(
            agent
                .contains("<string>/Applications/A&amp;B.app/Contents/MacOS/presencedeck</string>")
        );
        assert!(agent.contains("<string>--minimized</string>"));
        assert!(agent.contains("<key>RunAtLoad</key>\n\t<true/>"));
    }
}
