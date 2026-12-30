//! Profiles on disk: one JSON file per profile in `profiles/`, and their
//! order and the app settings in `settings.json` next to that folder.
//!
//! Every file is written to a temporary file first and then renamed over the
//! old one, so a crash never leaves half a profile behind. A file that does
//! not parse is left alone and skipped.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::Profile;
use crate::discord::Account;

const PROFILES_DIR: &str = "profiles";
const SETTINGS_FILE: &str = "settings.json";

/// The interface theme the user picked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    /// Follow the system.
    #[default]
    System,
    Dark,
    Light,
}

/// The interface language the user picked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Language {
    /// Follow the system.
    #[default]
    System,
    Ru,
    En,
}

/// The settings the settings screen changes. Start with the system is not
/// here: it lives in the system itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Preferences {
    pub theme: Theme,
    pub language: Language,
    /// Put the profile that was on air back on air when the app starts.
    pub restore_live: bool,
    /// Show the Discord avatar and name in the preview.
    pub show_account: bool,
    /// Color the preview header after the avatar.
    pub banner_from_avatar: bool,
    /// Client ID new profiles get. Empty uses the shared app.
    pub default_client_id: String,
    /// Look for a new version after the start and once a day.
    pub check_updates: bool,
    /// Download a new version by itself and install it at the next start.
    pub prefetch_updates: bool,
}

/// The last update the app installed or tried to, and what to bring back
/// after it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AfterUpdate {
    /// The new version.
    pub to: String,
    /// A profile was on air.
    pub live: bool,
    /// The window was open.
    pub window: bool,
    /// The app started since, so there is nothing left to bring back.
    pub done: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Settings {
    profile_order: Vec<String>,
    #[serde(deserialize_with = "or_default")]
    theme: Theme,
    #[serde(deserialize_with = "or_default")]
    language: Language,
    #[serde(deserialize_with = "or_default")]
    restore_live: bool,
    #[serde(deserialize_with = "or_true")]
    show_account: bool,
    #[serde(deserialize_with = "or_true")]
    banner_from_avatar: bool,
    #[serde(deserialize_with = "or_default")]
    default_client_id: String,
    #[serde(deserialize_with = "or_true")]
    check_updates: bool,
    #[serde(deserialize_with = "or_default")]
    prefetch_updates: bool,
    #[serde(
        deserialize_with = "or_default",
        skip_serializing_if = "Option::is_none"
    )]
    last_update: Option<AfterUpdate>,
    /// The first-run wizard was finished or skipped.
    #[serde(deserialize_with = "or_default")]
    setup_done: bool,
    /// The profile on air when the app last ran.
    #[serde(
        deserialize_with = "or_default",
        skip_serializing_if = "Option::is_none"
    )]
    live_profile: Option<String>,
    /// The Discord account of the last connection, so the preview can show
    /// it while Discord is away.
    #[serde(
        deserialize_with = "or_default",
        skip_serializing_if = "Option::is_none"
    )]
    discord_account: Option<Account>,
    /// Settings of newer versions, kept as they are.
    #[serde(flatten)]
    other: serde_json::Map<String, serde_json::Value>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            profile_order: Vec::new(),
            theme: Theme::default(),
            language: Language::default(),
            restore_live: false,
            show_account: true,
            banner_from_avatar: true,
            default_client_id: String::new(),
            check_updates: true,
            prefetch_updates: false,
            last_update: None,
            setup_done: false,
            live_profile: None,
            discord_account: None,
            other: serde_json::Map::new(),
        }
    }
}

/// A switch that is on unless the file says otherwise.
fn or_true<'de, D>(deserializer: D) -> Result<bool, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(value.as_bool().unwrap_or(true))
}

/// A value that does not parse, such as a theme of a newer version, takes
/// its default instead of making the whole settings file unreadable.
fn or_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de> + Default,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(T::deserialize(value).unwrap_or_default())
}

pub struct Store {
    dir: PathBuf,
    /// In list order.
    profiles: Vec<Profile>,
    settings: Settings,
}

impl Store {
    /// Reads the profiles in `dir`, creating the folder if it is missing.
    pub fn open(dir: PathBuf) -> io::Result<Self> {
        let folder = dir.join(PROFILES_DIR);
        fs::create_dir_all(&folder)?;
        let mut profiles = Vec::new();
        for entry in fs::read_dir(&folder)? {
            let path = entry?.path();
            if path.extension().is_some_and(|ext| ext == "json")
                && let Some(profile) = read_profile(&path)
            {
                profiles.push(profile);
            }
        }
        let settings = read_json::<Settings>(&dir.join(SETTINGS_FILE)).unwrap_or_default();
        let order = &settings.profile_order;
        // Listed profiles first, in their order; any others after them by title.
        let rank = |profile: &Profile| order.iter().position(|id| *id == profile.id);
        profiles.sort_by(|a, b| match (rank(a), rank(b)) {
            (Some(a), Some(b)) => a.cmp(&b),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => a.title.cmp(&b.title),
        });
        Ok(Self {
            dir,
            profiles,
            settings,
        })
    }

    pub fn profiles(&self) -> &[Profile] {
        &self.profiles
    }

    pub fn theme(&self) -> Theme {
        self.settings.theme
    }

    #[cfg(test)]
    pub fn set_theme(&mut self, theme: Theme) -> io::Result<()> {
        self.settings.theme = theme;
        self.write_settings()
    }

    pub fn preferences(&self) -> Preferences {
        let s = &self.settings;
        Preferences {
            theme: s.theme,
            language: s.language,
            restore_live: s.restore_live,
            show_account: s.show_account,
            banner_from_avatar: s.banner_from_avatar,
            default_client_id: s.default_client_id.clone(),
            check_updates: s.check_updates,
            prefetch_updates: s.prefetch_updates,
        }
    }

    pub fn set_preferences(&mut self, preferences: Preferences) -> io::Result<()> {
        let s = &mut self.settings;
        s.theme = preferences.theme;
        s.language = preferences.language;
        s.restore_live = preferences.restore_live;
        s.show_account = preferences.show_account;
        s.banner_from_avatar = preferences.banner_from_avatar;
        s.default_client_id = preferences.default_client_id;
        s.check_updates = preferences.check_updates;
        s.prefetch_updates = preferences.prefetch_updates;
        self.write_settings()
    }

    /// Whether the first-run wizard is behind.
    pub fn setup_done(&self) -> bool {
        self.settings.setup_done
    }

    pub fn set_setup_done(&mut self, done: bool) -> io::Result<()> {
        if self.settings.setup_done == done {
            return Ok(());
        }
        self.settings.setup_done = done;
        self.write_settings()
    }

    pub fn last_update(&self) -> Option<&AfterUpdate> {
        self.settings.last_update.as_ref()
    }

    pub fn set_last_update(&mut self, update: AfterUpdate) -> io::Result<()> {
        self.settings.last_update = Some(update);
        self.write_settings()
    }

    pub fn live_profile(&self) -> Option<&str> {
        self.settings.live_profile.as_deref()
    }

    /// Remembers the profile on air for the next start.
    pub fn set_live_profile(&mut self, id: Option<&str>) -> io::Result<()> {
        if self.settings.live_profile.as_deref() == id {
            return Ok(());
        }
        self.settings.live_profile = id.map(str::to_owned);
        self.write_settings()
    }

    /// Deletes every profile and setting. Settings of newer versions go too.
    pub fn clear(&mut self) -> io::Result<()> {
        for profile in std::mem::take(&mut self.profiles) {
            match fs::remove_file(self.profile_path(&profile.id)) {
                Err(err) if err.kind() != io::ErrorKind::NotFound => return Err(err),
                _ => {}
            }
        }
        self.settings = Settings::default();
        self.write_settings()
    }

    pub fn account(&self) -> Option<&Account> {
        self.settings.discord_account.as_ref()
    }

    /// Remembers the account. Returns whether it changed.
    pub fn set_account(&mut self, account: Account) -> io::Result<bool> {
        if self.settings.discord_account.as_ref() == Some(&account) {
            return Ok(false);
        }
        self.settings.discord_account = Some(account);
        self.write_settings()?;
        Ok(true)
    }

    pub fn get(&self, id: &str) -> Option<&Profile> {
        self.profiles.iter().find(|p| p.id == id)
    }

    /// Adds a profile with a new id at `index` (or at the end) and saves it.
    pub fn insert(&mut self, mut profile: Profile, index: Option<usize>) -> io::Result<String> {
        let taken: HashSet<&str> = self.profiles.iter().map(|p| p.id.as_str()).collect();
        profile.id = loop {
            let id = new_id();
            if !taken.contains(id.as_str()) {
                break id;
            }
        };
        self.write_profile(&profile)?;
        let id = profile.id.clone();
        let at = index
            .unwrap_or(self.profiles.len())
            .min(self.profiles.len());
        self.profiles.insert(at, profile);
        self.write_settings()?;
        Ok(id)
    }

    /// Saves a changed profile. Returns the old version, or `None` if there
    /// is no profile with this id.
    pub fn update(&mut self, profile: Profile) -> io::Result<Option<Profile>> {
        let Some(index) = self.index(&profile.id) else {
            return Ok(None);
        };
        self.write_profile(&profile)?;
        Ok(Some(std::mem::replace(&mut self.profiles[index], profile)))
    }

    pub fn remove(&mut self, id: &str) -> io::Result<bool> {
        let Some(index) = self.index(id) else {
            return Ok(false);
        };
        match fs::remove_file(self.profile_path(id)) {
            Ok(()) => {}
            Err(err) if err.kind() == io::ErrorKind::NotFound => {}
            Err(err) => return Err(err),
        }
        self.profiles.remove(index);
        self.write_settings()?;
        Ok(true)
    }

    /// Moves a profile to `index` in the list.
    pub fn reorder(&mut self, id: &str, index: usize) -> io::Result<bool> {
        let Some(from) = self.index(id) else {
            return Ok(false);
        };
        let profile = self.profiles.remove(from);
        let to = index.min(self.profiles.len());
        self.profiles.insert(to, profile);
        self.write_settings()?;
        Ok(true)
    }

    pub fn index(&self, id: &str) -> Option<usize> {
        self.profiles.iter().position(|p| p.id == id)
    }

    fn profile_path(&self, id: &str) -> PathBuf {
        self.dir.join(PROFILES_DIR).join(format!("{id}.json"))
    }

    fn write_profile(&self, profile: &Profile) -> io::Result<()> {
        write_json(&self.profile_path(&profile.id), profile)
    }

    /// Saves the settings with the current order of the profiles.
    fn write_settings(&mut self) -> io::Result<()> {
        self.settings.profile_order = self.profiles.iter().map(|p| p.id.clone()).collect();
        write_json(&self.dir.join(SETTINGS_FILE), &self.settings)
    }
}

/// A short id made of the current time and a counter: `p` and lowercase hex.
fn new_id() -> String {
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_nanos());
    let count = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("p{:x}{count:x}", nanos & 0xffff_ffff_ffff)
}

/// Ids are only lowercase letters and digits, so they are safe file names.
fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 40
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

fn read_profile(path: &Path) -> Option<Profile> {
    let stem = path.file_stem()?.to_str()?;
    if !valid_id(stem) {
        return None;
    }
    let mut profile: Profile = read_json(path)?;
    // The file name wins, so a copied file never clashes with its source.
    stem.clone_into(&mut profile.id);
    Some(profile)
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Option<T> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return None,
        Err(err) => {
            eprintln!("PresenceDeck: cannot read {}: {err}", path.display());
            return None;
        }
    };
    match serde_json::from_str(&text) {
        Ok(value) => Some(value),
        Err(err) => {
            eprintln!("PresenceDeck: skipping {}: {err}", path.display());
            None
        }
    }
}

fn write_json<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    let text = serde_json::to_string_pretty(value).map_err(io::Error::other)?;
    let temp = path.with_extension("json.tmp");
    fs::write(&temp, text)?;
    fs::rename(&temp, path)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::profiles::Timer;

    /// A fresh folder under the system temp folder, removed on drop.
    pub struct TempDir(pub PathBuf);

    impl TempDir {
        pub fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!(
                "presencedeck-test-{name}-{}-{}",
                std::process::id(),
                new_id()
            ));
            let _ = fs::remove_dir_all(&dir);
            Self(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn open(dir: &TempDir) -> Store {
        match Store::open(dir.0.clone()) {
            Ok(store) => store,
            Err(err) => panic!("store does not open: {err}"),
        }
    }

    fn titled(title: &str) -> Profile {
        Profile {
            title: title.into(),
            ..Profile::default()
        }
    }

    fn titles(store: &Store) -> Vec<&str> {
        store.profiles().iter().map(|p| p.title.as_str()).collect()
    }

    #[test]
    fn profiles_survive_a_restart_in_order() -> io::Result<()> {
        let dir = TempDir::new("restart");
        let mut store = open(&dir);
        assert!(store.profiles().is_empty());
        let work = store.insert(titled("Work"), None)?;
        store.insert(titled("Evening"), None)?;
        store.insert(titled("Music"), Some(0))?;
        assert_eq!(titles(&store), ["Music", "Work", "Evening"]);

        let mut changed = titled("Work hard");
        changed.id = work.clone();
        changed.timer = Timer::Off;
        let old = store.update(changed)?;
        assert_eq!(old.map(|p| p.title), Some("Work".into()));
        store.reorder(&work, 2)?;

        let store = open(&dir);
        assert_eq!(titles(&store), ["Music", "Evening", "Work hard"]);
        assert_eq!(store.get(&work).map(|p| p.timer), Some(Timer::Off));
        Ok(())
    }

    #[test]
    fn removed_profile_is_gone_after_restart() -> io::Result<()> {
        let dir = TempDir::new("remove");
        let mut store = open(&dir);
        let id = store.insert(titled("Old"), None)?;
        assert!(store.remove(&id)?);
        assert!(!store.remove(&id)?);
        assert!(open(&dir).profiles().is_empty());
        Ok(())
    }

    #[test]
    fn unknown_id_changes_nothing() -> io::Result<()> {
        let dir = TempDir::new("unknown");
        let mut store = open(&dir);
        let mut ghost = titled("Ghost");
        ghost.id = "nope".into();
        assert_eq!(store.update(ghost)?, None);
        assert!(!store.reorder("nope", 0)?);
        assert!(store.profiles().is_empty());
        Ok(())
    }

    #[test]
    fn broken_and_foreign_files_are_skipped() -> io::Result<()> {
        let dir = TempDir::new("broken");
        let mut store = open(&dir);
        store.insert(titled("Good"), None)?;
        let folder = dir.0.join(PROFILES_DIR);
        fs::write(folder.join("broken.json"), "{ not json")?;
        fs::write(folder.join("Bad Name.json"), r#"{"title":"Sneaky"}"#)?;
        fs::write(folder.join("notes.txt"), "hello")?;
        let store = open(&dir);
        assert_eq!(titles(&store), ["Good"]);
        // The broken file is kept for the user to fix.
        assert!(folder.join("broken.json").exists());
        Ok(())
    }

    #[test]
    fn copied_file_gets_its_own_id_and_goes_last() -> io::Result<()> {
        let dir = TempDir::new("copy");
        let mut store = open(&dir);
        let id = store.insert(titled("B"), None)?;
        let folder = dir.0.join(PROFILES_DIR);
        fs::copy(folder.join(format!("{id}.json")), folder.join("pcopy.json"))?;
        let store = open(&dir);
        let ids: Vec<&str> = store.profiles().iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, [id.as_str(), "pcopy"]);
        Ok(())
    }

    #[test]
    fn preferences_have_defaults_and_survive_a_restart() -> io::Result<()> {
        let dir = TempDir::new("prefs");
        let mut store = open(&dir);
        let defaults = store.preferences();
        assert!(defaults.show_account && defaults.banner_from_avatar);
        assert!(!defaults.restore_live);
        assert!(defaults.check_updates && !defaults.prefetch_updates);
        assert_eq!(defaults.language, Language::System);

        let changed = Preferences {
            theme: Theme::Dark,
            language: Language::En,
            restore_live: true,
            show_account: false,
            banner_from_avatar: false,
            default_client_id: "1349108241357307904".into(),
            check_updates: false,
            prefetch_updates: true,
        };
        store.set_preferences(changed.clone())?;
        store.set_live_profile(Some("p1"))?;

        let store = open(&dir);
        assert_eq!(store.preferences(), changed);
        assert_eq!(store.live_profile(), Some("p1"));
        Ok(())
    }

    #[test]
    fn bad_switch_values_keep_their_defaults() -> io::Result<()> {
        let dir = TempDir::new("bad-prefs");
        fs::create_dir_all(&dir.0)?;
        fs::write(
            dir.0.join(SETTINGS_FILE),
            r#"{"showAccount":"yes","restoreLive":3,"language":"de"}"#,
        )?;
        let prefs = open(&dir).preferences();
        assert!(prefs.show_account);
        assert!(!prefs.restore_live);
        assert_eq!(prefs.language, Language::System);
        Ok(())
    }

    #[test]
    fn setup_is_needed_until_done_and_again_after_clear() -> io::Result<()> {
        let dir = TempDir::new("setup");
        let mut store = open(&dir);
        assert!(!store.setup_done());
        store.set_setup_done(true)?;
        let mut store = open(&dir);
        assert!(store.setup_done());
        store.clear()?;
        assert!(!open(&dir).setup_done());
        Ok(())
    }

    #[test]
    fn clear_removes_profiles_and_settings() -> io::Result<()> {
        let dir = TempDir::new("clear");
        let mut store = open(&dir);
        store.insert(titled("Work"), None)?;
        store.set_theme(Theme::Light)?;
        store.clear()?;
        assert!(store.profiles().is_empty());

        let store = open(&dir);
        assert!(store.profiles().is_empty());
        assert_eq!(store.theme(), Theme::System);
        Ok(())
    }

    #[test]
    fn account_survives_a_restart_and_is_written_once() -> io::Result<()> {
        let dir = TempDir::new("account");
        let mut store = open(&dir);
        assert_eq!(store.account(), None);
        let account = Account {
            id: "1".into(),
            username: "bush".into(),
            avatar: Some("1269e74af4df7417b13759eae50c83dc".into()),
            ..Account::default()
        };
        assert!(store.set_account(account.clone())?);
        assert!(!store.set_account(account.clone())?);

        let store = open(&dir);
        assert_eq!(store.account(), Some(&account));
        Ok(())
    }

    #[test]
    fn broken_account_is_forgotten_not_fatal() -> io::Result<()> {
        let dir = TempDir::new("bad-account");
        fs::create_dir_all(&dir.0)?;
        fs::write(
            dir.0.join(SETTINGS_FILE),
            r#"{"theme":"dark","discordAccount":{"id":5}}"#,
        )?;
        let store = open(&dir);
        assert_eq!(store.account(), None);
        assert_eq!(store.theme(), Theme::Dark);
        Ok(())
    }

    #[test]
    fn theme_survives_a_restart_and_other_settings_stay() -> io::Result<()> {
        let dir = TempDir::new("theme");
        fs::create_dir_all(&dir.0)?;
        fs::write(
            dir.0.join(SETTINGS_FILE),
            r#"{"profileOrder":[],"future":{"x":1}}"#,
        )?;
        let mut store = open(&dir);
        assert_eq!(store.theme(), Theme::System);
        store.set_theme(Theme::Light)?;
        store.insert(titled("Work"), None)?;

        let store = open(&dir);
        assert_eq!(store.theme(), Theme::Light);
        let saved = fs::read_to_string(dir.0.join(SETTINGS_FILE))?;
        let saved: serde_json::Value = serde_json::from_str(&saved).unwrap_or_default();
        assert_eq!(saved["theme"], "light");
        assert_eq!(saved["future"]["x"], 1);
        Ok(())
    }

    #[test]
    fn unknown_theme_falls_back_to_the_system() -> io::Result<()> {
        let dir = TempDir::new("theme-unknown");
        let mut store = open(&dir);
        let a = store.insert(titled("A"), None)?;
        let b = store.insert(titled("B"), Some(0))?;
        let order = format!(r#"{{"profileOrder":["{b}","{a}"],"theme":"purple"}}"#);
        fs::write(dir.0.join(SETTINGS_FILE), order)?;
        let store = open(&dir);
        assert_eq!(store.theme(), Theme::System);
        // The rest of the file still counts.
        assert_eq!(titles(&store), ["B", "A"]);
        Ok(())
    }

    #[test]
    fn new_ids_are_unique_and_safe() {
        let ids: HashSet<String> = (0..1000).map(|_| new_id()).collect();
        assert_eq!(ids.len(), 1000);
        assert!(ids.iter().all(|id| valid_id(id)));
        assert!(!valid_id("../evil"));
        assert!(!valid_id(""));
    }
}
