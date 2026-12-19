//! Discord Rich Presence over the official local RPC.
//!
//! One background thread owns the connection. With no activity to show it
//! sleeps on its command queue and keeps no connection. With an activity it
//! finds Discord, retries every 2, 4, 8 and then 15 seconds while Discord is
//! away, shows the activity again after Discord restarts, and keeps every
//! update within Discord's rate limit.

mod account;
mod activity;
mod connection;
mod frame;
mod limiter;
mod transport;

use std::io;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::Value;

pub use account::Account;
pub use activity::{Activity, FieldError, Image, Problem, Request, Timestamps};
use connection::{CLOSE_INVALID_CLIENT_ID, Connection, Error};
use limiter::{Limiter, Trigger};
use transport::Connector;

/// Client ID of the shared PresenceDeck app on the Discord Developer Portal.
/// It works without any setup; an own app is optional.
pub const SHARED_CLIENT_ID: &str = "1581861095096713289";

/// What the window and the tray show about Discord.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Status {
    /// No activity is set, so there is no connection.
    Off,
    /// Discord is not running or not reachable. The next try is in
    /// `retry_in` seconds. `access_denied` means Discord runs with rights
    /// PresenceDeck does not have (as administrator on Windows).
    Waiting { retry_in: u64, access_denied: bool },
    /// The activity is shown. `pending_in` counts the seconds until a newer
    /// one may go out; `rejected` is Discord's message if it refused it.
    Connected {
        user: Option<Box<Account>>,
        pending_in: Option<u64>,
        rejected: Option<String>,
    },
    /// Discord does not know the Client ID. Retrying would not help, so the
    /// core waits for a new one.
    InvalidClientId,
}

/// What a quick look for Discord found. It shows nothing in Discord.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Probe {
    /// Discord answered, for this account.
    Found { account: Option<Box<Account>> },
    /// No Discord client runs on this computer.
    NotRunning,
    /// Discord runs with rights PresenceDeck does not have.
    AccessDenied,
    /// Discord is there but did not answer the handshake.
    NoAnswer,
}

/// Connects to Discord with the shared app and leaves at once: tells whether
/// Discord runs and whose it is. Blocks for up to a few seconds.
pub fn probe() -> Probe {
    probe_with(&mut transport::System, TIMING.reply)
}

fn probe_with(connector: &mut dyn Connector, timeout: Duration) -> Probe {
    let denied = |err: &io::Error| err.kind() == io::ErrorKind::PermissionDenied;
    let pipe = match connector.connect() {
        Ok(pipe) => pipe,
        Err(err) if denied(&err) => return Probe::AccessDenied,
        Err(_) => return Probe::NotRunning,
    };
    match Connection::open(pipe, SHARED_CLIENT_ID, timeout) {
        Ok((connection, ready)) => {
            connection.close();
            Probe::Found {
                account: ready.account.map(Box::new),
            }
        }
        Err(Error::Io(err)) if denied(&err) => Probe::AccessDenied,
        Err(_) => Probe::NoAnswer,
    }
}

/// Delays of the background thread. Tests run with shorter ones.
#[derive(Clone, Copy)]
struct Timing {
    /// Waits between connection attempts; the last one repeats.
    backoff: [Duration; 4],
    /// How often an idle connection checks that Discord is still there.
    health: Duration,
    /// How long to wait for Discord's answer.
    reply: Duration,
}

const TIMING: Timing = Timing {
    backoff: [
        Duration::from_secs(2),
        Duration::from_secs(4),
        Duration::from_secs(8),
        Duration::from_secs(15),
    ],
    health: Duration::from_secs(2),
    reply: Duration::from_secs(10),
};

enum Command {
    Apply {
        client_id: String,
        activity: Value,
        trigger: Trigger,
    },
    Stop,
}

/// Handle to the background thread.
pub struct Discord {
    commands: Sender<Command>,
    status: Arc<Mutex<Status>>,
}

impl Discord {
    /// Starts the background thread. `on_change` runs on that thread after
    /// every status change.
    pub fn start(on_change: impl Fn(&Status) + Send + 'static) -> io::Result<Self> {
        Self::spawn(Box::new(transport::System), TIMING, Box::new(on_change))
    }

    fn spawn(
        connector: Box<dyn Connector>,
        timing: Timing,
        on_change: Box<dyn Fn(&Status) + Send>,
    ) -> io::Result<Self> {
        let (commands, queue) = mpsc::channel();
        let status = Arc::new(Mutex::new(Status::Off));
        let worker = Worker::new(queue, connector, timing, Arc::clone(&status), on_change);
        thread::Builder::new()
            .name("discord".into())
            .spawn(move || worker.run())?;
        Ok(Self { commands, status })
    }

    /// Shows the activity, or returns the problems that keep it from Discord.
    pub fn apply(&self, request: &Request) -> Result<(), Vec<FieldError>> {
        self.queue(request, Trigger::User)
    }

    /// Shows a changed activity that nobody asked to send right away, such
    /// as an edit of the profile on air. It goes out at most once in 15
    /// seconds; the first one after a pause goes out at once.
    pub fn update(&self, request: &Request) -> Result<(), Vec<FieldError>> {
        self.queue(request, Trigger::Auto)
    }

    fn queue(&self, request: &Request, trigger: Trigger) -> Result<(), Vec<FieldError>> {
        let errors = request.validate();
        if !errors.is_empty() {
            return Err(errors);
        }
        self.send(Command::Apply {
            client_id: request.client_id().to_owned(),
            activity: request.activity.payload(),
            trigger,
        });
        Ok(())
    }

    /// Removes the activity and closes the connection.
    pub fn stop(&self) {
        self.send(Command::Stop);
    }

    pub fn status(&self) -> Status {
        lock(&self.status).clone()
    }

    fn send(&self, command: Command) {
        if self.commands.send(command).is_err() {
            eprintln!("PresenceDeck: the Discord thread has stopped");
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    match mutex.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

fn whole_seconds(duration: Duration) -> u64 {
    duration
        .as_millis()
        .div_ceil(1000)
        .try_into()
        .unwrap_or(u64::MAX)
}

struct Wanted {
    client_id: String,
    activity: Value,
}

struct Link {
    connection: Connection,
    user: Option<Box<Account>>,
    /// The activity Discord shows in this session.
    sent: Option<Value>,
}

struct Worker {
    queue: Receiver<Command>,
    connector: Box<dyn Connector>,
    timing: Timing,
    shared: Arc<Mutex<Status>>,
    on_change: Box<dyn Fn(&Status) + Send>,
    published: Status,
    pid: u32,
    limiter: Limiter,

    /// The activity the user wants to show.
    wanted: Option<Wanted>,
    /// Set while `wanted` still has to go out, with who asked for it.
    dirty: Option<Trigger>,
    link: Option<Link>,
    /// When the rate limit lets the next update out.
    send_at: Option<Instant>,
    next_health: Instant,
    failures: usize,
    retry_at: Option<Instant>,
    access_denied: bool,
    invalid_id: bool,
    rejected: Option<String>,
}

impl Worker {
    fn new(
        queue: Receiver<Command>,
        connector: Box<dyn Connector>,
        timing: Timing,
        shared: Arc<Mutex<Status>>,
        on_change: Box<dyn Fn(&Status) + Send>,
    ) -> Self {
        Self {
            queue,
            connector,
            timing,
            shared,
            on_change,
            published: Status::Off,
            pid: std::process::id(),
            limiter: Limiter::default(),
            wanted: None,
            dirty: None,
            link: None,
            send_at: None,
            next_health: Instant::now(),
            failures: 0,
            retry_at: None,
            access_denied: false,
            invalid_id: false,
            rejected: None,
        }
    }

    fn run(mut self) {
        loop {
            let now = Instant::now();
            let command = match self.wake_at(now) {
                // Nothing to do until a command comes: no timer, no wakeups.
                None => match self.queue.recv() {
                    Ok(command) => Some(command),
                    Err(_) => break,
                },
                Some(at) => match self.queue.recv_timeout(at.saturating_duration_since(now)) {
                    Ok(command) => Some(command),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => break,
                },
            };
            // Commands that piled up meanwhile collapse into one update.
            for command in command
                .into_iter()
                .chain(self.queue.try_iter().collect::<Vec<_>>())
            {
                self.handle(command, Instant::now());
            }
            self.tick(Instant::now());
            self.publish();
        }
        self.disconnect();
    }

    fn wake_at(&self, now: Instant) -> Option<Instant> {
        if self.wanted.is_none() || self.invalid_id {
            return None;
        }
        if self.link.is_none() {
            return Some(self.retry_at.unwrap_or(now));
        }
        Some(match self.send_at {
            Some(at) => at.min(self.next_health),
            None => self.next_health,
        })
    }

    fn handle(&mut self, command: Command, now: Instant) {
        match command {
            Command::Apply {
                client_id,
                activity,
                trigger,
            } => {
                let same_app = self
                    .wanted
                    .as_ref()
                    .is_some_and(|w| w.client_id == client_id);
                let unchanged =
                    same_app && self.wanted.as_ref().is_some_and(|w| w.activity == activity);
                if unchanged && !self.invalid_id {
                    // Sending now what already waits for its turn.
                    self.dirty = self.dirty.map(|pending| pending.max(trigger));
                    return;
                }
                if !same_app {
                    self.disconnect();
                }
                self.invalid_id = false;
                self.dirty = Some(self.dirty.map_or(trigger, |pending| pending.max(trigger)));
                self.wanted = Some(Wanted {
                    client_id,
                    activity,
                });
                match &self.link {
                    // Back to what Discord already shows: nothing to send.
                    Some(link)
                        if link.sent.as_ref() == self.wanted.as_ref().map(|w| &w.activity) =>
                    {
                        self.dirty = None;
                        self.send_at = None;
                    }
                    Some(_) => {}
                    None => {
                        self.failures = 0;
                        self.retry_at = Some(now);
                    }
                }
            }
            Command::Stop => {
                self.disconnect();
                self.wanted = None;
                self.dirty = None;
                self.invalid_id = false;
                self.retry_at = None;
                self.failures = 0;
                self.access_denied = false;
            }
        }
    }

    fn tick(&mut self, now: Instant) {
        if self.wanted.is_none() || self.invalid_id {
            return;
        }
        if self.link.is_none() {
            if self.retry_at.is_some_and(|at| at > now) {
                return;
            }
            self.connect(now);
        }
        if self.link.is_none() {
            return;
        }
        if let Some(trigger) = self.dirty {
            let at = self.limiter.next_allowed(trigger, now);
            if at <= now {
                self.send_activity(now);
            } else {
                self.send_at = Some(at);
            }
        }
        if self.link.is_some() && now >= self.next_health {
            self.check_health(now);
        }
    }

    fn connect(&mut self, now: Instant) {
        let Some(wanted) = &self.wanted else {
            return;
        };
        let opened = self
            .connector
            .connect()
            .map_err(Error::Io)
            .and_then(|pipe| Connection::open(pipe, &wanted.client_id, self.timing.reply));
        match opened {
            Ok((connection, ready)) => {
                self.link = Some(Link {
                    connection,
                    user: ready.account.map(Box::new),
                    sent: None,
                });
                self.failures = 0;
                self.retry_at = None;
                self.access_denied = false;
                // A new session starts empty, so the activity goes out again.
                self.dirty = Some(Trigger::User);
                self.next_health = now + self.timing.health;
            }
            Err(Error::Closed {
                code: CLOSE_INVALID_CLIENT_ID,
                ..
            }) => {
                self.invalid_id = true;
                self.retry_at = None;
            }
            Err(err) => {
                let kind = match &err {
                    Error::Io(io) => Some(io.kind()),
                    _ => None,
                };
                self.access_denied = kind == Some(io::ErrorKind::PermissionDenied);
                if kind != Some(io::ErrorKind::NotFound) {
                    eprintln!("PresenceDeck: Discord connection failed: {err}");
                }
                self.schedule_retry(now);
            }
        }
    }

    fn send_activity(&mut self, now: Instant) {
        let (Some(link), Some(wanted)) = (&mut self.link, &self.wanted) else {
            return;
        };
        self.limiter.record(now);
        match link
            .connection
            .set_activity(self.pid, Some(&wanted.activity))
        {
            Ok(result) => {
                link.sent = Some(wanted.activity.clone());
                self.rejected = result.err();
                self.dirty = None;
                self.send_at = None;
                self.next_health = now + self.timing.health;
            }
            Err(err) => self.lost(now, &err),
        }
    }

    fn check_health(&mut self, now: Instant) {
        let Some(link) = &mut self.link else {
            return;
        };
        match link.connection.poll() {
            Ok(()) => self.next_health = now + self.timing.health,
            Err(err) => self.lost(now, &err),
        }
    }

    /// The connection broke, most likely because Discord quit or restarted.
    fn lost(&mut self, now: Instant, err: &Error) {
        eprintln!("PresenceDeck: Discord connection lost: {err}");
        self.link = None;
        self.send_at = None;
        self.rejected = None;
        self.dirty = Some(Trigger::User);
        self.failures = 0;
        self.schedule_retry(now);
    }

    fn schedule_retry(&mut self, now: Instant) {
        let last = self.timing.backoff.len() - 1;
        let delay = self.timing.backoff[self.failures.min(last)];
        self.failures += 1;
        self.retry_at = Some(now + delay);
    }

    fn disconnect(&mut self) {
        if let Some(link) = self.link.take() {
            link.connection.close();
        }
        self.send_at = None;
        self.rejected = None;
    }

    fn status(&self, now: Instant) -> Status {
        if self.wanted.is_none() {
            return Status::Off;
        }
        if self.invalid_id {
            return Status::InvalidClientId;
        }
        match &self.link {
            Some(link) => Status::Connected {
                user: link.user.clone(),
                pending_in: self
                    .send_at
                    .filter(|_| self.dirty.is_some())
                    .map(|at| whole_seconds(at.saturating_duration_since(now))),
                rejected: self.rejected.clone(),
            },
            None => Status::Waiting {
                retry_in: self
                    .retry_at
                    .map_or(0, |at| whole_seconds(at.saturating_duration_since(now))),
                access_denied: self.access_denied,
            },
        }
    }

    fn publish(&mut self) {
        let status = self.status(Instant::now());
        if status == self.published {
            return;
        }
        *lock(&self.shared) = status.clone();
        (self.on_change)(&status);
        self.published = status;
    }
}

#[cfg(test)]
mod tests {
    use super::activity::Activity;
    use super::connection::fake;
    use super::*;

    const ID: &str = "1234567890123456789";

    fn fast() -> Timing {
        let ms = Duration::from_millis;
        Timing {
            backoff: [ms(20), ms(40), ms(80), ms(150)],
            health: ms(20),
            reply: ms(500),
        }
    }

    fn start(discord: &fake::Discord) -> Discord {
        let started = Discord::spawn(Box::new(discord.clone()), fast(), Box::new(|_| {}));
        match started {
            Ok(handle) => handle,
            Err(err) => panic!("thread did not start: {err}"),
        }
    }

    fn request(details: &str) -> Request {
        Request {
            client_id: ID.into(),
            activity: Activity {
                details: details.into(),
                ..Activity::default()
            },
        }
    }

    /// Waits up to two seconds for the condition.
    fn eventually(what: &str, mut condition: impl FnMut() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(2);
        while !condition() {
            assert!(Instant::now() < deadline, "timed out waiting for {what}");
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn connected(status: &Status) -> bool {
        matches!(
            status,
            Status::Connected {
                pending_in: None,
                rejected: None,
                ..
            }
        )
    }

    #[test]
    fn shared_client_id_is_valid() {
        let shared = Request {
            client_id: SHARED_CLIENT_ID.into(),
            ..Request::default()
        };
        assert!(shared.validate().is_empty());
    }

    #[test]
    fn idle_core_does_not_connect() {
        let fake = fake::Discord::default();
        let discord = start(&fake);
        thread::sleep(Duration::from_millis(100));
        assert_eq!(discord.status(), Status::Off);
        assert_eq!(fake.state().connections, 0);
    }

    #[test]
    fn invalid_request_is_refused() {
        let fake = fake::Discord::default();
        let discord = start(&fake);
        let mut bad = request("x");
        bad.client_id = "abc".into();
        let errors = discord.apply(&bad).err().unwrap_or_default();
        let fields: Vec<_> = errors.iter().map(|e| e.field.as_str()).collect();
        assert_eq!(fields, ["clientId", "details"]);
        thread::sleep(Duration::from_millis(50));
        assert_eq!(fake.state().connections, 0);
    }

    #[test]
    fn probe_finds_discord_and_its_account_without_an_activity() {
        let mut fake = fake::Discord::default();
        let found = probe_with(&mut fake, Duration::from_millis(500));
        let Probe::Found { account } = found else {
            panic!("expected Discord, got {found:?}");
        };
        assert_eq!(account.map(|a| a.username).as_deref(), Some("bush"));
        assert!(fake.state().activities.is_empty());

        fake.quit();
        assert_eq!(
            probe_with(&mut fake, Duration::from_millis(500)),
            Probe::NotRunning
        );
    }

    #[test]
    fn shows_activity_and_reports_the_user() {
        let fake = fake::Discord::default();
        let discord = start(&fake);
        assert!(discord.apply(&request("Hello")).is_ok());
        eventually("connection", || connected(&discord.status()));
        assert_eq!(
            discord.status(),
            Status::Connected {
                user: Some(Box::new(Account {
                    id: "1".into(),
                    username: "bush".into(),
                    display_name: Some("Bush".into()),
                    ..Account::default()
                })),
                pending_in: None,
                rejected: None
            }
        );
        let state = fake.state();
        assert_eq!(state.activities.len(), 1);
        assert_eq!(
            state.activities[0].as_ref().map(|a| a["details"].clone()),
            Some(Value::from("Hello"))
        );
    }

    #[test]
    fn waits_for_discord_and_connects_when_it_starts() {
        let fake = fake::Discord::default();
        fake.quit();
        let discord = start(&fake);
        assert!(discord.apply(&request("Hello")).is_ok());
        eventually("waiting", || {
            matches!(
                discord.status(),
                Status::Waiting {
                    access_denied: false,
                    ..
                }
            )
        });
        fake.start();
        eventually("connection", || connected(&discord.status()));
        assert_eq!(fake.state().activities.len(), 1);
    }

    #[test]
    fn shows_activity_again_after_discord_restarts() {
        let fake = fake::Discord::default();
        let discord = start(&fake);
        assert!(discord.apply(&request("Hello")).is_ok());
        eventually("connection", || connected(&discord.status()));

        fake.quit();
        eventually("lost connection", || {
            matches!(discord.status(), Status::Waiting { .. })
        });
        fake.start();
        eventually("reconnection", || connected(&discord.status()));
        let state = fake.state();
        assert_eq!(state.connections, 2);
        assert_eq!(state.activities.len(), 2);
        assert_eq!(state.activities[0], state.activities[1]);
    }

    #[test]
    fn unknown_client_id_stops_retrying() {
        let fake = fake::Discord::default();
        fake.state().known_ids = vec!["99999999999999999".into()];
        let discord = start(&fake);
        assert!(discord.apply(&request("Hello")).is_ok());
        eventually("invalid id", || discord.status() == Status::InvalidClientId);
        thread::sleep(Duration::from_millis(300));
        assert_eq!(fake.state().connections, 1);

        // A fixed app on the Developer Portal: applying again tries again.
        fake.state().known_ids.clear();
        assert!(discord.apply(&request("Hello")).is_ok());
        eventually("connection", || connected(&discord.status()));
    }

    #[test]
    fn rejected_activity_is_reported() {
        let fake = fake::Discord::default();
        fake.state().reject = Some("child \"activity\" fails".into());
        let discord = start(&fake);
        assert!(discord.apply(&request("Hello")).is_ok());
        eventually("rejection", || {
            matches!(
                discord.status(),
                Status::Connected {
                    rejected: Some(_),
                    ..
                }
            )
        });
    }

    #[test]
    fn same_activity_is_not_sent_twice() {
        let fake = fake::Discord::default();
        let discord = start(&fake);
        assert!(discord.apply(&request("Hello")).is_ok());
        eventually("connection", || connected(&discord.status()));
        assert!(discord.apply(&request("Hello")).is_ok());
        thread::sleep(Duration::from_millis(100));
        assert_eq!(fake.state().activities.len(), 1);
    }

    #[test]
    fn sixth_update_in_20_seconds_waits() {
        let fake = fake::Discord::default();
        let discord = start(&fake);
        for i in 1..=5 {
            assert!(discord.apply(&request(&format!("Text {i}"))).is_ok());
            eventually("update", || fake.state().activities.len() == i);
        }
        assert!(discord.apply(&request("Text 6")).is_ok());
        eventually(
            "delay",
            || matches!(discord.status(), Status::Connected { pending_in: Some(s), .. } if (1..=20).contains(&s)),
        );
        assert_eq!(fake.state().activities.len(), 5);
    }

    fn pending(status: &Status) -> bool {
        matches!(
            status,
            Status::Connected {
                pending_in: Some(_),
                ..
            }
        )
    }

    #[test]
    fn edit_right_after_an_update_waits_15_seconds() {
        let fake = fake::Discord::default();
        let discord = start(&fake);
        assert!(discord.apply(&request("Hello")).is_ok());
        eventually("connection", || connected(&discord.status()));
        assert!(discord.update(&request("Hello again")).is_ok());
        eventually(
            "delay",
            || matches!(discord.status(), Status::Connected { pending_in: Some(s), .. } if (1..=15).contains(&s)),
        );
        assert_eq!(fake.state().activities.len(), 1);
    }

    #[test]
    fn send_now_skips_the_wait() {
        let fake = fake::Discord::default();
        let discord = start(&fake);
        assert!(discord.apply(&request("Hello")).is_ok());
        eventually("connection", || connected(&discord.status()));
        assert!(discord.update(&request("Edited")).is_ok());
        eventually("delay", || pending(&discord.status()));
        assert!(discord.apply(&request("Edited")).is_ok());
        eventually("second update", || fake.state().activities.len() == 2);
        eventually("nothing pending", || connected(&discord.status()));
    }

    #[test]
    fn going_back_to_the_shown_activity_cancels_the_wait() {
        let fake = fake::Discord::default();
        let discord = start(&fake);
        assert!(discord.apply(&request("Hello")).is_ok());
        eventually("connection", || connected(&discord.status()));
        assert!(discord.update(&request("Edited")).is_ok());
        eventually("delay", || pending(&discord.status()));
        assert!(discord.update(&request("Hello")).is_ok());
        eventually("nothing pending", || connected(&discord.status()));
        thread::sleep(Duration::from_millis(100));
        assert_eq!(fake.state().activities.len(), 1);
    }

    #[test]
    fn stop_closes_the_connection() {
        let fake = fake::Discord::default();
        let discord = start(&fake);
        assert!(discord.apply(&request("Hello")).is_ok());
        eventually("connection", || connected(&discord.status()));
        discord.stop();
        eventually("off", || discord.status() == Status::Off);
        assert!(fake.state().closed);
    }

    #[test]
    fn new_client_id_opens_a_new_session() {
        let fake = fake::Discord::default();
        let discord = start(&fake);
        assert!(discord.apply(&request("Hello")).is_ok());
        eventually("connection", || connected(&discord.status()));
        let mut other = request("Hello");
        other.client_id = "98765432109876543".into();
        assert!(discord.apply(&other).is_ok());
        // The status stays "connected" across the switch, so wait for the
        // activity of the second session itself.
        eventually("second session", || fake.state().activities.len() == 2);
        assert_eq!(fake.state().connections, 2);
        assert!(connected(&discord.status()));
    }

    #[test]
    fn retry_delays_grow_to_15_seconds() {
        let fake = fake::Discord::default();
        let (_commands, queue) = mpsc::channel();
        let mut worker = Worker::new(
            queue,
            Box::new(fake),
            TIMING,
            Arc::new(Mutex::new(Status::Off)),
            Box::new(|_| {}),
        );
        let now = Instant::now();
        let delays: Vec<u64> = (0..6)
            .map(|_| {
                worker.schedule_retry(now);
                worker.retry_at.map_or(0, |at| (at - now).as_secs())
            })
            .collect();
        assert_eq!(delays, [2, 4, 8, 15, 15, 15]);
    }
}
