use std::collections::HashSet;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use rolebot_core::models::{NewEntry, NewPanel, Panel};
use serde::{Deserialize, Serialize};

use crate::auth::CurrentUser;
use crate::discord;
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

#[derive(Serialize)]
pub struct PanelDto {
    id: i64,
    channel_id: String,
    message_id: String,
    title: String,
    description: String,
    color: Option<String>,
    created_at: String,
    jump_url: String,
    entries: Vec<EntryDto>,
}

#[derive(Serialize, Deserialize)]
pub struct EntryDto {
    emoji: String,
    role_id: String,
    #[serde(default)]
    label: String,
}

impl From<Panel> for PanelDto {
    fn from(p: Panel) -> Self {
        Self {
            jump_url: format!(
                "https://discord.com/channels/{}/{}/{}",
                p.guild_id, p.channel_id, p.message_id
            ),
            id: p.id,
            channel_id: p.channel_id.to_string(),
            message_id: p.message_id.to_string(),
            title: p.title,
            description: p.description,
            color: p.color.map(|c| format!("#{c:06x}")),
            created_at: p.created_at,
            entries: p
                .entries
                .into_iter()
                .map(|e| EntryDto {
                    emoji: e.emoji,
                    role_id: e.role_id.to_string(),
                    label: e.label,
                })
                .collect(),
        }
    }
}

pub async fn list(
    State(state): State<AppState>,
    current: CurrentUser,
    Path(guild_id): Path<String>,
) -> ApiResult<Json<Vec<PanelDto>>> {
    current.require_guild(&state, &guild_id).await?;
    let guild = discord::parse_guild_id(&guild_id)?;
    let panels = state
        .reaction_roles
        .repo()
        .list_for_guild(guild.get())
        .await?;
    Ok(Json(panels.into_iter().map(Into::into).collect()))
}

#[derive(Deserialize)]
pub struct CreatePanel {
    channel_id: String,
    title: String,
    #[serde(default)]
    description: String,
    /// `#rrggbb`
    color: Option<String>,
    entries: Vec<EntryDto>,
}

pub async fn create(
    State(state): State<AppState>,
    current: CurrentUser,
    Path(guild_id): Path<String>,
    Json(body): Json<CreatePanel>,
) -> ApiResult<(StatusCode, Json<PanelDto>)> {
    let user_guild = current.require_guild(&state, &guild_id).await?;
    let guild = discord::parse_guild_id(&guild_id)?;

    // Never trust ids from the client: the channel and every role must
    // belong to this guild, and every role must be one this user may give.
    let channels = discord::text_channels(&state, guild).await?;
    if !channels.iter().any(|c| c.id == body.channel_id) {
        return Err(ApiError::bad_request("請選擇這個伺服器裡的文字頻道。"));
    }

    let roles = discord::roles(&state, guild, &user_guild, current.user_id()).await?;
    if !roles.bot_can_manage_roles {
        return Err(ApiError::bad_request(
            "機器人沒有「管理身分組」權限，無法發放身分組。",
        ));
    }
    let usable: HashSet<&str> = roles
        .roles
        .iter()
        .filter(|r| r.blocked_reason.is_none())
        .map(|r| r.id.as_str())
        .collect();

    let mut entries = Vec::with_capacity(body.entries.len());
    for e in &body.entries {
        if !usable.contains(e.role_id.as_str()) {
            return Err(ApiError::bad_request(
                "有身分組無法由機器人發放，請重新選擇。",
            ));
        }
        let role_id = e
            .role_id
            .parse()
            .map_err(|_| ApiError::bad_request("身分組 ID 無效。"))?;
        entries.push(NewEntry {
            emoji: e.emoji.clone(),
            role_id,
            label: e.label.clone(),
        });
    }

    let color = body
        .color
        .as_deref()
        .map(|c| u32::from_str_radix(c.trim_start_matches('#'), 16))
        .transpose()
        .map_err(|_| ApiError::bad_request("顏色格式應為 #rrggbb。"))?;

    let panel = state
        .reaction_roles
        .create(NewPanel {
            guild_id: guild.get(),
            channel_id: body
                .channel_id
                .parse()
                .map_err(|_| ApiError::bad_request("頻道 ID 無效。"))?,
            title: body.title,
            description: body.description,
            color,
            created_by: current.user_id(),
            entries,
        })
        .await?;

    Ok((StatusCode::CREATED, Json(panel.into())))
}

pub async fn remove(
    State(state): State<AppState>,
    current: CurrentUser,
    Path((guild_id, panel_id)): Path<(String, i64)>,
) -> ApiResult<StatusCode> {
    current.require_guild(&state, &guild_id).await?;
    let guild = discord::parse_guild_id(&guild_id)?;
    state.reaction_roles.delete(guild.get(), panel_id).await?;
    Ok(StatusCode::NO_CONTENT)
}
