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
    /// Members who are permanently married to each other. From `FIXED_MARRIAGES="a:b,c:d"`.
    pub fixed_marriages: Vec<(u64, u64)>,
}

/// Parse `"a:b,c:d"` into id pairs. Empty input gives no pairs.
pub fn parse_pairs(raw: &str) -> Result<Vec<(u64, u64)>> {
    let mut pairs = Vec::new();
    for item in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let (a, b) = item
            .split_once(':')
            .with_context(|| format!("FIXED_MARRIAGES entry '{item}' must look like id:id"))?;
        let a: u64 = a.trim().parse().with_context(|| format!("bad id in '{item}'"))?;
        let b: u64 = b.trim().parse().with_context(|| format!("bad id in '{item}'"))?;
        anyhow::ensure!(a != b, "FIXED_MARRIAGES cannot marry an id to itself: '{item}'");
        pairs.push((a, b));
    }
    Ok(pairs)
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
            fixed_marriages: parse_pairs(&optional("FIXED_MARRIAGES", ""))?,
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

#[cfg(test)]
mod tests {
    use super::parse_pairs;

    #[test]
    fn parses_pairs_and_ignores_blanks() {
        assert_eq!(parse_pairs("").unwrap(), vec![]);
        assert_eq!(parse_pairs(" 1:2 , 3:4 ,").unwrap(), vec![(1, 2), (3, 4)]);
    }

    #[test]
    fn rejects_bad_entries() {
        assert!(parse_pairs("12").is_err());
        assert!(parse_pairs("1:x").is_err());
        assert!(parse_pairs("5:5").is_err());
    }
}
