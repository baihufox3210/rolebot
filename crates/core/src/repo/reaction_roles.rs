use sqlx::{FromRow, SqlitePool};

use super::{from_db, to_db};
use crate::models::{Panel, PanelEntry};
use crate::CoreResult;

#[derive(Clone)]
pub struct ReactionRoleRepo {
    pool: SqlitePool,
}

#[derive(FromRow)]
struct PanelRow {
    id: i64,
    guild_id: i64,
    channel_id: i64,
    message_id: i64,
    title: String,
    description: String,
    color: Option<i64>,
    created_by: i64,
    created_at: String,
}

#[derive(FromRow)]
struct EntryRow {
    panel_id: i64,
    emoji: String,
    emoji_key: String,
    role_id: i64,
    label: String,
}

impl PanelRow {
    fn into_panel(self, entries: Vec<PanelEntry>) -> Panel {
        Panel {
            id: self.id,
            guild_id: from_db(self.guild_id),
            channel_id: from_db(self.channel_id),
            message_id: from_db(self.message_id),
            title: self.title,
            description: self.description,
            color: self.color.map(|c| c as u32),
            created_by: from_db(self.created_by),
            created_at: self.created_at,
            entries,
        }
    }
}

impl From<EntryRow> for PanelEntry {
    fn from(row: EntryRow) -> Self {
        Self {
            emoji: row.emoji,
            emoji_key: row.emoji_key,
            role_id: from_db(row.role_id),
            label: row.label,
        }
    }
}

/// Everything needed to persist a panel whose message already exists on Discord.
pub struct PanelRecord<'a> {
    pub guild_id: u64,
    pub channel_id: u64,
    pub message_id: u64,
    pub title: &'a str,
    pub description: &'a str,
    pub color: Option<u32>,
    pub created_by: u64,
    pub entries: &'a [PanelEntry],
}

impl ReactionRoleRepo {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn insert(&self, record: PanelRecord<'_>) -> CoreResult<i64> {
        let mut tx = self.pool.begin().await?;

        let panel_id: i64 = sqlx::query_scalar(
            "INSERT INTO reaction_role_panels
                (guild_id, channel_id, message_id, title, description, color, created_by)
             VALUES (?, ?, ?, ?, ?, ?, ?)
             RETURNING id",
        )
        .bind(to_db(record.guild_id))
        .bind(to_db(record.channel_id))
        .bind(to_db(record.message_id))
        .bind(record.title)
        .bind(record.description)
        .bind(record.color.map(i64::from))
        .bind(to_db(record.created_by))
        .fetch_one(&mut *tx)
        .await?;

        for (position, entry) in record.entries.iter().enumerate() {
            sqlx::query(
                "INSERT INTO reaction_role_entries (panel_id, emoji, emoji_key, role_id, label, position)
                 VALUES (?, ?, ?, ?, ?, ?)",
            )
            .bind(panel_id)
            .bind(&entry.emoji)
            .bind(&entry.emoji_key)
            .bind(to_db(entry.role_id))
            .bind(&entry.label)
            .bind(position as i64)
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;
        Ok(panel_id)
    }

    pub async fn list_for_guild(&self, guild_id: u64) -> CoreResult<Vec<Panel>> {
        let rows: Vec<PanelRow> = sqlx::query_as(
            "SELECT * FROM reaction_role_panels WHERE guild_id = ? ORDER BY id DESC",
        )
        .bind(to_db(guild_id))
        .fetch_all(&self.pool)
        .await?;

        let entries: Vec<EntryRow> = sqlx::query_as(
            "SELECT e.panel_id, e.emoji, e.emoji_key, e.role_id, e.label
             FROM reaction_role_entries e
             JOIN reaction_role_panels p ON p.id = e.panel_id
             WHERE p.guild_id = ?
             ORDER BY e.panel_id, e.position",
        )
        .bind(to_db(guild_id))
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(|row| {
                let mine = entries
                    .iter()
                    .filter(|e| e.panel_id == row.id)
                    .map(|e| PanelEntry {
                        emoji: e.emoji.clone(),
                        emoji_key: e.emoji_key.clone(),
                        role_id: from_db(e.role_id),
                        label: e.label.clone(),
                    })
                    .collect();
                row.into_panel(mine)
            })
            .collect())
    }

    pub async fn get(&self, guild_id: u64, panel_id: i64) -> CoreResult<Option<Panel>> {
        let row: Option<PanelRow> =
            sqlx::query_as("SELECT * FROM reaction_role_panels WHERE id = ? AND guild_id = ?")
                .bind(panel_id)
                .bind(to_db(guild_id))
                .fetch_optional(&self.pool)
                .await?;

        let Some(row) = row else { return Ok(None) };

        let entries: Vec<EntryRow> = sqlx::query_as(
            "SELECT panel_id, emoji, emoji_key, role_id, label FROM reaction_role_entries
             WHERE panel_id = ? ORDER BY position",
        )
        .bind(panel_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(Some(
            row.into_panel(entries.into_iter().map(Into::into).collect()),
        ))
    }

    pub async fn delete(&self, panel_id: i64) -> CoreResult<()> {
        sqlx::query("DELETE FROM reaction_role_panels WHERE id = ?")
            .bind(panel_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Called when the panel message disappears from Discord.
    pub async fn delete_by_message(&self, message_id: u64) -> CoreResult<bool> {
        let result = sqlx::query("DELETE FROM reaction_role_panels WHERE message_id = ?")
            .bind(to_db(message_id))
            .execute(&self.pool)
            .await?;
        Ok(result.rows_affected() > 0)
    }

    /// Hot path for the gateway: which role does this reaction grant?
    pub async fn find_role(&self, message_id: u64, emoji_key: &str) -> CoreResult<Option<u64>> {
        let role: Option<i64> = sqlx::query_scalar(
            "SELECT e.role_id FROM reaction_role_entries e
             JOIN reaction_role_panels p ON p.id = e.panel_id
             WHERE p.message_id = ? AND e.emoji_key = ?",
        )
        .bind(to_db(message_id))
        .bind(emoji_key)
        .fetch_optional(&self.pool)
        .await?;
        Ok(role.map(from_db))
    }
}
