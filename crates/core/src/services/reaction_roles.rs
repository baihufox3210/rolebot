use std::collections::HashSet;
use std::sync::Arc;

use serenity::all::{
    ButtonStyle, ChannelId, Colour, CreateActionRow, CreateButton, CreateEmbed, CreateMessage,
    Http, MessageId, ReactionType,
};

use crate::emoji;
use crate::models::{NewEntry, NewPanel, Panel, PanelEntry};
use crate::repo::{PanelRecord, ReactionRoleRepo};
use crate::{CoreError, CoreResult};

/// Kept at Discord's reaction limit so older panels and new ones behave alike.
pub const MAX_ENTRIES: usize = 20;
const MAX_TITLE: usize = 256;
const MAX_DESCRIPTION: usize = 3500;
/// Discord limits a button label to 80 characters.
const MAX_LABEL: usize = 80;

/// Creates and removes role panels: posts the message with one button per
/// emoji, and records the mapping so the gateway handler can act on it.
#[derive(Clone)]
pub struct ReactionRoleService {
    http: Arc<Http>,
    repo: ReactionRoleRepo,
}

impl ReactionRoleService {
    pub fn new(http: Arc<Http>, repo: ReactionRoleRepo) -> Self {
        Self { http, repo }
    }

    pub fn repo(&self) -> &ReactionRoleRepo {
        &self.repo
    }

    pub async fn create(&self, input: NewPanel) -> CoreResult<Panel> {
        let title = input.title.trim();
        let description = input.description.trim();
        validate_text(title, description)?;
        let parsed = parse_entries(&input.entries)?;

        let channel = ChannelId::new(input.channel_id);

        let mut embed = CreateEmbed::new()
            .title(title)
            .description(build_description(description, &parsed));
        if let Some(color) = input.color {
            embed = embed.colour(Colour::new(color));
        }

        // One button per entry, five to a row. The button shows the emoji; the
        // emoji key rides along in the custom id so the handler can look up the role.
        let rows: Vec<CreateActionRow> = parsed
            .chunks(5)
            .map(|chunk| {
                CreateActionRow::Buttons(
                    chunk
                        .iter()
                        .map(|(reaction, _, label)| {
                            let button = CreateButton::new(format!(
                                "rr:{}",
                                emoji::key(reaction).unwrap_or_default()
                            ))
                            .style(ButtonStyle::Secondary)
                            .emoji(reaction.clone());
                            if label.is_empty() {
                                button
                            } else {
                                button.label(label)
                            }
                        })
                        .collect(),
                )
            })
            .collect();

        let message = channel
            .send_message(
                &self.http,
                CreateMessage::new().embed(embed).components(rows),
            )
            .await
            .map_err(|err| {
                CoreError::validation(format!(
                    "無法發送訊息：{err}。請確認表情符號存在，且機器人在該頻道有「檢視頻道」與「發送訊息」權限。"
                ))
            })?;

        let entries: Vec<PanelEntry> = parsed
            .iter()
            .map(|(reaction, role_id, label)| PanelEntry {
                emoji: emoji::to_storage(reaction),
                emoji_key: emoji::key(reaction).unwrap_or_default(),
                role_id: *role_id,
                label: label.clone(),
            })
            .collect();

        let saved = self
            .repo
            .insert(PanelRecord {
                guild_id: input.guild_id,
                channel_id: input.channel_id,
                message_id: message.id.get(),
                title,
                description,
                color: input.color,
                created_by: input.created_by,
                entries: &entries,
            })
            .await;

        let panel_id = match saved {
            Ok(id) => id,
            Err(err) => {
                let _ = message.delete(&self.http).await;
                return Err(err);
            }
        };

        self.repo
            .get(input.guild_id, panel_id)
            .await?
            .ok_or(CoreError::NotFound)
    }

    /// Delete the panel record and, if it still exists, its Discord message.
    pub async fn delete(&self, guild_id: u64, panel_id: i64) -> CoreResult<()> {
        let panel = self
            .repo
            .get(guild_id, panel_id)
            .await?
            .ok_or(CoreError::NotFound)?;

        let result = self
            .http
            .delete_message(
                ChannelId::new(panel.channel_id),
                MessageId::new(panel.message_id),
                Some("Reaction role panel deleted from dashboard"),
            )
            .await;
        if let Err(err) = result {
            // Already gone or no access: the record still goes.
            tracing::warn!(panel_id, %err, "could not delete panel message");
        }

        self.repo.delete(panel_id).await
    }
}

fn validate_text(title: &str, description: &str) -> CoreResult<()> {
    if title.is_empty() {
        return Err(CoreError::validation("請替訊息加上標題。"));
    }
    if title.chars().count() > MAX_TITLE {
        return Err(CoreError::validation(format!("標題超過 {MAX_TITLE} 字。")));
    }
    if description.chars().count() > MAX_DESCRIPTION {
        return Err(CoreError::validation(format!(
            "內文超過 {MAX_DESCRIPTION} 字。"
        )));
    }
    Ok(())
}

fn parse_entries(raw: &[NewEntry]) -> CoreResult<Vec<(ReactionType, u64, String)>> {
    if raw.is_empty() {
        return Err(CoreError::validation("至少要設定一組表情符號與身分組。"));
    }
    if raw.len() > MAX_ENTRIES {
        return Err(CoreError::validation(format!(
            "Discord 每則訊息最多只能有 {MAX_ENTRIES} 組。"
        )));
    }

    let mut seen = HashSet::new();
    raw.iter()
        .map(|entry| {
            let text = &entry.emoji;
            let reaction = emoji::parse(text)?;
            let key = emoji::key(&reaction)
                .ok_or_else(|| CoreError::validation("不支援這個表情符號。"))?;
            if !seen.insert(key) {
                return Err(CoreError::validation(format!("{text} 重複使用了。")));
            }
            let label = entry.label.trim();
            if label.chars().count() > MAX_LABEL {
                return Err(CoreError::validation(format!(
                    "按鈕名稱「{label}」超過 {MAX_LABEL} 字。"
                )));
            }
            Ok((reaction, entry.role_id, label.to_owned()))
        })
        .collect()
}

/// The embed lists the mapping so members know what each reaction does.
fn build_description(description: &str, entries: &[(ReactionType, u64, String)]) -> String {
    let legend = entries
        .iter()
        .map(|(reaction, role, _)| format!("{}  <@&{}>", emoji::to_storage(reaction), role))
        .collect::<Vec<_>>()
        .join("\n");

    if description.is_empty() {
        legend
    } else {
        format!("{description}\n\n{legend}")
    }
}
