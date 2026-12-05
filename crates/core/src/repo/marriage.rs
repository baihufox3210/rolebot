use sqlx::SqlitePool;

use super::{from_db, to_db};
use crate::CoreResult;

/// Storage for the marriage game: partners, affection, once-a-day actions and the draw pool.
#[derive(Clone)]
pub struct MarriageRepo {
    pool: SqlitePool,
}

impl MarriageRepo {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    /// Record that a member spoke on `day`. Writes only when the day changed.
    pub async fn touch_member(&self, guild_id: u64, user_id: u64, day: i64) -> CoreResult<()> {
        sqlx::query(
            "INSERT INTO member_activity (guild_id, user_id, last_day) VALUES (?, ?, ?)
             ON CONFLICT (guild_id, user_id) DO UPDATE SET last_day = excluded.last_day
             WHERE member_activity.last_day <> excluded.last_day",
        )
        .bind(to_db(guild_id))
        .bind(to_db(user_id))
        .bind(day)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Members who spoke on or after `since_day`.
    pub async fn active_members(&self, guild_id: u64, since_day: i64) -> CoreResult<Vec<u64>> {
        let rows = sqlx::query_scalar::<_, i64>(
            "SELECT user_id FROM member_activity WHERE guild_id = ? AND last_day >= ?",
        )
        .bind(to_db(guild_id))
        .bind(since_day)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.into_iter().map(from_db).collect())
    }

    /// The partner `user_id` currently has, if any.
    pub async fn spouse(&self, guild_id: u64, user_id: u64) -> CoreResult<Option<u64>> {
        let row = sqlx::query_scalar::<_, i64>(
            "SELECT target_id FROM marriages WHERE guild_id = ? AND user_id = ?",
        )
        .bind(to_db(guild_id))
        .bind(to_db(user_id))
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(from_db))
    }

    /// How many members currently have `target_id` as their partner.
    pub async fn admirers(&self, guild_id: u64, target_id: u64) -> CoreResult<i64> {
        let count = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM marriages WHERE guild_id = ? AND target_id = ?",
        )
        .bind(to_db(guild_id))
        .bind(to_db(target_id))
        .fetch_one(&self.pool)
        .await?;
        Ok(count)
    }

    /// Set `user_id`'s partner, replacing any previous one.
    pub async fn set_spouse(
        &self,
        guild_id: u64,
        user_id: u64,
        target_id: u64,
        how: &str,
        now: i64,
    ) -> CoreResult<()> {
        sqlx::query(
            "INSERT INTO marriages (guild_id, user_id, target_id, how, updated_at)
             VALUES (?, ?, ?, ?, ?)
             ON CONFLICT (guild_id, user_id) DO UPDATE SET
                 target_id = excluded.target_id,
                 how = excluded.how,
                 updated_at = excluded.updated_at",
        )
        .bind(to_db(guild_id))
        .bind(to_db(user_id))
        .bind(to_db(target_id))
        .bind(how)
        .bind(now)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Affection `user_id` has toward `target_id`.
    pub async fn affection(&self, guild_id: u64, user_id: u64, target_id: u64) -> CoreResult<i64> {
        let points = sqlx::query_scalar::<_, i64>(
            "SELECT points FROM affection WHERE guild_id = ? AND user_id = ? AND target_id = ?",
        )
        .bind(to_db(guild_id))
        .bind(to_db(user_id))
        .bind(to_db(target_id))
        .fetch_optional(&self.pool)
        .await?;
        Ok(points.unwrap_or(0))
    }

    /// Add `gain` affection and return the new total.
    pub async fn add_affection(
        &self,
        guild_id: u64,
        user_id: u64,
        target_id: u64,
        gain: i64,
    ) -> CoreResult<i64> {
        let total = sqlx::query_scalar::<_, i64>(
            "INSERT INTO affection (guild_id, user_id, target_id, points) VALUES (?, ?, ?, ?)
             ON CONFLICT (guild_id, user_id, target_id) DO UPDATE SET points = points + excluded.points
             RETURNING points",
        )
        .bind(to_db(guild_id))
        .bind(to_db(user_id))
        .bind(to_db(target_id))
        .bind(gain)
        .fetch_one(&self.pool)
        .await?;
        Ok(total)
    }

    /// Mark `action` as used for `day`. Returns `false` if it was already used.
    pub async fn claim(&self, guild_id: u64, user_id: u64, day: i64, action: &str) -> CoreResult<bool> {
        let result = sqlx::query(
            "INSERT OR IGNORE INTO daily_actions (guild_id, user_id, day, action) VALUES (?, ?, ?, ?)",
        )
        .bind(to_db(guild_id))
        .bind(to_db(user_id))
        .bind(day)
        .bind(action)
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected() == 1)
    }
}
