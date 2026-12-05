use std::sync::Arc;

use anyhow::Result;
use rolebot_core::services::ReactionRoleService;
use rolebot_core::Config;
use serenity::all::{Http, UserId};

use std::collections::HashMap;

use tokio::sync::Mutex;

use crate::auth::{DiscordOAuth, SessionUser};
use crate::WebDeps;

/// Permissions requested when inviting the bot:
/// View Channels, Send Messages, Embed Links, Add Reactions,
/// Read Message History, Manage Roles.
pub const BOT_INVITE_PERMISSIONS: u64 = 1024 | 2048 | 16384 | 64 | 65536 | 268_435_456;

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    /// Bot-token HTTP client, shared with the services.
    pub http: Arc<Http>,
    pub bot_user_id: UserId,
    pub oauth: Arc<DiscordOAuth>,
    pub reaction_roles: ReactionRoleService,
    /// Newest Discord tokens per user id; see `CurrentUser::access_token`.
    pub tokens: Arc<Mutex<HashMap<String, SessionUser>>>,
}

impl AppState {
    pub async fn new(deps: WebDeps) -> Result<Self> {
        let bot_user_id = deps.http.get_current_user().await?.id;
        let oauth = DiscordOAuth::new(&deps.config)?;
        Ok(Self {
            config: Arc::new(deps.config),
            http: deps.http,
            bot_user_id,
            oauth: Arc::new(oauth),
            reaction_roles: deps.reaction_roles,
            tokens: Arc::default(),
        })
    }

    pub fn invite_url(&self, guild_id: &str) -> String {
        format!(
            "https://discord.com/oauth2/authorize?client_id={}&scope=bot%20applications.commands&permissions={}&guild_id={}&disable_guild_select=true",
            self.config.client_id, BOT_INVITE_PERMISSIONS, guild_id
        )
    }
}
