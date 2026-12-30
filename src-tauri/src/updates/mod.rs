//! App updates: looks for a newer release on GitHub, downloads it and
//! installs it.
//!
//! The only request is for the release data (`latest.json`) of the latest
//! release, and later for the package itself; nothing about the user is
//! sent. Every package is signed. The updater refuses one that does not
//! match the key in `tauri.conf.json`, or that was signed for another
//! version than the release data claims.

mod pending;

use std::io;
use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::async_runtime::{JoinHandle, spawn, spawn_blocking};
use tauri::utils::config::BundleType;
use tauri::utils::platform::bundle_type;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Error, Update, Updater, UpdaterExt};

use self::pending::Pending;
use crate::i18n::Locale;
use crate::profiles::AfterUpdate;
use crate::state::{Core, now_ms};
use crate::{tray, window};

/// Event the windows listen to for changes of the update state.
const UPDATES_EVENT: &str = "updates";

/// The first check waits until the start of the app is over.
const FIRST_CHECK: Duration = Duration::from_secs(10);
/// How often the schedule looks at the clock. The computer may sleep in
/// between, so the time of the next check is a clock time, not a pause.
const TICK: Duration = Duration::from_secs(15 * 60);
const DAY_MS: u64 = 24 * 60 * 60 * 1000;
const HOUR_MS: u64 = 60 * 60 * 1000;

const CHECK_TIMEOUT: Duration = Duration::from_secs(30);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
/// A download fails after this long without a single byte.
const STALL_TIMEOUT: Duration = Duration::from_secs(60);
const PROGRESS_EVERY: Duration = Duration::from_millis(150);

/// Longest list of changes the window shows.
const NOTES_MAX: usize = 2000;

/// How this copy of the app takes an update.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Method {
    /// Replaces itself without questions.
    Direct,
    /// A deb or rpm package: the system asks for the password.
    Package,
    /// Built from source or packed by someone else: only tells about a new
    /// version.
    Manual,
}

impl Method {
    fn of(bundle: Option<BundleType>) -> Self {
        match bundle {
            Some(BundleType::Nsis | BundleType::App | BundleType::AppImage) => Self::Direct,
            Some(BundleType::Deb | BundleType::Rpm) => Self::Package,
            _ => Self::Manual,
        }
    }

    fn current() -> Self {
        Self::of(bundle_type())
    }
}

/// What the updater was doing when it failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Step {
    Check,
    Download,
    Install,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Reason {
    /// GitHub did not answer.
    Offline,
    /// GitHub has no release data.
    NoRelease,
    /// The release has no package for this system.
    NoPackage,
    /// The package is not signed with our key, or not for this version.
    Signature,
    /// The user did not give the password.
    Denied,
    Other,
}

impl Reason {
    fn of(err: &Error) -> Self {
        match err {
            Error::Reqwest(_) | Error::Network(_) => Self::Offline,
            Error::ReleaseNotFound => Self::NoRelease,
            Error::TargetNotFound(_) | Error::TargetsNotFound(_) => Self::NoPackage,
            Error::Minisign(_)
            | Error::Base64(_)
            | Error::SignatureUtf8(_)
            | Error::SignedVersionMismatch { .. }
            | Error::MissingSignedVersion => Self::Signature,
            Error::AuthenticationFailed => Self::Denied,
            _ => Self::Other,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum Phase {
    /// Nothing was checked since the start.
    Idle,
    Checking,
    /// This is the latest version.
    Latest,
    Available,
    Downloading {
        received: u64,
        total: Option<u64>,
        /// Installs and restarts right after, as the user asked. Otherwise
        /// the package waits for the next start.
        restart: bool,
    },
    Installing,
    Failed {
        step: Step,
        reason: Reason,
    },
}

impl Phase {
    /// Whether a check or a download is running.
    fn busy(self) -> bool {
        matches!(
            self,
            Self::Checking | Self::Downloading { .. } | Self::Installing
        )
    }
}

/// What the windows show about updates.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    #[serde(flatten)]
    phase: Phase,
    method: Method,
    /// The newer version, if one is known.
    version: Option<String>,
    /// Its changes, one per line, in the language of the interface.
    notes: Vec<String>,
    /// The package is downloaded and its signature is right.
    ready: bool,
    /// When GitHub last answered, in milliseconds.
    checked_at: Option<u64>,
    /// Remind of the new version outside the settings.
    remind: bool,
}

struct Found {
    update: Update,
    /// Downloaded, checked and waiting on the disk.
    ready: bool,
}

struct State {
    phase: Phase,
    found: Option<Found>,
    checked_at: Option<u64>,
    /// Clock time of the next scheduled check.
    next_check: u64,
    /// The version the user answered with «Later», until the next start.
    snoozed: Option<String>,
    download: Option<JoinHandle<()>>,
}

pub struct Updates {
    state: Mutex<State>,
    pending: Pending,
}

impl Updates {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            state: Mutex::new(State {
                phase: Phase::Idle,
                found: None,
                checked_at: None,
                next_check: 0,
                snoozed: None,
                download: None,
            }),
            pending: Pending::new(data_dir),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        match self.state.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    pub fn view(&self, locale: Locale) -> View {
        let state = self.state();
        let update = state.found.as_ref().map(|found| &found.update);
        View {
            phase: state.phase,
            method: Method::current(),
            version: update.map(|update| update.version.clone()),
            notes: update.map_or_else(Vec::new, |update| {
                notes(&update.raw_json, update.body.as_deref(), locale)
            }),
            ready: state.found.as_ref().is_some_and(|found| found.ready),
            checked_at: state.checked_at,
            remind: state.reminder().is_some(),
        }
    }

    /// The version the tray reminds of.
    pub fn reminder(&self) -> Option<String> {
        self.state().reminder().map(str::to_owned)
    }

    /// Drops a package downloaded in advance.
    fn forget_package(&self) -> io::Result<()> {
        if let Some(found) = &mut self.state().found {
            found.ready = false;
        }
        self.pending.clear()
    }
}

impl State {
    fn reminder(&self) -> Option<&str> {
        let version = self.found.as_ref()?.update.version.as_str();
        (self.snoozed.as_deref() != Some(version)).then_some(version)
    }
}

/// Shows the update state in the windows and in the tray.
fn changed(app: &AppHandle) {
    let (Some(core), Some(updates)) = (app.try_state::<Core>(), app.try_state::<Updates>()) else {
        return;
    };
    if let Err(err) = app.emit(UPDATES_EVENT, updates.view(core.locale())) {
        eprintln!("PresenceDeck: {err}");
    }
}

fn set_phase(app: &AppHandle, phase: Phase) {
    app.state::<Updates>().state().phase = phase;
    changed(app);
}

/// The next phase of a running download. Returns false if the user stopped
/// it in the meantime.
fn advance(app: &AppHandle, phase: Phase) -> bool {
    {
        let updates = app.state::<Updates>();
        let mut state = updates.state();
        if !matches!(state.phase, Phase::Downloading { .. }) {
            return false;
        }
        state.phase = phase;
    }
    changed(app);
    true
}

fn fail(app: &AppHandle, step: Step, err: &Error) {
    eprintln!("PresenceDeck: update failed: {err}");
    let reason = Reason::of(err);
    set_phase(app, Phase::Failed { step, reason });
}

fn updater(app: &AppHandle) -> Result<Updater, Error> {
    app.updater_builder()
        .timeout(CHECK_TIMEOUT)
        .configure_client(|client| {
            client
                .connect_timeout(CONNECT_TIMEOUT)
                .read_timeout(STALL_TIMEOUT)
        })
        .build()
}

/// Checks after the start and then once a day, while the setting is on.
pub fn schedule(app: AppHandle) -> io::Result<()> {
    thread::Builder::new()
        .name("updates".into())
        .spawn(move || {
            thread::sleep(FIRST_CHECK);
            loop {
                let wanted = app.state::<Core>().deck().preferences().check_updates;
                let due = now_ms() >= app.state::<Updates>().state().next_check;
                if wanted && due {
                    check(&app);
                }
                thread::sleep(TICK);
            }
        })
        .map(drop)
}

/// The clock time of the check after one at `now`: the next day, or in an
/// hour if GitHub could not be reached.
fn next_check(now: u64, answered: bool) -> u64 {
    now.saturating_add(if answered { DAY_MS } else { HOUR_MS })
}

/// Looks for a newer version, unless the updater is busy.
pub fn check(app: &AppHandle) {
    {
        let updates = app.state::<Updates>();
        let mut state = updates.state();
        if state.phase.busy() {
            return;
        }
        state.phase = Phase::Checking;
        // Also when the check never ends, for example at a restart.
        state.next_check = next_check(now_ms(), false);
    }
    changed(app);
    let app = app.clone();
    spawn(async move {
        let result = match updater(&app) {
            Ok(updater) => updater.check().await,
            Err(err) => Err(err),
        };
        checked(&app, result);
    });
}

fn checked(app: &AppHandle, result: Result<Option<Update>, Error>) {
    let now = now_ms();
    let update = match result {
        Ok(update) => update,
        Err(err) => return fail(app, Step::Check, &err),
    };
    let found = {
        let updates = app.state::<Updates>();
        let mut state = updates.state();
        state.checked_at = Some(now);
        state.next_check = next_check(now, true);
        state.phase = match update {
            Some(_) => Phase::Available,
            None => Phase::Latest,
        };
        let ready = |version: &str| {
            state
                .found
                .as_ref()
                .is_some_and(|old| old.ready && old.update.version == version)
        };
        state.found = update.map(|update| Found {
            ready: ready(&update.version),
            update,
        });
        state.found.as_ref().map(|found| found.ready)
    };
    changed(app);
    tray::show_update(app);
    if found == Some(false) {
        prefetch(app);
    }
}

/// Downloads the known version for the next start, if the user wants that.
/// A version that failed to install is left to the user.
pub fn prefetch(app: &AppHandle) {
    if Method::current() != Method::Direct {
        return;
    }
    let (wanted, tried) = {
        let core = app.state::<Core>();
        let deck = core.deck();
        (
            deck.preferences().prefetch_updates,
            deck.last_update().map(|last| last.to.clone()),
        )
    };
    let version = {
        let updates = app.state::<Updates>();
        let state = updates.state();
        state
            .found
            .as_ref()
            .filter(|found| !found.ready)
            .map(|found| found.update.version.clone())
    };
    if wanted && version.is_some() && version != tried {
        download(app, false);
    }
}

/// Drops the package for the next start, also one on its way.
pub fn stop_prefetch(app: &AppHandle) {
    let phase = app.state::<Updates>().state().phase;
    if matches!(phase, Phase::Downloading { restart: false, .. }) {
        cancel(app);
    }
    forget_package(app);
    changed(app);
}

/// The user's «Update and restart».
pub fn install(app: &AppHandle) {
    if Method::current() == Method::Manual {
        return;
    }
    let ready = {
        let updates = app.state::<Updates>();
        let mut state = updates.state();
        if state.phase.busy() {
            return;
        }
        let ready = state
            .found
            .as_ref()
            .filter(|found| found.ready)
            .map(|found| found.update.clone());
        if ready.is_some() {
            state.phase = Phase::Installing;
        }
        ready
    };
    let package = app.state::<Updates>().pending.package();
    match (ready, package) {
        (Some(update), Ok(package)) => {
            let app = app.clone();
            spawn(async move {
                let after = after_update(&app, &update);
                // The package on the disk has done its job.
                forget_package(&app);
                if let Err(err) = apply(&app, update, package, after).await {
                    fail(&app, Step::Install, &err);
                }
            });
        }
        (ready, _) => {
            // Not downloaded yet, or somebody removed the file.
            if ready.is_some() {
                app.state::<Updates>().state().phase = Phase::Available;
            }
            download(app, true);
        }
    }
}

fn forget_package(app: &AppHandle) {
    if let Err(err) = app.state::<Updates>().forget_package() {
        eprintln!("PresenceDeck: downloaded update not removed: {err}");
    }
}

/// What to bring back after the update the user asked for.
fn after_update(app: &AppHandle, update: &Update) -> AfterUpdate {
    AfterUpdate {
        to: update.version.clone(),
        live: app.state::<Core>().deck().live_id().is_some(),
        window: app.get_webview_window(window::MAIN).is_some(),
        done: false,
    }
}

/// Downloads the known version, then installs it or keeps it for the next
/// start.
fn download(app: &AppHandle, restart: bool) {
    let updates = app.state::<Updates>();
    let mut state = updates.state();
    if state.phase.busy() {
        return;
    }
    let Some(update) = state.found.as_ref().map(|found| found.update.clone()) else {
        return;
    };
    state.phase = Phase::Downloading {
        received: 0,
        total: None,
        restart,
    };
    let task = app.clone();
    // Stored under the same lock, so «Cancel» always finds the task.
    state.download = Some(spawn(async move {
        changed(&task);
        run_download(&task, update, restart).await;
    }));
}

async fn run_download(app: &AppHandle, update: Update, restart: bool) {
    let mut received = 0u64;
    let mut shown = Instant::now();
    let result = update
        .download(
            |chunk, total| {
                received = received.saturating_add(chunk as u64);
                if shown.elapsed() >= PROGRESS_EVERY {
                    shown = Instant::now();
                    advance(
                        app,
                        Phase::Downloading {
                            received,
                            total,
                            restart,
                        },
                    );
                }
            },
            || {},
        )
        .await;
    let package = match result {
        Ok(package) => package,
        Err(err) if restart => return fail(app, Step::Download, &err),
        Err(err) => {
            // Nobody waits for this one: the version stays on offer, and
            // the user learns the reason when asking for it.
            eprintln!("PresenceDeck: update not downloaded in advance: {err}");
            advance(app, Phase::Available);
            return;
        }
    };
    if restart {
        if !advance(app, Phase::Installing) {
            return;
        }
        let after = after_update(app, &update);
        if let Err(err) = apply(app, update, package, after).await {
            fail(app, Step::Install, &err);
        }
        return;
    }
    let updates = app.state::<Updates>();
    let saved = updates.pending.save(&update.raw_json, &package);
    match saved {
        Ok(()) => {
            if let Some(found) = &mut updates.state().found {
                found.ready = found.update.version == update.version;
            }
        }
        Err(err) => eprintln!("PresenceDeck: update not kept for the next start: {err}"),
    }
    advance(app, Phase::Available);
}

/// Stops a download.
pub fn cancel(app: &AppHandle) {
    {
        let updates = app.state::<Updates>();
        let mut state = updates.state();
        if !matches!(state.phase, Phase::Downloading { .. }) {
            return;
        }
        if let Some(task) = state.download.take() {
            task.abort();
        }
        state.phase = Phase::Available;
    }
    changed(app);
}

/// «Later»: no reminders of this version until the next start.
pub fn snooze(app: &AppHandle) {
    {
        let updates = app.state::<Updates>();
        let mut state = updates.state();
        state.snoozed = state
            .found
            .as_ref()
            .map(|found| found.update.version.clone());
    }
    changed(app);
    tray::show_update(app);
}

/// Installs a package and restarts the app. On Windows the installer closes
/// and starts it, so a success never returns there.
async fn apply(
    app: &AppHandle,
    update: Update,
    package: Vec<u8>,
    after: AfterUpdate,
) -> Result<(), Error> {
    let remember = |after: AfterUpdate| {
        if let Err(err) = app.state::<Core>().deck().set_last_update(after) {
            eprintln!("PresenceDeck: state before the update not saved: {err}");
        }
    };
    remember(after.clone());
    let result = spawn_blocking(move || update.install(package))
        .await
        .unwrap_or_else(|err| Err(Error::Tauri(err)));
    match result {
        Ok(()) => {
            app.request_restart();
            Ok(())
        }
        Err(err) => {
            // The app goes on, so there is nothing to bring back.
            remember(AfterUpdate {
                done: true,
                ..after
            });
            Err(err)
        }
    }
}

/// The package downloaded in advance, if it should go in at this start.
pub fn at_start(app: &AppHandle) -> Option<(Update, Vec<u8>)> {
    let (release, package) = app.state::<Updates>().pending.take()?;
    let (wanted, tried) = {
        let core = app.state::<Core>();
        let deck = core.deck();
        (
            deck.preferences().prefetch_updates,
            deck.last_update().map(|last| last.to.clone()),
        )
    };
    if !wanted || Method::current() != Method::Direct {
        return None;
    }
    let checked = updater(app)
        .and_then(|updater| updater.restore_update(release))
        .and_then(|update| match update {
            // Tried once already, and this is still the old version.
            Some(update) if Some(&update.version) != tried.as_ref() => {
                update.verify(&package).map(|()| Some(update))
            }
            _ => Ok(None),
        });
    match checked {
        Ok(update) => update.map(|update| (update, package)),
        Err(err) => {
            eprintln!("PresenceDeck: downloaded update refused: {err}");
            None
        }
    }
}

/// Installs the package of [`at_start`]. `window` tells whether this start
/// opens the window; `otherwise` runs if the update does not go in.
pub fn install_at_start(
    app: &AppHandle,
    (update, package): (Update, Vec<u8>),
    window: bool,
    otherwise: impl FnOnce(&AppHandle) + Send + 'static,
) {
    app.state::<Updates>().state().phase = Phase::Installing;
    let app = app.clone();
    spawn(async move {
        let after = AfterUpdate {
            to: update.version.clone(),
            // The setting decides, as at any other start.
            live: false,
            window,
            done: false,
        };
        if let Err(err) = apply(&app, update, package, after).await {
            fail(&app, Step::Install, &err);
            otherwise(&app);
        }
    });
}

/// The changes of a release, one per line, without list marks. Our releases
/// carry them per language in `changes`; `notes` is the common field.
fn notes(release: &serde_json::Value, body: Option<&str>, locale: Locale) -> Vec<String> {
    let key = match locale {
        Locale::Ru => "ru",
        Locale::En => "en",
    };
    let text = release["changes"][key]
        .as_str()
        .or(body)
        .unwrap_or_default();
    let text: String = text.chars().take(NOTES_MAX).collect();
    text.lines()
        .map(|line| line.trim().trim_start_matches(['-', '*', '#']).trim())
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_our_packages_install_themselves() {
        assert_eq!(Method::of(Some(BundleType::Nsis)), Method::Direct);
        assert_eq!(Method::of(Some(BundleType::App)), Method::Direct);
        assert_eq!(Method::of(Some(BundleType::AppImage)), Method::Direct);
        assert_eq!(Method::of(Some(BundleType::Deb)), Method::Package);
        assert_eq!(Method::of(Some(BundleType::Rpm)), Method::Package);
        assert_eq!(Method::of(None), Method::Manual);
    }

    #[test]
    fn next_check_is_tomorrow_or_in_an_hour() {
        assert_eq!(next_check(1000, true), 1000 + DAY_MS);
        assert_eq!(next_check(1000, false), 1000 + HOUR_MS);
        assert_eq!(next_check(u64::MAX, true), u64::MAX);
    }

    #[test]
    fn a_check_does_not_start_over_a_running_one() {
        assert!(Phase::Checking.busy());
        assert!(Phase::Installing.busy());
        assert!(
            Phase::Downloading {
                received: 0,
                total: None,
                restart: true
            }
            .busy()
        );
        assert!(!Phase::Available.busy());
        assert!(
            !Phase::Failed {
                step: Step::Check,
                reason: Reason::Offline
            }
            .busy()
        );
    }

    #[test]
    fn a_wrong_signature_is_named() {
        assert_eq!(Reason::of(&Error::MissingSignedVersion), Reason::Signature);
        assert_eq!(
            Reason::of(&Error::SignedVersionMismatch {
                signed: "1.0.0".into(),
                announced: "1.0.1".into()
            }),
            Reason::Signature
        );
        assert_eq!(Reason::of(&Error::ReleaseNotFound), Reason::NoRelease);
        assert_eq!(
            Reason::of(&Error::TargetNotFound("windows-x86".into())),
            Reason::NoPackage
        );
        assert_eq!(Reason::of(&Error::InvalidUpdaterFormat), Reason::Other);
    }

    #[test]
    fn notes_follow_the_language() {
        let release = json!({
            "changes": {
                "ru": "- Первое.\n- Второе.\n",
                "en": "- First.\n\n- Second."
            }
        });
        assert_eq!(notes(&release, None, Locale::Ru), ["Первое.", "Второе."]);
        assert_eq!(
            notes(&release, Some("other"), Locale::En),
            ["First.", "Second."]
        );
    }

    #[test]
    fn notes_fall_back_to_the_common_field() {
        let body = Some("## Changes\n* One\nTwo");
        assert_eq!(
            notes(&json!({}), body, Locale::Ru),
            ["Changes", "One", "Two"]
        );
        assert!(notes(&json!({"changes": 5}), None, Locale::En).is_empty());
    }

    #[test]
    fn long_notes_are_cut() {
        let body = "ы".repeat(NOTES_MAX * 2);
        let lines = notes(&json!({}), Some(&body), Locale::En);
        assert_eq!(lines.concat().chars().count(), NOTES_MAX);
    }

    #[test]
    fn view_keeps_the_phase_flat() {
        let view = View {
            phase: Phase::Failed {
                step: Step::Check,
                reason: Reason::NoRelease,
            },
            method: Method::Direct,
            version: None,
            notes: Vec::new(),
            ready: false,
            checked_at: None,
            remind: false,
        };
        let json = serde_json::to_value(view).unwrap_or_default();
        assert_eq!(json["state"], "failed");
        assert_eq!(json["step"], "check");
        assert_eq!(json["reason"], "noRelease");
        assert_eq!(json["checkedAt"], serde_json::Value::Null);
    }
}
