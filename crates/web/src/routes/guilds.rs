use axum::extract::{Path, Query, State};
use axum::Json;
use serde::{Deserialize, Serialize};

use crate::auth::CurrentUser;
use crate::discord;
use crate::error::ApiResult;
use crate::state::AppState;

#[derive(Deserialize)]
pub struct ListQuery {
    #[serde(default)]
    refresh: bool,
}

#[derive(Serialize)]
pub struct GuildSummary {
    id: String,
    name: String,
    icon_url: Option<String>,
    bot_present: bool,
    invite_url: String,
}

/// Guilds the user manages, each marked with whether the bot is already in it.
pub async fn list(
    State(state): State<AppState>,
    current: CurrentUser,
    Query(q): Query<ListQuery>,
) -> ApiResult<Json<Vec<GuildSummary>>> {
    let guilds = current.manageable_guilds(&state, q.refresh).await?;
    let bot_in = discord::bot_guild_ids(&state).await?;

    let mut out: Vec<GuildSummary> = guilds
        .into_iter()
        .map(|g| GuildSummary {
            bot_present: bot_in.contains(&g.id),
            invite_url: state.invite_url(&g.id),
            icon_url: g.icon_url(),
            id: g.id,
            name: g.name,
        })
        .collect();
    out.sort_by(|a, b| {
        b.bot_present
            .cmp(&a.bot_present)
            .then_with(|| a.name.cmp(&b.name))
    });
    Ok(Json(out))
}

#[derive(Serialize)]
pub struct GuildDetail {
    id: String,
    name: String,
    icon_url: Option<String>,
    bot_can_manage_roles: bool,
    channels: Vec<Channel>,
    roles: Vec<Role>,
    emojis: Vec<Emoji>,
}

#[derive(Serialize)]
struct Channel {
    id: String,
    name: String,
    category: Option<String>,
}

#[derive(Serialize)]
struct Role {
    id: String,
    name: String,
    /// `#rrggbb`, or `null` for roles without a colour.
    color: Option<String>,
    assignable: bool,
    reason: Option<&'static str>,
}

#[derive(Serialize)]
struct Emoji {
    id: String,
    name: String,
    value: String,
    url: String,
}

/// Everything the panel editor needs for one guild, in one request.
pub async fn detail(
    State(state): State<AppState>,
    current: CurrentUser,
    Path(guild_id): Path<String>,
) -> ApiResult<Json<GuildDetail>> {
    let user_guild = current.require_guild(&state, &guild_id).await?;
    let guild = discord::parse_guild_id(&guild_id)?;

    let channels = discord::text_channels(&state, guild).await?;
    let (roles, emojis) = tokio::try_join!(
        discord::roles(&state, guild, &user_guild, current.user_id()),
        discord::emojis(&state, guild),
    )?;

    Ok(Json(GuildDetail {
        icon_url: user_guild.icon_url(),
        id: user_guild.id,
        name: user_guild.name,
        bot_can_manage_roles: roles.bot_can_manage_roles,
        channels: channels
            .into_iter()
            .map(|c| Channel {
                id: c.id,
                name: c.name,
                category: c.category,
            })
            .collect(),
        roles: roles
            .roles
            .into_iter()
            .map(|r| Role {
                id: r.id,
                name: r.name,
                color: (r.color != 0).then(|| format!("#{:06x}", r.color)),
                assignable: r.blocked_reason.is_none(),
                reason: r.blocked_reason,
            })
            .collect(),
        emojis: emojis
            .into_iter()
            .map(|e| Emoji {
                id: e.id,
                name: e.name,
                value: e.value,
                url: e.url,
            })
            .collect(),
    }))
}
