//! Read-only lookups made with the bot token.

use std::collections::HashSet;

use serenity::all::{ChannelType, GuildId, GuildPagination, Permissions, RoleId, UserId};

use crate::auth::UserGuild;
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

/// Ids of every guild the bot is in.
pub async fn bot_guild_ids(state: &AppState) -> ApiResult<HashSet<String>> {
    let mut ids = HashSet::new();
    let mut after = None;
    loop {
        let page = state
            .http
            .get_guilds(after.map(GuildPagination::After), Some(200))
            .await?;
        let done = page.len() < 200;
        after = page.last().map(|g| g.id);
        ids.extend(page.into_iter().map(|g| g.id.to_string()));
        if done {
            break;
        }
    }
    Ok(ids)
}

pub fn parse_guild_id(raw: &str) -> ApiResult<GuildId> {
    raw.parse::<u64>()
        .ok()
        .filter(|id| *id != 0)
        .map(GuildId::new)
        .ok_or(ApiError::NotFound)
}

pub struct ChannelInfo {
    pub id: String,
    pub name: String,
    pub category: Option<String>,
}

/// Text and announcement channels, ordered as in the Discord sidebar.
pub async fn text_channels(state: &AppState, guild: GuildId) -> ApiResult<Vec<ChannelInfo>> {
    let channels = state.http.get_channels(guild).await.map_err(|err| {
        tracing::debug!(%err, "get_channels failed");
        ApiError::Conflict("機器人還不在這個伺服器，請先邀請它。".into())
    })?;

    let category = |id| {
        channels
            .iter()
            .find(|c| c.id == id && c.kind == ChannelType::Category)
    };

    let mut text: Vec<_> = channels
        .iter()
        .filter(|c| matches!(c.kind, ChannelType::Text | ChannelType::News))
        .collect();
    text.sort_by_key(|c| {
        let cat_pos = c
            .parent_id
            .and_then(category)
            .map(|p| p.position as i32)
            .unwrap_or(-1);
        (cat_pos, c.position)
    });

    Ok(text
        .into_iter()
        .map(|c| ChannelInfo {
            id: c.id.to_string(),
            name: c.name.clone(),
            category: c.parent_id.and_then(category).map(|p| p.name.clone()),
        })
        .collect())
}

pub struct RoleInfo {
    pub id: String,
    pub name: String,
    pub color: u32,
    /// `None` when the role can be handed out; otherwise why not.
    pub blocked_reason: Option<&'static str>,
}

pub struct RoleOverview {
    pub bot_can_manage_roles: bool,
    pub roles: Vec<RoleInfo>,
}

/// Roles that a panel could give out, with the reason when one can't.
///
/// A role is usable when it is below the bot's highest role (Discord's rule)
/// and below the dashboard user's highest role (so a panel can't be used to
/// hand out roles the user couldn't assign themselves).
pub async fn roles(
    state: &AppState,
    guild: GuildId,
    user: &UserGuild,
    user_id: u64,
) -> ApiResult<RoleOverview> {
    let roles = state.http.get_guild_roles(guild).await?;
    let bot = state.http.get_member(guild, state.bot_user_id).await?;

    let everyone = RoleId::new(guild.get());
    let top_of = |ids: &[RoleId]| {
        roles
            .iter()
            .filter(|r| ids.contains(&r.id))
            .map(|r| r.position)
            .max()
            .unwrap_or(0)
    };
    let bot_top = top_of(&bot.roles);

    let bot_perms = roles
        .iter()
        .filter(|r| r.id == everyone || bot.roles.contains(&r.id))
        .fold(Permissions::empty(), |acc, r| acc | r.permissions);
    let bot_can_manage_roles = bot_perms.administrator() || bot_perms.manage_roles();

    let user_top = if user.is_admin() {
        None
    } else {
        let member = state.http.get_member(guild, UserId::new(user_id)).await?;
        Some(top_of(&member.roles))
    };

    let mut list: Vec<_> = roles
        .iter()
        .filter(|r| r.id != everyone && !r.managed)
        .collect();
    list.sort_by_key(|r| std::cmp::Reverse(r.position));

    Ok(RoleOverview {
        bot_can_manage_roles,
        roles: list
            .into_iter()
            .map(|r| RoleInfo {
                id: r.id.to_string(),
                name: r.name.clone(),
                color: r.colour.0,
                blocked_reason: if r.position >= bot_top {
                    Some("位置不低於機器人的最高身分組")
                } else if user_top.is_some_and(|top| r.position >= top) {
                    Some("位置不低於你的最高身分組")
                } else {
                    None
                },
            })
            .collect(),
    })
}

pub struct EmojiInfo {
    pub id: String,
    pub name: String,
    pub value: String,
    pub url: String,
}

pub async fn emojis(state: &AppState, guild: GuildId) -> ApiResult<Vec<EmojiInfo>> {
    Ok(state
        .http
        .get_emojis(guild)
        .await?
        .into_iter()
        .filter(|e| e.available)
        .map(|e| EmojiInfo {
            id: e.id.to_string(),
            value: format!(
                "<{}:{}:{}>",
                if e.animated { "a" } else { "" },
                e.name,
                e.id
            ),
            url: e.url(),
            name: e.name,
        })
        .collect())
}
