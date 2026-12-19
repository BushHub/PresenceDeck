//! Opens a folder in the file manager or a page in the browser, with the
//! system's own command, so no extra library is needed.

use std::ffi::OsStr;
use std::io;
use std::process::Command;
use std::thread;

#[cfg(windows)]
const PROGRAM: &str = "explorer";
#[cfg(target_os = "macos")]
const PROGRAM: &str = "open";
#[cfg(not(any(windows, target_os = "macos")))]
const PROGRAM: &str = "xdg-open";

pub fn open(target: &OsStr) -> io::Result<()> {
    let mut child = Command::new(PROGRAM).arg(target).spawn()?;
    // Reaped in the background so it leaves no zombie process. Explorer
    // exits with 1 even when it worked, so the code is not checked.
    thread::Builder::new()
        .name("opener".into())
        .spawn(move || {
            let _ = child.wait();
        })
        .map(drop)
}
