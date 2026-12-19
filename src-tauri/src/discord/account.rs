//! The Discord account a connection belongs to, as Discord's `READY` reports
//! it. Only what Discord sends to any app without a token: the window builds
//! the picture links from these ids and hashes.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    /// The user id, a snowflake.
    pub id: String,
    pub username: String,
    /// The name Discord shows instead of the username, if one is set.
    pub display_name: Option<String>,
    /// Avatar hash; `a_` in front marks an animated one.
    pub avatar: Option<String>,
    /// Asset of the avatar decoration (the frame around the avatar).
    pub decoration: Option<String>,
    /// The server tag shown next to the name.
    pub tag: Option<ServerTag>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerTag {
    pub guild_id: String,
    pub text: String,
    /// Hash of the small picture in front of the tag.
    pub badge: Option<String>,
}

impl Account {
    /// Reads the `user` object of `READY`. Values that do not look like
    /// Discord's are dropped, so they never end up in a link.
    pub fn from_ready(user: &Value) -> Option<Self> {
        let id = text(&user["id"]).filter(|id| snowflake(id))?;
        let username = text(&user["username"]).filter(|name| name.chars().count() <= 32)?;
        let display_name = text(&user["global_name"]).filter(|name| name.chars().count() <= 32);
        let avatar = text(&user["avatar"]).filter(|hash| image_hash(hash));
        let decoration =
            text(&user["avatar_decoration_data"]["asset"]).filter(|hash| image_hash(hash));
        Some(Self {
            id,
            username,
            display_name,
            avatar,
            decoration,
            tag: ServerTag::from_user(user),
        })
    }
}

impl ServerTag {
    fn from_user(user: &Value) -> Option<Self> {
        let guild = &user["primary_guild"];
        // `false` means the user took the tag off; a missing flag shows it.
        if guild["identity_enabled"] == Value::Bool(false) {
            return None;
        }
        let guild_id = text(&guild["identity_guild_id"]).filter(|id| snowflake(id))?;
        let tag = text(&guild["tag"]).filter(|tag| tag.chars().count() <= 8)?;
        let badge = text(&guild["badge"]).filter(|hash| image_hash(hash));
        Some(Self {
            guild_id,
            text: tag,
            badge,
        })
    }
}

/// A string that is not empty.
fn text(value: &Value) -> Option<String> {
    value
        .as_str()
        .filter(|text| !text.trim().is_empty())
        .map(str::to_owned)
}

fn snowflake(id: &str) -> bool {
    (1..=20).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_digit())
}

/// An image hash of Discord's CDN, such as `a_1269e74af4df7417b13759eae50c83dc`.
fn image_hash(hash: &str) -> bool {
    let hex = hash.strip_prefix("a_").unwrap_or(hash);
    (16..=64).contains(&hex.len()) && hex.bytes().all(|byte| byte.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const AVATAR: &str = "a_1269e74af4df7417b13759eae50c83dc";
    const PLAIN: &str = "1269e74af4df7417b13759eae50c83dc";

    #[test]
    fn reads_everything_discord_sends() {
        let user = json!({
            "id": "88515338000000000", "username": "rydve", "global_name": "Donatello",
            "avatar": AVATAR, "discriminator": "0",
            "avatar_decoration_data": { "asset": PLAIN, "sku_id": "1" },
            "primary_guild": {
                "identity_guild_id": "1100000000000000000", "identity_enabled": true,
                "tag": "BUSH", "badge": PLAIN
            }
        });
        let account = Account::from_ready(&user);
        assert_eq!(
            account,
            Some(Account {
                id: "88515338000000000".into(),
                username: "rydve".into(),
                display_name: Some("Donatello".into()),
                avatar: Some(AVATAR.into()),
                decoration: Some(PLAIN.into()),
                tag: Some(ServerTag {
                    guild_id: "1100000000000000000".into(),
                    text: "BUSH".into(),
                    badge: Some(PLAIN.into()),
                }),
            })
        );
    }

    #[test]
    fn minimal_user_keeps_only_names() {
        let user = json!({ "id": "1", "username": "bush", "global_name": null, "avatar": null });
        let account = Account::from_ready(&user);
        assert_eq!(account.as_ref().map(|a| a.username.as_str()), Some("bush"));
        assert_eq!(account.as_ref().and_then(|a| a.display_name.clone()), None);
        assert_eq!(account.and_then(|a| a.avatar), None);
    }

    #[test]
    fn foreign_values_are_dropped() {
        let user = json!({
            "id": "1", "username": "bush",
            "avatar": "../../evil", "avatar_decoration_data": { "asset": "x?y" },
            "primary_guild": { "identity_guild_id": "abc", "tag": "BUSH" }
        });
        let account = Account::from_ready(&user);
        assert_eq!(account.as_ref().and_then(|a| a.avatar.clone()), None);
        assert_eq!(account.as_ref().and_then(|a| a.decoration.clone()), None);
        assert_eq!(account.and_then(|a| a.tag), None);
    }

    #[test]
    fn hidden_tag_is_not_shown() {
        let user = json!({
            "id": "1", "username": "bush",
            "primary_guild": { "identity_guild_id": "2", "identity_enabled": false, "tag": "BUSH" }
        });
        assert_eq!(Account::from_ready(&user).and_then(|a| a.tag), None);
    }

    #[test]
    fn no_account_without_id() {
        assert_eq!(Account::from_ready(&json!({ "username": "bush" })), None);
        assert_eq!(
            Account::from_ready(&json!({ "id": "x1", "username": "bush" })),
            None
        );
    }
}
