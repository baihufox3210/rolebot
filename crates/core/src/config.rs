use anyhow::{Context, Result};

/// Runtime configuration, read once at startup.
#[derive(Clone, Debug)]
pub struct Config {
    /// Bot token from the Discord developer portal (Bot tab).
    pub discord_token: String,
    /// OAuth2 application id (also the bot's user id for invites).
    pub client_id: String,
    /// OAuth2 client secret, used by the dashboard login.
    pub client_secret: String,
    /// Public base URL of the dashboard, e.g. `http://localhost:7200`.
    pub public_url: String,
    /// Address the HTTP server binds to.
    pub bind_addr: String,
    /// SQLx connection string, e.g. `sqlite://rolebot.db?mode=rwc`.
    pub database_url: String,
    /// JSON file listing permanently married couples.
    pub fixed_marriages_file: String,
}



impl Config {
    pub fn from_env() -> Result<Self> {
        fn required(key: &str) -> Result<String> {
            std::env::var(key).with_context(|| format!("missing environment variable {key}"))
        }
        fn optional(key: &str, default: &str) -> String {
            std::env::var(key).unwrap_or_else(|_| default.to_owned())
        }

        Ok(Self {
            discord_token: required("DISCORD_TOKEN")?,
            client_id: required("DISCORD_CLIENT_ID")?,
            client_secret: required("DISCORD_CLIENT_SECRET")?,
            public_url: optional("PUBLIC_URL", "http://localhost:7200")
                .trim_end_matches('/')
                .to_owned(),
            bind_addr: optional("BIND_ADDR", "0.0.0.0:7200"),
            database_url: optional("DATABASE_URL", "sqlite://rolebot.db?mode=rwc"),
            fixed_marriages_file: optional("FIXED_MARRIAGES_FILE", "/config/fixed_marriages.json"),
        })
    }

    pub fn oauth_redirect_uri(&self) -> String {
        format!("{}/auth/callback", self.public_url)
    }

    /// Cookies are marked `Secure` only when the dashboard is served over HTTPS.
    pub fn secure_cookies(&self) -> bool {
        self.public_url.starts_with("https://")
    }
}

