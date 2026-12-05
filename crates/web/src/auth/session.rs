//! What we keep in the session, and the `CurrentUser` extractor.

use std::time::{SystemTime, UNIX_EPOCH};

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use serde::{Deserialize, Serialize};
use tower_sessions::Session;

use super::UserGuild;
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

const USER_KEY: &str = "user";
const OAUTH_STATE_KEY: &str = "oauth_state";
const GUILDS_KEY: &str = "guilds";

/// `/users/@me/guilds` is tightly rate-limited, so it's cached per session.
const GUILD_CACHE_SECS: u64 = 120;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SessionUser {
    pub id: String,
    pub username: String,
    pub global_name: Option<String>,
    pub avatar: Option<String>,
    pub access_token: String,
    #[serde(default)]
    pub refresh_token: String,
    /// Unix seconds when `access_token` stops working.
    #[serde(default)]
    pub expires_at: u64,
}

#[derive(Serialize, Deserialize)]
struct CachedGuilds {
    fetched_at: u64,
    guilds: Vec<UserGuild>,
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn session_err(err: tower_sessions::session::Error) -> ApiError {
    ApiError::Internal(anyhow::anyhow!(err))
}

/// Typed helpers over the raw session.
pub struct SessionData;

impl SessionData {
    pub async fn set_oauth_state(session: &Session, state: &str) -> ApiResult<()> {
        session
            .insert(OAUTH_STATE_KEY, state)
            .await
            .map_err(session_err)
    }

    pub async fn take_oauth_state(session: &Session) -> ApiResult<Option<String>> {
        session.remove(OAUTH_STATE_KEY).await.map_err(session_err)
    }

    pub async fn log_in(session: &Session, user: SessionUser) -> ApiResult<()> {
        // New id on privilege change prevents session fixation.
        session.cycle_id().await.map_err(session_err)?;
        session.insert(USER_KEY, user).await.map_err(session_err)
    }

    pub async fn log_out(session: &Session) -> ApiResult<()> {
        session.flush().await.map_err(session_err)
    }
}

/// The logged-in user. Using it as a handler argument makes the route
/// require login (401 otherwise).
pub struct CurrentUser {
    pub user: SessionUser,
    pub session: Session,
}

impl FromRequestParts<AppState> for CurrentUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let session = Session::from_request_parts(parts, state)
            .await
            .map_err(|(_, msg)| ApiError::Internal(anyhow::anyhow!(msg)))?;
        let user: SessionUser = session
            .get(USER_KEY)
            .await
            .map_err(session_err)?
            .ok_or(ApiError::Unauthorized)?;
        Ok(Self { user, session })
    }
}

impl CurrentUser {
    /// A Discord access token that is still valid, refreshing it when needed.
    ///
    /// Discord rotates refresh tokens, so concurrent requests must not each
    /// spend the same one: the newest tokens per user live in `state.tokens`,
    /// and only one refresh runs at a time.
    async fn access_token(&self, state: &AppState) -> ApiResult<String> {
        const MARGIN: u64 = 60;
        if self.user.expires_at > now() + MARGIN {
            return Ok(self.user.access_token.clone());
        }

        let mut tokens = state.tokens.lock().await;
        let mut latest = tokens
            .get(&self.user.id)
            .filter(|t| t.expires_at >= self.user.expires_at)
            .cloned()
            .unwrap_or_else(|| self.user.clone());

        if latest.expires_at <= now() + MARGIN {
            if latest.refresh_token.is_empty() {
                SessionData::log_out(&self.session).await?;
                return Err(ApiError::Unauthorized);
            }
            match state.oauth.refresh(&latest.refresh_token).await {
                Ok(t) => {
                    latest.access_token = t.access_token;
                    latest.refresh_token = t.refresh_token;
                    latest.expires_at = now() + t.expires_in;
                }
                Err(err) => {
                    tracing::warn!(%err, user = %self.user.id, "token refresh failed; logging out");
                    tokens.remove(&self.user.id);
                    SessionData::log_out(&self.session).await?;
                    return Err(ApiError::Unauthorized);
                }
            }
        }

        tokens.insert(self.user.id.clone(), latest.clone());
        self.session
            .insert(USER_KEY, latest.clone())
            .await
            .map_err(session_err)?;
        Ok(latest.access_token)
    }

    /// Guilds the user can manage, from cache when fresh.
    pub async fn manageable_guilds(
        &self,
        state: &AppState,
        force: bool,
    ) -> ApiResult<Vec<UserGuild>> {
        if !force {
            let cached: Option<CachedGuilds> =
                self.session.get(GUILDS_KEY).await.map_err(session_err)?;
            if let Some(c) =
                cached.filter(|c| now().saturating_sub(c.fetched_at) < GUILD_CACHE_SECS)
            {
                return Ok(c.guilds);
            }
        }

        let token = self.access_token(state).await?;
        let guilds = match state.oauth.user_guilds(&token).await {
            Ok(g) => g,
            Err(err) if err.status() == Some(reqwest::StatusCode::UNAUTHORIZED) => {
                // Token revoked or expired: force a fresh login.
                SessionData::log_out(&self.session).await?;
                return Err(ApiError::Unauthorized);
            }
            Err(err) => return Err(err.into()),
        };

        let guilds: Vec<UserGuild> = guilds.into_iter().filter(UserGuild::can_manage).collect();
        self.session
            .insert(
                GUILDS_KEY,
                CachedGuilds {
                    fetched_at: now(),
                    guilds: guilds.clone(),
                },
            )
            .await
            .map_err(session_err)?;
        Ok(guilds)
    }

    /// Authorise access to one guild. Every `/api/guilds/{id}/…` route calls this.
    pub async fn require_guild(&self, state: &AppState, guild_id: &str) -> ApiResult<UserGuild> {
        let find = |list: Vec<UserGuild>| list.into_iter().find(|g| g.id == guild_id);

        if let Some(g) = find(self.manageable_guilds(state, false).await?) {
            return Ok(g);
        }
        // Maybe permissions changed since the cache was filled.
        find(self.manageable_guilds(state, true).await?)
            .ok_or_else(|| ApiError::forbidden("你沒有這個伺服器的管理權限。"))
    }

    pub fn user_id(&self) -> u64 {
        self.user.id.parse().unwrap_or(0)
    }
}
