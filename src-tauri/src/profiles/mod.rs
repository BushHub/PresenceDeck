//! Profiles: saved activities the user switches between.
//!
//! A profile keeps the activity fields, the app it is shown under and a
//! timer mode. Times are filled in when the profile goes on air.

mod deck;
mod store;

pub use deck::{Created, Deck, DeckState, Saved, ToDiscord};
#[cfg(test)]
pub use store::tests::TempDir;
pub use store::{AfterUpdate, Language, Preferences, Theme};

use serde::{Deserialize, Serialize};

use crate::discord::{Activity, FieldError, Problem, Request, SHARED_CLIENT_ID, Timestamps};

/// Limits of the fields that only PresenceDeck has.
mod limits {
    pub const TITLE: (usize, usize) = (1, 40);
    /// One minute to one week.
    pub const MINUTES: (u32, u32) = (1, 10_080);
    /// 2001-09-09 in milliseconds, as in the activity checks.
    pub const TIME_MIN: u64 = 1_000_000_000_000;
}

const MINUTE_MS: u64 = 60_000;

/// What the time line of the activity shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "camelCase")]
pub enum Timer {
    /// No time line.
    Off,
    /// Time since the profile went on air.
    #[default]
    SinceOn,
    /// Time since PresenceDeck started.
    SinceLaunch,
    /// Time since a moment the user picked, in milliseconds.
    Since { start: u64 },
    /// Time left from going on air until `minutes` later.
    Countdown { minutes: u32 },
    /// Start and end, shown as a progress bar for Listening and Watching.
    Range { minutes: u32 },
}

impl Timer {
    /// The timestamps of a profile that went on air at `on` while the app
    /// started at `launched`. All times are in milliseconds.
    pub fn timestamps(self, on: u64, launched: u64) -> Timestamps {
        let later = |minutes: u32| on.saturating_add(u64::from(minutes) * MINUTE_MS);
        let (start, end) = match self {
            Self::Off => (None, None),
            Self::SinceOn => (Some(on), None),
            Self::SinceLaunch => (Some(launched), None),
            Self::Since { start } => (Some(start), None),
            Self::Countdown { minutes } => (None, Some(later(minutes))),
            Self::Range { minutes } => (Some(on), Some(later(minutes))),
        };
        Timestamps { start, end }
    }

    fn check(self, now: u64, errors: &mut Vec<FieldError>) {
        match self {
            Self::Since { start } if start < limits::TIME_MIN => {
                push(errors, "timer.start", Problem::Timestamp);
            }
            Self::Since { start } if start > now => push(errors, "timer.start", Problem::Future),
            Self::Countdown { minutes } | Self::Range { minutes } => {
                let (min, max) = limits::MINUTES;
                if !(min..=max).contains(&minutes) {
                    push(
                        errors,
                        "timer.minutes",
                        Problem::Range {
                            min: min.into(),
                            max: max.into(),
                        },
                    );
                }
            }
            _ => {}
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Profile {
    /// Set by the core, also the file name.
    pub id: String,
    /// Name in the profile list. Discord never sees it.
    pub title: String,
    /// Client ID of an own Discord app. Empty uses the shared app.
    pub client_id: String,
    pub activity: Activity,
    pub timer: Timer,
}

impl Profile {
    /// The Client ID the profile is shown under.
    pub fn app(&self) -> &str {
        match self.client_id.trim() {
            "" => SHARED_CLIENT_ID,
            own => own,
        }
    }

    /// The request that shows this profile. `on` is when it went on air.
    pub fn request(&self, on: u64, launched: u64) -> Request {
        let mut activity = self.activity.clone();
        activity.timestamps = self.timer.timestamps(on, launched);
        Request {
            client_id: self.app().to_owned(),
            activity,
        }
    }

    /// Checks every field as if the profile went on air at `now`.
    pub fn validate(&self, now: u64) -> Vec<FieldError> {
        let mut errors = Vec::new();
        let (min, max) = limits::TITLE;
        let title = self.title.trim().chars().count();
        if !(min..=max).contains(&title) {
            push(&mut errors, "title", Problem::Length { min, max });
        }
        let mut request = self.request(now, now);
        // The timer has its own checks below.
        request.activity.timestamps = Timestamps::default();
        errors.extend(request.validate());
        self.timer.check(now, &mut errors);
        errors
    }
}

fn push(errors: &mut Vec<FieldError>, field: &str, problem: Problem) {
    errors.push(FieldError {
        field: field.into(),
        problem,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const NOW: u64 = 1_765_000_000_000;

    fn profile() -> Profile {
        Profile {
            id: "p1".into(),
            title: "Work".into(),
            ..Profile::default()
        }
    }

    fn fields(profile: &Profile) -> Vec<String> {
        profile.validate(NOW).into_iter().map(|e| e.field).collect()
    }

    #[test]
    fn empty_client_id_uses_the_shared_app() {
        let mut p = profile();
        assert_eq!(p.request(NOW, NOW).client_id, SHARED_CLIENT_ID);
        p.client_id = " 12345678901234567 ".into();
        assert_eq!(p.request(NOW, NOW).client_id, "12345678901234567");
    }

    #[test]
    fn timer_modes_give_discord_timestamps() {
        let launched = NOW - 5 * MINUTE_MS;
        let cases = [
            (Timer::Off, None, None),
            (Timer::SinceOn, Some(NOW), None),
            (Timer::SinceLaunch, Some(launched), None),
            (Timer::Since { start: 42 }, Some(42), None),
            (
                Timer::Countdown { minutes: 10 },
                None,
                Some(NOW + 10 * MINUTE_MS),
            ),
            (
                Timer::Range { minutes: 3 },
                Some(NOW),
                Some(NOW + 3 * MINUTE_MS),
            ),
        ];
        for (timer, start, end) in cases {
            assert_eq!(
                timer.timestamps(NOW, launched),
                Timestamps { start, end },
                "{timer:?}"
            );
        }
    }

    #[test]
    fn title_is_required_and_short() {
        let mut p = profile();
        p.title = "  ".into();
        assert_eq!(fields(&p), ["title"]);
        p.title = "x".repeat(41);
        assert_eq!(fields(&p), ["title"]);
        p.title = "я".repeat(40);
        assert!(p.validate(NOW).is_empty());
    }

    #[test]
    fn activity_and_client_id_are_checked() {
        let mut p = profile();
        p.client_id = "abc".into();
        p.activity.details = "x".into();
        assert_eq!(fields(&p), ["clientId", "details"]);
    }

    #[test]
    fn timer_limits() {
        let mut p = profile();
        p.timer = Timer::Countdown { minutes: 0 };
        assert_eq!(
            p.validate(NOW)[0],
            FieldError {
                field: "timer.minutes".into(),
                problem: Problem::Range {
                    min: 1,
                    max: 10_080
                }
            }
        );
        p.timer = Timer::Range { minutes: 10_081 };
        assert_eq!(fields(&p), ["timer.minutes"]);
        p.timer = Timer::Since { start: NOW + 1 };
        assert_eq!(p.validate(NOW)[0].problem, Problem::Future);
        p.timer = Timer::Since { start: 1_765_000 };
        assert_eq!(p.validate(NOW)[0].problem, Problem::Timestamp);
        p.timer = Timer::Since { start: NOW - 1 };
        assert!(p.validate(NOW).is_empty());
    }

    #[test]
    fn profile_file_format() {
        let mut p = profile();
        p.activity.details = "Coding".into();
        p.timer = Timer::Countdown { minutes: 25 };
        let saved = serde_json::to_value(&p).unwrap_or_default();
        assert_eq!(
            saved["timer"],
            json!({ "mode": "countdown", "minutes": 25 })
        );
        assert_eq!(saved["activity"]["details"], "Coding");
        // Times are not saved: they are set when the profile goes on air.
        assert!(saved["activity"].get("timestamps").is_none());
        let back: Profile = serde_json::from_value(saved).unwrap_or_default();
        assert_eq!(back, p);
    }

    #[test]
    fn missing_fields_take_defaults() {
        let parsed: Profile =
            serde_json::from_value(json!({ "id": "p2", "title": "Old" })).unwrap_or_default();
        assert_eq!(parsed.timer, Timer::SinceOn);
        assert_eq!(parsed.activity, Activity::default());
    }
}
