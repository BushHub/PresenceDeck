//! The deck: the saved profiles and which one is on air.
//!
//! The deck decides what Discord should show and returns it as a [`ToDiscord`];
//! the caller passes that on to the Discord thread. So the deck itself never
//! waits and is easy to test.

use std::io;
use std::path::PathBuf;

use serde::Serialize;

use super::Profile;
use super::store::{AfterUpdate, Preferences, Store, Theme};
use crate::discord::{Account, FieldError, Request};

/// What Discord should do after a change.
#[derive(Debug, PartialEq, Eq)]
pub enum ToDiscord {
    Nothing,
    /// The user asked for it: send at once.
    Now(Request),
    /// An edit of the profile on air: send within the 15 second limit.
    Later(Request),
    Stop,
}

/// The profile on air.
struct Live {
    id: String,
    /// When it went on air, in milliseconds.
    on: u64,
    /// The version Discord showed before edits that still wait to go out.
    /// "Cancel" brings it back.
    base: Option<Profile>,
    /// Details typed in the tray panel. They replace the profile's details
    /// in Discord until another profile goes on air or the profile's own
    /// details are edited. The profile itself does not change.
    details: Option<String>,
}

/// What the window shows.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeckState {
    pub profiles: Vec<Profile>,
    pub live: Option<LiveState>,
    /// The profile the on/off switch puts on air: the one on air, else the
    /// one on air last, else the first one.
    pub resume: Option<String>,
    /// When PresenceDeck started, in milliseconds.
    pub launched: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveState {
    pub id: String,
    pub on: u64,
    /// Details typed in the tray panel, shown instead of the profile's.
    pub details: Option<String>,
}

#[derive(Serialize)]
pub struct Created {
    pub state: DeckState,
    pub id: String,
}

#[derive(Serialize)]
pub struct Saved {
    pub state: DeckState,
    pub errors: Vec<FieldError>,
}

pub struct Deck {
    store: Store,
    live: Option<Live>,
    /// The profile that was on air last in this run.
    last: Option<String>,
    launched: u64,
}

impl Deck {
    /// Opens the profiles in `dir`. With no profiles yet, saves `first`.
    pub fn open(dir: PathBuf, first: Profile, launched: u64) -> io::Result<Self> {
        let mut store = Store::open(dir)?;
        if store.profiles().is_empty() {
            store.insert(first, None)?;
        }
        Ok(Self {
            store,
            live: None,
            last: None,
            launched,
        })
    }

    pub fn state(&self) -> DeckState {
        DeckState {
            profiles: self.store.profiles().to_vec(),
            live: self.live.as_ref().map(|live| LiveState {
                id: live.id.clone(),
                on: live.on,
                details: live.details.clone(),
            }),
            resume: self.resume_id().map(str::to_owned),
            launched: self.launched,
        }
    }

    pub fn theme(&self) -> Theme {
        self.store.theme()
    }

    #[cfg(test)]
    pub fn set_theme(&mut self, theme: Theme) -> io::Result<()> {
        self.store.set_theme(theme)
    }

    pub fn setup_done(&self) -> bool {
        self.store.setup_done()
    }

    pub fn set_setup_done(&mut self, done: bool) -> io::Result<()> {
        self.store.set_setup_done(done)
    }

    pub fn preferences(&self) -> Preferences {
        self.store.preferences()
    }

    pub fn set_preferences(&mut self, preferences: Preferences) -> io::Result<()> {
        self.store.set_preferences(preferences)
    }

    pub fn account(&self) -> Option<&Account> {
        self.store.account()
    }

    /// Remembers the account of the Discord connection. Returns whether it
    /// changed.
    pub fn set_account(&mut self, account: Account) -> io::Result<bool> {
        self.store.set_account(account)
    }

    pub fn live_id(&self) -> Option<&str> {
        self.live.as_ref().map(|live| live.id.as_str())
    }

    /// The profile the on/off switch puts on air.
    pub fn resume_id(&self) -> Option<&str> {
        self.live_id()
            .or(self.last.as_deref())
            .filter(|id| self.store.get(id).is_some())
            .or_else(|| self.store.profiles().first().map(|p| p.id.as_str()))
    }

    /// Turns the activity off, or puts the profile from [`Self::resume_id`]
    /// on air.
    pub fn toggle(&mut self, now: u64) -> Result<ToDiscord, Vec<FieldError>> {
        if self.live.is_some() {
            return Ok(self.stop());
        }
        match self.resume_id().map(str::to_owned) {
            Some(id) => self.go_live(&id, now),
            None => Ok(ToDiscord::Nothing),
        }
    }

    /// Shows `text` as the details of the profile on air without changing
    /// the profile. `None`, or the profile's own details, brings those back.
    pub fn quick_details(
        &mut self,
        text: Option<String>,
        now: u64,
    ) -> Result<ToDiscord, Vec<FieldError>> {
        let Some(live) = &self.live else {
            return Ok(ToDiscord::Nothing);
        };
        let Some(profile) = self.store.get(&live.id) else {
            return Ok(ToDiscord::Nothing);
        };
        let text = text
            .map(|text| text.trim().to_owned())
            .filter(|text| *text != profile.activity.details.trim());
        if let Some(text) = &text {
            let mut shown = profile.clone();
            shown.activity.details.clone_from(text);
            let errors = shown.validate(now);
            if !errors.is_empty() {
                return Err(errors);
            }
        }
        let Some(live) = self.live.as_mut() else {
            return Ok(ToDiscord::Nothing);
        };
        if live.details == text {
            return Ok(ToDiscord::Nothing);
        }
        live.details = text;
        let (id, on) = (live.id.clone(), live.on);
        Ok(self.send(&id, on, true))
    }

    /// Adds `profile` at the end of the list and returns its id.
    pub fn create(&mut self, profile: Profile) -> io::Result<String> {
        self.store.insert(profile, None)
    }

    /// Copies a profile right below it, under the title `title`.
    pub fn duplicate(&mut self, id: &str, title: String) -> io::Result<Option<String>> {
        let (Some(source), Some(index)) = (self.store.get(id), self.store.index(id)) else {
            return Ok(None);
        };
        let copy = Profile {
            title,
            ..source.clone()
        };
        self.store.insert(copy, Some(index + 1)).map(Some)
    }

    pub fn remove(&mut self, id: &str) -> io::Result<ToDiscord> {
        if !self.store.remove(id)? {
            return Ok(ToDiscord::Nothing);
        }
        if self.last.as_deref() == Some(id) {
            self.last = None;
        }
        if self.live_id() == Some(id) {
            self.live = None;
            self.remember_live();
            return Ok(ToDiscord::Stop);
        }
        Ok(ToDiscord::Nothing)
    }

    pub fn reorder(&mut self, id: &str, index: usize) -> io::Result<()> {
        self.store.reorder(id, index).map(drop)
    }

    /// Saves an edited profile, even with errors, and returns them. An edit
    /// of the profile on air goes to Discord once it has no errors.
    /// `pending` tells whether Discord still waits for an earlier edit.
    pub fn save(
        &mut self,
        profile: Profile,
        pending: bool,
        now: u64,
    ) -> io::Result<(Vec<FieldError>, ToDiscord)> {
        let errors = profile.validate(now);
        let id = profile.id.clone();
        let Some(old) = self.store.update(profile)? else {
            return Ok((errors, ToDiscord::Nothing));
        };
        let Some(live) = self.live.as_mut().filter(|live| live.id == id) else {
            return Ok((errors, ToDiscord::Nothing));
        };
        if !errors.is_empty() {
            // Discord keeps the last good version until the errors are fixed.
            return Ok((errors, ToDiscord::Nothing));
        }
        // Editing the details in the window takes back the ones typed in
        // the tray panel.
        let edited = self.store.get(&id).map(|p| &p.activity.details);
        if edited != Some(&old.activity.details) {
            live.details = None;
        }
        if !pending || live.base.is_none() {
            live.base = Some(old);
        }
        let on = live.on;
        Ok((errors, self.send(&id, on, false)))
    }

    /// Puts a profile on air from `now`, or returns what keeps it back.
    pub fn go_live(&mut self, id: &str, now: u64) -> Result<ToDiscord, Vec<FieldError>> {
        let Some(profile) = self.store.get(id) else {
            return Ok(ToDiscord::Nothing);
        };
        let errors = profile.validate(now);
        if !errors.is_empty() {
            return Err(errors);
        }
        // Going on air again keeps the timer running.
        let on = match &self.live {
            Some(live) if live.id == id => live.on,
            _ => now,
        };
        self.live = Some(Live {
            id: id.to_owned(),
            on,
            base: None,
            details: None,
        });
        self.last = Some(id.to_owned());
        self.remember_live();
        Ok(self.send(id, on, true))
    }

    pub fn stop(&mut self) -> ToDiscord {
        match self.live.take() {
            Some(_) => {
                self.remember_live();
                ToDiscord::Stop
            }
            None => ToDiscord::Nothing,
        }
    }

    /// Saves which profile is on air, for «Включать последний профиль».
    fn remember_live(&mut self) {
        let id = self.live.as_ref().map(|live| live.id.clone());
        if let Err(err) = self.store.set_live_profile(id.as_deref()) {
            eprintln!("PresenceDeck: profile on air not saved: {err}");
        }
    }

    /// The last update the app installed or tried to.
    pub fn last_update(&self) -> Option<&AfterUpdate> {
        self.store.last_update()
    }

    pub fn set_last_update(&mut self, update: AfterUpdate) -> io::Result<()> {
        self.store.set_last_update(update)
    }

    /// At start: what to bring back after an update. Returns it once.
    pub fn take_after_update(&mut self) -> Option<AfterUpdate> {
        let update = self.store.last_update().filter(|last| !last.done)?.clone();
        let done = AfterUpdate {
            done: true,
            ..update.clone()
        };
        if let Err(err) = self.store.set_last_update(done) {
            eprintln!("PresenceDeck: update not marked as done: {err}");
        }
        Some(update)
    }

    /// At start: puts the profile that was on air at the last exit back on
    /// air, if the user wants that or an update took it off air.
    pub fn restore(&mut self, now: u64, updated: bool) -> ToDiscord {
        if !updated && !self.store.preferences().restore_live {
            return ToDiscord::Nothing;
        }
        let Some(id) = self.store.live_profile().map(str::to_owned) else {
            return ToDiscord::Nothing;
        };
        self.go_live(&id, now).unwrap_or(ToDiscord::Nothing)
    }

    /// Deletes every profile and setting and starts again with `first`.
    pub fn reset(&mut self, first: Profile) -> io::Result<ToDiscord> {
        let stop = match self.live.take() {
            Some(_) => ToDiscord::Stop,
            None => ToDiscord::Nothing,
        };
        self.last = None;
        self.store.clear()?;
        self.store.insert(first, None)?;
        Ok(stop)
    }

    /// Sends waiting edits of the profile on air without waiting.
    pub fn send_now(&mut self) -> ToDiscord {
        let Some(live) = &mut self.live else {
            return ToDiscord::Nothing;
        };
        live.base = None;
        let (id, on) = (live.id.clone(), live.on);
        self.send(&id, on, true)
    }

    /// Brings back the version Discord shows, dropping edits that wait.
    pub fn revert(&mut self) -> io::Result<ToDiscord> {
        let Some(base) = self.live.as_mut().and_then(|live| live.base.take()) else {
            return Ok(ToDiscord::Nothing);
        };
        let Some(live) = &self.live else {
            return Ok(ToDiscord::Nothing);
        };
        let (id, on) = (live.id.clone(), live.on);
        if self.store.update(base)?.is_none() {
            return Ok(ToDiscord::Nothing);
        }
        Ok(self.send(&id, on, false))
    }

    fn send(&self, id: &str, on: u64, now: bool) -> ToDiscord {
        match self.store.get(id) {
            Some(profile) => {
                let mut request = profile.request(on, self.launched);
                let quick = self.live.as_ref().filter(|live| live.id == id);
                if let Some(text) = quick.and_then(|live| live.details.as_ref()) {
                    request.activity.details.clone_from(text);
                }
                if now {
                    ToDiscord::Now(request)
                } else {
                    ToDiscord::Later(request)
                }
            }
            None => ToDiscord::Nothing,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Timer;
    use super::super::store::tests::TempDir;
    use super::*;

    const NOW: u64 = 1_765_000_000_000;

    fn first() -> Profile {
        Profile {
            title: "My profile".into(),
            ..Profile::default()
        }
    }

    fn deck(dir: &TempDir) -> Deck {
        match Deck::open(dir.0.clone(), first(), NOW - 1000) {
            Ok(deck) => deck,
            Err(err) => panic!("deck does not open: {err}"),
        }
    }

    fn details(send: &ToDiscord) -> Option<&str> {
        match send {
            ToDiscord::Now(request) | ToDiscord::Later(request) => {
                Some(request.activity.details.as_str())
            }
            _ => None,
        }
    }

    fn edit(deck: &Deck, id: &str, text: &str) -> Profile {
        let mut profile = deck
            .store
            .get(id)
            .cloned()
            .unwrap_or_else(|| panic!("no profile {id}"));
        profile.activity.details = text.into();
        profile
    }

    #[test]
    fn first_start_has_one_profile() {
        let dir = TempDir::new("first");
        let deck = deck(&dir);
        let state = deck.state();
        assert_eq!(state.profiles.len(), 1);
        assert_eq!(state.profiles[0].title, "My profile");
        assert!(state.live.is_none());
        // A second start does not add another one.
        drop(deck);
        assert_eq!(self::deck(&dir).state().profiles.len(), 1);
    }

    #[test]
    fn going_live_sends_at_once_with_the_timer() -> io::Result<()> {
        let dir = TempDir::new("live");
        let mut deck = deck(&dir);
        let id = deck.state().profiles[0].id.clone();
        deck.save(edit(&deck, &id, "Coding"), false, NOW)?;
        let sent = deck.go_live(&id, NOW).unwrap_or(ToDiscord::Nothing);
        let ToDiscord::Now(request) = sent else {
            panic!("expected an immediate send, got {sent:?}");
        };
        assert_eq!(request.activity.details, "Coding");
        assert_eq!(request.activity.timestamps.start, Some(NOW));
        assert_eq!(deck.state().live.map(|l| l.id), Some(id));
        Ok(())
    }

    #[test]
    fn profile_on_air_comes_back_only_when_wanted() -> io::Result<()> {
        let dir = TempDir::new("restore");
        let mut deck = deck(&dir);
        let id = deck.state().profiles[0].id.clone();
        deck.save(edit(&deck, &id, "Coding"), false, NOW)?;
        assert!(deck.go_live(&id, NOW).is_ok());
        drop(deck);

        // Off by default.
        let mut deck = self::deck(&dir);
        assert_eq!(deck.restore(NOW, false), ToDiscord::Nothing);
        let mut preferences = deck.preferences();
        preferences.restore_live = true;
        deck.set_preferences(preferences)?;
        assert!(matches!(deck.restore(NOW, false), ToDiscord::Now(_)));
        assert_eq!(deck.state().live.map(|l| l.id), Some(id));

        // Stopped before the exit: nothing to bring back.
        deck.stop();
        drop(deck);
        assert_eq!(self::deck(&dir).restore(NOW, false), ToDiscord::Nothing);
        Ok(())
    }

    #[test]
    fn an_update_brings_the_live_profile_back_once() -> io::Result<()> {
        let dir = TempDir::new("after-update");
        let mut deck = deck(&dir);
        assert_eq!(deck.take_after_update(), None);
        let id = deck.state().profiles[0].id.clone();
        deck.save(edit(&deck, &id, "Coding"), false, NOW)?;
        assert!(deck.go_live(&id, NOW).is_ok());
        let update = AfterUpdate {
            to: "1.0.1".into(),
            live: true,
            window: true,
            done: false,
        };
        deck.set_last_update(update.clone())?;

        let mut deck = self::deck(&dir);
        assert_eq!(deck.take_after_update(), Some(update));
        // The setting is off, but the update took the profile off air.
        assert_eq!(deck.restore(NOW, false), ToDiscord::Nothing);
        assert!(matches!(deck.restore(NOW, true), ToDiscord::Now(_)));

        let mut deck = self::deck(&dir);
        assert_eq!(deck.take_after_update(), None);
        // The version stays known, so a failed one is not tried on its own.
        assert_eq!(deck.last_update().map(|u| u.to.as_str()), Some("1.0.1"));
        Ok(())
    }

    #[test]
    fn reset_stops_and_starts_over() -> io::Result<()> {
        let dir = TempDir::new("reset");
        let mut deck = deck(&dir);
        let id = deck.state().profiles[0].id.clone();
        deck.save(edit(&deck, &id, "Coding"), false, NOW)?;
        assert!(deck.go_live(&id, NOW).is_ok());
        deck.set_theme(Theme::Dark)?;
        let fresh = Profile {
            title: "Fresh".into(),
            ..Profile::default()
        };
        assert_eq!(deck.reset(fresh)?, ToDiscord::Stop);
        let state = deck.state();
        assert!(state.live.is_none());
        assert_eq!(state.profiles.len(), 1);
        assert_eq!(state.profiles[0].title, "Fresh");
        assert_eq!(deck.theme(), Theme::System);
        Ok(())
    }

    #[test]
    fn invalid_profile_does_not_go_live() -> io::Result<()> {
        let dir = TempDir::new("invalid");
        let mut deck = deck(&dir);
        let id = deck.state().profiles[0].id.clone();
        let (errors, send) = deck.save(edit(&deck, &id, "x"), false, NOW)?;
        assert_eq!(errors[0].field, "details");
        assert_eq!(send, ToDiscord::Nothing);
        let refused = deck.go_live(&id, NOW).err().unwrap_or_default();
        assert_eq!(refused[0].field, "details");
        assert!(deck.state().live.is_none());
        Ok(())
    }

    #[test]
    fn edits_on_air_go_later_and_can_be_cancelled() -> io::Result<()> {
        let dir = TempDir::new("edits");
        let mut deck = deck(&dir);
        let id = deck.state().profiles[0].id.clone();
        deck.save(edit(&deck, &id, "One"), false, NOW)?;
        assert!(deck.go_live(&id, NOW).is_ok());

        let (_, send) = deck.save(edit(&deck, &id, "Two"), false, NOW + 1000)?;
        assert!(matches!(send, ToDiscord::Later(_)));
        assert_eq!(details(&send), Some("Two"));
        // The timer keeps its start across edits.
        if let ToDiscord::Later(request) = &send {
            assert_eq!(request.activity.timestamps.start, Some(NOW));
        }
        // Discord now waits: more edits keep "One" as the version to go back to.
        deck.save(edit(&deck, &id, "Three"), true, NOW + 2000)?;
        let back = deck.revert()?;
        assert_eq!(details(&back), Some("One"));
        assert_eq!(
            deck.store.get(&id).map(|p| p.activity.details.as_str()),
            Some("One")
        );
        // Nothing left to cancel.
        assert_eq!(deck.revert()?, ToDiscord::Nothing);
        Ok(())
    }

    #[test]
    fn broken_edit_on_air_keeps_the_last_good_version() -> io::Result<()> {
        let dir = TempDir::new("broken-edit");
        let mut deck = deck(&dir);
        let id = deck.state().profiles[0].id.clone();
        assert!(deck.go_live(&id, NOW).is_ok());
        let (errors, send) = deck.save(edit(&deck, &id, "x"), false, NOW)?;
        assert!(!errors.is_empty());
        assert_eq!(send, ToDiscord::Nothing);
        Ok(())
    }

    #[test]
    fn editing_another_profile_sends_nothing() -> io::Result<()> {
        let dir = TempDir::new("other");
        let mut deck = deck(&dir);
        let live = deck.state().profiles[0].id.clone();
        let other = deck.create(first())?;
        assert!(deck.go_live(&live, NOW).is_ok());
        let (_, send) = deck.save(edit(&deck, &other, "Hello"), false, NOW)?;
        assert_eq!(send, ToDiscord::Nothing);
        Ok(())
    }

    #[test]
    fn switching_profiles_restarts_the_timer_but_relive_keeps_it() -> io::Result<()> {
        let dir = TempDir::new("switch");
        let mut deck = deck(&dir);
        let a = deck.state().profiles[0].id.clone();
        let b = deck.create(first())?;
        assert!(deck.go_live(&a, NOW).is_ok());
        assert!(deck.go_live(&a, NOW + 5000).is_ok());
        assert_eq!(deck.state().live.map(|l| l.on), Some(NOW));
        assert!(deck.go_live(&b, NOW + 9000).is_ok());
        assert_eq!(
            deck.state().live.map(|l| (l.id, l.on)),
            Some((b, NOW + 9000))
        );
        Ok(())
    }

    #[test]
    fn since_launch_uses_the_start_of_the_app() -> io::Result<()> {
        let dir = TempDir::new("launch");
        let mut deck = deck(&dir);
        let id = deck.state().profiles[0].id.clone();
        let mut profile = edit(&deck, &id, "");
        profile.timer = Timer::SinceLaunch;
        deck.save(profile, false, NOW)?;
        let Ok(ToDiscord::Now(request)) = deck.go_live(&id, NOW) else {
            panic!("profile did not go live");
        };
        assert_eq!(request.activity.timestamps.start, Some(NOW - 1000));
        Ok(())
    }

    #[test]
    fn removing_the_live_profile_stops_discord() -> io::Result<()> {
        let dir = TempDir::new("remove-live");
        let mut deck = deck(&dir);
        let id = deck.state().profiles[0].id.clone();
        assert!(deck.go_live(&id, NOW).is_ok());
        assert_eq!(deck.remove(&id)?, ToDiscord::Stop);
        assert!(deck.state().live.is_none());
        assert_eq!(deck.stop(), ToDiscord::Nothing);
        Ok(())
    }

    #[test]
    fn duplicate_goes_right_below_its_source() -> io::Result<()> {
        let dir = TempDir::new("duplicate");
        let mut deck = deck(&dir);
        let a = deck.state().profiles[0].id.clone();
        deck.create(first())?;
        let copy = deck.duplicate(&a, "My profile (copy)".into())?;
        let state = deck.state();
        assert_eq!(Some(state.profiles[1].id.clone()), copy);
        assert_eq!(state.profiles[1].title, "My profile (copy)");
        assert_eq!(deck.duplicate("nope", String::new())?, None);
        Ok(())
    }

    #[test]
    fn send_now_skips_the_wait() -> io::Result<()> {
        let dir = TempDir::new("send-now");
        let mut deck = deck(&dir);
        let id = deck.state().profiles[0].id.clone();
        assert!(deck.go_live(&id, NOW).is_ok());
        deck.save(edit(&deck, &id, "Later"), true, NOW)?;
        let send = deck.send_now();
        assert!(matches!(send, ToDiscord::Now(_)));
        assert_eq!(details(&send), Some("Later"));
        assert_eq!(deck.revert()?, ToDiscord::Nothing);
        Ok(())
    }
    #[test]
    fn toggle_turns_off_and_back_on_the_last_profile() -> io::Result<()> {
        let dir = TempDir::new("toggle");
        let mut deck = deck(&dir);
        let a = deck.state().profiles[0].id.clone();
        let b = deck.create(first())?;
        // Nothing went on air yet: the switch takes the first profile.
        assert_eq!(deck.state().resume, Some(a.clone()));
        assert!(deck.go_live(&b, NOW).is_ok());
        assert_eq!(deck.toggle(NOW + 1000), Ok(ToDiscord::Stop));
        assert!(deck.state().live.is_none());
        assert_eq!(deck.state().resume, Some(b.clone()));
        let back = deck.toggle(NOW + 2000);
        assert!(matches!(back, Ok(ToDiscord::Now(_))));
        assert_eq!(deck.state().live.map(|l| l.id), Some(b.clone()));
        // A removed profile is not brought back.
        deck.stop();
        deck.remove(&b)?;
        assert_eq!(deck.state().resume, Some(a));
        Ok(())
    }

    #[test]
    fn toggle_refuses_a_broken_profile() -> io::Result<()> {
        let dir = TempDir::new("toggle-broken");
        let mut deck = deck(&dir);
        let id = deck.state().profiles[0].id.clone();
        deck.save(edit(&deck, &id, "x"), false, NOW)?;
        let refused = deck.toggle(NOW).err().unwrap_or_default();
        assert_eq!(refused[0].field, "details");
        assert!(deck.state().live.is_none());
        Ok(())
    }

    #[test]
    fn quick_details_replace_the_profile_details_in_discord_only() -> io::Result<()> {
        let dir = TempDir::new("quick");
        let mut deck = deck(&dir);
        let id = deck.state().profiles[0].id.clone();
        deck.save(edit(&deck, &id, "Coding"), false, NOW)?;
        // Off air there is nothing to change.
        assert_eq!(
            deck.quick_details(Some("Lunch".into()), NOW),
            Ok(ToDiscord::Nothing)
        );
        assert!(deck.go_live(&id, NOW).is_ok());

        let sent = deck.quick_details(Some(" Lunch ".into()), NOW + 1000);
        let Ok(ToDiscord::Now(request)) = &sent else {
            panic!("expected an immediate send, got {sent:?}");
        };
        assert_eq!(request.activity.details, "Lunch");
        // The timer keeps running and the profile keeps its own details.
        assert_eq!(request.activity.timestamps.start, Some(NOW));
        assert_eq!(
            deck.store.get(&id).map(|p| p.activity.details.as_str()),
            Some("Coding")
        );
        let live = deck.state().live.and_then(|l| l.details);
        assert_eq!(live.as_deref(), Some("Lunch"));
        // The same text again sends nothing.
        assert_eq!(
            deck.quick_details(Some("Lunch".into()), NOW),
            Ok(ToDiscord::Nothing)
        );

        // Too short for Discord: refused, the last text stays.
        let refused = deck.quick_details(Some("x".into()), NOW).err();
        assert_eq!(refused.unwrap_or_default()[0].field, "details");
        assert_eq!(
            deck.state().live.and_then(|l| l.details).as_deref(),
            Some("Lunch")
        );

        // The profile's own text, or none, brings it back.
        let back = deck.quick_details(Some("Coding".into()), NOW);
        assert_eq!(back.as_ref().ok().and_then(details), Some("Coding"));
        assert!(deck.state().live.and_then(|l| l.details).is_none());
        Ok(())
    }

    #[test]
    fn quick_details_last_until_another_profile_or_an_edit() -> io::Result<()> {
        let dir = TempDir::new("quick-end");
        let mut deck = deck(&dir);
        let a = deck.state().profiles[0].id.clone();
        let b = deck.create(first())?;
        assert!(deck.go_live(&a, NOW).is_ok());
        assert!(deck.quick_details(Some("Lunch".into()), NOW).is_ok());

        // Edits of other fields keep the typed details.
        let mut renamed = edit(&deck, &a, "");
        renamed.title = "Renamed".into();
        let (_, send) = deck.save(renamed, false, NOW)?;
        assert_eq!(details(&send), Some("Lunch"));

        // Editing the details in the window takes them back.
        let (_, send) = deck.save(edit(&deck, &a, "Writing"), false, NOW)?;
        assert_eq!(details(&send), Some("Writing"));
        assert!(deck.state().live.and_then(|l| l.details).is_none());

        assert!(deck.quick_details(Some("Lunch".into()), NOW).is_ok());
        assert!(deck.go_live(&b, NOW).is_ok());
        assert!(deck.state().live.and_then(|l| l.details).is_none());
        // Off and on again starts without them too.
        assert!(deck.quick_details(Some("Lunch".into()), NOW).is_ok());
        deck.stop();
        let back = deck.toggle(NOW);
        assert_eq!(back.as_ref().ok().and_then(details), Some(""));
        Ok(())
    }
}
