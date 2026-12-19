//! Interface texts. The core and the window share the files in `locales/`.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::Serialize;

const EN: &str = include_str!("../../locales/en.json");
const RU: &str = include_str!("../../locales/ru.json");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Locale {
    En,
    Ru,
}

impl Locale {
    /// Picks the interface language from the system language.
    pub fn detect() -> Self {
        sys_locale::get_locale()
            .as_deref()
            .map_or(Self::En, Self::from_tag)
    }

    /// The locale for a language setting.
    pub fn of(language: crate::profiles::Language) -> Self {
        use crate::profiles::Language;
        match language {
            Language::System => Self::detect(),
            Language::Ru => Self::Ru,
            Language::En => Self::En,
        }
    }

    /// Maps a language tag such as `ru-RU` to a supported locale.
    fn from_tag(tag: &str) -> Self {
        let language = tag.split(['-', '_']).next().unwrap_or_default();
        if language.eq_ignore_ascii_case("ru") {
            Self::Ru
        } else {
            Self::En
        }
    }

    /// Returns the text for a key. A missing key falls back to English and
    /// then to the key itself, so a broken file never stops the app.
    pub fn text(self, key: &str) -> String {
        let own = match self {
            Self::En => dictionary(&EN_DICT, EN),
            Self::Ru => dictionary(&RU_DICT, RU),
        };
        own.get(key)
            .or_else(|| dictionary(&EN_DICT, EN).get(key))
            .cloned()
            .unwrap_or_else(|| key.to_owned())
    }

    /// Returns the text for a key with `{name}` placeholders filled in.
    pub fn format(self, key: &str, params: &[(&str, &str)]) -> String {
        params.iter().fold(self.text(key), |text, (name, value)| {
            text.replace(&format!("{{{name}}}"), value)
        })
    }
}

type Dictionary = HashMap<String, String>;

static EN_DICT: OnceLock<Dictionary> = OnceLock::new();
static RU_DICT: OnceLock<Dictionary> = OnceLock::new();

fn dictionary<'a>(cell: &'a OnceLock<Dictionary>, source: &str) -> &'a Dictionary {
    cell.get_or_init(|| parse(source).unwrap_or_default())
}

fn parse(source: &str) -> Result<Dictionary, serde_json::Error> {
    serde_json::from_str(source)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn keys(source: &str) -> BTreeSet<String> {
        match parse(source) {
            Ok(dict) => dict.into_keys().collect(),
            Err(err) => panic!("locale file does not parse: {err}"),
        }
    }

    #[test]
    fn locale_files_have_the_same_keys() {
        assert_eq!(keys(EN), keys(RU));
    }

    #[test]
    fn locale_files_have_no_empty_texts() {
        for source in [EN, RU] {
            let dict = parse(source).unwrap_or_default();
            assert!(!dict.is_empty());
            assert!(dict.values().all(|text| !text.trim().is_empty()));
        }
    }

    #[test]
    fn language_tags_map_to_locales() {
        assert_eq!(Locale::from_tag("ru-RU"), Locale::Ru);
        assert_eq!(Locale::from_tag("ru_RU.UTF-8"), Locale::Ru);
        assert_eq!(Locale::from_tag("RU"), Locale::Ru);
        assert_eq!(Locale::from_tag("en-US"), Locale::En);
        assert_eq!(Locale::from_tag("uk-UA"), Locale::En);
        assert_eq!(Locale::from_tag(""), Locale::En);
    }

    #[test]
    fn format_fills_placeholders() {
        assert_eq!(
            Locale::En.format("tray.tooltip", &[("status", "ok")]),
            "PresenceDeck: ok"
        );
    }

    #[test]
    fn text_falls_back_to_the_key() {
        assert_eq!(Locale::Ru.text("tray.quit"), "Выход");
        assert_eq!(Locale::En.text("tray.quit"), "Quit");
        assert_eq!(Locale::Ru.text("no.such.key"), "no.such.key");
    }
}
