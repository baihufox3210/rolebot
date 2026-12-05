//! Emoji parsing and the matching key used to look up reactions.
//!
//! Users type either a unicode emoji ("🎮") or a custom one ("<:pog:1234>").
//! Discord reports reactions back as `ReactionType`, so both sides are reduced
//! to one stable key: the unicode text without variation selectors, or the
//! custom emoji id.

use serenity::all::ReactionType;

use crate::{CoreError, CoreResult};

const VARIATION_SELECTOR_16: char = '\u{FE0F}';

/// Parse what a user typed into something we can send to Discord.
pub fn parse(input: &str) -> CoreResult<ReactionType> {
    let input = input.trim();
    if input.is_empty() {
        return Err(CoreError::validation("表情符號是空的。"));
    }

    if input.starts_with('<') {
        return ReactionType::try_from(input)
            .map_err(|_| CoreError::validation(format!("「{input}」不是有效的自訂表情符號。")));
    }

    if input.chars().any(|c| c.is_ascii_alphanumeric()) || input.chars().count() > 16 {
        return Err(CoreError::validation(format!(
            "「{input}」不是表情符號。請貼上 Unicode 表情符號，或從伺服器表情中挑選。"
        )));
    }

    Ok(ReactionType::Unicode(input.to_owned()))
}

/// Stable lookup key for a reaction.
pub fn key(reaction: &ReactionType) -> Option<String> {
    match reaction {
        ReactionType::Unicode(s) => {
            Some(s.chars().filter(|c| *c != VARIATION_SELECTOR_16).collect())
        }
        ReactionType::Custom { id, .. } => Some(id.to_string()),
        _ => None,
    }
}

/// The text form we store and later send back to Discord.
pub fn to_storage(reaction: &ReactionType) -> String {
    match reaction {
        ReactionType::Custom { animated, id, name } => format!(
            "<{}:{}:{}>",
            if *animated { "a" } else { "" },
            name.as_deref().unwrap_or("_"),
            id
        ),
        ReactionType::Unicode(s) => s.clone(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unicode_key_ignores_variation_selector() {
        let a = parse("❤️").unwrap();
        let b = ReactionType::Unicode("❤".into());
        assert_eq!(key(&a), key(&b));
    }

    #[test]
    fn custom_emoji_round_trip() {
        let r = parse("<:pog:123456789012345678>").unwrap();
        assert_eq!(key(&r).as_deref(), Some("123456789012345678"));
        assert_eq!(to_storage(&r), "<:pog:123456789012345678>");

        let animated = parse("<a:dance:42>").unwrap();
        assert_eq!(to_storage(&animated), "<a:dance:42>");
    }

    #[test]
    fn rejects_plain_text() {
        assert!(parse("hello").is_err());
        assert!(parse("  ").is_err());
    }
}
