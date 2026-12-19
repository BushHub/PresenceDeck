//! The local connection to the Discord client: a named pipe on Windows and a
//! Unix socket on macOS and Linux.
//!
//! Reads never block. On Windows a synchronous pipe handle serializes reads
//! and writes, so a blocking read would hold back every write. Instead the
//! core checks for waiting bytes when it needs them.

use std::io;

/// Pipes and sockets are named `discord-ipc-0` to `discord-ipc-9`, one per
/// running Discord client.
const PIPES: u8 = 10;

pub trait Pipe: Send {
    /// Appends the bytes that are already waiting, without blocking. Fails
    /// once Discord has closed the connection; bytes read before the failure
    /// stay in `out`.
    fn read_ready(&mut self, out: &mut Vec<u8>) -> io::Result<()>;

    fn write_all(&mut self, bytes: &[u8]) -> io::Result<()>;
}

/// Opens a new connection to a running Discord client.
pub trait Connector: Send {
    fn connect(&mut self) -> io::Result<Box<dyn Pipe>>;
}

/// Connects to the first Discord client found on this computer.
pub struct System;

impl Connector for System {
    fn connect(&mut self) -> io::Result<Box<dyn Pipe>> {
        platform::connect()
    }
}

/// Keeps the most telling error of several failed attempts: no access beats
/// not found, because it means Discord is there but out of reach.
fn worse(current: Option<io::Error>, new: io::Error) -> io::Error {
    match current {
        Some(err) if err.kind() == io::ErrorKind::PermissionDenied => err,
        _ => new,
    }
}

fn not_found() -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, "Discord is not running")
}

#[cfg(windows)]
mod platform {
    use std::fs::{File, OpenOptions};
    use std::io::{self, Read, Write};
    use std::os::windows::io::AsRawHandle;

    use windows_sys::Win32::System::Pipes::PeekNamedPipe;

    use super::{PIPES, Pipe, not_found, worse};

    pub fn connect() -> io::Result<Box<dyn Pipe>> {
        let mut error = None;
        for i in 0..PIPES {
            let path = format!(r"\\.\pipe\discord-ipc-{i}");
            match OpenOptions::new().read(true).write(true).open(path) {
                Ok(file) => return Ok(Box::new(NamedPipe(file))),
                Err(err) if err.kind() == io::ErrorKind::NotFound => {}
                // Discord running as administrator denies access here.
                Err(err) => error = Some(worse(error, err)),
            }
        }
        Err(error.unwrap_or_else(not_found))
    }

    struct NamedPipe(File);

    impl Pipe for NamedPipe {
        fn read_ready(&mut self, out: &mut Vec<u8>) -> io::Result<()> {
            let mut available: u32 = 0;
            // SAFETY: the handle belongs to the open file, the buffer
            // arguments are null with size 0, and `available` is a valid u32.
            let ok = unsafe {
                PeekNamedPipe(
                    self.0.as_raw_handle(),
                    std::ptr::null_mut(),
                    0,
                    std::ptr::null_mut(),
                    &raw mut available,
                    std::ptr::null_mut(),
                )
            };
            if ok == 0 {
                return Err(io::Error::last_os_error());
            }
            let available = usize::try_from(available).unwrap_or(usize::MAX);
            if available == 0 {
                return Ok(());
            }
            let start = out.len();
            out.resize(start + available, 0);
            // These bytes are already in the pipe, so the read returns at once.
            let read = self.0.read(&mut out[start..]);
            let read = read.inspect_err(|_| out.truncate(start))?;
            out.truncate(start + read);
            if read == 0 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            Ok(())
        }

        fn write_all(&mut self, bytes: &[u8]) -> io::Result<()> {
            self.0.write_all(bytes)?;
            self.0.flush()
        }
    }
}

#[cfg(unix)]
mod platform {
    use std::io::{self, Read, Write};
    use std::os::unix::net::UnixStream;
    use std::path::PathBuf;
    use std::time::Duration;

    use super::{PIPES, Pipe, not_found, socket_dirs, worse};

    /// A write that takes longer means Discord has stopped reading.
    const WRITE_TIMEOUT: Duration = Duration::from_secs(5);

    pub fn connect() -> io::Result<Box<dyn Pipe>> {
        connect_in(socket_dirs(|name| std::env::var(name).ok()))
    }

    pub fn connect_in(dirs: Vec<PathBuf>) -> io::Result<Box<dyn Pipe>> {
        let mut error = None;
        for dir in dirs {
            for i in 0..PIPES {
                let path = dir.join(format!("discord-ipc-{i}"));
                if !path.exists() {
                    continue;
                }
                // A socket file can outlive a crashed Discord: refused, go on.
                match UnixStream::connect(&path) {
                    Ok(stream) => {
                        stream.set_nonblocking(true)?;
                        stream.set_write_timeout(Some(WRITE_TIMEOUT))?;
                        return Ok(Box::new(Socket(stream)));
                    }
                    Err(err) => error = Some(worse(error, err)),
                }
            }
        }
        match error {
            Some(err) if err.kind() == io::ErrorKind::PermissionDenied => Err(err),
            _ => Err(not_found()),
        }
    }

    struct Socket(UnixStream);

    impl Pipe for Socket {
        fn read_ready(&mut self, out: &mut Vec<u8>) -> io::Result<()> {
            let mut chunk = [0_u8; 4096];
            loop {
                match self.0.read(&mut chunk) {
                    Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
                    Ok(n) => out.extend_from_slice(&chunk[..n]),
                    Err(err) if err.kind() == io::ErrorKind::WouldBlock => return Ok(()),
                    Err(err) if err.kind() == io::ErrorKind::Interrupted => {}
                    Err(err) => return Err(err),
                }
            }
        }

        fn write_all(&mut self, bytes: &[u8]) -> io::Result<()> {
            // Frames are small, but a full socket buffer must wait, not fail.
            self.0.set_nonblocking(false)?;
            let written = self.0.write_all(bytes);
            self.0.set_nonblocking(true)?;
            written
        }
    }
}

/// Folders that may hold the Discord socket, most likely first.
#[cfg(any(unix, test))]
fn socket_dirs(var: impl Fn(&str) -> Option<String>) -> Vec<std::path::PathBuf> {
    use std::path::PathBuf;

    /// Inside the runtime folder: the regular client, then Flatpak and Snap
    /// packages of Discord, then Vesktop from Flatpak (it runs arRPC).
    const SUBDIRS: [&str; 7] = [
        "",
        "app/com.discordapp.Discord",
        "app/com.discordapp.DiscordCanary",
        "snap.discord",
        "snap.discord-canary",
        "app/dev.vencord.Vesktop",
        ".flatpak/dev.vencord.Vesktop/xdg-run",
    ];

    let mut bases: Vec<PathBuf> = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"]
        .into_iter()
        .filter_map(|name| var(name).filter(|value| !value.is_empty()))
        .map(PathBuf::from)
        .collect();
    bases.push(PathBuf::from("/tmp"));

    let mut dirs: Vec<PathBuf> = Vec::new();
    for base in &bases {
        for sub in SUBDIRS {
            let dir = if sub.is_empty() {
                base.clone()
            } else {
                base.join(sub)
            };
            if !dirs.contains(&dir) {
                dirs.push(dir);
            }
        }
    }
    dirs
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn socket_dirs_cover_runtime_folders_and_packages() {
        let dirs = socket_dirs(|name| match name {
            "XDG_RUNTIME_DIR" => Some("/run/user/1000".into()),
            "TMPDIR" => Some(String::new()),
            "TMP" => Some("/tmp".into()),
            _ => None,
        });
        let expected: Vec<PathBuf> = [
            "/run/user/1000",
            "/run/user/1000/app/com.discordapp.Discord",
            "/run/user/1000/app/com.discordapp.DiscordCanary",
            "/run/user/1000/snap.discord",
            "/run/user/1000/snap.discord-canary",
            "/run/user/1000/app/dev.vencord.Vesktop",
            "/run/user/1000/.flatpak/dev.vencord.Vesktop/xdg-run",
            "/tmp",
            "/tmp/app/com.discordapp.Discord",
            "/tmp/app/com.discordapp.DiscordCanary",
            "/tmp/snap.discord",
            "/tmp/snap.discord-canary",
            "/tmp/app/dev.vencord.Vesktop",
            "/tmp/.flatpak/dev.vencord.Vesktop/xdg-run",
        ]
        .into_iter()
        .map(PathBuf::from)
        .collect();
        assert_eq!(dirs, expected);
    }

    #[test]
    fn socket_dirs_fall_back_to_tmp() {
        let dirs = socket_dirs(|_| None);
        assert_eq!(dirs.first(), Some(&PathBuf::from("/tmp")));
        assert_eq!(dirs.len(), 7);
    }

    /// A real socket with a minimal Discord on the other end.
    #[cfg(unix)]
    #[test]
    fn unix_socket_carries_a_session() {
        use super::super::connection::Connection;
        use super::super::frame::{Decoder, Opcode, encode};
        use std::io::{Read, Write};
        use std::os::unix::net::UnixListener;
        use std::time::Duration;

        let dir = std::env::temp_dir().join(format!("presencedeck-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        if let Err(err) = std::fs::create_dir_all(&dir) {
            panic!("no temp dir: {err}");
        }
        // A socket file left by a crashed Discord comes first and is skipped.
        drop(UnixListener::bind(dir.join("discord-ipc-0")));
        let listener = match UnixListener::bind(dir.join("discord-ipc-1")) {
            Ok(listener) => listener,
            Err(err) => panic!("bind failed: {err}"),
        };

        let server = std::thread::spawn(move || -> Vec<Opcode> {
            let Ok((mut stream, _)) = listener.accept() else {
                return Vec::new();
            };
            let mut decoder = Decoder::default();
            let mut seen = Vec::new();
            let mut chunk = [0_u8; 1024];
            while let Ok(n) = stream.read(&mut chunk) {
                if n == 0 {
                    break;
                }
                decoder.push(&chunk[..n]);
                while let Ok(Some(frame)) = decoder.next_frame() {
                    seen.push(frame.op);
                    let message: serde_json::Value =
                        serde_json::from_slice(&frame.body).unwrap_or_default();
                    let reply = match frame.op {
                        Opcode::Handshake => serde_json::json!({
                            "cmd": "DISPATCH", "evt": "READY",
                            "data": { "user": { "id": "1", "username": "bush" } }
                        }),
                        Opcode::Frame => serde_json::json!({
                            "cmd": "SET_ACTIVITY", "evt": null, "nonce": message["nonce"]
                        }),
                        _ => return seen,
                    };
                    let bytes = encode(Opcode::Frame, reply.to_string().as_bytes());
                    let _ = stream.write_all(&bytes.unwrap_or_default());
                }
            }
            seen
        });

        let pipe = match platform::connect_in(vec![dir.clone()]) {
            Ok(pipe) => pipe,
            Err(err) => panic!("connect failed: {err}"),
        };
        let (mut connection, ready) = match Connection::open(pipe, "1", Duration::from_secs(5)) {
            Ok(opened) => opened,
            Err(err) => panic!("handshake failed: {err}"),
        };
        let name = ready.account.map(|account| account.username);
        assert_eq!(name.as_deref(), Some("bush"));
        let activity = serde_json::json!({ "details": "x".repeat(3000) });
        assert!(matches!(
            connection.set_activity(1, Some(&activity)),
            Ok(Ok(()))
        ));
        assert!(connection.poll().is_ok());
        connection.close();
        let seen = server.join().unwrap_or_default();
        assert_eq!(seen, [Opcode::Handshake, Opcode::Frame, Opcode::Close]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn missing_discord_is_not_found() {
        let dir = std::env::temp_dir().join("presencedeck-test-empty");
        let found = platform::connect_in(vec![dir]);
        assert_eq!(
            found.err().map(|err| err.kind()),
            Some(io::ErrorKind::NotFound)
        );
    }

    #[test]
    fn access_denied_wins_over_not_found() {
        let denied = io::Error::from(io::ErrorKind::PermissionDenied);
        let kept = worse(Some(denied), not_found());
        assert_eq!(kept.kind(), io::ErrorKind::PermissionDenied);
        let replaced = worse(Some(not_found()), io::ErrorKind::ConnectionRefused.into());
        assert_eq!(replaced.kind(), io::ErrorKind::ConnectionRefused);
    }
}
