//! HTTP dashboard.
//!
//! - `auth/`    Discord OAuth2 login and the session-backed `CurrentUser` extractor
//! - `discord`  read-only lookups done with the bot token (channels, roles, …)
//! - `routes/`  one module per resource; `routes::router` assembles them
//! - `static/`  the single-page frontend, embedded into the binary

mod auth;
mod discord;
mod error;
mod routes;
mod state;

use std::sync::Arc;

use anyhow::Result;
use rolebot_core::services::ReactionRoleService;
use rolebot_core::Config;
use serenity::all::Http;
use tokio::net::TcpListener;
use tower_http::trace::TraceLayer;
use tower_sessions::cookie::{time::Duration, SameSite};
use tower_sessions::session_store::ExpiredDeletion;
use tower_sessions::{Expiry, SessionManagerLayer};
use tower_sessions_sqlx_store::SqliteStore;

pub use state::AppState;

pub struct WebDeps {
    pub config: Config,
    pub http: Arc<Http>,
    pub reaction_roles: ReactionRoleService,
    /// Same database as the bot; sessions live in the `tower_sessions` table.
    pub pool: sqlx::SqlitePool,
}

pub async fn serve(
    deps: WebDeps,
    shutdown: impl std::future::Future<Output = ()> + Send + 'static,
) -> Result<()> {
    let bind_addr = deps.config.bind_addr.clone();
    let secure = deps.config.secure_cookies();
    let deps_pool = deps.pool.clone();
    let state = AppState::new(deps).await?;

    // Sessions persist in SQLite, so deploying or restarting does not log
    // anyone out. The cookie lasts 30 days from the last visit.
    let store = SqliteStore::new(deps_pool);
    store.migrate().await?;
    tokio::spawn({
        let store = store.clone();
        async move {
            let _ = store
                .continuously_delete_expired(tokio::time::Duration::from_secs(3600))
                .await;
        }
    });
    let sessions = SessionManagerLayer::new(store)
        .with_name("rolebot_session")
        .with_secure(secure)
        .with_same_site(SameSite::Lax)
        .with_http_only(true)
        .with_expiry(Expiry::OnInactivity(Duration::days(30)));

    let app = routes::router(state)
        .layer(sessions)
        .layer(TraceLayer::new_for_http());

    let listener = TcpListener::bind(&bind_addr).await?;
    tracing::info!("dashboard listening on http://{bind_addr}");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown)
        .await?;
    Ok(())
}
