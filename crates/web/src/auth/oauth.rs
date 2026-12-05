//! Minimal Discord OAuth2 (authorization code flow) client.

use anyhow::Result;
use reqwest::{Client, Url};
use rolebot_core::Config;
use serde::{Deserialize, Serialize};

const API: &str = "https://discord.com/api/v10";
const AUTHORIZE: &str = "https://discord.com/oauth2/authorize";
const SCOPES: &str = "identify guilds";

const PERM_ADMINISTRATOR: u64 = 1 << 3;
const PERM_MANAGE_GUILD: u64 = 1 << 5;

pub struct DiscordOAuth {
    client: Client,
    client_id: String,
    client_secret: String,
    redirect_uri: String,
}

#[derive(Deserialize)]
pub struct TokenResponse {
    pub access_token: String,
    pub refresh_token: String,
    /// Seconds until `access_token` expires.
    pub expires_in: u64,
}

#[derive(Deserialize)]
pub struct DiscordUser {
    pub id: String,
    pub username: String,
    pub global_name: Option<String>,
    pub avatar: Option<String>,
}

/// A guild as seen by the logged-in user (`GET /users/@me/guilds`).
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct UserGuild {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
    #[serde(default)]
    pub owner: bool,
    /// Bitfield as a decimal string.
    pub permissions: String,
}

impl UserGuild {
    fn perms(&self) -> u64 {
        self.permissions.parse().unwrap_or(0)
    }

    pub fn is_admin(&self) -> bool {
        self.owner || self.perms() & PERM_ADMINISTRATOR != 0
    }

    /// "Has control" = owner, Administrator, or Manage Server.
    pub fn can_manage(&self) -> bool {
        self.is_admin() || self.perms() & PERM_MANAGE_GUILD != 0
    }

    pub fn icon_url(&self) -> Option<String> {
        self.icon.as_ref().map(|h| {
            format!(
                "https://cdn.discordapp.com/icons/{}/{}.png?size=128",
                self.id, h
            )
        })
    }
}

impl DiscordOAuth {
    pub fn new(config: &Config) -> Result<Self> {
        Ok(Self {
            client: Client::builder().user_agent("rolebot-dashboard").build()?,
            client_id: config.client_id.clone(),
            client_secret: config.client_secret.clone(),
            redirect_uri: config.oauth_redirect_uri(),
        })
    }

    pub fn authorize_url(&self, state: &str) -> String {
        Url::parse_with_params(
            AUTHORIZE,
            &[
                ("response_type", "code"),
                ("client_id", self.client_id.as_str()),
                ("scope", SCOPES),
                ("redirect_uri", self.redirect_uri.as_str()),
                ("state", state),
                ("prompt", "none"),
            ],
        )
        .expect("static URL is valid")
        .to_string()
    }

    pub async fn exchange_code(&self, code: &str) -> reqwest::Result<TokenResponse> {
        self.client
            .post(format!("{API}/oauth2/token"))
            .form(&[
                ("client_id", self.client_id.as_str()),
                ("client_secret", self.client_secret.as_str()),
                ("grant_type", "authorization_code"),
                ("code", code),
                ("redirect_uri", self.redirect_uri.as_str()),
            ])
            .send()
            .await?
            .error_for_status()?
            .json()
            .await
    }

    /// Trade a refresh token for a new access token (Discord rotates the
    /// refresh token too, so the old one must be discarded).
    pub async fn refresh(&self, refresh_token: &str) -> reqwest::Result<TokenResponse> {
        self.client
            .post(format!("{API}/oauth2/token"))
            .form(&[
                ("client_id", self.client_id.as_str()),
                ("client_secret", self.client_secret.as_str()),
                ("grant_type", "refresh_token"),
                ("refresh_token", refresh_token),
            ])
            .send()
            .await?
            .error_for_status()?
            .json()
            .await
    }

    pub async fn current_user(&self, token: &str) -> reqwest::Result<DiscordUser> {
        self.get(token, "/users/@me").await
    }

    pub async fn user_guilds(&self, token: &str) -> reqwest::Result<Vec<UserGuild>> {
        self.get(token, "/users/@me/guilds").await
    }

    async fn get<T: serde::de::DeserializeOwned>(
        &self,
        token: &str,
        path: &str,
    ) -> reqwest::Result<T> {
        self.client
            .get(format!("{API}{path}"))
            .bearer_auth(token)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await
    }
}
