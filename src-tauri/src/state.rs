//! State owned by the core. The window reads it and never keeps its own copy.

use crate::discord::Discord;
use crate::i18n::Locale;

pub struct Core {
    pub locale: Locale,
    pub discord: Discord,
}
