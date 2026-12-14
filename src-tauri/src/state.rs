//! State owned by the core. The window reads it and never keeps its own copy.

use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::discord::{Discord, Status};
use crate::i18n::Locale;
use crate::profiles::{Deck, ToDiscord};

pub struct Core {
    pub locale: Locale,
    pub discord: Discord,
    deck: Mutex<Deck>,
}

impl Core {
    pub fn new(locale: Locale, discord: Discord, deck: Deck) -> Self {
        Self {
            locale,
            discord,
            deck: Mutex::new(deck),
        }
    }

    pub fn deck(&self) -> MutexGuard<'_, Deck> {
        match self.deck.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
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

/// Milliseconds since the Unix epoch.
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_millis().try_into().unwrap_or(u64::MAX))
}
