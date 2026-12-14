//! Activity fields, their checks against Discord's limits, and the payload
//! of `SET_ACTIVITY`.
//!
//! Text is trimmed before it is checked, and an empty field is left out of
//! the payload. Lengths are counted in characters.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

/// Limits from Discord's documentation of the activity object.
mod limits {
    pub const TEXT: (usize, usize) = (2, 128);
    pub const NAME: (usize, usize) = (2, 128);
    pub const IMAGE: (usize, usize) = (1, 300);
    pub const IMAGE_TEXT: (usize, usize) = (2, 128);
    pub const TEXT_URL: (usize, usize) = (2, 256);
    pub const IMAGE_URL: (usize, usize) = (1, 256);
    pub const PARTY_ID: (usize, usize) = (2, 128);
    pub const BUTTON_LABEL: (usize, usize) = (1, 32);
    pub const BUTTON_URL: (usize, usize) = (1, 512);
    pub const BUTTONS: usize = 2;
    pub const CLIENT_ID: (usize, usize) = (17, 20);
    /// 2001-09-09 in milliseconds. A smaller time is almost surely seconds.
    pub const TIMESTAMP_MIN: u64 = 1_000_000_000_000;
    /// Year 5138 in milliseconds.
    pub const TIMESTAMP_MAX: u64 = 100_000_000_000_000;
}

/// What the activity line says. `SET_ACTIVITY` accepts only these four.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    #[default]
    Playing,
    Listening,
    Watching,
    Competing,
}

impl Kind {
    fn code(self) -> u8 {
        match self {
            Self::Playing => 0,
            Self::Listening => 2,
            Self::Watching => 3,
            Self::Competing => 5,
        }
    }
}

/// Which text Discord shows next to the name in the member list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StatusDisplay {
    #[default]
    Name,
    State,
    Details,
}

impl StatusDisplay {
    fn code(self) -> u8 {
        match self {
            Self::Name => 0,
            Self::State => 1,
            Self::Details => 2,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Image {
    /// Asset key of the app or an image link.
    pub image: String,
    /// Hover text.
    pub text: String,
    /// Link opened on click.
    pub url: String,
}

/// Times in milliseconds since the Unix epoch.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Timestamps {
    pub start: Option<u64>,
    pub end: Option<u64>,
}

impl Timestamps {
    pub fn is_empty(&self) -> bool {
        self.start.is_none() && self.end.is_none()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Party {
    pub id: String,
    pub size: Option<u32>,
    /// Without a maximum Discord shows only the current size.
    pub max: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Button {
    pub label: String,
    pub url: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Activity {
    pub kind: Kind,
    pub status_display: StatusDisplay,
    /// Replaces the app name. Empty keeps the name from the Developer Portal.
    pub name: String,
    pub details: String,
    pub details_url: String,
    pub state: String,
    pub state_url: String,
    pub large: Image,
    pub small: Image,
    /// Profiles keep a timer mode instead and fill this in when they go on air.
    #[serde(skip_serializing_if = "Timestamps::is_empty")]
    pub timestamps: Timestamps,
    pub party: Party,
    pub buttons: Vec<Button>,
}

/// What the window asks the core to show.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Request {
    pub client_id: String,
    pub activity: Activity,
}

/// One problem with one field. `field` is a path such as `buttons.1.url`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FieldError {
    pub field: String,
    pub problem: Problem,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Problem {
    /// Text length outside `min..=max` characters.
    Length { min: usize, max: usize },
    /// Not an `http://` or `https://` link.
    Url,
    /// Not 17 to 20 digits.
    ClientId,
    /// The field needs the one named here.
    Needs { field: String },
    /// Start after end, or party size above its maximum.
    Order,
    /// Not a time in milliseconds.
    Timestamp,
    /// Size below 1.
    Positive,
    /// More items than allowed.
    TooMany { max: usize },
    /// A number outside `min..=max`.
    Range { min: u64, max: u64 },
    /// A time that has not come yet.
    Future,
}

impl Request {
    /// Checks every field and returns all problems, in form order.
    pub fn validate(&self) -> Vec<FieldError> {
        let mut errors = Errors::default();
        let id = self.client_id.trim();
        if id.is_empty() {
            errors.add("clientId", Problem::ClientId);
        } else {
            let (min, max) = limits::CLIENT_ID;
            let digits = id.bytes().all(|b| b.is_ascii_digit());
            if !digits || !(min..=max).contains(&id.len()) {
                errors.add("clientId", Problem::ClientId);
            }
        }
        self.activity.check(&mut errors);
        errors.0
    }

    pub fn client_id(&self) -> &str {
        self.client_id.trim()
    }
}

impl Activity {
    fn check(&self, errors: &mut Errors) {
        errors.text("name", &self.name, limits::NAME);
        errors.text("details", &self.details, limits::TEXT);
        errors.link("detailsUrl", &self.details_url, limits::TEXT_URL);
        errors.needs("detailsUrl", &self.details_url, "details", &self.details);
        errors.text("state", &self.state, limits::TEXT);
        errors.link("stateUrl", &self.state_url, limits::TEXT_URL);
        errors.needs("stateUrl", &self.state_url, "state", &self.state);
        for (prefix, image) in [("large", &self.large), ("small", &self.small)] {
            errors.image(&format!("{prefix}.image"), &image.image);
            errors.text(&format!("{prefix}.text"), &image.text, limits::IMAGE_TEXT);
            errors.link(&format!("{prefix}.url"), &image.url, limits::IMAGE_URL);
            for field in ["text", "url"] {
                let value = if field == "text" {
                    &image.text
                } else {
                    &image.url
                };
                errors.needs(
                    &format!("{prefix}.{field}"),
                    value,
                    &format!("{prefix}.image"),
                    &image.image,
                );
            }
        }
        self.check_timestamps(errors);
        self.check_party(errors);
        self.check_buttons(errors);
    }

    fn check_timestamps(&self, errors: &mut Errors) {
        let Timestamps { start, end } = self.timestamps;
        for (field, value) in [("timestamps.start", start), ("timestamps.end", end)] {
            if let Some(ms) = value
                && !(limits::TIMESTAMP_MIN..=limits::TIMESTAMP_MAX).contains(&ms)
            {
                errors.add(field, Problem::Timestamp);
            }
        }
        if let (Some(start), Some(end)) = (start, end)
            && start > end
        {
            errors.add("timestamps.end", Problem::Order);
        }
    }

    fn check_party(&self, errors: &mut Errors) {
        let party = &self.party;
        errors.text("party.id", &party.id, limits::PARTY_ID);
        if party.size == Some(0) {
            errors.add("party.size", Problem::Positive);
        }
        match (party.size, party.max) {
            (None, Some(_)) => errors.add(
                "party.max",
                Problem::Needs {
                    field: "party.size".into(),
                },
            ),
            (Some(size), Some(max)) if max < size => errors.add("party.max", Problem::Order),
            _ => {}
        }
    }

    fn check_buttons(&self, errors: &mut Errors) {
        if self.buttons.len() > limits::BUTTONS {
            errors.add(
                "buttons",
                Problem::TooMany {
                    max: limits::BUTTONS,
                },
            );
        }
        for (i, button) in self.buttons.iter().enumerate() {
            let label = format!("buttons.{i}.label");
            let url = format!("buttons.{i}.url");
            let has_label = !button.label.trim().is_empty();
            let has_url = !button.url.trim().is_empty();
            if has_label != has_url {
                // A button needs both. Point at the missing half.
                let (missing, other) = if has_label {
                    (&url, &label)
                } else {
                    (&label, &url)
                };
                errors.add(
                    missing,
                    Problem::Needs {
                        field: other.clone(),
                    },
                );
            }
            errors.text(&label, &button.label, limits::BUTTON_LABEL);
            errors.link(&url, &button.url, limits::BUTTON_URL);
        }
    }

    /// Builds the `activity` object of `SET_ACTIVITY`. Call it only on a
    /// request that passed [`Request::validate`].
    pub fn payload(&self) -> Value {
        let mut activity = Map::new();
        activity.insert("type".into(), json!(self.kind.code()));
        activity.insert(
            "status_display_type".into(),
            json!(self.status_display.code()),
        );
        put(&mut activity, "name", &self.name);
        put(&mut activity, "details", &self.details);
        if has(&self.details) {
            put(&mut activity, "details_url", &self.details_url);
        }
        put(&mut activity, "state", &self.state);
        if has(&self.state) {
            put(&mut activity, "state_url", &self.state_url);
        }

        let mut assets = Map::new();
        for (prefix, image) in [("large", &self.large), ("small", &self.small)] {
            if has(&image.image) {
                put(&mut assets, &format!("{prefix}_image"), &image.image);
                put(&mut assets, &format!("{prefix}_text"), &image.text);
                put(&mut assets, &format!("{prefix}_url"), &image.url);
            }
        }
        if !assets.is_empty() {
            activity.insert("assets".into(), Value::Object(assets));
        }

        let mut timestamps = Map::new();
        if let Some(start) = self.timestamps.start {
            timestamps.insert("start".into(), json!(start));
        }
        if let Some(end) = self.timestamps.end {
            timestamps.insert("end".into(), json!(end));
        }
        if !timestamps.is_empty() {
            activity.insert("timestamps".into(), Value::Object(timestamps));
        }

        let mut party = Map::new();
        put(&mut party, "id", &self.party.id);
        if let Some(size) = self.party.size {
            party.insert("size".into(), json!([size, self.party.max.unwrap_or(0)]));
        }
        if !party.is_empty() {
            activity.insert("party".into(), Value::Object(party));
        }

        let buttons: Vec<Value> = self
            .buttons
            .iter()
            .filter(|button| has(&button.label) && has(&button.url))
            .take(limits::BUTTONS)
            .map(|button| json!({ "label": button.label.trim(), "url": button.url.trim() }))
            .collect();
        if !buttons.is_empty() {
            activity.insert("buttons".into(), Value::Array(buttons));
        }
        Value::Object(activity)
    }
}

fn has(text: &str) -> bool {
    !text.trim().is_empty()
}

fn put(map: &mut Map<String, Value>, key: &str, text: &str) {
    let text = text.trim();
    if !text.is_empty() {
        map.insert(key.into(), Value::String(text.into()));
    }
}

/// An `http` or `https` link with a host and no spaces.
fn is_web_link(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    let Some(rest) = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
    else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    !host.is_empty() && !text.chars().any(|c| c.is_whitespace() || c.is_control())
}

#[derive(Default)]
struct Errors(Vec<FieldError>);

impl Errors {
    fn add(&mut self, field: &str, problem: Problem) {
        self.0.push(FieldError {
            field: field.into(),
            problem,
        });
    }

    /// Optional text: empty is fine, otherwise within the length limits.
    fn text(&mut self, field: &str, text: &str, (min, max): (usize, usize)) {
        let len = text.trim().chars().count();
        if len != 0 && !(min..=max).contains(&len) {
            self.add(field, Problem::Length { min, max });
        }
    }

    /// Optional link: empty is fine, otherwise a web link within the limits.
    fn link(&mut self, field: &str, text: &str, limits: (usize, usize)) {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return;
        }
        if !is_web_link(trimmed) {
            self.add(field, Problem::Url);
        } else {
            self.text(field, trimmed, limits);
        }
    }

    /// Optional image: an asset key, or a web link if it looks like one.
    fn image(&mut self, field: &str, text: &str) {
        let trimmed = text.trim();
        if trimmed.contains("://") && !is_web_link(trimmed) {
            self.add(field, Problem::Url);
        } else {
            self.text(field, trimmed, limits::IMAGE);
        }
    }

    /// `value` only makes sense together with `other`.
    fn needs(&mut self, field: &str, value: &str, other_field: &str, other: &str) {
        if has(value) && !has(other) {
            self.add(
                field,
                Problem::Needs {
                    field: other_field.into(),
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "1234567890123456789";

    fn request(activity: Activity) -> Request {
        Request {
            client_id: ID.into(),
            activity,
        }
    }

    fn fields(request: &Request) -> Vec<String> {
        request.validate().into_iter().map(|e| e.field).collect()
    }

    #[test]
    fn empty_activity_is_valid() {
        assert!(request(Activity::default()).validate().is_empty());
    }

    #[test]
    fn client_id_must_be_17_to_20_digits() {
        for id in [
            "",
            "abc",
            "1234567890123456",
            "123456789012345678901",
            "12345678901234567a",
        ] {
            let req = Request {
                client_id: id.into(),
                ..Request::default()
            };
            assert_eq!(fields(&req), ["clientId"], "{id}");
        }
        for id in [
            "12345678901234567",
            " 1234567890123456789 ",
            "12345678901234567890",
        ] {
            let req = Request {
                client_id: id.into(),
                ..Request::default()
            };
            assert!(req.validate().is_empty(), "{id}");
        }
    }

    #[test]
    fn text_fields_follow_discord_limits() {
        let long = "x".repeat(129);
        let req = request(Activity {
            name: "x".into(),
            details: "x".into(),
            state: long.clone(),
            large: Image {
                image: "x".repeat(301),
                text: "x".into(),
                ..Image::default()
            },
            ..Activity::default()
        });
        assert_eq!(
            req.validate(),
            [
                ("name", 2, 128),
                ("details", 2, 128),
                ("state", 2, 128),
                ("large.image", 1, 300),
                ("large.text", 2, 128),
            ]
            .map(|(field, min, max)| FieldError {
                field: field.into(),
                problem: Problem::Length { min, max },
            })
        );

        let ok = request(Activity {
            name: "ab".into(),
            details: "x".repeat(128),
            state: "  ab  ".into(),
            large: Image {
                image: "k".into(),
                text: "ab".into(),
                ..Image::default()
            },
            ..Activity::default()
        });
        assert!(ok.validate().is_empty());
    }

    #[test]
    fn length_counts_characters_not_bytes() {
        let req = request(Activity {
            details: "я".repeat(128),
            ..Activity::default()
        });
        assert!(req.validate().is_empty());
    }

    #[test]
    fn links_must_be_web_links_within_limits() {
        let req = request(Activity {
            details: "Hello".into(),
            details_url: "ftp://example.com".into(),
            state: "World".into(),
            state_url: format!("https://e.com/{}", "a".repeat(250)),
            large: Image {
                image: "https://".into(),
                url: "https://example.com/a b".into(),
                ..Image::default()
            },
            small: Image {
                image: "key".into(),
                url: format!("https://e.com/{}", "a".repeat(250)),
                ..Image::default()
            },
            ..Activity::default()
        });
        assert_eq!(
            fields(&req),
            [
                "detailsUrl",
                "stateUrl",
                "large.image",
                "large.url",
                "small.url"
            ]
        );
        assert_eq!(
            req.validate()[1].problem,
            Problem::Length { min: 2, max: 256 }
        );
        assert_eq!(
            req.validate()[4].problem,
            Problem::Length { min: 1, max: 256 }
        );
    }

    #[test]
    fn link_without_its_text_is_an_error() {
        let req = request(Activity {
            details_url: "https://example.com".into(),
            small: Image {
                text: "Hover".into(),
                ..Image::default()
            },
            ..Activity::default()
        });
        assert_eq!(fields(&req), ["detailsUrl", "small.text"]);
        assert_eq!(
            req.validate()[0].problem,
            Problem::Needs {
                field: "details".into()
            }
        );
    }

    #[test]
    fn image_link_is_accepted_as_image() {
        let req = request(Activity {
            large: Image {
                image: "https://media.example.com/cat.gif".into(),
                ..Image::default()
            },
            ..Activity::default()
        });
        assert!(req.validate().is_empty());
    }

    #[test]
    fn timestamps_must_be_milliseconds_in_order() {
        let seconds = request(Activity {
            timestamps: Timestamps {
                start: Some(1_765_000_000),
                end: None,
            },
            ..Activity::default()
        });
        assert_eq!(seconds.validate()[0].problem, Problem::Timestamp);

        let reversed = request(Activity {
            timestamps: Timestamps {
                start: Some(1_765_000_100_000),
                end: Some(1_765_000_000_000),
            },
            ..Activity::default()
        });
        assert_eq!(
            reversed.validate(),
            [FieldError {
                field: "timestamps.end".into(),
                problem: Problem::Order
            }]
        );
    }

    #[test]
    fn party_follows_discord_limits() {
        let bad = request(Activity {
            party: Party {
                id: "x".into(),
                size: Some(3),
                max: Some(2),
            },
            ..Activity::default()
        });
        assert_eq!(fields(&bad), ["party.id", "party.max"]);

        let zero = request(Activity {
            party: Party {
                size: Some(0),
                ..Party::default()
            },
            ..Activity::default()
        });
        assert_eq!(zero.validate()[0].problem, Problem::Positive);

        let max_only = request(Activity {
            party: Party {
                max: Some(5),
                ..Party::default()
            },
            ..Activity::default()
        });
        assert_eq!(fields(&max_only), ["party.max"]);
    }

    #[test]
    fn buttons_follow_discord_limits() {
        let button = |label: &str, url: &str| Button {
            label: label.into(),
            url: url.into(),
        };
        let req = request(Activity {
            buttons: vec![
                button(&"x".repeat(33), "https://example.com"),
                button("Site", ""),
                button("Third", "https://example.com"),
            ],
            ..Activity::default()
        });
        assert_eq!(
            fields(&req),
            ["buttons", "buttons.0.label", "buttons.1.url"]
        );

        let long_url = request(Activity {
            buttons: vec![button("Ok", &format!("https://e.com/{}", "a".repeat(500)))],
            ..Activity::default()
        });
        assert_eq!(
            long_url.validate()[0].problem,
            Problem::Length { min: 1, max: 512 }
        );
    }

    #[test]
    fn payload_uses_discord_names_and_skips_empty_fields() {
        let activity = Activity {
            kind: Kind::Listening,
            status_display: StatusDisplay::Details,
            name: " Radio ".into(),
            details: "Song".into(),
            details_url: "https://example.com/song".into(),
            state: "".into(),
            state_url: "https://example.com/ignored".into(),
            large: Image {
                image: "cover".into(),
                text: "Album".into(),
                url: String::new(),
            },
            small: Image {
                image: String::new(),
                text: "ignored".into(),
                url: String::new(),
            },
            timestamps: Timestamps {
                start: Some(1_765_000_000_000),
                end: Some(1_765_000_180_000),
            },
            party: Party {
                id: "room".into(),
                size: Some(2),
                max: Some(5),
            },
            buttons: vec![
                Button {
                    label: "Listen".into(),
                    url: "https://example.com".into(),
                },
                Button::default(),
            ],
        };
        assert_eq!(
            activity.payload(),
            json!({
                "type": 2,
                "status_display_type": 2,
                "name": "Radio",
                "details": "Song",
                "details_url": "https://example.com/song",
                "assets": { "large_image": "cover", "large_text": "Album" },
                "timestamps": { "start": 1_765_000_000_000_u64, "end": 1_765_000_180_000_u64 },
                "party": { "id": "room", "size": [2, 5] },
                "buttons": [{ "label": "Listen", "url": "https://example.com" }],
            })
        );
    }

    #[test]
    fn payload_of_empty_activity_has_only_type() {
        assert_eq!(
            Activity::default().payload(),
            json!({ "type": 0, "status_display_type": 0 })
        );
    }

    #[test]
    fn party_without_maximum_sends_zero() {
        let activity = Activity {
            party: Party {
                size: Some(3),
                ..Party::default()
            },
            ..Activity::default()
        };
        assert_eq!(activity.payload()["party"], json!({ "size": [3, 0] }));
    }

    #[test]
    fn request_reads_window_json() {
        let parsed: Result<Request, _> = serde_json::from_value(json!({
            "clientId": ID,
            "activity": {
                "kind": "watching",
                "statusDisplay": "state",
                "details": "Film",
                "large": { "image": "poster" },
                "timestamps": { "start": 1_765_000_000_000_u64 },
                "buttons": [{ "label": "Trailer", "url": "https://example.com" }]
            }
        }));
        let Ok(parsed) = parsed else {
            panic!("request does not parse: {parsed:?}");
        };
        assert_eq!(parsed.activity.kind, Kind::Watching);
        assert_eq!(parsed.activity.status_display, StatusDisplay::State);
        assert_eq!(parsed.activity.large.image, "poster");
        assert!(parsed.validate().is_empty());
    }
}
