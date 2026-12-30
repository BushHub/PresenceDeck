//! State owned by the core. The window reads it and never keeps its own copy.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::discord::{Discord, Status};
use crate::i18n::Locale;
use crate::profiles::{Deck, ToDiscord};

pub struct Core {
    /// Changes when the user picks another language.
    locale: Mutex<Locale>,
    pub discord: Discord,
    /// Folder of the profiles and settings.
    pub data_dir: PathBuf,
    deck: Mutex<Deck>,
    /// The profile a newly opened window selects, set from the tray.
    selection: Mutex<Option<String>>,
    /// The settings section a newly opened window shows, set from the tray.
    section: Mutex<Option<&'static str>>,
}

impl Core {
    pub fn new(locale: Locale, discord: Discord, data_dir: PathBuf, deck: Deck) -> Self {
        Self {
            locale: Mutex::new(locale),
            discord,
            data_dir,
            deck: Mutex::new(deck),
            selection: Mutex::new(None),
            section: Mutex::new(None),
        }
    }

    pub fn locale(&self) -> Locale {
        *lock(&self.locale)
    }

    pub fn set_locale(&self, locale: Locale) {
        *lock(&self.locale) = locale;
    }

    pub fn deck(&self) -> MutexGuard<'_, Deck> {
        lock(&self.deck)
    }

    /// Asks the next window that opens to select `id`.
    pub fn select_on_open(&self, id: Option<String>) {
        *lock(&self.selection) = id;
    }

    pub fn take_selection(&self) -> Option<String> {
        lock(&self.selection).take()
    }

    /// Asks the next window that opens to show a settings section.
    pub fn show_section_on_open(&self, section: &'static str) {
        *lock(&self.section) = Some(section);
    }

    pub fn take_section(&self) -> Option<&'static str> {
        lock(&self.section).take()
    }

    /// Whether Discord still waits for an earlier update.
    pub fn pending(&self) -> bool {
        matches!(
            self.discord.status(),
            Status::Connected {
                pending_in: Some(_),
                ..
            }
        )
    }

    /// Passes the deck's decision on to the Discord thread.
    pub fn send(&self, action: ToDiscord) {
        let result = match action {
            ToDiscord::Nothing => Ok(()),
            ToDiscord::Now(request) => self.discord.apply(&request),
            ToDiscord::Later(request) => self.discord.update(&request),
            ToDiscord::Stop => {
                self.discord.stop();
                Ok(())
            }
        };
        // The deck checks every profile before it goes out.
        if let Err(errors) = result {
            eprintln!("PresenceDeck: activity refused: {errors:?}");
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    match mutex.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

/// Milliseconds since the Unix epoch.
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_millis().try_into().unwrap_or(u64::MAX))
}
