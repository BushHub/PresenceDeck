//! State owned by the core. The window reads it and never keeps its own copy.

use serde::Serialize;

use crate::i18n::Locale;

/// Discord connection state. The Discord client comes in a later stage, so
/// for now the core is always disconnected.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DiscordStatus {
    Off,
}

pub struct Core {
    pub locale: Locale,
    pub discord: DiscordStatus,
}

impl Core {
    pub fn new(locale: Locale) -> Self {
        Self {
            locale,
            discord: DiscordStatus::Off,
        }
    }
}
