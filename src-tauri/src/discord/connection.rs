//! One RPC session with Discord: handshake, `SET_ACTIVITY` and keeping the
//! connection alive.

use std::fmt;
use std::io;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::frame::{self, Decoder, Frame, FrameError, Opcode};
use super::transport::Pipe;

/// How often to look for a reply while waiting for one.
const REPLY_POLL: Duration = Duration::from_millis(20);

/// Close code Discord sends for an unknown Client ID.
pub const CLOSE_INVALID_CLIENT_ID: u32 = 4000;

#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    /// Discord closed the connection with this code and message.
    Closed {
        code: u32,
        message: String,
    },
    Protocol(String),
    Timeout,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(err) => write!(f, "{err}"),
            Self::Closed { code, message } => write!(f, "closed by Discord: {code} {message}"),
            Self::Protocol(text) => write!(f, "protocol error: {text}"),
            Self::Timeout => write!(f, "Discord did not answer"),
        }
    }
}

impl From<io::Error> for Error {
    fn from(err: io::Error) -> Self {
        Self::Io(err)
    }
}

impl From<FrameError> for Error {
    fn from(err: FrameError) -> Self {
        Self::Protocol(err.to_string())
    }
}

impl From<serde_json::Error> for Error {
    fn from(err: serde_json::Error) -> Self {
        Self::Protocol(err.to_string())
    }
}

/// The Discord account the connection belongs to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ready {
    pub user: Option<String>,
}

pub struct Connection {
    pipe: Box<dyn Pipe>,
    decoder: Decoder,
    nonce: u64,
    timeout: Duration,
}

impl Connection {
    /// Sends the handshake and waits for Discord's `READY`.
    pub fn open(
        pipe: Box<dyn Pipe>,
        client_id: &str,
        timeout: Duration,
    ) -> Result<(Self, Ready), Error> {
        let mut connection = Self {
            pipe,
            decoder: Decoder::default(),
            nonce: 0,
            timeout,
        };
        connection.send(
            Opcode::Handshake,
            &json!({ "v": 1, "client_id": client_id }),
        )?;
        let ready = connection
            .wait_for(|message| message["cmd"] == "DISPATCH" && message["evt"] == "READY")?;
        let user = &ready["data"]["user"];
        let name = [&user["global_name"], &user["username"]]
            .into_iter()
            .find_map(|value| value.as_str().filter(|name| !name.is_empty()))
            .map(str::to_owned);
        Ok((connection, Ready { user: name }))
    }

    /// Shows the activity, or clears it with `None`. The inner error is
    /// Discord's own message when it rejects the activity.
    pub fn set_activity(
        &mut self,
        pid: u32,
        activity: Option<&Value>,
    ) -> Result<Result<(), String>, Error> {
        self.nonce += 1;
        let nonce = self.nonce.to_string();
        let mut args = json!({ "pid": pid });
        if let Some(activity) = activity {
            args["activity"] = activity.clone();
        }
        self.send(
            Opcode::Frame,
            &json!({ "cmd": "SET_ACTIVITY", "args": args, "nonce": nonce }),
        )?;
        let reply = self.wait_for(|message| message["nonce"] == nonce.as_str())?;
        if reply["evt"] == "ERROR" {
            let message = reply["data"]["message"].as_str().unwrap_or("error");
            return Ok(Err(message.to_owned()));
        }
        Ok(Ok(()))
    }

    /// Handles whatever Discord sent meanwhile. Fails if the connection is gone.
    pub fn poll(&mut self) -> Result<(), Error> {
        self.read_messages(|_| false).map(|_| ())
    }

    /// Asks Discord to close the session. The activity goes away with it.
    pub fn close(mut self) {
        // Best effort: the pipe is dropped right after either way.
        let _ = self.send(Opcode::Close, &json!({}));
    }

    fn send(&mut self, op: Opcode, body: &Value) -> Result<(), Error> {
        let bytes = frame::encode(op, &serde_json::to_vec(body)?)?;
        self.pipe.write_all(&bytes)?;
        Ok(())
    }

    fn wait_for(&mut self, wanted: impl Fn(&Value) -> bool) -> Result<Value, Error> {
        let deadline = Instant::now() + self.timeout;
        loop {
            if let Some(message) = self.read_messages(&wanted)? {
                return Ok(message);
            }
            if Instant::now() >= deadline {
                return Err(Error::Timeout);
            }
            thread::sleep(REPLY_POLL);
        }
    }

    /// Reads what is waiting and handles each frame. Returns the first
    /// message for which `wanted` is true; later frames stay buffered.
    fn read_messages(&mut self, wanted: impl Fn(&Value) -> bool) -> Result<Option<Value>, Error> {
        let mut bytes = Vec::new();
        let read = self.pipe.read_ready(&mut bytes);
        self.decoder.push(&bytes);
        // Frames that arrived before a close are handled first, so Discord's
        // close code is not lost behind the read error.
        while let Some(frame) = self.decoder.next_frame()? {
            if let Some(message) = self.handle(frame)?
                && wanted(&message)
            {
                return Ok(Some(message));
            }
        }
        read?;
        Ok(None)
    }

    fn handle(&mut self, frame: Frame) -> Result<Option<Value>, Error> {
        match frame.op {
            Opcode::Frame => Ok(Some(serde_json::from_slice(&frame.body)?)),
            Opcode::Ping => {
                let bytes = frame::encode(Opcode::Pong, &frame.body)?;
                self.pipe.write_all(&bytes)?;
                Ok(None)
            }
            Opcode::Close => {
                let body: Value = serde_json::from_slice(&frame.body).unwrap_or_default();
                Err(Error::Closed {
                    code: body["code"]
                        .as_u64()
                        .and_then(|code| u32::try_from(code).ok())
                        .unwrap_or(0),
                    message: body["message"].as_str().unwrap_or_default().to_owned(),
                })
            }
            Opcode::Pong | Opcode::Handshake => Ok(None),
        }
    }
}

#[cfg(test)]
pub mod fake {
    //! A stand-in for the Discord client, for tests of the core.

    use std::io;
    use std::sync::{Arc, Mutex, MutexGuard};

    use serde_json::{Value, json};

    use super::super::frame::{Decoder, Opcode, encode};
    use super::super::transport::{Connector, Pipe};

    #[derive(Default)]
    pub struct State {
        /// Client IDs Discord accepts. Empty accepts any.
        pub known_ids: Vec<String>,
        /// Discord is not running: connecting fails.
        pub down: bool,
        /// Connections opened so far.
        pub connections: usize,
        /// Activities received, newest last. `None` is a clear.
        pub activities: Vec<Option<Value>>,
        /// Rejects every activity with this message.
        pub reject: Option<String>,
        /// The current connection was closed by Discord.
        pub closed: bool,
        pending: Vec<u8>,
        decoder: Decoder,
    }

    #[derive(Clone, Default)]
    pub struct Discord(Arc<Mutex<State>>);

    impl Discord {
        pub fn state(&self) -> MutexGuard<'_, State> {
            match self.0.lock() {
                Ok(guard) => guard,
                Err(poisoned) => poisoned.into_inner(),
            }
        }

        /// Simulates Discord quitting: the open connection breaks.
        pub fn quit(&self) {
            let mut state = self.state();
            state.down = true;
            state.closed = true;
        }

        pub fn start(&self) {
            self.state().down = false;
        }
    }

    impl Connector for Discord {
        fn connect(&mut self) -> io::Result<Box<dyn Pipe>> {
            let mut state = self.state();
            if state.down {
                return Err(io::ErrorKind::NotFound.into());
            }
            state.connections += 1;
            state.closed = false;
            state.pending.clear();
            state.decoder = Decoder::default();
            Ok(Box::new(FakePipe(self.clone())))
        }
    }

    struct FakePipe(Discord);

    impl Pipe for FakePipe {
        fn read_ready(&mut self, out: &mut Vec<u8>) -> io::Result<()> {
            let mut state = self.0.state();
            out.append(&mut state.pending);
            if state.closed {
                return Err(io::ErrorKind::BrokenPipe.into());
            }
            Ok(())
        }

        fn write_all(&mut self, bytes: &[u8]) -> io::Result<()> {
            let mut state = self.0.state();
            if state.closed {
                return Err(io::ErrorKind::BrokenPipe.into());
            }
            state.decoder.push(bytes);
            while let Ok(Some(frame)) = state.decoder.next_frame() {
                let message: Value = serde_json::from_slice(&frame.body).unwrap_or_default();
                reply(&mut state, frame.op, &message);
            }
            Ok(())
        }
    }

    fn push(state: &mut State, op: Opcode, body: &Value) {
        let bytes = encode(op, body.to_string().as_bytes()).unwrap_or_default();
        state.pending.extend(bytes);
    }

    fn reply(state: &mut State, op: Opcode, message: &Value) {
        match op {
            Opcode::Handshake => {
                let id = message["client_id"].as_str().unwrap_or_default();
                if state.known_ids.is_empty() || state.known_ids.iter().any(|known| known == id) {
                    let ready = json!({
                        "cmd": "DISPATCH", "evt": "READY", "nonce": null,
                        "data": { "v": 1, "user": { "username": "bush", "global_name": "Bush" } }
                    });
                    push(state, Opcode::Frame, &ready);
                } else {
                    let close = json!({ "code": 4000, "message": "Invalid Client ID" });
                    push(state, Opcode::Close, &close);
                    state.closed = true;
                }
            }
            Opcode::Frame if message["cmd"] == "SET_ACTIVITY" => {
                let nonce = message["nonce"].clone();
                if let Some(text) = state.reject.clone() {
                    let error = json!({
                        "cmd": "SET_ACTIVITY", "evt": "ERROR", "nonce": nonce,
                        "data": { "code": 4000, "message": text }
                    });
                    push(state, Opcode::Frame, &error);
                } else {
                    let activity = message["args"].get("activity").cloned();
                    state.activities.push(activity.clone());
                    let ok = json!({
                        "cmd": "SET_ACTIVITY", "evt": null, "nonce": nonce, "data": activity
                    });
                    push(state, Opcode::Frame, &ok);
                }
            }
            Opcode::Close => state.closed = true,
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fake::Discord;
    use super::*;
    use crate::discord::transport::Connector;

    const TIMEOUT: Duration = Duration::from_millis(500);

    fn open(discord: &mut Discord, id: &str) -> Result<(Connection, Ready), Error> {
        Connection::open(discord.connect()?, id, TIMEOUT)
    }

    #[test]
    fn handshake_reads_user_name() {
        let mut discord = Discord::default();
        let Ok((_, ready)) = open(&mut discord, "1") else {
            panic!("handshake failed");
        };
        assert_eq!(ready.user.as_deref(), Some("Bush"));
    }

    #[test]
    fn unknown_client_id_gives_close_code() {
        let mut discord = Discord::default();
        discord.state().known_ids = vec!["1".into()];
        match open(&mut discord, "2") {
            Err(Error::Closed { code, .. }) => assert_eq!(code, CLOSE_INVALID_CLIENT_ID),
            Err(other) => panic!("wrong error: {other}"),
            Ok(_) => panic!("handshake must fail"),
        }
    }

    #[test]
    fn set_activity_sends_pid_and_reports_rejection() {
        let mut discord = Discord::default();
        let Ok((mut connection, _)) = open(&mut discord, "1") else {
            panic!("handshake failed");
        };
        let activity = json!({ "details": "Hi" });
        assert!(matches!(
            connection.set_activity(42, Some(&activity)),
            Ok(Ok(()))
        ));
        assert_eq!(discord.state().activities, [Some(activity.clone())]);

        discord.state().reject = Some("bad field".into());
        match connection.set_activity(42, Some(&activity)) {
            Ok(Err(message)) => assert_eq!(message, "bad field"),
            _ => panic!("rejection expected"),
        }
    }

    #[test]
    fn poll_notices_closed_connection() {
        let mut discord = Discord::default();
        let Ok((mut connection, _)) = open(&mut discord, "1") else {
            panic!("handshake failed");
        };
        assert!(connection.poll().is_ok());
        discord.quit();
        assert!(connection.poll().is_err());
    }
}
