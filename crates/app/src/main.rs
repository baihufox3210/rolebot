//! Composition root: build shared dependencies once, then run the gateway bot
//! and the dashboard side by side. Either one stopping stops the process.

use std::sync::Arc;

use anyhow::Result;
use rolebot_bot::BotDeps;
use rolebot_core::repo::{MarriageRepo, ReactionRoleRepo};
use rolebot_core::services::ReactionRoleService;
use rolebot_core::{db, Config};
use rolebot_web::WebDeps;
use serenity::all::Http;
use tokio::sync::watch;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<()> {
    let _ = dotenvy::dotenv();
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,serenity=warn,tracing::span=warn".into()),
        )
        .init();

    let config = Config::from_env()?;
    let fixed_marriages =
        rolebot_core::fixed_marriages::load(std::path::Path::new(&config.fixed_marriages_file))?;
    let pool = db::connect(&config.database_url).await?;

    let reaction_role_repo = ReactionRoleRepo::new(pool.clone());
    let http = Arc::new(Http::new(&config.discord_token));
    let reaction_roles = ReactionRoleService::new(http.clone(), reaction_role_repo.clone());

    let mut client = rolebot_bot::build_client(
        &config.discord_token,
        BotDeps {
            reaction_roles: reaction_role_repo,
            marriage: MarriageRepo::new(pool.clone()),
            fixed_marriages,
        },
    )
    .await?;
    let shard_manager = client.shard_manager.clone();

    let (stop_tx, mut stop_rx) = watch::channel(false);
    let web_shutdown = async move {
        let _ = stop_rx.changed().await;
    };

    let web = rolebot_web::serve(
        WebDeps {
            config,
            http,
            reaction_roles,
            pool: pool.clone(),
        },
        web_shutdown,
    );
    let bot = async { client.start().await.map_err(anyhow::Error::from) };

    tokio::select! {
        res = bot => { tracing::error!(?res, "bot stopped"); }
        res = web => { tracing::error!(?res, "dashboard stopped"); }
        _ = tokio::signal::ctrl_c() => { tracing::info!("shutting down"); }
    }

    let _ = stop_tx.send(true);
    shard_manager.shutdown_all().await;
    pool.close().await;
    Ok(())
}
